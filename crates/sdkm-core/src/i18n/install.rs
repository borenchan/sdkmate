//! install / switch / uninstall / import 文案

use super::{Msg, msg};

// ── install ──

pub fn fetching_remote(sdk: &str) -> Msg {
    Msg {
        en: format!("Fetching remote versions for {sdk}..."),
        zh: format!("正在拉取 {sdk} 的远程版本列表..."),
    }
}

pub fn resolving_version(input: &str, sdk: &str) -> Msg {
    Msg {
        en: format!("Resolving version '{input}' for {sdk}..."),
        zh: format!("正在解析 {sdk} 的版本 '{input}'..."),
    }
}

pub fn resolved(input: &str, full: &str) -> Msg {
    Msg {
        en: format!("✅ Resolved: {input} → {full}"),
        zh: format!("✅ 已解析：{input} → {full}"),
    }
}

pub fn fetched_remote(sdk: &str) -> Msg {
    Msg {
        en: format!("✅ Fetched remote versions for {sdk}"),
        zh: format!("✅ 已拉取 {sdk} 的远程版本列表"),
    }
}

pub fn tomcat_no_version_url_resolve() -> Msg {
    msg(
        "tomcat has no version_url configured, cannot resolve versions (version discovery drives the download template)",
        "tomcat 未配置 version_url，无法解析版本（版本发现驱动下载模板）",
    )
}

pub fn tomcat_no_version_url_list() -> Msg {
    msg(
        "tomcat has no version_url configured, cannot list remote versions",
        "tomcat 未配置 version_url，无法列出远程版本",
    )
}

pub fn sdk_no_version_url_list(sdk: &str) -> Msg {
    Msg {
        en: format!("{sdk} has no version_url configured, cannot list remote versions"),
        zh: format!("{sdk} 未配置 version_url，无法列出远程版本"),
    }
}

pub fn exact_version_required(input: &str) -> Msg {
    Msg {
        en: format!("exact version required, fuzzy '{input}' not supported (no version_url configured)"),
        zh: format!("需要精确版本号，不支持模糊输入 '{input}'（未配置 version_url）"),
    }
}

pub fn stale_tmp_clean_failed(dir: &str, e: &str) -> Msg {
    Msg {
        en: format!("failed to clean stale tmp at {dir}: {e}"),
        zh: format!("清理残留临时目录 {dir} 失败：{e}"),
    }
}

pub fn already_installed(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("{sdk} {version} is already installed locally."),
        zh: format!("{sdk} {version} 已在本地安装。"),
    }
}

pub fn reinstall_hint(dir: &str) -> Msg {
    Msg {
        en: format!("If you want to reinstall, remove it first: delete {dir}"),
        zh: format!("如需重新安装，请先删除：{dir}"),
    }
}

pub fn not_installed_proceeding(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("{sdk} {version} is not installed locally, proceeding..."),
        zh: format!("{sdk} {version} 尚未安装，继续安装..."),
    }
}

pub fn download_url_detail(url: &str, count: usize) -> Msg {
    Msg {
        en: format!("Download URL: {url} ({count} candidate source(s))"),
        zh: format!("下载地址：{url}（{count} 个候选源）"),
    }
}

pub fn tmp_dir_detail(dir: &str) -> Msg {
    Msg {
        en: format!("Temporary directory: {dir}"),
        zh: format!("临时目录：{dir}"),
    }
}

pub fn tmp_create_failed() -> Msg {
    msg("Failed to create temporary directory", "创建临时目录失败")
}

pub fn tmp_cleanup_failed() -> Msg {
    msg("Failed to clean up temporary directory", "清理临时目录失败")
}

pub fn downloading(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("Downloading {sdk} {version}..."),
        zh: format!("正在下载 {sdk} {version}..."),
    }
}

pub fn primary_failed_try_fallback(url: &str) -> Msg {
    Msg {
        en: format!("Primary download failed, trying fallback URL: {url}"),
        zh: format!("主源下载失败，尝试备用地址：{url}"),
    }
}

pub fn downloaded(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("✅ Downloaded {sdk} {version}"),
        zh: format!("✅ 已下载 {sdk} {version}"),
    }
}

pub fn extracting(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("Extracting {sdk} {version}..."),
        zh: format!("正在解压 {sdk} {version}..."),
    }
}

pub fn extracted(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("✅ Extracted {sdk} {version}"),
        zh: format!("✅ 已解压 {sdk} {version}"),
    }
}

pub fn extract_no_output() -> Msg {
    msg("Extraction failed: no output directory found", "解压失败：未找到输出目录")
}

pub fn verifying() -> Msg {
    msg("Verifying installation...", "正在校验安装...")
}

pub fn moved_to(dir: &str) -> Msg {
    Msg {
        en: format!("📂 Moved to {dir}"),
        zh: format!("📂 已移动到 {dir}"),
    }
}

