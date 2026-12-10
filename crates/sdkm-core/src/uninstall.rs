// 卸载本地已安装的 SDK 版本
//
// 复用既有逻辑（跨模块调用的均为已 pub 的公共 API，无需抽取通用文件）：
// - list_local_sdk_versions / fuzzy_match_version_core：版本扫描（静默）+ 模糊匹配（与 install/switch 同源）
// - switch_sdk_to_version：卸载当前版本且有其他版本时，复用 switch 流程切到其他版本（业务编排）
// - remove_symlink / EnvOperation trait 方法 / config 快照回滚：底层公共 API

use crate::config::{rollback_config, take_config_snapshot};
use crate::env::report_env_actions;
use crate::i18n;
use crate::link::symlink::remove_symlink;
use crate::manager::SdkManager;
use crate::project_config::find_project_config;
use crate::report::{err, lctx};
use crate::version::match_installed_version;
use anyhow::{Context, Result};
use sdkm_util::path::get_installed_sdks_dir;
use sdkm_util::sdk::SdkId;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;
use tracing::{debug, info, instrument, warn};

/// resolve_uninstall_target 的返回：目标版本 + 模糊命中 + active 状态与卸载后将切换到的版本
/// （调用端据此组装确认文案；文案说什么归 core 数据，怎么展示归前端）
pub struct ResolvedUninstall {
    pub version: String,
    pub fuzzy_matched: bool,
    pub is_active: bool,
    /// active 时：卸载后将切换到的其他已装版本（第一个，非"最新"）
    pub other_version: Option<String>,
    /// Link 导入版本：卸载只删 store 内链接，外部目录不动（调用端确认文案据此区分）
    pub link_target: Option<PathBuf>,
}

impl SdkManager {
    /// 卸载目标预检（只读）：解析目标版本 + active/其他版本状态，供调用端组装确认文案；
    /// 模糊与破坏性确认在调用端做（core 零 stdin）。执行段自行重算这些状态，不信任本结果
    #[instrument(skip(self), err(Debug), fields(sdk = %sdk, version_input))]
    pub fn resolve_uninstall_target(&self, sdk: &SdkId, version_input: &str) -> Result<ResolvedUninstall> {
        let versions = self.list_local_sdk_versions(sdk)?;
        if versions.is_empty() {
            return Err(err(i18n::nothing_to_uninstall(sdk.as_str()), self.sink.locale()));
        }

        // 模糊匹配本地已装版本（复用 fuzzy 核心，找不到匹配内部带 did-you-mean）
        let version_strings: Vec<String> = versions.iter().map(|v| v.sdk_version.clone()).collect();
        let matched = match_installed_version(sdk, &version_strings, version_input, self.sink.locale())?;
        let target_version = matched.full_version;

        let target_item = lctx(
            versions.iter().find(|v| v.sdk_version == target_version),
            i18n::local_version_not_found_short(sdk.as_str(), &target_version),
            self.sink.locale(),
        )?;
        let is_active = target_item.is_active;

        // active 时是否有其他已装版本（取第一个，不做"最新"计算——提示告知具体版本号，
        // 用户不满意可取消后手动 switch；断链版本不可作为切换目标，跳过）
        let other_version: Option<String> = if is_active {
            versions
                .iter()
                .find(|v| v.sdk_version != target_version && !v.is_broken)
                .map(|v| v.sdk_version.clone())
        } else {
            None
        };

        Ok(ResolvedUninstall {
            version: target_version,
            fuzzy_matched: matched.fuzzy_matched,
            is_active,
            other_version,
            link_target: target_item.link_target.clone(),
        })
    }

