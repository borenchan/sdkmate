// 自更新：检查 GitHub release，下载对应平台产物，替换 CLI 与 GUI 二进制。
//
// 关键设计：
// - CLI 与 GUI 版本必须对齐：同目录存在 sdkm-gui 时使用 desktop 组合包，一次替换两个二进制；
//   纯 CLI 安装继续使用单 CLI 包；目标版本缺少 desktop 包时直接报错，绝不产生版本不一致。
// - 回退不再使用本地 .bak：查询发布列表，选择低于当前版本且包含所需组合包的最新版本，
//   走与升级完全相同的下载/替换流程。
// - 替换前权限预检；全程 rename 不 delete（Windows 允许 rename 正在运行的 exe）。
// - 替换后逐个 spawn `--version` 验证；失败恢复原文件。

use crate::i18n;
use crate::install::downloader::{build_download_client, build_reqwest_client, download_best};
use crate::install::extractor::extract_archive;
use crate::manager::SdkManager;
use crate::report::{ProgressKind, err, lctx};
use crate::runtime::run_blocking;
use anyhow::Result;
use sdkm_util::consts::SDKM_TMP_DIR;
use sdkm_util::path::get_sdkm_home;
use serde::Deserialize;
use std::cmp::Reverse;
use std::env;
use std::fs;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tracing::{debug, info, instrument};

/// GitHub releases/latest API（拿 tag_name + assets 下载 URL，单请求）
const RELEASES_API: &str = "https://api.github.com/repos/borenchan/sdkmate/releases/latest";

/// GitHub releases 列表 API（回退时挑选上一个可用版本；100 条足够覆盖历史）
const RELEASES_LIST_API: &str = "https://api.github.com/repos/borenchan/sdkmate/releases?per_page=100";

/// 当前二进制版本（编译期烤入，与 `--version` 一致）
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// 探测二进制版本的最长等待时间（旧版 GUI 不认识 --version 会打开窗口，必须兜底 kill）
const VERSION_PROBE_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Deserialize, Clone)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
    /// 草稿/预发布不参与回退（与 releases/latest 的默认语义一致）
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

#[derive(Deserialize, Clone)]
struct Asset {
    name: String,
    browser_download_url: String,
}

/// 需要替换的二进制组合
#[derive(Clone, Copy, PartialEq, Eq)]
enum Bundle {
    /// 只有 CLI 的纯命令行安装
    Cli,
    /// CLI + GUI 同目录的桌面组合
    Desktop,
}

/// 自更新结果（CLI 忽略返回值；GUI 据此决定是否提示重启）
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelfUpdateOutcome {
    /// 升级检查：所有二进制都已是目标版本
    UpToDate { version: String },
    /// 仅检查：存在可用更新
    Checked { latest: String },
    /// 已替换到新版本
    Updated { version: String },
    /// 已回退到旧版本
    RolledBack { version: String },
}

/// 同目录下参与版本对齐的二进制
struct InstalledBinaries {
    cli: PathBuf,
    gui: Option<PathBuf>,
}

impl InstalledBinaries {
    fn bundle(&self) -> Bundle {
        if self.gui.is_some() {
            Bundle::Desktop
        } else {
            Bundle::Cli
        }
    }
}

impl SdkManager {
    /// 查询 GitHub 最新版本号（只读：不下载不替换；供检查更新/GUI 复用）
    #[instrument(skip(self), err(Debug))]
    pub async fn fetch_latest_version_async(&self) -> Result<String> {
        let release = self.fetch_latest_release().await?;
        Ok(strip_v(&release.tag_name).to_string())
    }

    /// 回退目标：低于当前版本、且包含所需组合包的最新发布版本（只读，供 GUI 确认弹窗展示）
    #[instrument(skip(self), err(Debug))]
    pub async fn fetch_previous_version_async(&self) -> Result<String> {
        let release = self.fetch_previous_release().await?;
        Ok(strip_v(&release.tag_name).to_string())
    }

