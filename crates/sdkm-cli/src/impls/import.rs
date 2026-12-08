// `sdkm import`（别名 link / ln，纯别名、语法完全一致）：把本地已有的 SDK 版本目录
// 纳入管理（链接/复制/移动三种方式）。SDK 位是纯名字，版本走独立 [VERSION] 参数
// （2026-12-09 用户裁定：不做 mise/vfox 式 `sdk@version` 写法，保持自有语法）
//
// 默认 Link（零拷贝，mise/vfox 哲学）；--copy 复制进 sdkm 统一托管（源保留）；
// --move 破坏性需确认（-y 跳过）。确认交互归 CLI（core 零 stdin）。

use crate::CommandHandler;
use crate::runtime::runtime;
use crate::terminal::prompt_confirm;
use crate::terminal_sink::manager;
use anyhow::bail;
use clap::Parser;
use sdkm_core::import::ImportMode;
use std::path::{Path, PathBuf};

#[derive(Debug, Parser)]
#[command(override_usage = "sdkm import [OPTIONS] <SDK> [VERSION] <PATH>")]
pub struct ImportHandler {
    /// SDK name (must be registered; custom SDKs: `sdkm config add-sdk <name>` first)
    #[arg(
        value_name = "SDK",
        help = "SDK name (register custom SDKs with `sdkm config add-sdk` first)"
    )]
    sdk: String,

    /// Version name and/or source path: `<SDK> <PATH>` or `<SDK> <VERSION> <PATH>`.
    /// A single value is the path (version defaults to the directory name); with two
    /// values the last one is the path. clap forbids an optional positional before a
    /// required one, so the pair is captured here and disambiguated by value count.
    #[arg(
        value_names = ["VERSION", "PATH"],
        num_args = 1..=2,
        help = "Version name (optional, defaults to the directory name) followed by the local version directory (the version root, e.g. a JDK home)"
    )]
    version_and_path: Vec<String>,

    /// Move the directory into the store (source is removed; destructive)
    #[arg(
        long = "move",
        conflicts_with = "copy",
        help = "Move into store: source directory is removed (destructive)"
    )]
    move_: bool,

    /// Copy the directory into sdkm management (source is kept)
    #[arg(long, help = "Copy into sdkm management (source is kept)")]
    copy: bool,

    /// Skip interactive confirmation (only affects --move)
    #[arg(short = 'y', long, help = "Skip interactive confirmation (only affects --move)")]
    yes: bool,
}

impl CommandHandler for ImportHandler {
    fn run(&self) -> anyhow::Result<()> {
        let manager = manager()?;
        // 位置参数消歧：1 个值 = PATH（版本缺省目录名）；2 个值 = VERSION + PATH
        let (positional_version, path) = match self.version_and_path.as_slice() {
            [path] => (None, PathBuf::from(path)),
            [version, path] => (Some(version.as_str()), PathBuf::from(path)),
            _ => bail!("expected <PATH> or <VERSION> <PATH> after the SDK name"),
        };
        if self.sdk.contains('@') {
            bail!(
                "`{}`: SDK name must not contain '@'; pass the version as the separate VERSION argument (`sdkm import <SDK> [VERSION] <PATH>`)",
                self.sdk
            );
        }
        let sdk = manager.match_valid_sdk(&self.sdk)?;
        let mode = if self.move_ {
            ImportMode::Move
        } else if self.copy {
            ImportMode::Copy
        } else {
            ImportMode::Link
        };
        let version = resolve_import_version(&path, positional_version)?;
        if mode == ImportMode::Move && !self.yes {
            let confirmed = prompt_confirm(&format!(
                "Move `{}` into the sdkm store as `{}` `{}`? The source directory will be REMOVED. Continue?",
                path.display(),
                sdk,
                version
            ))?;
            if !confirmed {
                bail!("Import cancelled by user");
            }
        }
        runtime().block_on(manager.import_local_version_async(&sdk, &path, &version, mode))
    }
}

/// 版本名缺省取目录名（VERSION 参数优先）
fn resolve_import_version(path: &Path, explicit: Option<&str>) -> anyhow::Result<String> {
    match explicit {
        Some(v) => Ok(v.to_string()),
        None => path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|n| !n.is_empty())
            .ok_or_else(|| {
                anyhow::anyhow!("cannot derive version name from `{}`; pass VERSION explicitly", path.display())
            }),
    }
}