pub fn verify_failed_rollback(e: &str) -> Msg {
    Msg {
        en: format!("Installation verification failed: {e}. Rolled back."),
        zh: format!("安装校验失败：{e}。已回滚。"),
    }
}

pub fn verified(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("✅ Verified {sdk} {version}"),
        zh: format!("✅ 已校验 {sdk} {version}"),
    }
}

pub fn bin_dir_mismatch_found(sdk: &str, bin: &str, rel: &str) -> Msg {
    Msg {
        en: format!(
            "bin dir mismatch for `{sdk}`: '{bin}' not at version root (found at '{rel}') — fix: sdkm config set sdk.{sdk}.bin_dir {rel}"
        ),
        zh: format!(
            "{sdk} 的 bin 目录与配置不符：`{bin}` 实际位于 `{rel}`。修复：`sdkm config set sdk.{sdk}.bin_dir {rel}`"
        ),
    }
}

pub fn bin_dir_mismatch_missing(sdk: &str, bin: &str, dir: &str) -> Msg {
    Msg {
        en: format!(
            "bin dir mismatch for `{sdk}`: '{bin}' not found in '{dir}' — unexpected package layout, SDK may be unusable"
        ),
        zh: format!("{sdk} 的 bin 目录与配置不符：未找到 `{bin}`，包布局异常，SDK 可能不可用。目录：{dir}"),
    }
}

pub fn bin_dir_mismatch_missing_import(sdk: &str, bin: &str, dir: &str) -> Msg {
    Msg {
        en: format!(
            "bin dir mismatch for `{sdk}`: '{bin}' not found in '{dir}' — unexpected layout, SDK may be unusable"
        ),
        zh: format!("{sdk} 的 bin 目录与配置不符：未找到 `{bin}`，包布局异常，SDK 可能不可用。目录：{dir}"),
    }
}

pub fn tmp_cleaned() -> Msg {
    msg("Temporary files cleaned up.", "临时文件已清理。")
}

pub fn auto_switching(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("🔗 Switching {sdk} to {version}..."),
        zh: format!("🔗 正在将 {sdk} 切换到 {version}..."),
    }
}

pub fn installed_and_switched(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("{sdk} {version} installed and switched successfully!"),
        zh: format!("{sdk}「{version}」已安装并切换成功！"),
    }
}

pub fn installed_not_switched(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!(
            "{sdk} {version} installed successfully! (not switched, use 'sdkm switch {sdk} {version}' to activate)"
        ),
        zh: format!("{sdk}「{version}」已成功安装！执行 `sdkm switch {sdk} {version}` 可切换使用"),
    }
}

pub fn direct_url_missing(sdk: &str) -> Msg {
    Msg {
        en: format!("[Download] direct URL is missing for `{sdk}`"),
        zh: format!("[下载] `{sdk}` 缺少直接下载地址"),
    }
}

pub fn switch_only_sdk(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!(
            "`{sdk}` has no download_url configured and cannot be installed remotely. \
             This is a local switch-only SDK — place the version dir at `store/{sdk}/{version}` manually, \
             or set a download_url via `sdkm config set sdk.{sdk}.download_url <url>`."
        ),
        zh: format!(
            "{sdk} 未配置下载地址，无法远程安装。\
             这是仅本地切换的 SDK：请手动把版本目录放到 `store/{sdk}/{version}`，\
             或执行 `sdkm config set sdk.{sdk}.download_url <url>` 配置下载地址。"
        ),
    }
}

pub fn invalid_os_style(style: &str) -> Msg {
    Msg {
        en: format!("Invalid os_style '{style}'. Valid values: default, short, adoptium"),
        zh: format!("无效的 os_style '{style}'。可选值：default、short、adoptium"),
    }
}

pub fn invalid_arch_style(style: &str) -> Msg {
    Msg {
        en: format!("Invalid arch_style '{style}'. Valid values: default, adoptium, python, go"),
        zh: format!("无效的 arch_style '{style}'。可选值：default、adoptium、python、go"),
    }
}

// ── switch ──

pub fn no_installed_versions_install(sdk: &str, input: &str) -> Msg {
    Msg {
        en: format!("`{sdk}` has no installed versions. Install it first (`sdkm install {sdk} {input}`)"),
        zh: format!("`{sdk}` 没有已安装版本。请先安装（`sdkm install {sdk} {input}`）"),
    }
}

pub fn switch_success(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("switch sdk `{sdk}` to version `{version}` success!"),
        zh: format!("{sdk} 已成功切换到「{version}」版本！"),
    }
}

pub fn local_version_not_found(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("local not found `{sdk}` version `{version}`, please check store dir or install the version!"),
        zh: format!("本地未找到 {sdk} 的 {version} 版本，请检查存储目录或先安装该版本"),
    }
}

pub fn local_version_not_found_short(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("local not found `{sdk}` version `{version}`, please check store dir"),
        zh: format!("本地未找到 {sdk} 的 {version} 版本，请检查存储目录"),
    }
}