    /// 拉取 GitHub 最新 release（token 只注入本请求，避免下载时把 token 发给镜像第三方）
    async fn fetch_latest_release(&self) -> Result<Release> {
        self.sink.info_msg(i18n::checking_latest());
        let client = build_reqwest_client(&self.config.network, self.sink.locale())?;
        info!(url = RELEASES_API, "update check request");
        let mut req = client.get(RELEASES_API).header("Accept", "application/vnd.github+json");
        if let Some(token) = &self.config.network.github_token {
            req = req.header("Authorization", format!("Bearer {}", token));
        }
        let resp = lctx(req.send().await, i18n::gh_api_query_failed(), self.sink.locale())?;
        let status = resp.status();
        if !status.is_success() {
            return Err(err(i18n::gh_api_http(&status.to_string()), self.sink.locale()));
        }
        lctx(resp.json().await, i18n::gh_latest_parse_failed(), self.sink.locale())
    }

    /// 拉取发布列表（回退挑选目标版本用）
    async fn fetch_releases(&self) -> Result<Vec<Release>> {
        self.sink.info_msg(i18n::querying_releases());
        let client = build_reqwest_client(&self.config.network, self.sink.locale())?;
        info!(url = RELEASES_LIST_API, "update rollback query request");
        let mut req = client.get(RELEASES_LIST_API).header("Accept", "application/vnd.github+json");
        if let Some(token) = &self.config.network.github_token {
            req = req.header("Authorization", format!("Bearer {}", token));
        }
        let resp = lctx(req.send().await, i18n::gh_api_query_failed(), self.sink.locale())?;
        let status = resp.status();
        if !status.is_success() {
            return Err(err(i18n::gh_api_http(&status.to_string()), self.sink.locale()));
        }
        lctx(resp.json().await, i18n::gh_releases_parse_failed(), self.sink.locale())
    }

    /// 挑选回退目标：版本低于当前、含所需组合包、版本号最大
    async fn fetch_previous_release(&self) -> Result<Release> {
        let bundle = i18n::with_locale(self.sink.locale(), installed_binaries)?.bundle();
        let wanted_asset = i18n::with_locale(self.sink.locale(), || asset_name(bundle))?;
        let mut older: Vec<Release> = self
            .fetch_releases()
            .await?
            .into_iter()
            .filter(|r| !r.draft && !r.prerelease)
            .filter(|r| is_newer(CURRENT_VERSION, strip_v(&r.tag_name)))
            .filter(|r| r.assets.iter().any(|a| a.name == wanted_asset))
            .collect();
        // 高版本在前
        older.sort_by_key(|r| Reverse(parse_ver(strip_v(&r.tag_name))));
        lctx(
            older.into_iter().next(),
            i18n::no_older_release(wanted_asset),
            self.sink.locale(),
        )
    }

