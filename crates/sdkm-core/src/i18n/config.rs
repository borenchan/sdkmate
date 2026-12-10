//! config 写入 / 回滚 / 校验文案

use super::{Msg, msg};

pub fn write_rolling_back() -> Msg {
    msg("Failed to write config, rolling back...", "写入配置失败，正在回滚...")
}

pub fn write_rolling_back_lower() -> Msg {
    msg("failed to write config, rolling back...", "写入配置失败，正在回滚...")
}

pub fn rollback_failed_corrupt() -> Msg {
    msg(
        "Config rollback failed! Your config file may be corrupted.",
        "配置回滚失败！配置文件可能已损坏。",
    )
}

pub fn rollback_failed() -> Msg {
    msg("Config rollback failed!", "配置回滚失败！")
}

pub fn manual_recovery_hint() -> Msg {
    msg(
        "Manual recovery may be needed. Re-run `sdkm init --force` to reset.",
        "可能需要手动恢复。重新执行 `sdkm init --force` 可重置配置。",
    )
}

pub fn env_file_migrate_failed(e: &str) -> Msg {
    Msg {
        en: format!("Failed to migrate env file content: {e}"),
        zh: format!("迁移环境文件内容失败：{e}"),
    }
}

pub fn env_file_rebuild_hint() -> Msg {
    msg(
        "Re-run `sdkm init` and switch SDKs again to rebuild it.",
        "重新执行 `sdkm init` 并再次切换 SDK 可重建该文件。",
    )
}

pub fn env_source_redirect_failed(e: &str) -> Msg {
    Msg {
        en: format!("Failed to update env file source line in profile: {e}"),
        zh: format!("更新 profile 中环境文件 source 行失败：{e}"),
    }
}

pub fn env_file_is_dir(path: &str) -> Msg {
    Msg {
        en: format!("`env_file` must be a file path, but `{path}` is a directory"),
        zh: format!("`env_file` 必须是文件路径，但 `{path}` 是目录"),
    }
}

pub fn key_not_deletable(key: &str) -> Msg {
    Msg {
        en: format!(
            "Cannot delete config key '{key}'. It is a required field or belongs to a built-in SDK.\nUse `sdkm config set {key} <value>` to modify it instead."
        ),
        zh: format!(
            "无法删除配置键 '{key}'：它是必填字段或属于内置 SDK。\n请改用 `sdkm config set {key} <value>` 修改。"
        ),
    }
}

pub fn sdk_not_found(name: &str) -> Msg {
    Msg {
        en: format!("SDK '{name}' not found in config"),
        zh: format!("配置中不存在 SDK '{name}'"),
    }
}

pub fn sdk_not_found_dot(name: &str) -> Msg {
    Msg {
        en: format!("SDK '{name}' not found in config."),
        zh: format!("配置中不存在 SDK '{name}'。"),
    }
}

pub fn invalid_bin_dir(bin: &str, name: &str) -> Msg {
    Msg {
        en: format!("Invalid bin_dir '{bin}' for SDK '{name}'"),
        zh: format!("SDK '{name}' 的 bin_dir '{bin}' 无效"),
    }
}

pub fn sdk_already_exists(name: &str) -> Msg {
    Msg {
        en: format!(
            "SDK '{name}' already exists in config. Use `sdkm config set sdk.{name}.xxx <value>` to modify it."
        ),
        zh: format!("SDK '{name}' 已存在于配置中。请用 `sdkm config set sdk.{name}.xxx <value>` 修改。"),
    }
}

pub fn builtin_sdk_not_removable(name: &str) -> Msg {
    Msg {
        en: format!("Cannot remove built-in SDK '{name}'. Use `sdkm config set` to modify its fields."),
        zh: format!("内置 SDK '{name}' 不可移除。请用 `sdkm config set` 修改其字段。"),
    }
}

pub fn custom_sdk_no_defaults(name: &str) -> Msg {
    Msg {
        en: format!(
            "SDK '{name}' is a custom SDK with no built-in defaults. Use `sdkm config set` / `sdkm config delete` to adjust it."
        ),
        zh: format!("SDK '{name}' 是自定义 SDK，没有内置默认值。请用 `sdkm config set` / `sdkm config delete` 调整。"),
    }
}

pub fn sdk_no_seed(name: &str) -> Msg {
    Msg {
        en: format!("SDK '{name}' has no built-in seed"),
        zh: format!("SDK '{name}' 没有内置种子默认值"),
    }
}

pub fn current_version_not_resettable() -> Msg {
    msg("`current_version` cannot be reset", "`current_version` 不可重置")
}

pub fn current_version_not_resettable_full(name: &str) -> Msg {
    Msg {
        en: format!("`sdk.{name}.current_version` is runtime state maintained by `sdkm switch` and cannot be reset."),
        zh: format!("`sdk.{name}.current_version` 是由 `sdkm switch` 维护的运行状态，不可重置。"),
    }
}

pub fn not_network_setting(key: &str) -> Msg {
    Msg {
        en: format!("`{key}` is not a network setting"),
        zh: format!("`{key}` 不是网络设置项"),
    }
}

pub fn bin_dir_invalid_value() -> Msg {
    msg(
        "bin_dir must be a relative sub-path inside the SDK directory (e.g. `bin` or `Contents/Home/bin`), or empty for binaries in SDK root",
        "bin_dir 必须是 SDK 目录内的相对子路径（如 `bin` 或 `Contents/Home/bin`），留空表示二进制位于 SDK 根目录",
    )
}

pub fn snapshot_read_failed() -> Msg {
    msg("Failed to read current config for snapshot", "读取当前配置以创建快照失败")
}

pub fn snapshot_restore_failed() -> Msg {
    msg("Failed to restore config from raw backup", "从原始备份恢复配置失败")
}

pub fn config_serialize_failed() -> Msg {
    msg("Failed to serialize config to TOML", "序列化配置为 TOML 失败")
}

pub fn config_tmp_write_failed() -> Msg {
    msg("Failed to write temporary config file", "写入临时配置文件失败")
}

pub fn config_rename_failed() -> Msg {
    msg(
        "Failed to rename temporary config to final path",
        "临时配置文件重命名为正式路径失败",
    )
}

pub fn config_no_parent() -> Msg {
    msg("config file has no parent directory", "配置文件没有父目录")
}

pub fn project_serialize_failed() -> Msg {
    msg("Failed to serialize project config to TOML", "序列化项目配置为 TOML 失败")
}

pub fn project_tmp_write_failed() -> Msg {
    msg("Failed to write temporary project config", "写入临时项目配置失败")
}

pub fn project_rename_failed() -> Msg {
    msg(
        "Failed to rename temporary project config to final path",
        "临时项目配置重命名为正式路径失败",
    )
}

pub fn current_dir_failed() -> Msg {
    msg("cannot get current directory", "无法获取当前目录")
}
