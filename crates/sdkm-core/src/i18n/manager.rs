//! manager / config 读取 / 通用文案

use super::{Msg, msg};

pub fn unregistered_sdk_register(sdk: &str) -> Msg {
    Msg {
        en: format!(
            "Unregistered SDK `{sdk}`. Register it with: `sdkm config add-sdk {sdk}` \
             (add `--download-url <url>` for remote install, or omit for a local switch-only SDK)."
        ),
        zh: format!(
            "未注册的 SDK `{sdk}`。请先注册：`sdkm config add-sdk {sdk}`\
             （加 `--download-url <url>` 支持远程安装，省略则为仅本地切换的 SDK）。"
        ),
    }
}

pub fn unregistered_sdk_check(sdk: &str) -> Msg {
    Msg {
        en: format!("Unregistered SDK:`{sdk}` please check config!"),
        zh: format!("SDK `{sdk}` 未注册，请检查配置"),
    }
}

pub fn config_parse_failed() -> Msg {
    msg(
        "Failed to parse toml file,please check config.toml syntax!",
        "解析 TOML 文件失败，请检查 config.toml 语法！",
    )
}

pub fn config_read_failed() -> Msg {
    msg(
        "Failed to read sdkm config! please try again after executing `sdkm init` in sdkm home dir",
        "读取 sdkm 配置失败，请先在 sdkm 安装目录执行 `sdkm init` 后重试",
    )
}

pub fn symlink_original_missing(path: &str) -> Msg {
    Msg {
        en: format!("original path `{path}` does not exist"),
        zh: format!("原始路径 `{path}` 不存在"),
    }
}

pub fn install_cancelled() -> Msg {
    msg("install cancelled", "安装已取消")
}

pub fn source_label(label: &str) -> Msg {
    Msg {
        en: label.to_string(),
        zh: match label {
            "primary" => "主源".to_string(),
            "secondary" => "备源".to_string(),
            other => other.to_string(),
        },
    }
}