    /// 异步自更新核心：查询 → 对齐检查 →（--check 到此为止）下载解压 → 替换验证
    /// 自更新入口（检查 GitHub release → 下载 → 替换 → 验证；runtime 由调用端持有）
    #[instrument(skip(self), err(Debug), fields(check, rollback))]
    pub async fn update_self_async(&self, check: bool, rollback: bool) -> Result<SelfUpdateOutcome> {
        let locale = self.sink.locale();
        if check && rollback {
            return Err(err(i18n::check_rollback_exclusive(), locale));
        }
        // 包管理器安装防护：原地替换会破坏包管理器的版本记录，一进来就挡（不查网、不下载）。
        // `--check` 只读不写，放行（用户看版本差无妨）；真正要动二进制的路径全部拦截
        let exe = env::current_exe().ok();
        if let Some(manager) = exe.as_deref().and_then(|p| self_update_block_reason(check, p)) {
            let exe_dir = exe
                .as_deref()
                .and_then(|p| p.parent())
                .map(|d| d.display().to_string())
                .unwrap_or_default();
            return Err(err(i18n::managed_by_package_manager(&exe_dir, manager), locale));
        }
        let release = if rollback {
            self.fetch_previous_release().await?
        } else {
            self.fetch_latest_release().await?
        };
        let target_version = strip_v(&release.tag_name).to_string();
        info!(current = CURRENT_VERSION, target = %target_version, check, rollback, "self update started");

        self.sink.detail_msg(i18n::current_version_detail(CURRENT_VERSION));
        self.sink.detail_msg(i18n::target_version_detail(&target_version));

        let binaries = i18n::with_locale(locale, installed_binaries)?;

        // 升级：CLI/GUI 都已对齐到最新 → 无操作；--check 只报告
        if !rollback && all_at_version(&binaries, &target_version) {
            self.sink.success_msg(i18n::already_up_to_date(&target_version));
            return Ok(SelfUpdateOutcome::UpToDate {
                version: target_version,
            });
        }
        if check {
            self.sink.info_msg(i18n::update_available(CURRENT_VERSION, &target_version));
            // 包管理器安装不能 self update，提示改用管理器自己的升级命令
            let hint = match exe.as_deref().and_then(package_manager_of) {
                Some(manager) => i18n::update_apply_hint_managed(manager),
                None => i18n::update_apply_hint(),
            };
            self.sink.info_msg(hint);
            return Ok(SelfUpdateOutcome::Checked { latest: target_version });
        }

        // ── 匹配平台产物（有 GUI 必须用 desktop 组合包）──
        let bundle = binaries.bundle();
        let asset_name = i18n::with_locale(locale, || asset_name(bundle))?;
        let asset = lctx(
            release.assets.iter().find(|a| a.name == asset_name),
            i18n::asset_not_in_release(asset_name, &target_version),
            locale,
        )?;
        // GitHub 下载镜像/国内镜像候选（白名单域名展开，API 直链原样保留）
        let download_candidates = self.config.network.download_candidates(&asset.browser_download_url);

        // ── 权限预检：在 CLI 父目录试写（碰网络前挡权限失败）──
        let exe_dir = lctx(binaries.cli.parent(), i18n::cli_no_parent(), locale)?;
        i18n::with_locale(locale, || check_writable(exe_dir))?;

        // ── 下载 ──
        let home = get_sdkm_home()?;
        let work_dir = home.join(SDKM_TMP_DIR).join("self_update");
        lctx(fs::create_dir_all(&work_dir), i18n::work_dir_create_failed(), locale)?;
        let archive_path = work_dir.join(asset_name);
        let extract_dir = work_dir.join("extract");
        // 兜底清理：下载/解压中途失败（? 提前返回）时半截包与解压目录不留到下次
        let mut cleanup = TempGuard {
            archive: &archive_path,
            extract: &extract_dir,
            armed: true,
        };

        self.sink.info_msg(i18n::downloading_asset(asset_name));
        let pb = self
            .sink
            .progress(ProgressKind::SelfUpdateDownload, i18n::downloading_sdkm().at(locale));
        let client = build_download_client(&self.config.network, locale)?;
        // 多候选单次尝试；单候选（最后一个兜底）允许 1 次重试
        let attempts = if download_candidates.len() > 1 { 1 } else { 2 };
        download_best(
            &client,
            &download_candidates,
            &archive_path,
            pb.as_ref(),
            self.sink.as_ref(),
            attempts,
        )
        .await?;
        pb.finish_with_message(i18n::download_complete().at(locale));
        info!(asset = %asset_name, "self update download completed");

        // ── 解压取包内 .sdkm/ 下的二进制 ──
        if extract_dir.exists() {
            let dir = extract_dir.clone();
            let _ = run_blocking(move || fs::remove_dir_all(dir)).await;
        }
        let ex_pb = self
            .sink
            .progress(ProgressKind::SelfUpdateExtract, i18n::extracting_short().at(locale));
        // 解压是长阻塞段，走阻塞线程池；pb 随闭包移入并带回，外层继续收尾
        let archive = archive_path.clone();
        let dest = extract_dir.clone();
        let (res, ex_pb) = run_blocking(move || {
            i18n::with_locale(locale, || {
                let r = extract_archive(&archive, &dest, ex_pb.as_ref());
                (r, ex_pb)
            })
        })
        .await?;
        res?;
        ex_pb.finish_with_message(i18n::extraction_complete().at(locale));
        info!(dir = %extract_dir.display(), "self update archive extracted");

        let new_cli = extract_dir.join(".sdkm").join(cli_bin_name());
        if !new_cli.exists() {
            return Err(err(i18n::extracted_cli_missing(&new_cli.display().to_string()), locale));
        }
        let new_gui = extract_dir.join(".sdkm").join(gui_bin_name());
        if binaries.gui.is_some() && !new_gui.exists() {
            return Err(err(i18n::desktop_bundle_missing_gui(asset_name, gui_bin_name()), locale));
        }

        // ── 替换 + 验证（失败恢复原文件）──
        let mut pairs = vec![(binaries.cli.clone(), new_cli)];
        if let Some(gui) = &binaries.gui {
            pairs.push((gui.clone(), new_gui));
        }
        i18n::with_locale(locale, || swap_binaries(&pairs, &target_version))?;
        info!(target = %target_version, "self update binaries replaced");

        // 清理下载/解压临时文件（discard 残留交给下次 clean_leftovers）
        cleanup.armed = false;
        if let Err(e) = fs::remove_file(&archive_path) {
            debug!(path = %archive_path.display(), error = %e, "failed to remove self-update archive");
        }
        let dir = extract_dir.clone();
        if let Err(e) = run_blocking(move || fs::remove_dir_all(dir)).await {
            debug!(error = %e, "failed to remove self-update extract dir");
        }

        if rollback {
            self.sink.success_msg(i18n::rolled_back(&target_version));
            Ok(SelfUpdateOutcome::RolledBack {
                version: target_version,
            })
        } else {
            self.sink.success_msg(i18n::updated(&target_version));
            if binaries.gui.is_some() {
                self.sink.info_msg(i18n::restart_gui_hint());
            }
            Ok(SelfUpdateOutcome::Updated {
                version: target_version,
            })
        }
    }
}