pub fn broken_link_pin(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!(
            "`{sdk}` version `{version}` is a broken link (external directory no longer exists); relink or uninstall it first"
        ),
        zh: format!("{sdk} 的 {version} 版本是失效链接（外部目录已不存在），请先重新链接或卸载"),
    }
}

pub fn broken_link_switch(sdk: &str, version: &str, dir: &str) -> Msg {
    Msg {
        en: format!(
            "`{sdk}` version `{version}` is a broken link (external directory `{dir}` no longer exists); relink it, switch to another version, or uninstall it to remove the reference"
        ),
        zh: format!(
            "{sdk} 的 {version} 版本是失效链接（外部目录 `{dir}` 已不存在）；请重新链接、切换到其他版本，或卸载以清除该记录"
        ),
    }
}

pub fn create_symlink_rolling_back() -> Msg {
    msg("Failed to create symlink, rolling back...", "创建符号链接失败，正在回滚...")
}

pub fn symlink_created(link: &str, target: &str) -> Msg {
    Msg {
        en: format!("success create symlink, link path: {link} original path: {target}"),
        zh: format!("符号链接已创建：{link} → {target}"),
    }
}

pub fn set_env_rolling_back() -> Msg {
    msg("Failed to set env vars, rolling back...", "设置环境变量失败，正在回滚...")
}

pub fn add_main_path_rolling_back() -> Msg {
    msg("Failed to add main path, rolling back...", "添加主 PATH 条目失败，正在回滚...")
}

pub fn add_extra_path_rolling_back(path: &str) -> Msg {
    Msg {
        en: format!("Failed to add extra path `{path}`, rolling back..."),
        zh: format!("添加额外 PATH 条目 `{path}` 失败，正在回滚..."),
    }
}

pub fn extra_path_missing(path: &str) -> Msg {
    Msg {
        en: format!("extra_path `{path}` does not exist, skipping"),
        zh: format!("额外路径 `{path}` 不存在，已跳过"),
    }
}

pub fn path_updated_hint() -> Msg {
    msg(
        "PATH has been updated. Press Enter to apply, or restart your terminal if hooks are not installed.",
        "PATH 已更新：按回车即可生效，未安装 hook 时请重启终端。",
    )
}

pub fn not_added_to_path(sdk: &str, dir: &str) -> Msg {
    Msg {
        en: format!("`{sdk}` is not added to PATH. Launch it from: {dir}"),
        zh: format!("{sdk} 不加入 PATH，请从以下目录启动：{dir}"),
    }
}

/// PATH 冲突警告：冲突路径 + 优先级安抚一条说完（GUI 单条 toast；多路径换行列出）
pub fn path_conflicts(sdk: &str, paths: &[String]) -> Msg {
    let en_paths = paths.iter().map(|p| format!("'{p}'")).collect::<Vec<_>>().join(", ");
    let zh_paths = paths.join("\n");
    Msg {
        en: format!(
            "Found existing SDK[{sdk}] path(s) in PATH: {en_paths}. \
             sdkm's path has highest priority, these conflicts won't affect your usage."
        ),
        zh: format!("检测到 PATH 中已有 {sdk} 路径，sdkm 优先级更高，不影响使用：\n{zh_paths}"),
    }
}

pub fn perm_hint_windows() -> Msg {
    msg("run sdkm as administrator", "请以管理员身份运行 sdkm")
}

pub fn perm_hint_unix() -> Msg {
    msg("check permissions", "请检查权限")
}

pub fn symlink_removed(path: &str) -> Msg {
    Msg {
        en: format!("removed symlink at {path}"),
        zh: format!("已删除符号链接 {path}"),
    }
}

pub fn rollback_incomplete() -> Msg {
    msg("Switch failed and rollback was incomplete:", "切换失败且回滚未完全成功：")
}

pub fn rollback_config_desc() -> Msg {
    msg(
        "Config file may be inconsistent with actual state.",
        "配置文件可能与实际状态不一致。",
    )
}

pub fn rollback_config_suggestion() -> Msg {
    msg(
        "Run `sdkm switch <sdk> <version>` again to auto-fix.",
        "再次执行 `sdkm switch <sdk> <version>` 可自动修复。",
    )
}

pub fn rollback_path_desc(path: &str) -> Msg {
    Msg {
        en: format!("PATH has stale entries for {path}."),
        zh: format!("PATH 中残留了 {path} 的失效条目。"),
    }
}

pub fn rollback_path_suggestion() -> Msg {
    msg(
        "Restart your terminal or run `sdkm switch` again.",
        "重启终端或再次执行 `sdkm switch`。",
    )
}

pub fn rollback_env_desc() -> Msg {
    msg(
        "Environment variables (e.g. JAVA_HOME) may point to wrong path.",
        "环境变量（如 JAVA_HOME）可能指向错误路径。",
    )
}

pub fn rollback_env_suggestion() -> Msg {
    msg("Check your system environment variables settings.", "请检查系统环境变量设置。")
}

