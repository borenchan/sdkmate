use crate::impls::clean::CleanHandler;
use crate::impls::config::ConfigHandler;
use crate::impls::current::CurrentHandler;
use crate::impls::doctor::DoctorHandler;
use crate::impls::env::EnvHandler;
use crate::impls::hook::HookHandler;
use crate::impls::import::ImportHandler;
use crate::impls::init::InitHandler;
use crate::impls::install::InstallHandler;
use crate::impls::list::ListHandler;
use crate::impls::self_cmd::SelfHandler;
use crate::impls::switch::SwitchHandler;
use crate::impls::uninstall::UninstallHandler;
use crate::impls::use_cmd::UseHandler;
use clap::builder::styling;
use clap::{ColorChoice, Parser, Subcommand};
use crossterm::style::Stylize;
use sdkm_util::consts::{ABOUT, BANNER, BugReportError};
use std::env;
use std::process::ExitCode;

mod impls;
mod macros;
mod runtime;
mod terminal;
mod terminal_sink;
mod tui;

use crate::terminal::suggest_bug_report;

#[derive(Debug, Parser)]
#[command(name = "sdkm", author,  version, about = ABOUT.cyan().to_string(), long_about = BANNER.cyan().to_string())]
#[command(propagate_version = true)] //subcommand extend parent's version
#[command(styles = cargo_style(), color = ColorChoice::Always)] // open color output
pub struct SdkMateCli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    #[command(name = "init", about = "Initialize sdkm for first-time use")]
    Init(InitHandler),

    #[command(name = "install", visible_alias = "i", about = "Install an SDK version from remote")]
    Install(InstallHandler),

    #[command(name = "uninstall", visible_aliases = ["rm", "un"], about = "Uninstall an SDK version from local store")]
    Uninstall(UninstallHandler),

    #[command(
        name = "import",
        visible_aliases = ["link", "ln"],
        about = "Import a local SDK version directory (link by default; --copy or --move)"
    )]
    Import(ImportHandler),

    #[command(name = "list", visible_aliases = ["ls", "l"], about = "List installed or remote SDK versions")]
    List(ListHandler),

    #[command(
        name = "switch",
        visible_alias = "s",
        about = "Switch an SDK to a specific version (global)"
    )]
    Switch(SwitchHandler),

    #[command(
        name = "use",
        about = "Pin an SDK version for this project (.sdkm.toml) or the current shell (--shell)"
    )]
    Use(UseHandler),

    #[command(
        name = "env",
        about = "Print env setup script for the current dir (used by shell hook)"
    )]
    Env(EnvHandler),

    #[command(
        name = "hook",
        about = "Print shell hook registration code (eval \"$(sdkm hook <shell>)\" for bash/zsh, or `sdkm hook fish | source` for fish)"
    )]
    Hook(HookHandler),

    #[command(name = "current", visible_alias = "c", about = "Show the active version of an SDK")]
    Current(CurrentHandler),

    #[command(name = "config", about = "View or edit sdkm configuration")]
    Config(ConfigHandler),

    #[command(name = "doctor", about = "Print diagnostic report (sdkm context for issue reports)")]
    Doctor(DoctorHandler),

    #[command(
        name = "clean",
        about = "Clean cache and temp data (.cache / .tmp); no flags = clean both"
    )]
    Clean(CleanHandler),

    #[command(name = "self", about = "Manage sdkm itself")]
    Self_(SelfHandler),
}

impl SdkMateCli {
    /// 运行 CLI 应用，返回退出码（SUCCESS=成功, FAILURE=失败）
    pub fn run(self) -> ExitCode {
        self.command.run()
    }
}

pub trait CommandHandler {
    /// 执行命令
    ///
    /// 例如打印表格或AscII字符到控制台
    fn run(&self) -> anyhow::Result<()>;
}