// ───────────────────────────── 替换 / 恢复 ─────────────────────────────

/// 自更新临时文件兜底：任何提前返回（下载/解压/替换失败）都会在 Drop 时清理；
/// 成功路径 disarm 后走异步清理（保持长阻塞段不进 runtime worker）
struct TempGuard<'a> {
    archive: &'a Path,
    extract: &'a Path,
    armed: bool,
}

impl Drop for TempGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(self.archive);
            let _ = fs::remove_dir_all(self.extract);
        }
    }
}

/// 待替换的一对：当前路径 + 新二进制路径 + 临时挪走的原文件
struct Staged {
    current: PathBuf,
    new_path: PathBuf,
    discard: PathBuf,
}

/// 一次替换全部二进制：先全部挪走旧文件，再全部换入新文件，最后逐个校验版本
///
/// 任何一步失败都会把已挪走的原文件恢复回来，避免 CLI/GUI 版本不一致。
fn swap_binaries(pairs: &[(PathBuf, PathBuf)], target_version: &str) -> Result<()> {
    let locale = i18n::context_locale();
    let work = work_dir()?;
    lctx(fs::create_dir_all(&work), i18n::work_dir_create_failed(), locale)?;
    let mut staged: Vec<Staged> = Vec::with_capacity(pairs.len());

    // 阶段 1：旧二进制 rename 到临时区（不 delete，避开 Windows 运行中锁定）
    for (current, new_path) in pairs {
        let name = bin_name(current);
        clean_leftovers(&work, &name);
        // 带 PID 的临时名：同一进程重复更新时不会撞上上次残留（运行中的 GUI 副本可能删不掉）
        let discard = work.join(format!("{}.{}.discard", name, std::process::id()));
        if let Err(e) = fs::rename(current, &discard) {
            restore_staged(&staged);
            return Err(err(
                i18n::set_aside_failed(&current.display().to_string(), &e.to_string()),
                locale,
            ));
        }
        staged.push(Staged {
            current: current.clone(),
            new_path: new_path.clone(),
            discard,
        });
    }

    // 阶段 2：新二进制换入
    for s in &staged {
        if let Err(e) = fs::rename(&s.new_path, &s.current) {
            restore_staged(&staged);
            return Err(err(
                i18n::place_new_failed(&s.current.display().to_string(), &e.to_string()),
                locale,
            ));
        }
    }

    // 验证：逐个执行 --version，确认版本与目标一致
    for s in &staged {
        match spawn_version(&s.current) {
            Ok(out) if reports_version(&out, target_version) => {}
            Ok(out) => {
                restore_staged(&staged);
                return Err(err(
                    i18n::version_mismatch(&s.current.display().to_string(), out.trim(), target_version),
                    locale,
                ));
            }
            Err(e) => {
                restore_staged(&staged);
                return Err(err(
                    i18n::new_binary_start_failed(&s.current.display().to_string(), &e.to_string()),
                    locale,
                ));
            }
        }
    }

    // 成功：清理临时副本；运行中的 GUI 副本可能删不掉，交给下次 clean_leftovers
    for s in &staged {
        let _ = fs::remove_file(&s.discard);
    }
    Ok(())
}