pub fn rollback_symlink_desc(path: &str) -> Msg {
    Msg {
        en: format!("Symlink at {path} could not be restored — SDK may be unavailable."),
        zh: format!("{path} 的符号链接未能恢复，SDK 可能不可用。"),
    }
}

pub fn rollback_symlink_suggestion() -> Msg {
    msg(
        "Try `sdkm switch <sdk> <version>` again or check the symlink manually.",
        "再次执行 `sdkm switch <sdk> <version>`，或手动检查符号链接。",
    )
}

// ── uninstall ──

pub fn nothing_to_uninstall(sdk: &str) -> Msg {
    Msg {
        en: format!("No installed versions for `{sdk}`. Nothing to uninstall."),
        zh: format!("`{sdk}` 没有已安装版本，无需卸载。"),
    }
}

pub fn uninstalling_active_warning(sdk: &str) -> Msg {
    Msg {
        en: format!(
            "You are uninstalling the globally active version of `{sdk}`. \
             IDEs/non-shell tools using the global symlink may break until you switch."
        ),
        zh: format!(
            "正在卸载 {sdk} 当前使用中的版本；\
             切换到其他版本前，依赖它的 IDE 等工具可能暂时不可用。"
        ),
    }
}

pub fn project_pin_warning(path: &str, sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!(
            "Project config '{path}' pins {sdk} = {version}. After uninstall, `sdkm env` will fall back \
             to global/system for that project."
        ),
        zh: format!("项目配置 {path} 固定了 {sdk} {version}；卸载后该项目将回退到全局版本。"),
    }
}

pub fn uninstalling(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("uninstalling `{sdk}` `{version}`..."),
        zh: format!("正在卸载 `{sdk}` `{version}`..."),
    }
}

pub fn switching_before_uninstall(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("switching to {sdk} {version} before uninstall..."),
        zh: format!("卸载前先切换到 {sdk} {version}..."),
    }
}

pub fn uninstall_success(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("uninstall `{sdk}` version `{version}` success!"),
        zh: format!("{sdk}「{version}」已成功卸载！"),
    }
}

pub fn unlink_success(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("unlinked `{sdk}` version `{version}` (external install kept)"),
        zh: format!("{sdk}「{version}」已解除链接（外部安装目录保留）"),
    }
}

pub fn uninstall_partial(sdk: &str, version: &str, dir: &str) -> Msg {
    Msg {
        en: format!(
            "uninstall `{sdk}` `{version}` partially complete: version directory remains at `{dir}` (may be locked by another process or antivirus), please remove it manually"
        ),
        zh: format!("{sdk}「{version}」已卸载，但版本目录未能删除（可能被其他进程或杀毒软件占用），请手动删除：{dir}"),
    }
}

pub fn cleaning_sdk_env(sdk: &str) -> Msg {
    Msg {
        en: format!("cleaning up `{sdk}` environment (symlink/PATH/env/current_version)..."),
        zh: format!("正在清理 {sdk} 的环境配置（符号链接 / PATH / 环境变量）..."),
    }
}

pub fn remove_symlink_failed(path: &str, e: &str) -> Msg {
    Msg {
        en: format!("failed to remove symlink `{path}`: {e}"),
        zh: format!("删除符号链接 `{path}` 失败：{e}"),
    }
}

pub fn remove_main_path_failed(path: &str, e: &str) -> Msg {
    Msg {
        en: format!("failed to remove main path `{path}`: {e}"),
        zh: format!("移除主 PATH 条目 `{path}` 失败：{e}"),
    }
}

pub fn remove_extra_path_failed(path: &str, e: &str) -> Msg {
    Msg {
        en: format!("failed to remove extra path `{path}`: {e}"),
        zh: format!("移除额外 PATH 条目 `{path}` 失败：{e}"),
    }
}

pub fn unset_env_failed(key: &str, e: &str) -> Msg {
    Msg {
        en: format!("failed to unset env `{key}`: {e}"),
        zh: format!("删除环境变量 `{key}` 失败：{e}"),
    }
}

pub fn persist_config_failed(e: &str) -> Msg {
    Msg {
        en: format!("failed to persist config after uninstall: {e}"),
        zh: format!("卸载后写入配置失败：{e}"),
    }
}

pub fn removing_version_dir(dir: &str) -> Msg {
    Msg {
        en: format!("removing version directory: {dir}"),
        zh: format!("正在删除版本目录：{dir}"),
    }
}

pub fn remove_dir_locked(dir: &str) -> Msg {
    Msg {
        en: format!("failed to remove directory `{dir}` (may be locked by another process or antivirus)"),
        zh: format!("删除目录 `{dir}` 失败（可能被其他进程或杀毒软件锁定）"),
    }
}

pub fn remove_dir_reason(e: &str) -> Msg {
    Msg {
        en: format!("reason: {e}"),
        zh: format!("原因：{e}"),
    }
}

