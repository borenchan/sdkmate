pub mod download_planner;
pub mod download_url;
pub mod downloader;
pub mod extractor;

use anyhow::{Context, Result, bail};
use sdkm_util::builtin::DedicatedSdk;
use sdkm_util::consts::SDKM_TMP_DIR;
use sdkm_util::path::{get_installed_sdks_dir, get_sdkm_home};
use sdkm_util::sdk::SdkId;
use sdkm_util::{bail_bug, try_bug};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tracing::{debug, info, instrument, warn};

/// 安装阶段（显式标识，mark 按阶段落位，不依赖调用顺序）
#[derive(Clone, Copy)]
enum Stage {
    Download,
    Extract,
    Normalize,
    Verify,
}

/// 阶段耗时收集器：各阶段结束时记下耗时，收尾一行汇总（避免每个阶段一条日志刷屏）。
/// 输出格式带单位（如 5.94ms / 1.20s），与 span close 的 time.busy 风格一致。
#[derive(Default)]
struct StageTimings {
    stages: [Option<Duration>; 4],
}

/// Duration 展示：<10ms 保 2 位小数毫秒；≥10ms 整毫秒；≥10s 用秒（2 位小数）
fn fmt_dur(d: Duration) -> String {
    let ms = d.as_secs_f64() * 1000.0;
    if ms < 10.0 {
        format!("{ms:.2}ms")
    } else if ms < 10_000.0 {
        format!("{ms:.0}ms")
    } else {
        format!("{:.2}s", d.as_secs_f64())
    }
}

impl StageTimings {
    /// 记录单阶段耗时（显式阶段标识，跳过/重排不会错位）
    fn mark(&mut self, stage: Stage, start: &mut Instant, now: Instant) {
        self.stages[stage as usize] = Some(now.duration_since(*start));
        *start = now;
    }

    /// 收尾一行：各阶段耗时 + 总耗时
    fn summarize(&self, started: Instant) {
        let d = |v: Option<Duration>| v.map(fmt_dur).unwrap_or_else(|| "-".to_string());
        info!(
            download = %d(self.stages[Stage::Download as usize]),
            extract = %d(self.stages[Stage::Extract as usize]),
            normalize = %d(self.stages[Stage::Normalize as usize]),
            verify = %d(self.stages[Stage::Verify as usize]),
            total = %fmt_dur(started.elapsed()),
            "install stages timing"
        );
    }
}

