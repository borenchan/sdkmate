//! SDK 身份类型。
//!
//! 这里只存储“是哪个 SDK”，不携带内置/自定义分类状态。
//! 分类按需向种子表查询：内置判定用 `builtin::is_builtin_sdk(name)`，
//! 专属代码路径由 `builtin::SdkSeed::dedicated` 声明并经 [`SdkId::dedicated`] 派生。

use crate::builtin::{DedicatedSdk, find_seed};
use std::fmt::{self, Display, Formatter};
use std::str::FromStr;

/// SDK 唯一标识（config.toml 中的 `name`）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SdkId(String);

impl SdkId {
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// 该 SDK 是否需要手写专属代码路径；用户自定义 SDK 一律为 `None`。
    pub fn dedicated(&self) -> Option<DedicatedSdk> {
        find_seed(self.as_str()).and_then(|seed| seed.dedicated)
    }
}

impl FromStr for SdkId {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self::new(s))
    }
}

impl Display for SdkId {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl AsRef<str> for SdkId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl From<&str> for SdkId {
    fn from(name: &str) -> Self {
        Self::new(name)
    }
}

impl From<String> for SdkId {
    fn from(name: String) -> Self {
        Self::new(name)
    }
}
