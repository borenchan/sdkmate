//! 下载器 / 版本源网络管线文案（downloader + version/cache）

use super::{Msg, msg};

// ── downloader ──

pub fn download_start_failed(url: &str) -> Msg {
    Msg {
        en: format!("Failed to start download from {url}"),
        zh: format!("从 {url} 启动下载失败"),
    }
}

pub fn no_response_first(secs: u64, url: &str) -> Msg {
    Msg {
        en: format!("No response within {secs}s from {url}"),
        zh: format!("{url} 在 {secs} 秒内无响应"),
    }
}

pub fn download_http_failed(status: &str, url: &str) -> Msg {
    Msg {
        en: format!("Download failed: HTTP {status} from {url}"),
        zh: format!("下载失败：{url} 返回 HTTP {status}"),
    }
}

pub fn download_dest_no_parent() -> Msg {
    msg("Download destination has no parent directory", "下载目标路径没有父目录")
}

pub fn download_dest_create_failed() -> Msg {
    msg("Failed to create download destination directory", "创建下载目标目录失败")
}

pub fn resuming(size: &str) -> Msg {
    Msg {
        en: format!("Resuming download: {size} already downloaded"),
        zh: format!("断点续传：已下载 {size}"),
    }
}

pub fn resume_unsupported() -> Msg {
    msg(
        "Server doesn't support resume, restarting download",
        "服务器不支持断点续传，重新下载",
    )
}

pub fn open_partial_failed() -> Msg {
    msg("Failed to open partial file for resume", "打开续传的半截文件失败")
}

pub fn create_download_file_failed() -> Msg {
    msg("Failed to create download file", "创建下载文件失败")
}

pub fn read_stream_failed() -> Msg {
    msg("Error reading download stream", "读取下载流失败")
}

pub fn download_stalled(secs: u64, url: &str) -> Msg {
    Msg {
        en: format!("Download stalled: no data for {secs}s from {url}"),
        zh: format!("下载卡死：{url} 已 {secs} 秒无数据"),
    }
}

pub fn write_chunk_failed() -> Msg {
    msg("Error writing download chunk to file", "写入下载数据块失败")
}

pub fn download_too_slow(size: &str, secs: u64, url: &str) -> Msg {
    Msg {
        en: format!("Download too slow: {size} in {secs}s from {url}"),
        zh: format!("下载速度过慢：{url} 在 {secs} 秒内仅传输 {size}"),
    }
}

pub fn flush_failed() -> Msg {
    msg("Error flushing download file", "刷写下载文件失败")
}

pub fn source_progress(host: &str) -> Msg {
    Msg {
        en: format!("Source: {host}"),
        zh: format!("下载源：{host}"),
    }
}

pub fn downloaded_from(host: &str) -> Msg {
    Msg {
        en: format!("Downloaded from {host}"),
        zh: format!("已从 {host} 下载"),
    }
}

pub fn source_failed_switch(host: &str, e: &str, next: Option<&str>) -> Msg {
    let (en_hint, zh_hint) = match next {
        Some(n) => (format!("; switching to {n}"), format!("；切换到 {n}")),
        None => (String::new(), String::new()),
    };
    Msg {
        en: format!("Source {host} failed: {e}{en_hint}"),
        zh: format!("下载源 {host} 失败：{e}{zh_hint}"),
    }
}

pub fn all_sources_failed(count: usize, hosts: &str) -> Msg {
    Msg {
        en: format!("All {count} download sources failed: {hosts}"),
        zh: format!("全部 {count} 个下载源均失败：{hosts}"),
    }
}

pub fn retry_progress(attempt: u32, host: &str) -> Msg {
    Msg {
        en: format!("Retry #{attempt} from {host}..."),
        zh: format!("正在从 {host} 重试第 {attempt} 次..."),
    }
}

pub fn attempt_failed_retry(attempt: u32, e: &str) -> Msg {
    Msg {
        en: format!("Download attempt #{attempt} failed: {e}. Retrying (will resume)..."),
        zh: format!("第 {attempt} 次下载尝试失败：{e}。正在重试（将断点续传）..."),
    }
}

pub fn invalid_proxy(url: &str) -> Msg {
    Msg {
        en: format!("Invalid proxy URL: {url}"),
        zh: format!("无效的代理 URL：{url}"),
    }
}

pub fn build_client_failed() -> Msg {
    msg("Failed to build reqwest client", "构建 HTTP 客户端失败")
}

// ── version/cache（版本源管线；sdk 标签与 HTTP 状态原样保留）──

pub fn primary_failed_try_secondary(sdk: &str, e: &str) -> Msg {
    Msg {
        en: format!("[{sdk}] primary source failed ({e}), trying secondary source..."),
        zh: format!("[{sdk}] 主源失败（{e}），尝试备源..."),
    }
}

pub fn secondary_failed_stale(sdk: &str, e: &str) -> Msg {
    Msg {
        en: format!("[{sdk}] secondary source also failed ({e}), falling back to stale cache if any"),
        zh: format!("[{sdk}] 备源也失败（{e}），尝试回退到本地过期缓存"),
    }
}

pub fn using_stale_cache(sdk: &str) -> Msg {
    Msg {
        en: format!("[{sdk}] both primary and secondary sources failed, using stale local cache (may be outdated)"),
        zh: format!("[{sdk}] 主备源均失败，使用本地过期缓存（可能不是最新）"),
    }
}