use crate::manager::SdkManager;
use crate::report::ProgressKind;
use crate::runtime::run_blocking;
use crate::version::github_releases::{ensure_per_page, github_api_headers, is_github_releases_url};
use crate::version::{
    ResolvedVersion, VersionSource, get_version_discovery, resolve_java_version, resolve_sdk_version,
    resolve_tomcat_version,
};
use download_planner::{DownloadContext, select_download_planner};
use downloader::{build_download_client, build_reqwest_client, download_best};
use extractor::{extract_archive, locate_bin_dir, normalize_extracted_dir, verify_extraction};
impl SdkManager {
    /// 解析安装版本（模糊输入 → 精确版本；网络查询/缓存/主备源）。只读零副作用，
    /// 供调用端展示解析结果并获取用户确认后执行安装；模糊确认在调用端做（core 零 stdin）。
    /// runtime 由调用端持有（CLI/GUI 常驻 runtime 直调）
    #[instrument(skip(self), err(Debug), fields(sdk = %sdk, version_input))]
    pub async fn resolve_install_version_async(&self, sdk: &SdkId, version_input: &str) -> Result<ResolvedVersion> {
        let sdk_conf = self.config.find_sdk_ok(sdk)?;
        let sdk_name = sdk.to_string();

        // 文案区分：ls 浏览模式无版本输入（空串）→ 拉取远程列表；install 场景为版本解析
        let resolve_title = if version_input.is_empty() {
            format!("Fetching remote versions for {}...", sdk_name)
        } else {
            format!("Resolving version '{}' for {}...", version_input, sdk_name)
        };
        let resolve_pb = self.sink.progress(ProgressKind::Resolve, resolve_title);
        let client = build_reqwest_client(&self.config.network)?;
        let cache_ttl = self.config.network.cache_ttl_secs as u64;

        let resolved = if sdk.dedicated() == Some(DedicatedSdk::Java) {
            // Java 多供应商解析（sdkman 式后缀 / `vendor@major` 输入；下载直链来自各供应商 API）
            resolve_java_version(&client, &self.config.network, cache_ttl, self.sink.as_ref(), version_input).await?
        } else if sdk.dedicated() == Some(DedicatedSdk::Tomcat) {
            // Tomcat：Apache 归档两级 HTML 目录（root → 分支）多请求发现，下载走 config 模板
            let root = sdk_conf.version_url.clone().unwrap_or_default();
            if root.is_empty() {
                bail!(
                    "tomcat has no version_url configured, cannot resolve versions (version discovery drives the download template)"
                );
            }
            resolve_tomcat_version(
                &client,
                &self.config.network,
                cache_ttl,
                self.sink.as_ref(),
                &root,
                sdk_conf.version_fallback_url.as_deref(),
                version_input,
            )
            .await?
        } else {
            // 通用流程：版本源统一读 config（内置 SDK 的种子已由 ensure_builtin_sdks 物化，
            // 用户可 config set sdk.<name>.version_url 换源/镜像）+ 缓存兜底 + 模糊匹配
            let version_url = sdk_conf.version_url.clone().unwrap_or_default();
            let version_fallback_url = sdk_conf.version_fallback_url.clone();

            if version_url.is_empty() && version_fallback_url.as_ref().is_none_or(|s| s.is_empty()) {
                // 无版本发现源 → 仅支持精确版本
                if !version_input.contains('.') {
                    bail!(
                        "exact version required, fuzzy '{}' not supported (no version_url configured)",
                        version_input
                    );
                }
                let fv = version_input.split('.').next().map(|v| v.to_string());
                ResolvedVersion {
                    full_version: version_input.to_string(),
                    feature_version: fv,
                    release_tag: None,
                    download_url: None,
                    fuzzy_matched: false,
                }
            } else {
                // GH 版本源自动补 per_page=100（GH 默认 30 条，高频发版工具不够）
                let version_url = ensure_per_page(&version_url);
                let cache_key = sdk_name.to_lowercase();
                // GitHub API 请求统一注入 Accept header（主源或备源任一为 GH API 即注入，
                // 覆盖 Python 的 GH 备源与全部标准 B SDK）
                let headers = if is_github_releases_url(&version_url)
                    || version_fallback_url.as_ref().is_some_and(|u| is_github_releases_url(u))
                {
                    Some(github_api_headers())
                } else {
                    None
                };
                let source = VersionSource {
                    primary_url: version_url.clone(),
                    secondary_url: version_fallback_url,
                };
                let discovery = get_version_discovery(sdk, &version_url);
                resolve_sdk_version(
                    &client,
                    discovery.as_ref(),
                    &source,
                    &cache_key,
                    &sdk_name,
                    version_input,
                    headers,
                    cache_ttl,
                    &self.config.network,
                    self.sink.as_ref(),
                )
                .await?
            }
        };

        // resolve 已完成,先停止 spinner（finish 定格帧也供非 TTY 之外的展示收尾）
        resolve_pb.finish_with_message(format!("✅ Resolved: {} → {}", version_input, resolved.full_version));
        info!(
            resolved = %resolved.full_version,
            fuzzy = resolved.fuzzy_matched,
            "install version resolved"
        );
        Ok(resolved)
    }