pub fn remove_manually(dir: &str) -> Msg {
    Msg {
        en: format!("please remove it manually: {dir}"),
        zh: format!("请手动删除：{dir}"),
    }
}

pub fn remove_inspect_failed(dir: &str) -> Msg {
    Msg {
        en: format!("failed to inspect `{dir}`"),
        zh: format!("读取 `{dir}` 信息失败"),
    }
}

pub fn removing_version_link(dir: &str) -> Msg {
    Msg {
        en: format!("removing version link: {dir} (external install is kept)"),
        zh: format!("正在移除版本链接：{dir}（外部安装目录保留）"),
    }
}

pub fn remove_link_failed(dir: &str, e: &str) -> Msg {
    Msg {
        en: format!("failed to remove link `{dir}`: {e}"),
        zh: format!("移除链接 `{dir}` 失败：{e}"),
    }
}

pub fn remove_empty_store_failed(dir: &str, e: &str) -> Msg {
    Msg {
        en: format!("failed to remove empty store dir `{dir}`: {e}"),
        zh: format!("删除空的存储目录 `{dir}` 失败：{e}"),
    }
}

// ── import ──

pub fn version_name_empty() -> Msg {
    msg("version name must not be empty", "版本名不能为空")
}

pub fn version_name_invalid(version: &str) -> Msg {
    Msg {
        en: format!("invalid version name `{version}`: must not contain path separators or start with '.'"),
        zh: format!("版本名 `{version}` 无效：不能包含路径分隔符，也不能以点开头"),
    }
}

pub fn import_src_inaccessible(dir: &str) -> Msg {
    Msg {
        en: format!("source directory `{dir}` is not accessible"),
        zh: format!("源目录 `{dir}` 不可访问"),
    }
}

pub fn import_version_exists(sdk: &str, version: &str, dir: &str) -> Msg {
    Msg {
        en: format!(
            "`{sdk}` version `{version}` already exists at `{dir}`; choose another version name or uninstall it first"
        ),
        zh: format!("{sdk} 的 {version} 版本已存在，请换个版本名或先卸载。目录：{dir}"),
    }
}

pub fn import_src_contains_store(dir: &str) -> Msg {
    Msg {
        en: format!("source directory `{dir}` contains the sdkm store; choose the version directory itself"),
        zh: format!("`{dir}` 包含 sdkm 存储目录，请直接选择版本目录本身"),
    }
}

pub fn import_src_is_link_mode(dir: &str) -> Msg {
    Msg {
        en: format!(
            "source `{dir}` is a link/junction; choose the real version directory, or use link mode to reference it"
        ),
        zh: format!("`{dir}` 是链接目录，请选择真实的版本目录，或改用链接方式引用它"),
    }
}

pub fn import_src_broken(dir: &str) -> Msg {
    Msg {
        en: format!("source directory `{dir}` is not accessible (broken link?)"),
        zh: format!("源目录 `{dir}` 不可访问（链接已失效？）"),
    }
}

pub fn import_src_not_dir_resolved(dir: &str) -> Msg {
    Msg {
        en: format!("source `{dir}` does not resolve to a directory"),
        zh: format!("`{dir}` 解析后不是目录"),
    }
}

pub fn import_src_in_store(dir: &str) -> Msg {
    Msg {
        en: format!("source `{dir}` is inside the sdkm store; managed versions cannot be imported again"),
        zh: format!("`{dir}` 位于 sdkm 存储目录内，已托管的版本不能重复导入"),
    }
}

pub fn importing_mode(sdk: &str, version: &str, dir: &str, mode: crate::import::ImportMode) -> Msg {
    use crate::import::ImportMode;
    let (en_verb, zh_verb) = match mode {
        ImportMode::Copy => ("copying", "复制"),
        ImportMode::Move => ("moving", "移动"),
        ImportMode::Link => ("linking", "链接"),
    };
    Msg {
        en: format!("importing `{sdk}` `{version}` from `{dir}` ({en_verb})..."),
        zh: format!("正在以{zh_verb}方式从 `{dir}` 导入 {sdk}「{version}」..."),
    }
}

pub fn import_progress_title(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("Importing {sdk} {version}..."),
        zh: format!("正在导入 {sdk} {version}..."),
    }
}

pub fn import_progress_done(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("Imported {sdk} {version}"),
        zh: format!("已导入 {sdk} {version}"),
    }
}

pub fn import_linked(sdk: &str, version: &str, dir: &str) -> Msg {
    Msg {
        en: format!("linked `{sdk}` version `{version}` → `{dir}` (external install; uninstall removes only the link)"),
        zh: format!("{sdk}「{version}」已链接到外部目录（卸载只删链接，源目录不动）：{dir}"),
    }
}

pub fn import_success_moved(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("imported `{sdk}` version `{version}` to store (source removed)"),
        zh: format!("{sdk}「{version}」已成功移入存储目录（源目录已删除）！"),
    }
}

