//! init / clean 文案

use super::{Msg, msg};

pub fn already_initialized() -> Msg {
    msg(
        "sdkm is already initialized; ensuring directories exist.",
        "sdkm 已初始化，正在补齐缺失目录。",
    )
}

pub fn step_store() -> Msg {
    msg("Creating store directory", "创建存储目录")
}

pub fn step_path() -> Msg {
    msg("Adding sdkm to system PATH", "将 sdkm 加入系统 PATH")
}

pub fn step_config() -> Msg {
    msg("Preparing config file", "准备配置文件")
}

pub fn step_symlink() -> Msg {
    msg("Creating symlink directory", "创建符号链接目录")
}

pub fn step_hook() -> Msg {
    msg("Injecting shell hook", "注入 shell hook")
}

pub fn path_detail(root: &str) -> Msg {
    Msg {
        en: format!("{root} — sdkm CLI accessible from any terminal"),
        zh: format!("{root}（任意终端均可使用 sdkm 命令）"),
    }
}

pub fn symlink_detail(dir: &str) -> Msg {
    Msg {
        en: format!("{dir} — active SDK bin links for PATH resolution"),
        zh: format!("{dir}（存放各 SDK 当前版本的 bin 链接，供 PATH 使用）"),
    }
}

pub fn add_path_failed(e: &str) -> Msg {
    Msg {
        en: format!("Failed to add sdkm to system PATH: {e}"),
        zh: format!("将 sdkm 加入系统 PATH 失败：{e}"),
    }
}

pub fn env_source_inject_failed(e: &str) -> Msg {
    Msg {
        en: format!("Failed to inject env file source line: {e}"),
        zh: format!("注入环境文件 source 行失败：{e}"),
    }
}

pub fn symlink_dir_create_failed(dir: &str, e: &str) -> Msg {
    Msg {
        en: format!(
            "Failed to create symlink directory '{dir}': {e}\n  Tip: run `sdkm config set symlink_dir <writable_dir>` to use a custom location, then `sdkm init` again."
        ),
        zh: format!(
            "创建符号链接目录 '{dir}' 失败：{e}\n  提示：执行 `sdkm config set symlink_dir <可写目录>` 改用自定义位置，然后重新 `sdkm init`。"
        ),
    }
}

pub fn china_mirrors_enabled() -> Msg {
    msg(
        "China mainland timezone detected — GitHub mirrors enabled by default (gh-proxy.org + edgeone + cdn + gh-proxy.com + ghfast.top)",
        "检测到中国大陆时区，已默认启用 GitHub 镜像（gh-proxy.org + edgeone + cdn + gh-proxy.com + ghfast.top）",
    )
}

pub fn china_mirrors_hint() -> Msg {
    msg(
        "Mirrors are probed at download time; disable with: sdkm config set network.github_download_mirror \"\"",
        "镜像会在下载时探测选优；关闭请执行：sdkm config set network.github_download_mirror \"\"",
    )
}

pub fn dir_desc_store() -> Msg {
    msg("SDK versions storage", "SDK 版本存储目录")
}

pub fn dir_desc_config() -> Msg {
    msg("global config", "全局配置")
}

pub fn cleaning_dir(dir: &str) -> Msg {
    Msg {
        en: format!("cleaning `{dir}`..."),
        zh: format!("正在清理 `{dir}`..."),
    }
}

pub fn clean_read_failed(dir: &str) -> Msg {
    Msg {
        en: format!("Failed to read `{dir}`"),
        zh: format!("读取 `{dir}` 失败"),
    }
}

pub fn clean_remove_failed(path: &str, e: &str) -> Msg {
    Msg {
        en: format!("failed to remove `{path}`: {e} (skipped)"),
        zh: format!("删除 `{path}` 失败：{e}（已跳过）"),
    }
}
