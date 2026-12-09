use crate::env::{EnvAction, EnvOperation};
use crate::report::EventSink;
use crate::shell::inject;
use anyhow::Result;
use sdkm_util::consts::ENV_PATH;
use std::collections::HashMap;
use tracing::debug;
use windows_sys::Win32::UI::WindowsAndMessaging::HWND_BROADCAST;
use winreg::RegKey;
use winreg::RegValue;
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_EXPAND_SZ, REG_SZ};
use winreg::types::{FromRegValue, ToRegValue};

pub struct WindowsEnvOperation;

impl EnvOperation for WindowsEnvOperation {
    fn set_sdk_envs(&self, envs: &HashMap<String, String>) -> Result<Vec<EnvAction>> {
        let key = open_env_key(true)?;
        let mut actions = Vec::with_capacity(envs.len());
        for (env_key, env_val) in envs {
            set_env_string_preserving_kind(&key, env_key, env_val)?;
            debug!(key = %env_key, "registry env var written");
            actions.push(EnvAction::EnvSet {
                key: env_key.clone(),
                value: env_val.clone(),
            });
        }
        broadcast_env_change();
        Ok(actions)
    }

    fn add_sdk_path(&self, sdk_path: &str) -> Result<Vec<EnvAction>> {
        let key = open_env_key(true)?;
        let current: String = key.get_value(ENV_PATH).unwrap_or_default();

        // 检查是否已存在（大小写不敏感）
        if current.split(';').any(|p| p.eq_ignore_ascii_case(sdk_path)) {
            return Ok(vec![EnvAction::PathExists {
                path: sdk_path.to_string(),
            }]);
        }

        // 前置添加 sdkm 路径，确保优先级最高
        let new_value = format!("{};{}", sdk_path, current);
        set_env_string_preserving_kind(&key, ENV_PATH, &new_value)?;
        broadcast_env_change();
        debug!(path = %sdk_path, "registry PATH entry added");
        Ok(vec![EnvAction::PathAdded {
            path: sdk_path.to_string(),
        }])
    }

    fn get_path(&self) -> Result<String> {
        let key = open_env_key(false)?;
        let path: String = key.get_value(ENV_PATH)?;
        Ok(path)
    }

    fn remove_sdk_path(&self, target: &str) -> Result<Vec<EnvAction>> {
        let key = open_env_key(true)?;
        let current: String = key.get_value(ENV_PATH).unwrap_or_default();

        let new_value: String = current
            .split(';')
            .filter(|p| !p.eq_ignore_ascii_case(target))
            .collect::<Vec<&str>>()
            .join(";");

        // PATH 中不存在该条目则幂等返回（不重复写注册表、不发误导性 removed）
        if new_value == current {
            return Ok(Vec::new());
        }
        set_env_string_preserving_kind(&key, ENV_PATH, &new_value)?;
        broadcast_env_change();
        debug!(path = %target, "registry PATH entry removed");
        Ok(vec![EnvAction::PathRemoved {
            path: target.to_string(),
        }])
    }

    fn get_env_value(&self, key: &str) -> Result<Option<String>> {
        let hklm_key = open_env_key(false)?;
        match hklm_key.get_value(key) {
            Ok(v) => Ok(Some(v)),
            Err(_) => Ok(None), // 注册表中不存在该值
        }
    }

    fn unset_sdk_env(&self, key: &str) -> Result<Vec<EnvAction>> {
        let reg_key = open_env_key(true)?;
        // 值不存在时忽略错误（可能已被手动删除）
        let result = reg_key.delete_value(key);
        broadcast_env_change();
        match result {
            Ok(()) => Ok(vec![EnvAction::EnvRemoved { key: key.to_string() }]),
            Err(_) => Ok(vec![EnvAction::EnvMissing { key: key.to_string() }]),
        }
    }

    fn restore_sdk_envs(&self, old_envs: &HashMap<String, Option<String>>) -> Result<Vec<EnvAction>> {
        let reg_key = open_env_key(true)?;
        let mut actions = Vec::with_capacity(old_envs.len());
        for (env_key, old_val) in old_envs {
            if let Some(val) = old_val {
                // 有旧值，写回注册表
                set_env_string_preserving_kind(&reg_key, env_key, val)?;
                actions.push(EnvAction::EnvRestored {
                    key: env_key.clone(),
                    value: val.clone(),
                });
            } else {
                // 之前不存在，删除当前值
                actions.extend(self.unset_sdk_env(env_key)?);
            }
        }
        broadcast_env_change();
        Ok(actions)
    }

    /// PowerShell profile 的 hook 行移除（self uninstall 用；Windows 上 profile 归本实现管）
    fn remove_shell_hook(&self, sink: &dyn EventSink) -> Result<()> {
        inject::remove_shell_hook(sink)
    }
}

// HKLM 的系统 Environment：系统级环境变量，需管理员权限
const ENV_KEY: &str = "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment";