pub fn import_success_copied(sdk: &str, version: &str) -> Msg {
    Msg {
        en: format!("imported `{sdk}` version `{version}` to store (source kept)"),
        zh: format!("{sdk}「{version}」已成功复制到存储目录（源目录保留）！"),
    }
}

pub fn import_store_dir_create_failed(dir: &str) -> Msg {
    Msg {
        en: format!("failed to create store directory `{dir}`"),
        zh: format!("创建存储目录 `{dir}` 失败"),
    }
}

pub fn import_link_failed(link: &str, target: &str) -> Msg {
    Msg {
        en: format!("failed to link `{link}` → `{target}`"),
        zh: format!("创建链接 `{link}` → `{target}` 失败"),
    }
}

pub fn import_junction_failed(link: &str, target: &str) -> Msg {
    Msg {
        en: format!("failed to create junction `{link}` → `{target}`"),
        zh: format!("创建 junction `{link}` → `{target}` 失败"),
    }
}

pub fn junction_target_not_local(dir: &str) -> Msg {
    Msg {
        en: format!("junction target must be a local absolute path, got `{dir}`"),
        zh: format!("junction 目标必须是本地绝对路径，实际为 `{dir}`"),
    }
}

pub fn junction_slot_create_failed(dir: &str) -> Msg {
    Msg {
        en: format!("failed to create junction slot `{dir}`"),
        zh: format!("创建 junction 槽位目录 `{dir}` 失败"),
    }
}

pub fn junction_slot_open_failed() -> Msg {
    msg("failed to open junction slot directory", "打开 junction 槽位目录失败")
}

pub fn junction_ioctl_failed() -> Msg {
    msg(
        "DeviceIoControl(FSCTL_SET_REPARSE_POINT) failed",
        "设置 junction 重解析点失败（DeviceIoControl）",
    )
}

pub fn import_no_parent() -> Msg {
    msg("import target has no parent directory", "导入目标没有父目录")
}

pub fn import_staging_clean_failed(dir: &str) -> Msg {
    Msg {
        en: format!("failed to clean stale staging `{dir}`"),
        zh: format!("清理残留暂存目录 `{dir}` 失败"),
    }
}

pub fn import_copy_verify_failed(source: u64, staged: u64) -> Msg {
    Msg {
        en: format!(
            "copy verification failed: source has {source} files but staging has {staged}; source kept, nothing imported"
        ),
        zh: format!("复制校验失败：源目录有 {source} 个文件，暂存目录只有 {staged} 个；源目录已保留，本次未导入"),
    }
}

pub fn import_target_appeared(dir: &str) -> Msg {
    Msg {
        en: format!("target `{dir}` appeared during import; choose another version name"),
        zh: format!("导入过程中目标 `{dir}` 被占用，请换个版本名"),
    }
}

pub fn import_slot_rename_failed(dir: &str) -> Msg {
    Msg {
        en: format!("failed to move imported directory into store slot `{dir}`"),
        zh: format!("将导入目录移入存储槽位 `{dir}` 失败"),
    }
}

pub fn import_failed_untouched(dir: &str) -> Msg {
    Msg {
        en: format!("import failed, nothing imported (source `{dir}` untouched)"),
        zh: format!("导入失败，本次未导入任何内容（源目录 `{dir}` 未改动）"),
    }
}

pub fn import_source_remove_failed(dir: &str) -> Msg {
    Msg {
        en: format!(
            "imported to store, but failed to remove source `{dir}`; the store copy is complete, remove the source manually"
        ),
        zh: format!("已导入存储目录，但删除源目录 `{dir}` 失败；存储副本完整，请手动删除源目录"),
    }
}

pub fn import_refuse_root(dir: &str) -> Msg {
    Msg {
        en: format!("refusing to move a drive/root directory `{dir}`; choose the SDK version directory itself"),
        zh: format!("拒绝移动盘符/根目录 `{dir}`，请选择 SDK 版本目录本身"),
    }
}

pub fn import_refuse_windows(dir: &str) -> Msg {
    Msg {
        en: format!("refusing to move `{dir}`: it is inside the Windows system directory"),
        zh: format!("拒绝移动 `{dir}`：它位于 Windows 系统目录内"),
    }
}

pub fn import_refuse_program_files(dir: &str) -> Msg {
    Msg {
        en: format!(
            "refusing to move `{dir}`: Program Files installs are system-managed; use copy or link mode instead"
        ),
        zh: format!("拒绝移动 `{dir}`：Program Files 安装由系统管理，请改用复制或链接方式"),
    }
}

pub fn import_refuse_system(dir: &str) -> Msg {
    Msg {
        en: format!("refusing to move `{dir}`: system-managed location; use copy or link mode instead"),
        zh: format!("拒绝移动 `{dir}`：系统管理目录，请改用复制或链接方式"),
    }
}