/// 替换失败时恢复：把已换入的新二进制移到 .bad，再把原文件换回
fn restore_staged(staged: &[Staged]) {
    for s in staged.iter().rev() {
        let bad = s.discard.with_extension("bad");
        if s.current.exists() {
            let _ = fs::remove_file(&bad);
            let _ = fs::rename(&s.current, &bad);
        }
        if s.discard.exists() {
            let _ = fs::rename(&s.discard, &s.current);
        }
        let _ = fs::remove_file(&bad);
    }
}

// ───────────────────────────── 工具函数 ─────────────────────────────

/// 当前进程同目录下参与版本对齐的二进制（CLI 必须存在；GUI 可选）
fn installed_binaries() -> Result<InstalledBinaries> {
    let locale = i18n::context_locale();
    let exe = lctx(env::current_exe(), i18n::cannot_locate_exe(), locale)?;
    let dir = lctx(exe.parent(), i18n::exe_no_parent(), locale)?;
    let cli = dir.join(cli_bin_name());
    if !cli.is_file() {
        return Err(err(i18n::cli_not_sibling(&cli.display().to_string()), locale));
    }
    let gui = dir.join(gui_bin_name());
    Ok(InstalledBinaries {
        cli,
        gui: gui.is_file().then_some(gui),
    })
}

/// 包管理器安装特征（exe 路径含这些片段说明二进制归包管理器管辖）。
/// brew 的真身在 Cellar/<name>/<ver>/（libexec），scoop 在 apps/<app>/current/，
/// winget portable 在 WinGet/Packages/；只匹配程序本体目录，不会误伤 links 里的 SDK。
fn package_manager_of(exe: &Path) -> Option<&'static str> {
    // Unix 路径区分大小写；Windows 不区分（自定义 Scoop 根可能是 D:\Scoop），先统一小写
    const MARKERS: &[(&str, &str)] = &[
        ("/Cellar/", "Homebrew"),
        ("/linuxbrew/", "Homebrew"),
        ("/scoop/apps/", "Scoop"),
        ("/WinGet/Packages/", "WinGet"),
    ];
    const WINDOWS_MARKERS: &[(&str, &str)] = &[
        ("/cellar/", "Homebrew"),
        ("/scoop/apps/", "Scoop"),
        ("/winget/packages/", "WinGet"),
    ];
    // 统一分隔符，同一份特征同时匹配 Unix 与 Windows 路径
    let norm = exe.to_string_lossy().replace('\\', "/");
    let (hay, markers): (String, &[(&str, &str)]) = if cfg!(windows) {
        (norm.to_lowercase(), WINDOWS_MARKERS)
    } else {
        (norm, MARKERS)
    };
    markers.iter().find(|(frag, _)| hay.contains(frag)).map(|(_, manager)| *manager)
}

/// 自更新是否应被包管理器拦截：`--check` 只读，放行；否则命中特征即拦截
fn self_update_block_reason(check: bool, exe: &Path) -> Option<&'static str> {
    if check { None } else { package_manager_of(exe) }
}

