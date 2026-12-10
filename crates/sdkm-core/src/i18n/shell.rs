//! shell hook 注入 / 移除文案

use super::{Msg, msg};

pub fn restart_shell_hint() -> Msg {
    msg(
        "Restart your shell for project-level hooks to take effect.",
        "重启 shell 后项目级 hook 才会生效。",
    )
}

pub fn hook_already_injected(shell: &str) -> Msg {
    Msg {
        en: format!("Shell hook already injected in your {shell} profile — nothing to do."),
        zh: format!("{shell} profile 中已注入 shell hook — 无需操作。"),
    }
}

pub fn hook_inject_failed(e: &str) -> Msg {
    Msg {
        en: format!("Failed to inject shell hook: {e}"),
        zh: format!("注入 shell hook 失败：{e}"),
    }
}

pub fn hook_optional_hint() -> Msg {
    msg(
        "Project-level auto switching is optional; `sdkm switch` still works globally.",
        "项目级自动切换是可选功能；`sdkm switch` 的全局切换不受影响。",
    )
}

pub fn hook_upgraded(path: &str) -> Msg {
    Msg {
        en: format!("Hook line upgraded from legacy form: {path}"),
        zh: format!("已升级旧格式 hook 行：{path}"),
    }
}

pub fn hook_injected(path: &str) -> Msg {
    Msg {
        en: format!("Hook injected: {path}"),
        zh: format!("已注入 hook：{path}"),
    }
}

pub fn env_sourced(path: &str) -> Msg {
    Msg {
        en: format!("Env file sourced in profile: {path}"),
        zh: format!("已在 profile 中 source 环境文件：{path}"),
    }
}

pub fn hook_removed(path: &str) -> Msg {
    Msg {
        en: format!("Hook removed from profile: {path}"),
        zh: format!("已从 profile 移除 hook：{path}"),
    }
}

pub fn hook_clean_failed(path: &str, e: &str) -> Msg {
    Msg {
        en: format!("failed to clean hook in `{path}`: {e}"),
        zh: format!("清理 `{path}` 中的 hook 失败：{e}"),
    }
}