    /// 安装已解析的 SDK 版本（通用主备 + 已装检测 + 下载解压验证清理）。
    /// 版本解析与模糊确认归调用端；执行段保留已装检测自查。
    /// 错误用 ? 传播（用户取消/网络失败不标 BugReport），真正的 bug 在内部用 try_bug!/bail_bug! 精确标记
    #[instrument(skip(self, resolved), err(Debug), fields(sdk = %sdk, version = %resolved.full_version, auto_switch))]
    pub async fn install_sdk_async(
        &mut self,
        sdk: &SdkId,
        resolved: &ResolvedVersion,
        auto_switch: bool,
    ) -> Result<()> {
        let sdk_conf = self.config.find_sdk_ok(sdk)?;
        let sdk_name = sdk.to_string();
        // 安装分阶段耗时：结束时一行汇总（热点路径排障）
        let started = Instant::now();
        let mut timings = StageTimings::default();
        let mut stage_start = started;

        // 先清理该 sdk 上次中断的残留，避免旧 sdk.zip/extracted 污染本次
        let sdk_tmp_root = get_sdkm_home()?.join(SDKM_TMP_DIR).join(&sdk_name);
        if sdk_tmp_root.exists() {
            // 残留清理可能删大量文件（秒级），走阻塞线程池
            let dir = sdk_tmp_root.clone();
            if let Err(e) = run_blocking(move || fs::remove_dir_all(&dir)).await {
                warn!(path = %sdk_tmp_root.display(), error = %e, "failed to clean stale tmp");
                self.sink
                    .warning(format!("failed to clean stale tmp at {}: {}", sdk_tmp_root.display(), e));
            }
        }

        let full_version = &resolved.full_version;

        // ── Phase 2: 检查本地是否已安装 ──────────────────────────
        let store_dir = get_installed_sdks_dir()?;
        let version_dir = store_dir.join(&sdk_name).join(full_version);
        if version_dir.exists() {
            info!(path = %version_dir.display(), "version already installed");
            self.sink
                .warning(format!("{} {} is already installed locally.", sdk_name, full_version));
            self.sink.info(format!(
                "If you want to reinstall, remove it first: delete {}",
                version_dir.display()
            ));
            if auto_switch {
                self.switch_sdk_to_version(sdk, full_version)?;
            }
            return Ok(());
        }
        self.sink
            .info(format!("{} {} is not installed locally, proceeding...", sdk_name, full_version));

        // ── Phase 3: 构建下载 URL（主/备 + 候选源）────────────────
        let plan = select_download_planner(sdk_conf, resolved).plan(&DownloadContext {
            sdk,
            sdk_config: sdk_conf,
            resolved,
        })?;
        let download_url = plan.primary_url;
        let mut candidates = self.config.network.download_candidates(&download_url);

        // 备源已由下载规划器渲染；主备同资产时合并候选，异形态时保留独立备源组。
        let fallback_raw = plan.fallback_url;

        // 主备指向同一资产（文件名一致）时合并候选：探测选最快 + 跨源断点续传；
        // 文件名不同（自定义 SDK 的异形态备源）则保留分组，主源整组失败才试备源
        let mut fallback_group: Option<(String, Vec<String>)> = None;
        if let Some(raw) = fallback_raw {
            let fb_candidates = self.config.network.download_candidates(&raw);
            if derive_archive_filename(&download_url) == derive_archive_filename(&raw) {
                for c in fb_candidates {
                    if !candidates.contains(&c) {
                        candidates.push(c);
                    }
                }
            } else {
                fallback_group = Some((raw, fb_candidates));
            }
        }
        self.sink.detail(format!(
            "Download URL: {} ({} candidate source(s))",
            download_url,
            candidates.len()
        ));
        debug!(url = %download_url, candidates = candidates.len(), "download planned");
        info!(candidates = candidates.len(), "download candidate sources selected");
        // 外层主备策略：有备援（多候选 / 异形态备源）时单次尝试，失败立刻切；
        // 仅当这是最后一个兜底源时才允许 1 次重试
        let primary_attempts = if candidates.len() > 1 || fallback_group.is_some() {
            1
        } else {
            2
        };

        // ── Phase 4: 创建临时目录 ─────────────────────────────────
        let sdkm_home = get_sdkm_home()?;
        let tmp_root = sdkm_home.join(SDKM_TMP_DIR);
        let tmp_dir = tmp_root.join(&sdk_name).join(full_version);
        try_bug!(fs::create_dir_all(&tmp_dir).context("Failed to create temporary directory"));
        let mut tmp_guard = TmpGuard {
            dir: &tmp_dir,
            armed: true,
        };
        self.sink.detail(format!("Temporary directory: {}", tmp_dir.display()));

        let archive_filename = derive_archive_filename(&download_url);
        let tmp_archive_path = tmp_dir.join(&archive_filename);
        let tmp_extracted_path = tmp_dir.join("extracted");

        // ── Phase 5: 下载（候选源探测 + 失败切换 + 跨源续传）────────
        let download_client = build_download_client(&self.config.network)?;
        let download_pb = self
            .sink
            .progress(ProgressKind::Download, format!("Downloading {} {}...", sdk_name, full_version));

        let download_result = download_best(
            &download_client,
            &candidates,
            &tmp_archive_path,
            download_pb.as_ref(),
            self.sink.as_ref(),
            primary_attempts,
        )
        .await;

        // 主备源任一成功的 bar（成功消息由实际下载的 bar 收尾，主源 bar 不复活）
        let (final_archive_path, active_pb) = match download_result {
            Ok(_) => (tmp_archive_path, download_pb),
            Err(err) => {
                let Some((fallback_raw, fallback_candidates)) = fallback_group else {
                    return Err(err);
                };
                // 主源/候选全失败，尝试异形态备源（文件名不同，独立临时文件）
                self.sink.warning(format!(
                    "Primary download failed, trying fallback URL: {}",
                    truncate(&fallback_raw, 80)
                ));
                // 备源切换细节记 debug（请求 URL 已由 downloader 在 info 记录），warn 只留错误链
                debug!(fallback_url = %fallback_raw, "switching to fallback download source");
                warn!(error = %format!("{err:#}"), "primary download failed, trying fallback");
                // 主源 bar 显式收尾（停 tick + 清残帧）：句柄仍存活、Drop 兜底不触发，
                // 不收尾会与备源 bar 双活重绘互相踩踏（终端闪烁，既有缺陷，本次修复）
                download_pb.finish_and_clear();
                let fallback_pb = self
                    .sink
                    .progress(ProgressKind::Download, format!("Downloading {} {}...", sdk_name, full_version));
                let fallback_archive_path = tmp_dir.join(derive_archive_filename(&fallback_raw));
                // 备源组内部仍是候选链：多候选时单次尝试，单候选（最后兜底）才重试 1 次
                let fallback_attempts = if fallback_candidates.len() > 1 { 1 } else { 2 };
                download_best(
                    &download_client,
                    &fallback_candidates,
                    &fallback_archive_path,
                    fallback_pb.as_ref(),
                    self.sink.as_ref(),
                    fallback_attempts,
                )
                .await?;
                (fallback_archive_path, fallback_pb)
            }
        };
        active_pb.finish_with_message(format!("✅ Downloaded {} {}", sdk_name, full_version));
        info!(archive = %final_archive_path.display(), "download completed");
        timings.mark(Stage::Download, &mut stage_start, Instant::now());
        if active_pb.is_cancelled() {
            bail!("install cancelled");
        }

        // ── Phase 6: 解压 ────────────────────────────────────────
        let actual_archive_path = final_archive_path;
        let extract_kind = match actual_archive_path.file_name().and_then(|n| n.to_str()) {
            Some(n) if n.ends_with(".zip") => ProgressKind::ExtractZip,
            Some(n) if n.ends_with(".tar.xz") => ProgressKind::ExtractTarXz,
            _ => ProgressKind::ExtractTarGz,
        };
        let extract_pb = self
            .sink
            .progress(extract_kind, format!("Extracting {} {}...", sdk_name, full_version));
        // 解压是 10~30s 纯 CPU+IO 长段，走阻塞线程池；pb 随闭包移入并带回，外层继续收尾
        let archive = actual_archive_path.clone();
        let dest = tmp_extracted_path.clone();
        let (res, extract_pb) = run_blocking(move || {
            let r = extract_archive(&archive, &dest, extract_pb.as_ref());
            (r, extract_pb)
        })
        .await?;
        try_bug!(res);
        extract_pb.finish_with_message(format!("✅ Extracted {} {}", sdk_name, full_version));
        info!(dest = %tmp_extracted_path.display(), "archive extracted");
        timings.mark(Stage::Extract, &mut stage_start, Instant::now());

        // ── Phase 7: 验证解压结果 ────────────────────────────────
        if !tmp_extracted_path.exists() {
            cleanup_temp_blocking(&tmp_dir).await?;
            bail_bug!("Extraction failed: no output directory found");
        }

        if extract_pb.is_cancelled() {
            bail!("install cancelled");
        }

        // ── Phase 8: 目录调整（归一化 + macOS bundle 摊平）─────────
        let move_pb = self
            .sink
            .progress(ProgressKind::Verify, "Verifying installation...".to_string());
        let src = tmp_extracted_path.clone();
        let dst = version_dir.clone();
        let norm_bin_dir = sdk_conf.bin_dir.clone();
        try_bug!(run_blocking(move || normalize_extracted_dir(&src, &dst, norm_bin_dir.as_deref())).await?);
        move_pb.finish_with_message(format!("📂 Moved to {}", version_dir.display()));
        info!(path = %version_dir.display(), "install directory normalized");
        timings.mark(Stage::Normalize, &mut stage_start, Instant::now());
        if move_pb.is_cancelled() {
            remove_dir_blocking(version_dir.clone()).await;
            bail!("install cancelled");
        }

        // ── Phase 9: 验证安装 ────────────────────────────────────
        // 9a 完整性硬校验：目录缺失/空 → 回滚（真解压 bug）
        let verify_pb = self
            .sink
            .progress(ProgressKind::Verify, "Verifying installation...".to_string());
        let dir = version_dir.clone();
        let verify = run_blocking(move || verify_extraction(&dir)).await;
        if let Err(e) = verify {
            remove_dir_blocking(version_dir.clone()).await;
            cleanup_temp_blocking(&tmp_dir).await?;
            bail_bug!("Installation verification failed: {}. Rolled back.", e);
        }
        verify_pb.finish_with_message(format!("✅ Verified {} {}", sdk_name, full_version));
        info!("install verification passed");
        timings.mark(Stage::Verify, &mut stage_start, Instant::now());
        if verify_pb.is_cancelled() {
            remove_dir_blocking(version_dir.clone()).await;
            bail!("install cancelled");
        }

        // 9b bin_dir 布局软警告：不在版本根时不回滚（中间目录未提升掉 /
        // bin_dir 配置不匹配 / 不同版本 bin 目录不同），搜出实际位置提前通知，
        // 用户改配置即可救活，避免 switch 后才发现不可用
        if let Some(d) = sdk_conf.bin_dir.as_deref() {
            if !version_dir.join(d).is_dir() {
                let dir = version_dir.clone();
                let name = d.to_string();
                let hit = run_blocking(move || locate_bin_dir(&dir, &name)).await.unwrap_or(None);
                match hit {
                    // 前缀 "bin dir mismatch for `<sdk>`" 是 GUI 翻译层的解析锚点（取 SDK 名），
                    // 改动前缀时同步更新 sdkm-gui 的 errors::translate
                    Some(rel) => self.sink.warning(format!(
                        "bin dir mismatch for `{}`: '{}' not at version root (found at '{}') — fix: sdkm config set sdk.{}.bin_dir {}",
                        sdk_name,
                        d,
                        rel.display(),
                        sdk_name,
                        rel.display()
                    )),
                    None => self.sink.warning(format!(
                        "bin dir mismatch for `{}`: '{}' not found in '{}' — unexpected package layout, SDK may be unusable",
                        sdk_name,
                        d,
                        version_dir.display()
                    )),
                }
            }
        }

        // ── Phase 10: 清理临时文件 ──────────────────────────────
        cleanup_temp_blocking(&tmp_dir).await?;
        tmp_guard.armed = false;
        self.sink.detail("Temporary files cleaned up.".to_string());

        // ── Phase 11: 自动切换 ──────────────────────────────────
        if verify_pb.is_cancelled() {
            bail!("install cancelled");
        }
        if auto_switch {
            info!("auto-switching after install");
            self.sink.info(format!("🔗 Switching {} to {}...", sdk_name, full_version));
            self.switch_sdk_to_version(sdk, full_version)?;
        }

        // ── Phase 12: 安装完成 ──────────────────────────────────
        timings.summarize(started);
        info!(switched = auto_switch, "install completed");
        if auto_switch {
            self.sink
                .success(format!("{} {} installed and switched successfully!", sdk_name, full_version));
        } else {
            self.sink.success(format!(
                "{} {} installed successfully! (not switched, use 'sdkm switch {} {}' to activate)",
                sdk_name, full_version, sdk_name, full_version
            ));
        }

        Ok(())
    }
}