/// 所有已安装二进制是否都报告目标版本（GUI 不支持 --version 的旧版本会被视为未对齐）
fn all_at_version(binaries: &InstalledBinaries, version: &str) -> bool {
    let cli_ok = spawn_version(&binaries.cli)
        .map(|out| reports_version(&out, version))
        .unwrap_or(false);
    let gui_ok = binaries
        .gui
        .as_ref()
        .is_none_or(|path| spawn_version(path).map(|out| reports_version(&out, version)).unwrap_or(false));
    cli_ok && gui_ok
}

/// 探测 CLI 版本（供诊断展示同目录 CLI 的版本；GUI 版本取运行中编译期常量）
pub(crate) fn sibling_cli_version() -> Option<String> {
    let exe = env::current_exe().ok()?;
    let cli = exe.parent()?.join(cli_bin_name());
    if !cli.is_file() {
        return None;
    }
    spawn_version(&cli)
        .ok()
        .and_then(|out| out.split_whitespace().last().map(|v| v.trim_start_matches('v').to_string()))
        .filter(|v| !v.is_empty())
}

/// 当前平台的 CLI 单包名（编译期确定，与 CI 矩阵一致）
fn cli_asset_name() -> Result<&'static str> {
    let name = if cfg!(target_os = "windows") && cfg!(target_arch = "x86_64") {
        "sdkm-windows-x86_64.zip"
    } else if cfg!(target_os = "macos") && cfg!(target_arch = "aarch64") {
        "sdkm-macos-aarch64.tar.gz"
    } else if cfg!(target_os = "macos") && cfg!(target_arch = "x86_64") {
        "sdkm-macos-x86_64.tar.gz"
    } else if cfg!(target_os = "linux") && cfg!(target_arch = "x86_64") && cfg!(target_env = "musl") {
        "sdkm-linux-x86_64-musl.tar.gz"
    } else if cfg!(target_os = "linux") && cfg!(target_arch = "x86_64") && cfg!(target_env = "gnu") {
        "sdkm-linux-x86_64-gnu.tar.gz"
    } else if cfg!(target_os = "linux") && cfg!(target_arch = "aarch64") && cfg!(target_env = "musl") {
        "sdkm-linux-aarch64-musl.tar.gz"
    } else if cfg!(target_os = "linux") && cfg!(target_arch = "aarch64") && cfg!(target_env = "gnu") {
        "sdkm-linux-aarch64-gnu.tar.gz"
    } else {
        return Err(err(i18n::no_asset_for_platform(), i18n::context_locale()));
    };
    Ok(name)
}

/// 当前平台的 Desktop 组合包名（CLI+GUI，仅 gnu Linux/macOS/Windows 提供）
fn desktop_asset_name() -> Result<&'static str> {
    let name = if cfg!(target_os = "windows") && cfg!(target_arch = "x86_64") {
        "sdkm-desktop-windows-x86_64.zip"
    } else if cfg!(target_os = "macos") && cfg!(target_arch = "aarch64") {
        "sdkm-desktop-macos-aarch64.tar.gz"
    } else if cfg!(target_os = "macos") && cfg!(target_arch = "x86_64") {
        "sdkm-desktop-macos-x86_64.tar.gz"
    } else if cfg!(target_os = "linux") && cfg!(target_arch = "x86_64") && cfg!(target_env = "gnu") {
        "sdkm-desktop-linux-x86_64-gnu.tar.gz"
    } else if cfg!(target_os = "linux") && cfg!(target_arch = "aarch64") && cfg!(target_env = "gnu") {
        "sdkm-desktop-linux-aarch64-gnu.tar.gz"
    } else {
        return Err(err(i18n::no_desktop_for_platform(), i18n::context_locale()));
    };
    Ok(name)
}

fn asset_name(bundle: Bundle) -> Result<&'static str> {
    match bundle {
        Bundle::Cli => cli_asset_name(),
        Bundle::Desktop => desktop_asset_name(),
    }
}