pub fn import_read_dir_failed(dir: &str) -> Msg {
    Msg {
        en: format!("failed to read directory `{dir}`"),
        zh: format!("读取目录 `{dir}` 失败"),
    }
}

pub fn import_create_dir_failed(dir: &str) -> Msg {
    Msg {
        en: format!("failed to create directory `{dir}`"),
        zh: format!("创建目录 `{dir}` 失败"),
    }
}

pub fn import_cancelled() -> Msg {
    msg("import cancelled", "导入已取消")
}

pub fn import_copy_file_failed(src: &str, dst: &str) -> Msg {
    Msg {
        en: format!("failed to copy file: {src} → {dst}"),
        zh: format!("复制文件失败：{src} → {dst}"),
    }
}

pub fn import_read_link_failed(path: &str) -> Msg {
    Msg {
        en: format!("failed to read link `{path}`"),
        zh: format!("读取链接 `{path}` 失败"),
    }
}

pub fn import_recreate_link_failed(path: &str) -> Msg {
    Msg {
        en: format!("failed to recreate link `{path}`"),
        zh: format!("重建链接 `{path}` 失败"),
    }
}

pub fn import_recreate_dir_link_failed(path: &str) -> Msg {
    Msg {
        en: format!("failed to recreate directory link `{path}` (run as administrator or enable Developer Mode)"),
        zh: format!("重建目录链接 `{path}` 失败（请以管理员运行或开启开发者模式）"),
    }
}

pub fn import_copy_link_target_failed(path: &str) -> Msg {
    Msg {
        en: format!("failed to copy link target `{path}`"),
        zh: format!("复制链接目标 `{path}` 失败"),
    }
}

pub fn import_link_missing_target(path: &str) -> Msg {
    Msg {
        en: format!("link `{path}` points to a missing target"),
        zh: format!("链接 `{path}` 指向的目标不存在"),
    }
}

pub fn import_remove_file_failed(path: &str) -> Msg {
    Msg {
        en: format!("failed to remove file `{path}`"),
        zh: format!("删除文件 `{path}` 失败"),
    }
}

pub fn import_remove_dir_failed(path: &str) -> Msg {
    Msg {
        en: format!("failed to remove directory `{path}`"),
        zh: format!("删除目录 `{path}` 失败"),
    }
}

pub fn import_remove_link_failed(path: &str) -> Msg {
    Msg {
        en: format!("failed to remove link `{path}`"),
        zh: format!("删除链接 `{path}` 失败"),
    }
}

// ── extractor（解压/目录调整；纯函数层按线程语言上下文渲染）──

pub fn unsupported_archive(path: &str) -> Msg {
    Msg {
        en: format!("Unsupported archive format: {path}. Only .zip, .tar.gz and .tar.xz are supported."),
        zh: format!("不支持的压缩格式：{path}。仅支持 .zip、.tar.gz 和 .tar.xz。"),
    }
}

pub fn extract_dir_create_failed() -> Msg {
    msg("Failed to create extraction directory", "创建解压目录失败")
}

pub fn open_archive_failed(kind: &str, path: &str) -> Msg {
    Msg {
        en: format!("Failed to open {kind} archive: {path}"),
        zh: format!("打开 {kind} 压缩包失败：{path}"),
    }
}

pub fn read_zip_failed() -> Msg {
    msg("Failed to read zip archive", "读取 zip 压缩包失败")
}

pub fn read_zip_entry_failed(index: usize) -> Msg {
    Msg {
        en: format!("Failed to read zip entry #{index}"),
        zh: format!("读取 zip 条目 #{index} 失败"),
    }
}

pub fn invalid_zip_entry_path(index: usize) -> Msg {
    Msg {
        en: format!("Invalid zip entry path at #{index}"),
        zh: format!("zip 条目 #{index} 的路径无效"),
    }
}

pub fn create_dir_failed(path: &str) -> Msg {
    Msg {
        en: format!("Failed to create directory: {path}"),
        zh: format!("创建目录失败：{path}"),
    }
}

pub fn create_parent_failed(path: &str) -> Msg {
    Msg {
        en: format!("Failed to create parent directory: {path}"),
        zh: format!("创建父目录失败：{path}"),
    }
}

pub fn create_file_failed(path: &str) -> Msg {
    Msg {
        en: format!("Failed to create file: {path}"),
        zh: format!("创建文件失败：{path}"),
    }
}

pub fn write_zip_entry_failed(path: &str) -> Msg {
    Msg {
        en: format!("Failed to write zip entry to: {path}"),
        zh: format!("写入 zip 条目失败：{path}"),
    }
}

pub fn restore_permissions_failed(path: &str) -> Msg {
    Msg {
        en: format!("Failed to restore permissions on {path}"),
        zh: format!("恢复文件权限失败：{path}"),
    }
}

pub fn read_zip_symlink_target_failed(index: usize) -> Msg {
    Msg {
        en: format!("Failed to read zip symlink target at #{index}"),
        zh: format!("读取 zip 符号链接目标失败（条目 #{index}）"),
    }
}

