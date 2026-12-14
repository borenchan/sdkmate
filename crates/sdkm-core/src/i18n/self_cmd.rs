//! self update / self uninstall 文案

use super::{Msg, msg};

// ── self update ──

pub fn checking_latest() -> Msg {
    msg("checking latest release from GitHub...", "正在从 GitHub 查询最新版本...")
}

pub fn querying_releases() -> Msg {
    msg("querying GitHub releases...", "正在查询 GitHub 发布列表...")
}

pub fn gh_api_query_failed() -> Msg {
    msg("Failed to query GitHub releases API", "查询 GitHub releases API 失败")
}

pub fn gh_api_http(status: &str) -> Msg {
    Msg {
        en: format!("GitHub API returned HTTP {status} (rate limited? set github_token in config.toml)"),
        zh: format!("GitHub API 返回 HTTP {status}（被限流？可在 config.toml 配置 github_token）"),
    }
}

pub fn gh_latest_parse_failed() -> Msg {
    msg("Failed to parse latest release JSON", "解析最新 release JSON 失败")
}

pub fn gh_releases_parse_failed() -> Msg {
    msg("Failed to parse releases JSON", "解析 releases JSON 失败")
}

pub fn no_older_release(asset: &str) -> Msg {
    Msg {
        en: format!("no older release contains `{asset}`; cannot roll back without breaking CLI/GUI version alignment"),
        zh: format!("没有包含 `{asset}` 的更旧发布版本；回退会破坏 CLI/GUI 版本对齐，无法执行"),
    }
}

pub fn check_rollback_exclusive() -> Msg {
    msg(
        "`--check` and `--rollback` are mutually exclusive",
        "`--check` 与 `--rollback` 互斥",
    )
}

/// 各包管理器对应的升级命令（文案提示共用）
fn upgrade_command(manager: &str) -> Option<&'static str> {
    match manager {
        "Homebrew" => Some("brew upgrade sdkm"),
        "Scoop" => Some("scoop update sdkm"),
        "WinGet" => Some("winget upgrade sdkm"),
        _ => None,
    }
}

pub fn managed_by_package_manager(exe_dir: &str, manager: &str) -> Msg {
    let (en_action, zh_action) = match upgrade_command(manager) {
        Some(cmd) => (format!("run `{cmd}` instead"), format!("请改用 `{cmd}` 升级")),
        None => (
            "run the package manager's own upgrade command instead".to_string(),
            "请改用包管理器自带的升级命令".to_string(),
        ),
    };
    Msg {
        en: format!(
            "`sdkm self update` is disabled here: sdkm is managed by {manager} ({exe_dir}). \
             Updating in place would break {manager}'s version tracking — {en_action}"
        ),
        zh: format!(
            "此处已禁用 `sdkm self update`：sdkm 由 {manager} 管理（{exe_dir}）。\
             原地替换会破坏 {manager} 的版本记录 —— {zh_action}"
        ),
    }
}

pub fn current_version_detail(version: &str) -> Msg {
    Msg {
        en: format!("current: v{version}"),
        zh: format!("当前版本：v{version}"),
    }
}

pub fn target_version_detail(version: &str) -> Msg {
    Msg {
        en: format!("target:  v{version}"),
        zh: format!("目标版本：v{version}"),
    }
}

pub fn already_up_to_date(version: &str) -> Msg {
    Msg {
        en: format!("sdkm is already up to date (v{version})"),
        zh: format!("sdkm 已是最新版本（v{version}）"),
    }
}

pub fn update_available(current: &str, latest: &str) -> Msg {
    Msg {
        en: format!("update available: v{current} -> v{latest}"),
        zh: format!("有可用更新：v{current} -> v{latest}"),
    }
}

pub fn update_apply_hint() -> Msg {
    msg(
        "run `sdkm self update` (without --check) to apply",
        "执行 `sdkm self update`（不带 --check）即可更新",
    )
}

/// 包管理器安装的升级提示：不能用 self update，指向管理器自己的命令
pub fn update_apply_hint_managed(manager: &str) -> Msg {
    match upgrade_command(manager) {
        Some(cmd) => Msg {
            en: format!("apply the update with `{cmd}`"),
            zh: format!("请用 `{cmd}` 升级"),
        },
        None => update_apply_hint(),
    }
}

pub fn asset_not_in_release(asset: &str, version: &str) -> Msg {
    Msg {
        en: format!(
            "asset `{asset}` not found in release v{version}; a CLI+GUI install must be updated together, \
             so this version cannot be applied without breaking version alignment"
        ),
        zh: format!(
            "发布 v{version} 中未找到资产 `{asset}`；CLI+GUI 安装必须一起更新，\
             应用该版本会破坏版本对齐"
        ),
    }
}