    /// 卸载本地已安装的 SDK 版本
    ///
    /// - 非当前激活版本：仅删 `store/<sdk>/<version>` 目录
    /// - 当前激活版本且有其他已装版本：先 switch 到其他版本再删（复用 switch 流程）
    /// - 当前激活版本且仅此一版：清理 symlink/PATH/env/current 后再删
    ///
    /// 破坏性确认归调用端（resolve_uninstall_target + 调用端确认后传入精确版本）
    #[instrument(skip(self), err(Debug), fields(sdk = %sdk, version_input))]
    pub fn uninstall_sdk(&mut self, sdk: &SdkId, version_input: &str) -> Result<()> {
        let versions = self.list_local_sdk_versions(sdk)?;
        if versions.is_empty() {
            return Err(err(i18n::nothing_to_uninstall(sdk.as_str()), self.sink.locale()));
        }

        // 模糊匹配本地已装版本（复用 fuzzy 核心，找不到匹配内部带 did-you-mean）——
        // 执行段自查：调用端确认期间状态可能变化，不信任预检查结果
        let version_strings: Vec<String> = versions.iter().map(|v| v.sdk_version.clone()).collect();
        let matched = match_installed_version(sdk, &version_strings, version_input, self.sink.locale())?;
        let target_version = matched.full_version;

        // 定位目标版本项
        let target_item = lctx(
            versions.iter().find(|v| v.sdk_version == target_version),
            i18n::local_version_not_found_short(sdk.as_str(), &target_version),
            self.sink.locale(),
        )?;
        let target_sdk_dir = target_item.sdk_dir.clone();
        let is_active = target_item.is_active;
        info!(target = %target_version, active = is_active, path = %target_sdk_dir.display(), "uninstall target resolved");

        // active 时是否有其他已装版本（取第一个，不做"最新"计算）
        let other_version: Option<String> = if is_active {
            versions
                .iter()
                .find(|v| v.sdk_version != target_version && !v.is_broken)
                .map(|v| v.sdk_version.clone())
        } else {
            None
        };

        // ── 卸载前只读检测（只提示不阻断）──
        if is_active {
            self.sink.warning_msg(i18n::uninstalling_active_warning(sdk.as_str()));
        }
        for path in Self::check_project_references(sdk, &target_version) {
            self.sink.warning_msg(i18n::project_pin_warning(
                &path.display().to_string(),
                sdk.as_str(),
                &target_version,
            ));
        }

        self.sink.info_msg(i18n::uninstalling(sdk.as_str(), &target_version));

        if is_active {
            match &other_version {
                Some(other) => {
                    self.sink.info_msg(i18n::switching_before_uninstall(sdk.as_str(), other));
                    // switch 重建 symlink 指向新版本，PATH 加的是 symlink 路径非实路径，删旧版本目录安全无残留
                    self.switch_sdk_to_version(sdk, other)?;
                }
                None => self.cleanup_sdk_environment(sdk)?,
            }
        }

        // Link 版本卸载语义 = 只删链接：成功文案区分，不宣称删除了安装
        let is_link = target_item.link_target.is_some();

        // 删除目标版本目录（失败不中断：环境已清理/switch 已完成，残留目录仅占磁盘，告知用户手动处理）
        let removed = self.remove_version_dir(&target_sdk_dir)?;
        debug!(removed, "version directory cleanup finished");

        // 清理空的 store/<sdk> 目录
        self.cleanup_empty_sdk_store_dir(sdk)?;

        if removed && is_link {
            self.sink.success_msg(i18n::unlink_success(sdk.as_str(), &target_version));
        } else if removed {
            self.sink.success_msg(i18n::uninstall_success(sdk.as_str(), &target_version));
        } else {
            self.sink.warning_msg(i18n::uninstall_partial(
                sdk.as_str(),
                &target_version,
                &target_sdk_dir.display().to_string(),
            ));
        }
        Ok(())
    }