pub fn zip_symlink_target_too_long(index: usize, path: &str) -> Msg {
    Msg {
        en: format!("zip symlink target too long at entry #{index} ({path})"),
        zh: format!("zip 符号链接目标过长（条目 #{index}：{path}）"),
    }
}

pub fn zip_symlink_not_utf8(index: usize) -> Msg {
    Msg {
        en: format!("zip symlink target is not UTF-8 at #{index}"),
        zh: format!("zip 符号链接目标不是 UTF-8（条目 #{index}）"),
    }
}

pub fn zip_symlink_escapes(index: usize, path: &str, target: &str) -> Msg {
    Msg {
        en: format!("zip symlink entry escapes extraction directory at #{index}: {path} -> {target}"),
        zh: format!("zip 符号链接条目越出解压目录（条目 #{index}）：{path} -> {target}"),
    }
}

pub fn create_symlink_failed(path: &str, target: &str) -> Msg {
    Msg {
        en: format!("Failed to create symlink {path} -> {target}"),
        zh: format!("创建符号链接失败：{path} -> {target}"),
    }
}

pub fn zip_symlink_unsupported_platform(path: &str, target: &str) -> Msg {
    Msg {
        en: format!("zip symlink entry is not supported on this platform: {path} -> {target}"),
        zh: format!("当前平台不支持 zip 符号链接条目：{path} -> {target}"),
    }
}

pub fn extract_archive_failed(kind: &str) -> Msg {
    Msg {
        en: format!("Failed to extract {kind} archive"),
        zh: format!("解压 {kind} 压缩包失败"),
    }
}

pub fn read_extracted_dir_failed() -> Msg {
    msg("Failed to read extracted directory", "读取解压目录失败")
}

pub fn list_extracted_entries_failed() -> Msg {
    msg("Failed to list extracted directory entries", "列出解压目录条目失败")
}

pub fn read_inner_lift_dir_failed() -> Msg {
    msg("Failed to read target directory for inner lift", "读取内层提升的目标目录失败")
}

pub fn list_inner_lift_entries_failed() -> Msg {
    msg("Failed to list target directory entries", "列出目标目录条目失败")
}

pub fn read_macos_home_failed() -> Msg {
    msg("Failed to read macOS bundle Home directory", "读取 macOS bundle Home 目录失败")
}

pub fn list_macos_home_failed() -> Msg {
    msg("Failed to list macOS bundle Home entries", "列出 macOS bundle Home 条目失败")
}

pub fn copy_file_failed(path: &str) -> Msg {
    Msg {
        en: format!("Failed to copy file: {path}"),
        zh: format!("复制文件失败：{path}"),
    }
}

pub fn remove_source_after_copy_failed(path: &str) -> Msg {
    Msg {
        en: format!("Failed to remove source file after copy: {path}"),
        zh: format!("复制后删除源文件失败：{path}"),
    }
}

pub fn remove_macos_contents_failed(path: &str) -> Msg {
    Msg {
        en: format!("Failed to remove macOS bundle Contents: {path}"),
        zh: format!("删除 macOS bundle Contents 失败：{path}"),
    }
}

pub fn create_target_parent_failed(path: &str) -> Msg {
    Msg {
        en: format!("Failed to create target parent directory: {path}"),
        zh: format!("创建目标父目录失败：{path}"),
    }
}

pub fn remove_existing_target_failed(path: &str) -> Msg {
    Msg {
        en: format!("Failed to remove existing target directory: {path}"),
        zh: format!("删除已存在的目标目录失败：{path}"),
    }
}

pub fn remove_source_after_move_failed(path: &str) -> Msg {
    Msg {
        en: format!("Failed to remove source after copy: {path}"),
        zh: format!("复制后删除源目录失败：{path}"),
    }
}

pub fn read_dir_failed(path: &str) -> Msg {
    Msg {
        en: format!("Failed to read directory: {path}"),
        zh: format!("读取目录失败：{path}"),
    }
}

pub fn read_dir_entry_failed() -> Msg {
    msg("Failed to read directory entry", "读取目录条目失败")
}

pub fn copy_file_between_failed(src: &str, dst: &str) -> Msg {
    Msg {
        en: format!("Failed to copy file: {src} → {dst}"),
        zh: format!("复制文件失败：{src} → {dst}"),
    }
}

pub fn verify_read_target_failed() -> Msg {
    msg("Failed to read extracted target directory", "读取解压目标目录失败")
}

pub fn verify_empty_dir(dir: &str) -> Msg {
    Msg {
        en: format!("Extraction verification failed: directory {dir} is empty"),
        zh: format!("解压校验失败：目录 {dir} 为空"),
    }
}

pub fn verify_dir_missing(dir: &str) -> Msg {
    Msg {
        en: format!("Extraction verification failed: directory {dir} does not exist"),
        zh: format!("解压校验失败：目录 {dir} 不存在"),
    }
}
