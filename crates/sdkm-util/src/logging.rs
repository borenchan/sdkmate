//! 结构化日志：文件订阅器 + 级别解析 + 尺寸轮转
//!
//! 只由前端（CLI/GUI）初始化；core 仅发 tracing 事件。日志默认写
//! `<sdkm_home>/logs/sdkm.log`：单文件 2 MiB、保留 1 个备份（总占用约 4 MiB），
//! 超限滚动替换，不无限膨胀。默认不向 stdout/stderr 输出。

use anyhow::{Context, Result};
use chrono::Local;
use std::env;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::fmt::format::{FmtSpan, Writer};
use tracing_subscriber::fmt::time::FormatTime;
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields, FormattedFields, MakeWriter};
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::reload;
use tracing_subscriber::util::SubscriberInitExt as _;

use crate::path::get_sdkm_home;

const LOG_DIR_NAME: &str = "logs";
const LOG_FILE_NAME: &str = "sdkm.log";
const LOG_BACKUP_NAME: &str = "sdkm.log.1";
/// 单文件上限（备份同样受此限制，总占用约 4 MiB）
const LOG_MAX_BYTES: u64 = 2 * 1024 * 1024;
/// 日志级别覆盖变量（优先于 config.toml [log] level）
const LOG_ENV: &str = "SDKM_LOG";

/// 规范日志级别名（config 校验 / GUI 下拉共用同一份白名单）
pub const LOG_LEVELS: [&str; 6] = ["off", "error", "warn", "info", "debug", "trace"];

/// 日志时间戳：本地时区 + 3 位毫秒（默认 RFC3339 是 UTC + 6 位微秒，不便肉眼定位）
struct LocalMillis;

impl FormatTime for LocalMillis {
    fn format_time(&self, w: &mut Writer<'_>) -> fmt::Result {
        write!(w, "{}", Local::now().format("%Y-%m-%d %H:%M:%S%.3f"))
    }
}

/// 自定义事件格式：`时间 级别 span上下文: target: 文件:行号: 字段`
///
/// 结构与 stock Full 格式一致，差别在文件路径：工作区相对路径（`crates\...`）
/// 原样保留，绝对路径（cargo registry 的三方库源码）只取文件名——registry
/// 前缀动辄上百字符，会把每行日志刷得没法看（业界惯例同 zap short caller）。
struct SdkmFormat;

impl<S, N> FormatEvent<S, N> for SdkmFormat
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(&self, ctx: &FmtContext<'_, S, N>, mut writer: Writer<'_>, event: &Event<'_>) -> fmt::Result {
        let meta = event.metadata();

        LocalMillis.format_time(&mut writer)?;
        writer.write_char(' ')?;
        // 级别固定 5 字符宽对齐（与 stock 格式一致）
        let level = match *meta.level() {
            Level::ERROR => "ERROR",
            Level::WARN => " WARN",
            Level::INFO => " INFO",
            Level::DEBUG => "DEBUG",
            Level::TRACE => "TRACE",
        };
        writer.write_str(level)?;
        writer.write_char(' ')?;

        // span 上下文：从根到叶 `name{fields}: `（错误链排障时按 span 参数过滤）
        if let Some(scope) = ctx.event_scope() {
            let mut seen = false;
            for span in scope.from_root() {
                write!(writer, "{}", span.metadata().name())?;
                let ext = span.extensions();
                if let Some(fields) = ext.get::<FormattedFields<N>>()
                    && !fields.is_empty()
                {
                    write!(writer, "{{{fields}}}")?;
                }
                writer.write_char(':')?;
                seen = true;
            }
            if seen {
                writer.write_char(' ')?;
            }
        }

        write!(writer, "{}: ", meta.target())?;
        let line = meta.line();
        if let Some(file) = meta.file() {
            write!(writer, "{}{}", file_field(file), if line.is_some() { ":" } else { ": " })?;
        }
        if let Some(line) = line {
            write!(writer, "{line}: ")?;
        }

        ctx.format_fields(writer.by_ref(), event)?;
        writeln!(writer)
    }
}

/// 文件路径统一为 `crates::sdkm-core::src::list.rs` 风格：`\` `/` 都换成 `::`，
/// 三方库的 registry 绝对路径只取文件名（zap short caller 惯例）。
fn shorten_file(file: &str) -> &str {
    if Path::new(file).is_absolute() {
        file.rsplit(['\\', '/']).next().unwrap_or(file)
    } else {
        file
    }
}

/// 路径分隔符 `::` 化（缩短后仍可能含 `\`）
fn file_field(file: &str) -> String {
    shorten_file(file).replace(['\\', '/'], "::")
}

/// 日志目录：`<sdkm_home>/logs`
pub fn log_dir() -> Result<PathBuf> {
    Ok(get_sdkm_home()?.join(LOG_DIR_NAME))
}

/// 日志文件：`<sdkm_home>/logs/sdkm.log`
pub fn log_file_path() -> Result<PathBuf> {
    Ok(log_dir()?.join(LOG_FILE_NAME))
}