pub fn all_version_sources_failed(sdk: &str) -> Msg {
    Msg {
        en: format!(
            "[{sdk}] all version sources failed with no local cache available. Check your network or configure a mirror URL"
        ),
        zh: format!("[{sdk}] 全部版本源失败且无本地缓存。请检查网络或配置镜像 URL"),
    }
}

pub fn no_candidates(sdk: &str, source: &str) -> Msg {
    Msg {
        en: format!("[{sdk}] {source} source has no candidates configured"),
        zh: format!("[{sdk}] {source}没有可用的候选地址"),
    }
}

pub fn source_unreachable_next(sdk: &str, source: &str) -> Msg {
    Msg {
        en: format!("[{sdk}] {source} source unreachable, trying next mirror..."),
        zh: format!("[{sdk}] {source}不可达，尝试下一个镜像..."),
    }
}

pub fn source_retrying(sdk: &str, source: &str, reason: &str, delay: u64, attempt: u32, budget: u32) -> Msg {
    Msg {
        en: format!("[{sdk}] {source} source {reason}, retrying in {delay}s... (attempt {attempt}/{budget})"),
        zh: format!("[{sdk}] {source}{reason}，{delay} 秒后重试...（第 {attempt}/{budget} 次）"),
    }
}

pub fn source_failed_after(sdk: &str, source: &str, reason: &str, budget: u32) -> Msg {
    Msg {
        en: format!("[{sdk}] {source} source {reason} after {budget} attempts"),
        zh: format!("[{sdk}] {source}{reason}（已尝试 {budget} 次）"),
    }
}

pub fn source_server_error_retrying(
    sdk: &str,
    source: &str,
    status: &str,
    delay: u64,
    attempt: u32,
    budget: u32,
) -> Msg {
    Msg {
        en: format!(
            "[{sdk}] {source} source server error (HTTP {status}), retrying in {delay}s... (attempt {attempt}/{budget})"
        ),
        zh: format!("[{sdk}] {source}服务器错误（HTTP {status}），{delay} 秒后重试...（第 {attempt}/{budget} 次）"),
    }
}

pub fn source_server_error_after(sdk: &str, source: &str, status: &str, budget: u32) -> Msg {
    Msg {
        en: format!("[{sdk}] {source} source server error (HTTP {status}) after {budget} attempts"),
        zh: format!("[{sdk}] {source}服务器错误（HTTP {status}，已尝试 {budget} 次）"),
    }
}

pub fn source_rate_limited(sdk: &str, source: &str, status: &str) -> Msg {
    Msg {
        en: format!("[{sdk}] {source} source rate-limited (HTTP {status})"),
        zh: format!("[{sdk}] {source}被限流（HTTP {status}）"),
    }
}

pub fn source_http_error(sdk: &str, source: &str, status: &str) -> Msg {
    Msg {
        en: format!("[{sdk}] {source} source returned HTTP {status}"),
        zh: format!("[{sdk}] {source}返回 HTTP {status}"),
    }
}

pub fn source_network_error_retrying(sdk: &str, source: &str, delay: u64, attempt: u32, budget: u32, e: &str) -> Msg {
    Msg {
        en: format!("[{sdk}] {source} source network error, retrying in {delay}s... (attempt {attempt}/{budget}): {e}"),
        zh: format!("[{sdk}] {source}网络错误，{delay} 秒后重试...（第 {attempt}/{budget} 次）：{e}"),
    }
}

pub fn source_network_error_after(sdk: &str, source: &str, budget: u32, e: &str) -> Msg {
    Msg {
        en: format!("[{sdk}] {source} source network error after {budget} attempts: {e}"),
        zh: format!("[{sdk}] {source}网络错误（已尝试 {budget} 次）：{e}"),
    }
}

pub fn read_source_response_failed(sdk: &str, source: &str) -> Msg {
    Msg {
        en: format!("[{sdk}] failed to read {source} source response"),
        zh: format!("[{sdk}] 读取{source}响应失败"),
    }
}

pub fn no_response_secs(secs: u64) -> Msg {
    Msg {
        en: format!("no response within {secs}s"),
        zh: format!("{secs} 秒内无响应"),
    }
}

pub fn rate_limited_short(status: &str) -> Msg {
    Msg {
        en: format!("rate-limited (HTTP {status})"),
        zh: format!("被限流（HTTP {status}）"),
    }
}

pub fn body_timeout(secs: u64) -> Msg {
    Msg {
        en: format!("response body timeout after {secs}s"),
        zh: format!("响应体读取超时（{secs} 秒）"),
    }
}

pub fn read_body_failed() -> Msg {
    msg("failed to read response body", "读取响应体失败")
}

pub fn retries_exhausted(sdk: &str, source: &str) -> Msg {
    Msg {
        en: format!("[{sdk}] {source} source all retries exhausted"),
        zh: format!("[{sdk}] {source}重试次数已用尽"),
    }
}

pub fn sdk_tagged(sdk: &str, body: &str) -> Msg {
    Msg {
        en: format!("[{sdk}] {body}"),
        zh: format!("[{sdk}] {body}"),
    }
}