/// 写环境变量字符串，保留原值的 `REG_EXPAND_SZ` 类型（issue #56）。
///
/// `RegKey::set_value` 对 `String` 固定写 `REG_SZ`。系统 PATH 等值常用
/// `REG_EXPAND_SZ` 保存 `%SystemRoot%` 引用；一旦类型被覆盖，新进程会拿到
/// 未展开的字面量 PATH，系统命令随之失效。这里按原类型写回；值不存在或
/// 原类型不是 `REG_EXPAND_SZ` 时仍写 `REG_SZ`。
fn set_env_string_preserving_kind(key: &RegKey, name: &str, value: &str) -> std::io::Result<()> {
    let vtype = match key.get_raw_value(name) {
        Ok(raw) if raw.vtype == REG_EXPAND_SZ => REG_EXPAND_SZ,
        _ => REG_SZ,
    };
    let raw = RegValue {
        vtype,
        bytes: value.to_reg_value().bytes,
    };
    key.set_raw_value(name, &raw)
}

/// 机器级 PATH 的注册表健康状态（只读诊断，issue #56）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachinePathStatus {
    /// 注册表值类型名（`REG_SZ` / `REG_EXPAND_SZ` 等）
    pub kind: String,
    /// 原值类型是否支持展开环境变量引用
    pub expandable: bool,
    /// 值中仍以 `%VAR%` 形式存在、但不会被系统展开的引用（去重排序）
    pub unexpanded_refs: Vec<String>,
}

impl MachinePathStatus {
    /// `REG_SZ` 且含 `%VAR%`：系统命令会找不到，属于 issue #56 的破坏形态
    pub fn is_broken(&self) -> bool {
        !self.expandable && !self.unexpanded_refs.is_empty()
    }
}

/// 读取机器 PATH 的原始类型与未展开引用（只读，不修改注册表）
pub fn inspect_machine_path() -> Result<MachinePathStatus> {
    let key = open_env_key(false)?;
    let raw = key.get_raw_value(ENV_PATH)?;
    let value = String::from_reg_value(&raw).unwrap_or_default();
    Ok(MachinePathStatus {
        kind: format!("{:?}", raw.vtype),
        expandable: raw.vtype == REG_EXPAND_SZ,
        unexpanded_refs: unexpanded_refs(&value),
    })
}

/// 把被历史版本写成 `REG_SZ`、且仍含未展开 `%VAR%` 的机器 PATH 改回 `REG_EXPAND_SZ`。
///
/// 只改类型、不改内容；返回 `true` 表示本次执行了修复，`false` 表示无需修复。
pub fn repair_machine_path_type() -> Result<bool> {
    // 先只读判断，健康机器无需管理员权限也能直接返回
    let read_key = open_env_key(false)?;
    let raw = read_key.get_raw_value(ENV_PATH)?;
    if raw.vtype != REG_SZ {
        return Ok(false);
    }
    let value = String::from_reg_value(&raw).unwrap_or_default();
    if unexpanded_refs(&value).is_empty() {
        return Ok(false);
    }
    drop(read_key);

    let key = open_env_key(true)?;
    let repaired = repair_path_kind(&key)?;
    if repaired {
        broadcast_env_change();
    }
    Ok(repaired)
}

fn repair_path_kind(key: &RegKey) -> std::io::Result<bool> {
    let raw = key.get_raw_value(ENV_PATH)?;
    if raw.vtype != REG_SZ {
        return Ok(false);
    }
    let value = String::from_reg_value(&raw).unwrap_or_default();
    if unexpanded_refs(&value).is_empty() {
        return Ok(false);
    }
    let fixed = RegValue {
        vtype: REG_EXPAND_SZ,
        bytes: raw.bytes,
    };
    key.set_raw_value(ENV_PATH, &fixed)?;
    Ok(true)
}

/// 找出字符串中未展开的 `%VAR%` 引用。
///
/// 只保留当前进程环境里真实存在的变量名，避免把普通路径里的 `%` 误报成问题。
pub fn unexpanded_refs(value: &str) -> Vec<String> {
    let mut refs = Vec::new();
    let mut rest = value;
    while let Some(start) = rest.find('%') {
        let after_start = &rest[start + 1..];
        let Some(end) = after_start.find('%') else {
            break;
        };
        let name = &after_start[..end];
        let valid = !name.is_empty()
            && !name.chars().any(|c| matches!(c, '\\' | '/' | ';' | '%' | ' '))
            && std::env::var(name).is_ok();
        if valid {
            refs.push(format!("%{name}%"));
        }
        rest = &after_start[end + 1..];
    }
    refs.sort();
    refs.dedup();
    refs
}

fn open_env_key(write: bool) -> Result<RegKey> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = if write {
        hklm.open_subkey_with_flags(ENV_KEY, KEY_READ | KEY_WRITE)?
    } else {
        hklm.open_subkey(ENV_KEY)?
    };
    Ok(key)
}

/// 广播环境变量变更，让 Explorer 和其他程序感知
fn broadcast_env_change() {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE};

    let msg: Vec<u16> = OsStr::new("Environment\0").encode_wide().collect();

    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            msg.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            5000,
            ptr::null_mut(),
        );
    }
}