/// 解析日志级别：环境变量优先，其次 config；非法值回退 info。
pub fn resolve_level(env_level: Option<&str>, config_level: &str) -> LevelFilter {
    let raw = env_level
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| config_level.trim());
    parse_level(raw).unwrap_or(LevelFilter::INFO)
}

/// 初始化文件日志订阅器。失败由调用端吞掉——日志不能阻断命令。
///
/// 级别装在 reload 层里（`set_level` 运行中可热切换）；重复初始化（同进程
/// 第二次调用）视为已初始化，不报错。
pub fn init(config_level: &str) -> Result<()> {
    let level = resolve_level(env::var(LOG_ENV).ok().as_deref(), config_level);
    // OFF：不建目录、不做任何 IO、不装订阅器（便携 home 不留日志痕迹）；
    // 运行中从 off 切其他级别需重启生效（set_level 会报订阅器未初始化）
    if level == LevelFilter::OFF {
        return Ok(());
    }

    let dir = log_dir()?;
    fs::create_dir_all(&dir).with_context(|| format!("cannot create log dir {}", dir.display()))?;
    let state = Arc::new(Mutex::new(LogState::new(dir)));
    // 启动时先处理历史超大文件，避免先追加再轮转
    lock_state(&state).rotate_if_oversized();

    let writer = LogMakeWriter { state };
    // reload 过滤层：级别可运行中热替换（modify 内部会重建 callsite 兴趣缓存）
    let (filter, handle) = reload::Layer::new(level);
    // span 生命周期只记 CLOSE（带耗时）：NEW 行无信息量，纯噪音
    let fmt_layer = tracing_subscriber::fmt::layer()
        .with_writer(writer)
        .with_ansi(false)
        .with_span_events(FmtSpan::CLOSE)
        .event_format(SdkmFormat);
    // 句柄类型含全部分层结构，用闭包擦除存进静态；set_level 后续按需调用
    let _ = SET_LEVEL_FN.set(Box::new(move |parsed: LevelFilter| {
        handle.modify(|f| *f = parsed).map_err(|e| anyhow::anyhow!("{e}"))
    }));
    // 订阅器已存在时 try_init 返回 Err（重复初始化），此处忽略
    let _ = tracing_subscriber::registry().with(filter).with(fmt_layer).try_init();
    Ok(())
}

/// 热切换日志级别（GUI 设置页下拉选中即调）。订阅器未初始化时返回 Err。
pub fn set_level(level: &str) -> Result<()> {
    let parsed = parse_level(level).with_context(|| format!("invalid log level: {level}"))?;
    let apply = SET_LEVEL_FN.get().context("log subscriber not initialized")?;
    apply(parsed)
}

/// init 时存入的级别热切换句柄（闭包擦除 reload Handle 的分层类型）
static SET_LEVEL_FN: OnceLock<Box<dyn Fn(LevelFilter) -> Result<()> + Send + Sync>> = OnceLock::new();

/// 安装 panic hook：panic 时先写日志（位置 + 消息 + backtrace），再交给默认 hook。
///
/// 进程级一次性安装；subscriber 未初始化时事件被丢弃，行为与默认 hook 一致。
/// backtrace 仅在 panic 时抓取（平时零开销；release 剥符号后可能只剩地址）。
pub fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
            .unwrap_or("<non-string panic payload>");
        let location = info.location().map(ToString::to_string).unwrap_or_default();
        let backtrace = std::backtrace::Backtrace::force_capture();
        tracing::error!(
            location = %location,
            panic = %message,
            backtrace = %backtrace,
            "panicked"
        );
        default_hook(info);
    }));
}

/// 归一化级别名：trim + 大小写不敏感，warning → warn；非法值返回 None
pub fn normalize_level(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "off" => Some("off"),
        "error" => Some("error"),
        "warn" | "warning" => Some("warn"),
        "info" => Some("info"),
        "debug" => Some("debug"),
        "trace" => Some("trace"),
        _ => None,
    }
}

fn parse_level(raw: &str) -> Option<LevelFilter> {
    match normalize_level(raw)? {
        "off" => Some(LevelFilter::OFF),
        "error" => Some(LevelFilter::ERROR),
        "warn" => Some(LevelFilter::WARN),
        "info" => Some(LevelFilter::INFO),
        "debug" => Some(LevelFilter::DEBUG),
        "trace" => Some(LevelFilter::TRACE),
        _ => None,
    }
}

/// 一次日志事件的缓冲写入器：fmt 先写满 Vec，Drop 时统一落盘。
///
/// 不长期持有文件句柄：自卸载删 home 时不会因日志文件被占用而失败。
struct EventBuffer {
    state: Arc<Mutex<LogState>>,
    buf: Vec<u8>,
}

impl Write for EventBuffer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.buf.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for EventBuffer {
    fn drop(&mut self) {
        if self.buf.is_empty() {
            return;
        }
        lock_state(&self.state).append(&self.buf);
    }
}

struct LogMakeWriter {
    state: Arc<Mutex<LogState>>,
}

impl<'a> MakeWriter<'a> for LogMakeWriter {
    type Writer = EventBuffer;

