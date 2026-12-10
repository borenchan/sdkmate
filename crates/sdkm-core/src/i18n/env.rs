//! 环境变量 / PATH 动作事件文案（EnvAction → CoreEvent）

use super::{Msg, msg};

pub fn env_set(key: &str, value: &str) -> Msg {
    Msg {
        en: format!("success set env key:`{key}` value:`{value}` !"),
        zh: format!("环境变量 {key} 已设置为 {value}"),
    }
}

pub fn env_restored(key: &str, value: &str) -> Msg {
    Msg {
        en: format!("restored env `{key}` to `{value}`"),
        zh: format!("已恢复环境变量 `{key}` 为 `{value}`"),
    }
}

pub fn env_missing(key: &str) -> Msg {
    Msg {
        en: format!("env `{key}` does not exist, skip unset"),
        zh: format!("环境变量 `{key}` 不存在，跳过删除"),
    }
}

pub fn env_removed(key: &str) -> Msg {
    Msg {
        en: format!("removed env `{key}`"),
        zh: format!("已删除环境变量 `{key}`"),
    }
}

pub fn path_exists(path: &str) -> Msg {
    Msg {
        en: format!("path exists. sdk_path: {path}"),
        zh: format!("PATH 中已存在该路径，无需重复添加：{path}"),
    }
}

pub fn path_added(path: &str) -> Msg {
    Msg {
        en: format!("success add `{path}` to path!"),
        zh: format!("已将 {path} 加入 PATH"),
    }
}

pub fn path_removed(path: &str) -> Msg {
    Msg {
        en: format!("removed `{path}` from PATH"),
        zh: format!("已从 PATH 移除 `{path}`"),
    }
}

pub fn env_file_removed(path: &str) -> Msg {
    Msg {
        en: format!("removed env file `{path}`"),
        zh: format!("已删除托管环境文件 `{path}`"),
    }
}

pub fn legacy_swept(path: &str, removed: usize) -> Msg {
    Msg {
        en: format!("removed {removed} legacy sdkm line(s) from `{path}`"),
        zh: format!("已从 `{path}` 清除 {removed} 行旧版 sdkm 配置"),
    }
}

pub fn env_file_no_persistence() -> Msg {
    msg(
        "current shell has no unix profile persistence",
        "当前 shell 没有 Unix profile 持久化机制",
    )
}