/// 临时目录守卫：任何提前返回（取消/网络/解压失败）都清理；成功路径显式解除
struct TmpGuard<'a> {
    dir: &'a PathBuf,
    armed: bool,
}

impl Drop for TmpGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_dir_all(self.dir);
        }
    }
}

/// 清理临时目录
/// 临时目录清理可能删大量文件（秒级），走阻塞线程池
async fn cleanup_temp_blocking(tmp_dir: &Path) -> Result<()> {
    let dir = tmp_dir.to_path_buf();
    run_blocking(move || cleanup_temp(&dir)).await?
}

/// 失败回滚的目录删除，同样走阻塞线程池
async fn remove_dir_blocking(dir: PathBuf) {
    let _ = run_blocking(move || fs::remove_dir_all(dir)).await;
}

fn cleanup_temp(tmp_dir: &PathBuf) -> Result<()> {
    if tmp_dir.exists() {
        fs::remove_dir_all(tmp_dir).context("Failed to clean up temporary directory")?;
    }
    if let Some(parent) = tmp_dir.parent()
        && parent.exists()
    {
        let entries = fs::read_dir(parent);
        if let Ok(entries) = entries
            && entries.count() == 0
        {
            let _ = fs::remove_dir(parent);
        }
    }
    Ok(())
}

/// 从下载 URL 推导压缩包文件名
fn derive_archive_filename(url: &str) -> String {
    let path_part = url.split('?').next().unwrap_or(url);
    let filename = path_part.rsplit('/').next().unwrap_or("download");

    if filename.contains(".") {
        filename.replace("%2B", "+")
    } else if cfg!(target_os = "windows") {
        "sdk.zip".to_string()
    } else {
        "sdk.tar.gz".to_string()
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        s[..max].to_string()
    }
}
