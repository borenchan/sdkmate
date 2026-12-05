use crate::CommandHandler;
use crate::terminal::{ColumnColor, print_table};
use crate::terminal_sink::manager;
use crate::{divider, info, warning};
use clap::Parser;
use crossterm::style::Stylize;
use sdkm_core::current::VersionOrigin;
use sdkm_util::path::get_sdkm_home;
use std::path::Path;

#[derive(Debug, Parser)]
pub struct CurrentHandler {
    /// SDK name. Built-in: java, node, python, go, maven, ... (see docs); omit to show all active versions
    #[arg(
        value_name = "SDK",
        help = "SDK name. Built-in: java, node, python, go, maven, ... (see docs). Omit to show all active versions"
    )]
    sdk: Option<String>,
}

impl CommandHandler for CurrentHandler {
    fn run(&self) -> anyhow::Result<()> {
        let manager = manager()?;
        if let Some(sdk_name) = &self.sdk {
            let sdk = manager.match_valid_sdk(sdk_name)?;
            let effective = manager.effective_version(&sdk);
            match &effective {
                Some(ev) => println!(
                    "ℹ️  {} {} ({})",
                    sdk.to_string().bold(),
                    ev.version.as_str().green(),
                    styled_origin(&ev.origin)
                ),
                None => println!("ℹ️  {} {}", sdk.to_string().bold(), "N/A".green()),
            }
            let paths = manager.sdk_paths(&sdk, effective.as_ref().map(|ev| ev.version.as_str()))?;
            print_path_line("link:", Some(paths.link_dir.as_path()));
            print_path_line("version:", paths.version_dir.as_deref());
            return Ok(());
        }
        info!("sdkm home: {}", get_sdkm_home()?.display());
        let all = manager.effective_versions_all()?;
        for (name, err) in &all.skipped {
            warning!("skip unregistered SDK directory `{}`: {}", name, err);
        }
        let mut rows: Vec<Vec<String>> = Vec::new();
        for (sdk, ev) in &all.entries {
            // source 列富文本：三档渐进色自带样式，列色 None 原样输出
            let (current, source) = match ev {
                Some(ev) => (ev.version.clone(), styled_origin(&ev.origin)),
                None => ("N/A".to_string(), "N/A".to_string()),
            };
            rows.push(vec![sdk.to_string(), current, source]);
        }
        divider!();
        if rows.is_empty() {
            info!("no active sdks.");
        } else {
            print_table(
                &["sdk", "current", "source"],
                &rows,
                &[ColumnColor::Bold, ColumnColor::Green, ColumnColor::None],
                4,
            );
        }
        divider!();
        Ok(())
    }
}

fn print_path_line(label: &str, path: Option<&Path>) {
    let value = path.map(|p| p.display().to_string()).unwrap_or_else(|| "-".to_string());
    let label = format!("{label:<8}");
    println!("    {} {}", label.white().bold(), value.as_str().dark_grey());
}

/// 三档渐进富文本：session 品红斜体 > project 黄斜体（路径暗化）> global 暗灰斜体
fn styled_origin(origin: &VersionOrigin) -> String {
    match origin {
        VersionOrigin::Session => "session".magenta().italic().to_string(),
        VersionOrigin::Project(path) => format!(
            "{} {}",
            "project".yellow().italic(),
            format!("({})", path.display()).yellow().italic().dim()
        ),
        VersionOrigin::Global => "global".dark_grey().italic().to_string(),
    }
}