/// 当前平台的 CLI 二进制文件名（包内 .sdkm/ 下）
fn cli_bin_name() -> &'static str {
    if cfg!(windows) { "sdkm.exe" } else { "sdkm" }
}

/// 当前平台的 GUI 二进制文件名（包内 .sdkm/ 下）
fn gui_bin_name() -> &'static str {
    if cfg!(windows) { "sdkm-gui.exe" } else { "sdkm-gui" }
}

/// self_update 工作目录（<home>/.tmp/self_update）：存放下载/解压/临时副本，
/// 使 exe 同目录保持干净（临时副本残留都在此，不污染 sdkm 安装目录）
fn work_dir() -> Result<PathBuf> {
    let home = get_sdkm_home()?;
    Ok(home.join(SDKM_TMP_DIR).join("self_update"))
}

/// exe 的文件名（用于在 work_dir 下构造临时副本名）
fn bin_name(exe: &Path) -> String {
    exe.file_name().and_then(|n| n.to_str()).unwrap_or("sdkm").to_string()
}

/// 清理 work_dir 下残留的临时副本：
/// - .bak 为旧版本备份机制的遗留文件（机制已取消）
/// - .discard/.bad 为替换中断留下的副本
fn clean_leftovers(work: &Path, name: &str) {
    let prefix = format!("{}.", name);
    let Ok(entries) = fs::read_dir(work) else {
        return;
    };
    for entry in entries.flatten() {
        let fname = entry.file_name().to_string_lossy().to_string();
        let ours = fname.starts_with(&prefix)
            && ["discard", "bad", "bak"]
                .iter()
                .any(|ext| fname.ends_with(&format!(".{}", ext)));
        if ours {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// 权限预检：在 exe 父目录建临时文件试写，PermissionDenied → bail（碰网络前挡）
fn check_writable(dir: &Path) -> Result<()> {
    let locale = i18n::context_locale();
    let test = dir.join(".sdkm_write_test");
    match fs::File::create(&test) {
        Ok(_) => {
            let _ = fs::remove_file(&test);
            Ok(())
        }
        Err(e) if e.kind() == ErrorKind::PermissionDenied => {
            Err(err(i18n::no_write_permission(&dir.display().to_string()), locale))
        }
        Err(e) => {
            let _ = fs::remove_file(&test);
            Err(err(i18n::cannot_write(&dir.display().to_string(), &e.to_string()), locale))
        }
    }
}

/// spawn exe --version，返回 stdout（带超时，避免旧版 GUI 打开窗口后永久阻塞）
fn spawn_version(exe: &Path) -> Result<String> {
    let locale = i18n::context_locale();
    let mut child = Command::new(exe)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| anyhow::anyhow!(e).context(i18n::spawn_version_failed(&exe.display().to_string()).at(locale)))?;

    let deadline = Instant::now() + VERSION_PROBE_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return Err(err(
                        i18n::version_exit_failed(&exe.display().to_string(), &status.to_string()),
                        locale,
                    ));
                }
                break;
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(err(i18n::version_timeout(&exe.display().to_string()), locale));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(err(
                    i18n::version_wait_failed(&exe.display().to_string(), &e.to_string()),
                    locale,
                ));
            }
        }
    }

    let mut out = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        lctx(
            stdout.read_to_string(&mut out),
            i18n::version_read_failed(&exe.display().to_string()),
            locale,
        )?;
    }
    Ok(out)
}

/// `--version` 输出中是否包含目标版本号（逐 token 比较，避免 0.5.1 命中 0.5.10）
fn reports_version(out: &str, target: &str) -> bool {
    out.split_whitespace().any(|tok| strip_v(tok) == target)
}

/// tag 去掉前导 'v'（v0.2.8 → 0.2.8）
fn strip_v(tag: &str) -> &str {
    tag.trim().trim_start_matches('v')
}