pub fn cli_no_parent() -> Msg {
    msg("CLI binary has no parent directory", "CLI 二进制没有父目录")
}

pub fn work_dir_create_failed() -> Msg {
    msg("Failed to create self_update work directory", "创建自更新工作目录失败")
}

pub fn downloading_asset(asset: &str) -> Msg {
    Msg {
        en: format!("downloading {asset}..."),
        zh: format!("正在下载 {asset}..."),
    }
}

pub fn downloading_sdkm() -> Msg {
    msg("Downloading sdkm...", "正在下载 sdkm...")
}

pub fn download_complete() -> Msg {
    msg("download complete", "下载完成")
}

pub fn extracting_short() -> Msg {
    msg("Extracting...", "正在解压...")
}

pub fn extraction_complete() -> Msg {
    msg("extraction complete", "解压完成")
}

pub fn extracted_cli_missing(path: &str) -> Msg {
    Msg {
        en: format!("extracted CLI binary not found at {path}"),
        zh: format!("解压后未找到 CLI 二进制：{path}"),
    }
}

pub fn desktop_bundle_missing_gui(asset: &str, gui: &str) -> Msg {
    Msg {
        en: format!("desktop bundle `{asset}` does not contain {gui}; refusing a CLI-only update"),
        zh: format!("桌面组合包 `{asset}` 不含 {gui}；拒绝仅更新 CLI"),
    }
}

pub fn rolled_back(version: &str) -> Msg {
    Msg {
        en: format!("sdkm rolled back to v{version}"),
        zh: format!("sdkm 已回退到 v{version}"),
    }
}

pub fn updated(version: &str) -> Msg {
    Msg {
        en: format!("sdkm updated to v{version}"),
        zh: format!("sdkm 已更新到 v{version}"),
    }
}

pub fn restart_gui_hint() -> Msg {
    msg("restart sdkm-gui to use the new version", "重启 sdkm-gui 后新版本生效")
}

pub fn set_aside_failed(path: &str, e: &str) -> Msg {
    Msg {
        en: format!(
            "Failed to set aside `{path}`: {e} (keep sdkm home on the same drive as the binaries; \
             close other sdkm/sdkm-gui instances and retry)"
        ),
        zh: format!(
            "挪走原文件 `{path}` 失败：{e}（请保持 sdkm home 与二进制在同一磁盘；\
             关闭其他 sdkm/sdkm-gui 实例后重试）"
        ),
    }
}

pub fn place_new_failed(path: &str, e: &str) -> Msg {
    Msg {
        en: format!("Failed to place new binary `{path}`: {e}; original binaries restored"),
        zh: format!("换入新二进制 `{path}` 失败：{e}；已恢复原文件"),
    }
}

pub fn version_mismatch(path: &str, reported: &str, expected: &str) -> Msg {
    Msg {
        en: format!("new binary `{path}` reported `{reported}` (expected v{expected}); original binaries restored"),
        zh: format!("新二进制 `{path}` 报告版本 `{reported}`（预期 v{expected}）；已恢复原文件"),
    }
}

pub fn new_binary_start_failed(path: &str, e: &str) -> Msg {
    Msg {
        en: format!("new binary `{path}` failed to start ({e}); original binaries restored"),
        zh: format!("新二进制 `{path}` 启动失败（{e}）；已恢复原文件"),
    }
}

pub fn cannot_locate_exe() -> Msg {
    msg("cannot locate sdkm executable", "无法定位 sdkm 可执行文件")
}

pub fn exe_no_parent() -> Msg {
    msg("sdkm executable has no parent directory", "sdkm 可执行文件没有父目录")
}

pub fn cli_not_sibling(path: &str) -> Msg {
    Msg {
        en: format!(
            "CLI binary `{path}` not found in the same directory as the running executable; \
             keep sdkm and sdkm-gui together so their versions stay aligned"
        ),
        zh: format!(
            "运行目录中未找到 CLI 二进制 `{path}`；\
             请让 sdkm 与 sdkm-gui 放在同一目录以保持版本对齐"
        ),
    }
}

pub fn no_asset_for_platform() -> Msg {
    msg(
        "no prebuilt sdkm asset for this platform; download manually from \
         https://github.com/borenchan/sdkmate/releases",
        "该平台没有预构建的 sdkm 包；请手动下载：\
         https://github.com/borenchan/sdkmate/releases",
    )
}