    /// 清除 SDK 的全部激活环境（卸载当前唯一版本时调用）
    ///
    /// 尽力而为：symlink/PATH/env 清理失败仅 warning 不中断后续步骤；
    /// 仅 config（current_version=None）写入失败时回滚并 bail（避免残留指向已删版本的幽灵 current）。
    pub(crate) fn cleanup_sdk_environment(&mut self, sdk: &SdkId) -> Result<()> {
        self.sink.info_msg(i18n::cleaning_sdk_env(sdk.as_str()));
        let symlink_root = self.config.resolved_symlink_dir()?;
        let sdk_symlink_dir = PathBuf::from(symlink_root).join(sdk.to_string());

        let (bin_dir, extra_paths, env_keys): (Option<String>, Vec<String>, Vec<String>) = {
            let conf = self.config.find_sdk_ok(sdk)?;
            (
                conf.bin_dir.clone(),
                conf.extra_paths.clone(),
                conf.extra_vars.keys().cloned().collect(),
            )
        };

        // 1. 删 symlink（尽力而为，remove_symlink 对不存在路径幂等返回 Ok；实删才报 removed）
        match remove_symlink(&sdk_symlink_dir) {
            Err(e) => {
                warn!(path = %sdk_symlink_dir.display(), error = %e, "failed to remove symlink during uninstall");
                self.sink.warning_msg(i18n::remove_symlink_failed(
                    &sdk_symlink_dir.display().to_string(),
                    &e.to_string(),
                ));
            }
            Ok(true) => {
                self.sink
                    .detail_msg(i18n::symlink_removed(&sdk_symlink_dir.display().to_string()));
            }
            Ok(false) => {}
        }

        // 2. PATH 清理：主 bin 目录 + extra_paths（尽力而为，remove_sdk_path 跨平台幂等）
        let main_bin = sdk_symlink_dir.join(bin_dir.as_deref().unwrap_or(""));
        match self.env_operation.remove_sdk_path(&main_bin.to_string_lossy()) {
            Err(e) => {
                warn!(path = %main_bin.display(), error = %e, "failed to remove main path during uninstall");
                self.sink
                    .warning_msg(i18n::remove_main_path_failed(&main_bin.display().to_string(), &e.to_string()));
            }
            Ok(actions) => report_env_actions(self.sink.as_ref(), &actions),
        }
        for extra in &extra_paths {
            let extra_bin = sdk_symlink_dir.join(extra);
            match self.env_operation.remove_sdk_path(&extra_bin.to_string_lossy()) {
                Err(e) => {
                    warn!(path = %extra_bin.display(), error = %e, "failed to remove extra path during uninstall");
                    self.sink
                        .warning_msg(i18n::remove_extra_path_failed(&extra_bin.display().to_string(), &e.to_string()));
                }
                Ok(actions) => report_env_actions(self.sink.as_ref(), &actions),
            }
        }

        // 3. env 清理：遍历 extra_vars 的 keys 逐个 unset（尽力而为）
        for key in &env_keys {
            match self.env_operation.unset_sdk_env(key) {
                Err(e) => {
                    warn!(key, error = %e, "failed to unset env during uninstall");
                    self.sink.warning_msg(i18n::unset_env_failed(key, &e.to_string()));
                }
                Ok(actions) => report_env_actions(self.sink.as_ref(), &actions),
            }
        }

        // 4. config: current_version = None（复用 config 快照回滚，写失败才 bail）
        let snapshot = take_config_snapshot()?;
        {
            let sdk_conf_mut = self.config.find_sdk_mut_ok(sdk)?;
            sdk_conf_mut.current_version = None;
        }
        if let Err(e) = self.config.write_to_disk() {
            warn!(error = %format!("{e:#}"), "failed to persist config after uninstall");
            self.sink.warning_msg(i18n::write_rolling_back_lower());
            let _ = rollback_config(&snapshot);
            return Err(err(i18n::persist_config_failed(&e.to_string()), self.sink.locale()));
        }
        Ok(())
    }