/// 解析 "x.y.z" 为三段 u64（无法解析的段当 0）
fn parse_ver(s: &str) -> (u64, u64, u64) {
    let mut parts = s.split('.');
    let major = parts.next().map(first_digits).unwrap_or(0);
    let minor = parts.next().map(first_digits).unwrap_or(0);
    let patch = parts.next().map(first_digits).unwrap_or(0);
    (major, minor, patch)
}

/// 取段开头连续数字（"0-rc1" → 0，"2beta" → 2）
fn first_digits(seg: &str) -> u64 {
    let digits: String = seg.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().unwrap_or(0)
}

/// latest 是否更新于 current（只升不降）
pub fn is_newer(latest: &str, current: &str) -> bool {
    parse_ver(latest) > parse_ver(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_tokens_match_exactly() {
        assert!(reports_version("sdkm 0.5.6\n", "0.5.6"));
        assert!(reports_version("0.5.6\n", "0.5.6"));
        assert!(!reports_version("sdkm 0.5.60\n", "0.5.6"));
    }

    #[test]
    fn previous_ordering_prefers_highest_older() {
        assert!(is_newer("0.5.6", "0.5.5"));
        assert!(!is_newer("0.5.5", "0.5.6"));
    }

    #[test]
    fn package_manager_detection_matches_installer_paths() {
        // brew：Cellar 与 linuxbrew 前缀（macOS / Linux 各一）
        assert_eq!(
            package_manager_of(Path::new("/opt/homebrew/Cellar/sdkm/0.6.6/libexec/sdkm")),
            Some("Homebrew")
        );
        assert_eq!(
            package_manager_of(Path::new("/home/linuxbrew/.linuxbrew/Cellar/sdkm/0.6.6/libexec/sdkm")),
            Some("Homebrew")
        );
        // scoop：apps/<app>/current（Windows 反斜杠路径统一后匹配）
        assert_eq!(
            package_manager_of(Path::new(r"C:\Users\u\scoop\apps\sdkm\current\.sdkm\sdkm.exe")),
            Some("Scoop")
        );
        // winget portable 安装目录
        assert_eq!(
            package_manager_of(Path::new(
                r"C:\Users\u\AppData\Local\Microsoft\WinGet\Packages\Borenchan.Sdkm\sdkm.exe"
            )),
            Some("WinGet")
        );
        // 手动/脚本安装（含 .sdkm 目录）不误伤
        assert_eq!(package_manager_of(Path::new("/home/u/.sdkm/sdkm")), None);
        assert_eq!(package_manager_of(Path::new(r"D:\tools\.sdkm\sdkm.exe")), None);
        // 只认完整的目录段，Cellar-tools 这类前缀不算
        assert_eq!(package_manager_of(Path::new("/opt/Cellar-tools/sdkm")), None);
        // links 目录里的 SDK 二进制（/java/bin/java 等）不含特征，不受影响
        assert_eq!(package_manager_of(Path::new("/home/u/.sdkm/links/java/bin/java")), None);
    }

    /// Windows 路径不区分大小写：自定义 Scoop 根目录常写成 D:\Scoop
    #[test]
    #[cfg(windows)]
    fn package_manager_detection_is_case_insensitive_on_windows() {
        assert_eq!(
            package_manager_of(Path::new(r"D:\Scoop\apps\sdkm\current\sdkm.exe")),
            Some("Scoop")
        );
        assert_eq!(
            package_manager_of(Path::new(
                r"C:\Users\u\AppData\Local\Microsoft\WinGet\Packages\Borenchan.Sdkm\sdkm.exe"
            )),
            Some("WinGet")
        );
    }

    #[test]
    fn self_update_guard_skips_check_but_blocks_apply() {
        let cellar = Path::new("/home/linuxbrew/.linuxbrew/Cellar/sdkm/0.6.6/libexec/sdkm");
        // --check 只读查询，放行
        assert_eq!(self_update_block_reason(true, cellar), None);
        // 真正执行（升级/回退）必须拦截
        assert_eq!(self_update_block_reason(false, cellar), Some("Homebrew"));
        // 非包管理器安装不拦截
        assert_eq!(self_update_block_reason(false, Path::new("/home/u/.sdkm/sdkm")), None);
    }
}