impl Commands {
    /// 子命令名（日志用；不含参数，避免泄露 token 等敏感值）
    fn command_name(&self) -> &'static str {
        match self {
            Commands::Init(_) => "init",
            Commands::Install(_) => "install",
            Commands::Import(_) => "import",
            Commands::Uninstall(_) => "uninstall",
            Commands::List(_) => "list",
            Commands::Switch(_) => "switch",
            Commands::Use(_) => "use",
            Commands::Env(_) => "env",
            Commands::Hook(_) => "hook",
            Commands::Current(_) => "current",
            Commands::Config(_) => "config",
            Commands::Doctor(_) => "doctor",
            Commands::Clean(_) => "clean",
            Commands::Self_(_) => "self",
        }
    }

    /// 执行子命令，返回退出码
    pub fn run(self) -> ExitCode {
        // 获取完整命令行输入（用于 bug report 信息）
        let command_line = full_command_line();
        // env/hook 是提示符热路径，self uninstall 会删 home——均跳过日志初始化
        let log_enabled = !matches!(self, Commands::Env(_) | Commands::Hook(_))
            && !matches!(&self, Commands::Self_(h) if h.is_uninstall());
        if log_enabled {
            let level = sdkm_core::config::load_log_level();
            if sdkm_util::logging::init(&level).is_ok() {
                tracing::info!(
                    version = env!("CARGO_PKG_VERSION"),
                    command = self.command_name(),
                    "sdkm started"
                );
            }
        }
        // panic 也留日志（意外崩溃可回溯；未初始化日志时退化为默认 stderr 输出）
        sdkm_util::logging::install_panic_hook();
        let res = match self {
            Commands::Init(handler) => handler.run(),
            Commands::Install(handler) => handler.run(),
            Commands::Import(handler) => handler.run(),
            Commands::List(handler) => handler.run(),
            Commands::Switch(handler) => handler.run(),
            Commands::Use(handler) => handler.run(),
            Commands::Env(handler) => handler.run(),
            Commands::Hook(handler) => handler.run(),
            Commands::Current(handler) => handler.run(),
            Commands::Config(handler) => handler.run(),
            Commands::Doctor(handler) => handler.run(),
            Commands::Clean(handler) => handler.run(),
            Commands::Uninstall(handler) => handler.run(),
            Commands::Self_(handler) => handler.run(),
        };
        match res {
            Ok(()) => ExitCode::SUCCESS,
            Err(cli_err) => {
                // 只记错误链，不记完整命令行（可能含 token 等敏感参数）
                tracing::error!(error = %format!("{cli_err:#}"), "command failed");
                error!("{}", cli_err);
                #[cfg(debug_assertions)]
                error!("debug log detail:\n {}", cli_err.backtrace());
                // 检测 BugReport 标记 → 提示 bug report
                if needs_bug_report(&cli_err) {
                    suggest_bug_report(&command_line, &cli_err.to_string());
                }
                ExitCode::FAILURE
            }
        }
    }
}

/// 检测 anyhow 错误中是否包含 BugReportError 标记
/// BugReportError 表示该错误不可由用户自行解决，建议提交 bug report
/// 通过 downcast_ref 类型检测，无需字符串匹配
fn needs_bug_report(err: &anyhow::Error) -> bool {
    err.downcast_ref::<BugReportError>().is_some()
}

/// 获取完整命令行输入，如 "switch java 21" 或 "install node 18 --no-switch"
/// 用 env::args 获取原始输入，去掉 args[0]（程序路径）只保留子命令和参数
fn full_command_line() -> String {
    let args: Vec<String> = env::args().collect();
    // args[0] 是程序路径（如 "sdkm.exe"），不需要包含在输出中
    args[1..].join(" ")
}

// 定义 cargo 风格的颜色方案
fn cargo_style() -> styling::Styles {
    styling::Styles::styled()
        .header(styling::AnsiColor::Green.on_default() | styling::Effects::BOLD)
        .usage(styling::AnsiColor::Green.on_default() | styling::Effects::BOLD)
        .literal(styling::AnsiColor::Cyan.on_default() | styling::Effects::BOLD)
        .placeholder(styling::AnsiColor::Cyan.on_default())
        .error(styling::AnsiColor::Red.on_default() | styling::Effects::BOLD)
        .valid(styling::AnsiColor::Cyan.on_default() | styling::Effects::BOLD)
        .invalid(styling::AnsiColor::Yellow.on_default() | styling::Effects::BOLD)
}