    fn make_writer(&'a self) -> Self::Writer {
        EventBuffer {
            state: Arc::clone(&self.state),
            buf: Vec::with_capacity(256),
        }
    }
}

struct LogState {
    dir: PathBuf,
    /// 当前 `sdkm.log` 字节数
    len: u64,
    max_bytes: u64,
}

impl LogState {
    fn new(dir: PathBuf) -> Self {
        let mut state = Self {
            dir,
            len: 0,
            max_bytes: LOG_MAX_BYTES,
        };
        state.len = file_len(&state.file_path());
        state
    }

    fn file_path(&self) -> PathBuf {
        self.dir.join(LOG_FILE_NAME)
    }

    fn backup_path(&self) -> PathBuf {
        self.dir.join(LOG_BACKUP_NAME)
    }

    /// 启动时文件已超限则先滚动一次
    fn rotate_if_oversized(&mut self) {
        if self.len > self.max_bytes {
            self.rotate();
        }
    }

    fn rotate(&mut self) {
        // 旧的 .1 直接覆盖，备份最多 1 份
        let _ = fs::remove_file(self.backup_path());
        let _ = fs::rename(self.file_path(), self.backup_path());
        self.len = file_len(&self.file_path());
    }

    fn append(&mut self, buf: &[u8]) {
        // 超限先滚动；len == 0 时不轮转（单条超过上限也允许写入一次）
        if self.len > 0 && self.len.saturating_add(buf.len() as u64) > self.max_bytes {
            self.rotate();
        }
        let Ok(mut file) = OpenOptions::new().create(true).append(true).open(self.file_path()) else {
            // 目录被删/无权限时静默丢弃，不重建 home
            return;
        };
        if file.write_all(buf).is_ok() {
            self.len = self.len.saturating_add(buf.len() as u64);
        }
    }
}

fn lock_state(state: &Mutex<LogState>) -> MutexGuard<'_, LogState> {
    // 日志写入不应因锁中毒而中断
    state.lock().unwrap_or_else(|e| e.into_inner())
}

fn file_len(path: &Path) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let dir = env::temp_dir().join(format!("sdkm_log_{}_{}_{}", process::id(), tag, nanos));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn state_with_max(dir: &Path, max: u64) -> Arc<Mutex<LogState>> {
        Arc::new(Mutex::new(LogState {
            dir: dir.to_path_buf(),
            len: 0,
            max_bytes: max,
        }))
    }

    #[test]
    fn resolve_level_priority_and_fallback() {
        assert_eq!(resolve_level(Some("debug"), "error"), LevelFilter::DEBUG);
        assert_eq!(resolve_level(Some("  OFF "), "debug"), LevelFilter::OFF);
        assert_eq!(resolve_level(Some(""), "warn"), LevelFilter::WARN);
        assert_eq!(resolve_level(None, "trace"), LevelFilter::TRACE);
        assert_eq!(resolve_level(None, "warning"), LevelFilter::WARN);
        assert_eq!(resolve_level(Some("nonsense"), "error"), LevelFilter::INFO);
        assert_eq!(resolve_level(None, "nonsense"), LevelFilter::INFO);
    }

    #[test]
    fn event_buffer_appends_to_file() {
        let dir = temp_dir("append");
        let state = state_with_max(&dir, 1024);
        {
            let mut writer = EventBuffer {
                state: Arc::clone(&state),
                buf: Vec::new(),
            };
            writer.write_all(b"hello\n").unwrap();
        }
        assert_eq!(fs::read_to_string(dir.join(LOG_FILE_NAME)).unwrap(), "hello\n");
        assert_eq!(lock_state(&state).len, 6);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rotates_when_over_limit() {
        let dir = temp_dir("rotate");
        let state = state_with_max(&dir, 8);
        {
            let mut writer = EventBuffer {
                state: Arc::clone(&state),
                buf: Vec::new(),
            };
            writer.write_all(b"123456").unwrap();
        }
        // 再来一条会超限 → 旧内容滚到 .1
        {
            let mut writer = EventBuffer {
                state: Arc::clone(&state),
                buf: Vec::new(),
            };
            writer.write_all(b"abcdef").unwrap();
        }
        assert_eq!(fs::read_to_string(dir.join(LOG_BACKUP_NAME)).unwrap(), "123456");
        assert_eq!(fs::read_to_string(dir.join(LOG_FILE_NAME)).unwrap(), "abcdef");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rotates_oversized_file_on_startup() {
        let dir = temp_dir("startup_rotate");
        fs::write(dir.join(LOG_FILE_NAME), b"oversized-content").unwrap();
        let state = state_with_max(&dir, 8);
        let mut guard = lock_state(&state);
        guard.len = file_len(&guard.file_path());
        guard.rotate_if_oversized();
        drop(guard);
        assert!(!dir.join(LOG_FILE_NAME).exists());
        assert_eq!(fs::read_to_string(dir.join(LOG_BACKUP_NAME)).unwrap(), "oversized-content");
        let _ = fs::remove_dir_all(&dir);
    }
}