pub fn no_desktop_for_platform() -> Msg {
    msg(
        "no prebuilt sdkm desktop bundle for this platform; download manually from \
         https://github.com/borenchan/sdkmate/releases",
        "该平台没有预构建的 sdkm 桌面组合包；请手动下载：\
         https://github.com/borenchan/sdkmate/releases",
    )
}

pub fn no_write_permission(dir: &str) -> Msg {
    Msg {
        en: format!(
            "no write permission to `{dir}`; run as admin/sudo or update manually from \
             https://github.com/borenchan/sdkmate/releases"
        ),
        zh: format!(
            "对 `{dir}` 没有写权限；请以管理员/sudo 运行，或手动更新：\
             https://github.com/borenchan/sdkmate/releases"
        ),
    }
}

pub fn cannot_write(dir: &str, e: &str) -> Msg {
    Msg {
        en: format!("cannot write to `{dir}`: {e}"),
        zh: format!("无法写入 `{dir}`：{e}"),
    }
}

pub fn spawn_version_failed(exe: &str) -> Msg {
    Msg {
        en: format!("Failed to spawn `{exe}` --version"),
        zh: format!("启动 `{exe}` --version 失败"),
    }
}

pub fn version_exit_failed(exe: &str, status: &str) -> Msg {
    Msg {
        en: format!("`{exe} --version` exited with {status}"),
        zh: format!("`{exe} --version` 退出码 {status}"),
    }
}

pub fn version_timeout(exe: &str) -> Msg {
    Msg {
        en: format!("`{exe} --version` timed out"),
        zh: format!("`{exe} --version` 超时"),
    }
}

pub fn version_wait_failed(exe: &str, e: &str) -> Msg {
    Msg {
        en: format!("Failed to wait for `{exe}`: {e}"),
        zh: format!("等待 `{exe}` 结束失败：{e}"),
    }
}

pub fn version_read_failed(exe: &str) -> Msg {
    Msg {
        en: format!("Failed to read `{exe} --version` output"),
        zh: format!("读取 `{exe} --version` 输出失败"),
    }
}

// ── self uninstall ──

pub fn cleaning_managed_sdks(count: usize) -> Msg {
    Msg {
        en: format!("cleaning up {count} managed SDK environment(s)..."),
        zh: format!("正在清理 {count} 个受管 SDK 的激活环境..."),
    }
}

pub fn clean_sdk_env_failed(sdk: &str, e: &str) -> Msg {
    Msg {
        en: format!("failed to clean up `{sdk}` environment: {e}"),
        zh: format!("清理 `{sdk}` 激活环境失败：{e}"),
    }
}

pub fn remove_hook_lines_failed(e: &str) -> Msg {
    Msg {
        en: format!("failed to remove shell hook lines: {e}"),
        zh: format!("移除 shell hook 行失败：{e}"),
    }
}

pub fn sweep_legacy_failed(e: &str) -> Msg {
    Msg {
        en: format!("failed to sweep legacy profile lines: {e}"),
        zh: format!("清扫旧版 profile 配置行失败：{e}"),
    }
}

pub fn clean_env_file_failed(e: &str) -> Msg {
    Msg {
        en: format!("failed to clean up env file: {e}"),
        zh: format!("清理托管环境文件失败：{e}"),
    }
}

pub fn removing_home(dir: &str) -> Msg {
    Msg {
        en: format!("removing sdkm home contents at {dir}"),
        zh: format!("正在删除 sdkm home 目录内容：{dir}"),
    }
}

pub fn remove_path_failed(path: &str, e: &str) -> Msg {
    Msg {
        en: format!("failed to remove `{path}`: {e}"),
        zh: format!("删除 `{path}` 失败：{e}"),
    }
}

pub fn remove_sdkm_path_failed(path: &str, e: &str) -> Msg {
    Msg {
        en: format!("failed to remove sdkm PATH entry `{path}`: {e}"),
        zh: format!("移除 sdkm 的 PATH 条目 `{path}` 失败：{e}"),
    }
}

pub fn binary_remains(path: &str) -> Msg {
    Msg {
        en: format!("sdkm binary remains at `{path}` (cannot self-remove while running); please remove it manually"),
        zh: format!("sdkm 二进制仍留在 `{path}`（运行中无法自删）；请手动删除"),
    }
}

pub fn self_uninstall_complete() -> Msg {
    msg(
        "sdkm self-uninstall complete (binary remains to remove manually)",
        "sdkm 自卸载完成（二进制文件需手动删除）",
    )
}