    /// 删除指定版本目录（不存在视为已删；删失败重试后仍失败则 warning 告知手动处理，返 false 不中断）。
    /// Link 导入版本只摘链接（含断链），绝不触碰外部源目录——symlink_metadata 判定不跟随。
    fn remove_version_dir(&self, dir: &Path) -> Result<bool> {
        let meta = match fs::symlink_metadata(dir) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(true),
            Err(e) => {
                return Err(e).context(i18n::remove_inspect_failed(&dir.display().to_string()).at(self.sink.locale()));
            }
        };
        if meta.file_type().is_symlink() {
            self.sink.info_msg(i18n::removing_version_link(&dir.display().to_string()));
            return match crate::import::remove_link_entry(dir) {
                Ok(()) => Ok(true),
                Err(e) => {
                    self.sink
                        .warning_msg(i18n::remove_link_failed(&dir.display().to_string(), &e.to_string()));
                    self.sink.detail_msg(i18n::remove_manually(&dir.display().to_string()));
                    Ok(false)
                }
            };
        }
        if !meta.is_dir() {
            return Ok(true);
        }
        self.sink.info_msg(i18n::removing_version_dir(&dir.display().to_string()));
        // Windows 上目录可能被杀毒/索引/进程短暂锁定，重试几次通常可恢复
        let mut last_err: Option<io::Error> = None;
        for attempt in 0..3u32 {
            match fs::remove_dir_all(dir) {
                Ok(()) => return Ok(true),
                Err(e) => {
                    // 非末次才记重试日志；末次失败由循环后统一记录，避免虚假 retrying + 重复 warn
                    if attempt < 2 {
                        warn!(attempt = attempt + 1, path = %dir.display(), error = %e, "failed to remove version dir, retrying");
                        thread::sleep(Duration::from_millis(300));
                    }
                    last_err = Some(e);
                }
            }
        }
        self.sink.warning_msg(i18n::remove_dir_locked(&dir.display().to_string()));
        warn!(path = %dir.display(), error = ?last_err.as_ref().map(|e| e.to_string()), "version directory removal failed");
        if let Some(e) = last_err {
            self.sink.detail_msg(i18n::remove_dir_reason(&e.to_string()));
        }
        self.sink.detail_msg(i18n::remove_manually(&dir.display().to_string()));
        Ok(false)
    }

    /// 删完版本后若 store/<sdk> 为空目录则清理（尽力而为，失败仅 warning）
    fn cleanup_empty_sdk_store_dir(&self, sdk: &SdkId) -> Result<()> {
        let sdk_store = get_installed_sdks_dir()?.join(sdk.to_string());
        if sdk_store.exists() {
            // 判空忽略隐藏条目（macOS .DS_Store 等）：只剩隐藏内容时，
            // 连同全部隐藏条目（含隐藏目录）一并 remove_dir_all 清理
            let is_empty = fs::read_dir(&sdk_store)
                .map(|mut it| {
                    !it.any(|e| e.map(|en| !en.file_name().to_string_lossy().starts_with('.')).unwrap_or(true))
                })
                .unwrap_or(false);
            if is_empty && let Err(e) = fs::remove_dir_all(&sdk_store) {
                self.sink.warning_msg(i18n::remove_empty_store_failed(
                    &sdk_store.display().to_string(),
                    &e.to_string(),
                ));
            }
        }
        Ok(())
    }

    /// 检测当前目录向上的 `.sdkm.toml` 是否引用该 SDK+版本（只读，只提示不阻断）
    ///
    /// 返回引用了该版本的配置文件路径列表。
    fn check_project_references(sdk: &SdkId, version: &str) -> Vec<PathBuf> {
        let Some((path, project_cfg)) = find_project_config().ok().flatten() else {
            return Vec::new();
        };
        // pin 可能是模糊值（如 "21"：用户手写 .sdkm.toml），不能精确比较——
        // 把被卸载版本当候选池、pin 当输入做模糊匹配，命中即视为引用
        match project_cfg.pins.get(&sdk.to_string()) {
            Some(pin)
                if match_installed_version(sdk, &[version.to_string()], pin, crate::i18n::context_locale()).is_ok() =>
            {
                vec![path]
            }
            _ => Vec::new(),
        }
    }
}
