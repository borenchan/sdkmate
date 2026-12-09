// 版本数据缓存 + 网络获取(无 SDK 语义,纯传输层)

use crate::config::NetworkConfig;
use crate::probe::probe_parallel;
use crate::report::EventSink;
use anyhow::{Context, Result, bail};
use reqwest::Client;
use sdkm_util::consts::SDKM_CACHE_DIR;
use sdkm_util::path::get_sdkm_home;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use tracing::{debug, info, warn};

use super::truncate;

/// 版本源配置(主/备)
pub struct VersionSource {
    pub primary_url: String,
    pub secondary_url: Option<String>,
}

// ─── 通用缓存(缓存优先 + TTL 过期) ─────────────────────────────

/// 缓存路径:<sdkm_home>/.cache/api/<sdk_name>.json
fn cache_path(sdk_name: &str) -> Result<PathBuf> {
    let dir = get_sdkm_home()?.join(SDKM_CACHE_DIR).join("api");
    fs::create_dir_all(&dir)?;
    Ok(dir.join(format!("{}.json", sdk_name)))
}

fn save_to_cache(sdk_name: &str, body: &str) -> Result<()> {
    fs::write(cache_path(sdk_name)?, body)?;
    Ok(())
}

/// 仅当缓存新鲜(在 TTL 内)时加载。
/// 以文件修改时间作为隐式时间戳——无需解析额外元数据。
fn load_from_cache_if_fresh(sdk_name: &str, ttl_secs: u64) -> Option<String> {
    let path = cache_path(sdk_name).ok().filter(|p| p.exists())?;
    let mtime = fs::metadata(&path).ok()?.modified().ok()?;
    let age = mtime.elapsed().ok()?.as_secs();
    if age <= ttl_secs {
        fs::read_to_string(&path).ok()
    } else {
        None
    }
}

/// 不考虑时效直接加载缓存(网络失败时的降级兜底)。
fn load_from_cache_stale(sdk_name: &str) -> Option<String> {
    cache_path(sdk_name)
        .ok()
        .filter(|p| p.exists())
        .and_then(|p| fs::read_to_string(p).ok())
}

// ─── 通用网络请求:主备切换 + 重试 + 缓存兜底 ──────────────────

/// 最后一次兜底（无任何备援）时的尝试次数：1 次重试
const LAST_RESORT_ATTEMPTS: u32 = 2;

/// 单次请求等待响应头的上限（connect+TLS+响应头）。
/// connect_timeout 只管 TCP 建连，黑洞源可能在建连后长时间不发响应头；
/// 有候选/备源时不该为一个源等到 connect_timeout(默认 30s) 才切换。
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(8);
/// 并行竞速胜出后的响应体读取上限（版本列表可达数 MB）
const BODY_TIMEOUT: Duration = Duration::from_secs(30);

/// 缓存优先的版本数据获取,带 TTL 与 API 兜底。
///
/// 流程:查缓存 → 新鲜则立即返回 → 过期/缺失
///       → 主源候选链（有备援则每个只试 1 次，直接切）
///       → 备源候选链（多候选同样 1 次；单候选为最后兜底，允许 1 次重试）
///       → 写入缓存 → 返回。
///       主备均失败 → 返回过期缓存作为降级兜底 → bail。
#[allow(clippy::too_many_arguments)] // 传输层管线参数天然多（client/source/cache/label/ttl/network/sink），打包反而模糊
pub async fn fetch_version_data(
    client: &Client,
    source: &VersionSource,
    cache_key: &str,
    sdk_label: &str,
    headers: Option<HashMap<String, String>>,
    cache_ttl_secs: u64,
    network: &NetworkConfig,
    sink: &dyn EventSink,
) -> Result<String> {
    // 缓存优先:新鲜则立即返回,不发起网络请求
    if let Some(cached) = load_from_cache_if_fresh(cache_key, cache_ttl_secs) {
        debug!(cache_key, "version cache hit");
        return Ok(cached);
    }
    debug!(cache_key, "version cache miss");

    // 候选源链：GitHub 白名单域名（含 api.github.com）展开为「镜像前缀 + 高校镜像 + 直连」，
    // 多候选并行竞速，单个坏源不再吃掉整段重试时间
    let primary_candidates = network.download_candidates(&source.primary_url);
    let secondary_url = source.secondary_url.as_deref().filter(|s| !s.is_empty());
    let secondary_candidates = secondary_url.map(|s| network.download_candidates(s));

    // token 只注入 host 恰为 api.github.com 的请求（client 不再全局带 Authorization；
    // 镜像 URL 的 host 是代理域名，不会把 PAT 发给第三方）
    // 外层主备策略：主源有备援（多候选 / 配置了备源）时只给 1 次机会，失败立刻切；
    // 备源组内多候选同样 1 次；只有单候选的最后兜底才允许 1 次重试
    let primary_attempts = if primary_candidates.len() > 1 || secondary_candidates.is_some() {
        1
    } else {
        LAST_RESORT_ATTEMPTS
    };
    let primary_result = fetch_from_candidates(
        client,
        &primary_candidates,
        &source.primary_url,
        headers.clone(),
        sdk_label,
        "primary",
        sink,
        network,
        primary_attempts,
    )
    .await;

    if let Ok(body) = primary_result {
        if let Err(e) = save_to_cache(cache_key, &body) {
            warn!(cache_key, error = %e, "failed to write version cache");
        }
        return Ok(body);
    }

    // 主源失败原因打出（404 等确定性失败此前静默跳备源，用户看不到主源已失效）。
    // try_url_with_retry 的错误串自带 "[sdk] primary source ..." 前缀，这里剥掉避免重复
    let primary_err = primary_result.unwrap_err();
    let strip_prefix = |e: anyhow::Error, label: &str| -> String {
        e.to_string()
            .strip_prefix(&format!("[{}] ", label))
            .unwrap_or(&e.to_string())
            .to_string()
    };
    let primary_err_str = strip_prefix(primary_err, sdk_label);
    if let Some(secondary_candidates) = &secondary_candidates {
        sink.warning(format!(
            "[{}] primary source failed ({}), trying secondary source...",
            sdk_label,
            truncate(&primary_err_str, 160)
        ));
        let secondary_attempts = if secondary_candidates.len() > 1 {
            1
        } else {
            LAST_RESORT_ATTEMPTS
        };
        let secondary_result = fetch_from_candidates(
            client,
            secondary_candidates,
            secondary_url.unwrap_or_default(),
            headers,
            sdk_label,
            "secondary",
            sink,
            network,
            secondary_attempts,
        )
        .await;

        if let Ok(body) = secondary_result {
            if let Err(e) = save_to_cache(cache_key, &body) {
                warn!(cache_key, error = %e, "failed to write version cache");
            }
            return Ok(body);
        }
        sink.warning(format!(
            "[{}] secondary source also failed ({}), falling back to stale cache if any",
            sdk_label,
            truncate(&strip_prefix(secondary_result.unwrap_err(), sdk_label), 160)
        ));
    } else {
        // 无备源配置时把主源错误带上，避免只剩笼统的 no cache 提示
        return Err(anyhow::anyhow!("[{}] {}", sdk_label, primary_err_str));
    }

    // 主备均失败 → 返回过期缓存作为降级兜底
    if let Some(cached) = load_from_cache_stale(cache_key) {
        debug!(cache_key, "using stale version cache fallback");
        sink.warning(format!(
            "[{sdk_label}] both primary and secondary sources failed, using stale local cache (may be outdated)"
        ));
        return Ok(cached);
    }

    bail!(
        "[{}] all version sources failed with no local cache available. Check your network or configure a mirror URL",
        sdk_label
    );
}

/// GH API 请求附加 Authorization header（未配置 token 或非 GH API URL 则原样返回）
///
/// token 不再走 client 全局 header（镜像 URL 会把 token 发给第三方代理），
/// 由本函数按 **host** 判定精确注入：镜像前缀 URL 的 host 是代理域名，即使路径里
/// 带 `api.github.com` 也不会携带 token。
fn with_github_token_if_api(
    mut headers: Option<HashMap<String, String>>,
    url: &str,
    network: &NetworkConfig,
) -> Option<HashMap<String, String>> {
    let Some(token) = network.github_token.as_deref().filter(|t| !t.trim().is_empty()) else {
        return headers;
    };
    if !url::Url::parse(url).is_ok_and(|u| u.host_str() == Some("api.github.com")) {
        return headers;
    }
    headers
        .get_or_insert_with(HashMap::new)
        .insert("Authorization".to_string(), format!("Bearer {}", token));
    headers
}

/// 候选组拉取：多候选并行竞速取首个成功，单候选走带重试的顺序请求。
#[allow(clippy::too_many_arguments)] // 传输层管线参数天然多（client/候选/头/标签/sink/network/预算），打包反而模糊
async fn fetch_from_candidates(
    client: &Client,
    candidates: &[String],
    original_url: &str,
    headers: Option<HashMap<String, String>>,
    sdk_label: &str,
    source_label: &str,
    sink: &dyn EventSink,
    network: &NetworkConfig,
    single_attempts: u32,
) -> Result<String> {
    if candidates.len() <= 1 {
        return try_candidates(
            client,
            candidates,
            headers,
            sdk_label,
            source_label,
            sink,
            network,
            single_attempts,
        )
        .await;
    }

    let per_url_headers: Vec<Option<HashMap<String, String>>> = candidates
        .iter()
        .map(|url| with_github_token_if_api(headers.clone(), url, network))
        .collect();
    let per_url_headers = std::sync::Arc::new(per_url_headers);
    let client = client.clone();
    let results = probe_parallel(candidates, true, move |idx, url| {
        let client = client.clone();
        let headers = per_url_headers[idx].clone();
        async move { fetch_body_once(&client, &url, headers).await }
    })
    .await;

    // 镜像探测失败属正常淘汰，不向 UI 报事件（否则每个坏镜像都是一条噪音）；
    // 仅保留原始源（非镜像）的错误作为整组失败时的诊断信息
    let mut original_err = None;
    let mut last_err = None;
    for (idx, result) in results {
        match result {
            Ok(body) => {
                // 竞速胜者：多个镜像同时发起，这是「为什么选中它」的直接答案
                info!(url = %candidates[idx], "version data race winner");
                return Ok(body);
            }
            Err(e) => {
                if candidates[idx] == original_url {
                    original_err = Some(e);
                } else {
                    last_err = Some(e);
                }
            }
        }
    }
    Err(original_err
        .or(last_err)
        .unwrap_or_else(|| anyhow::anyhow!("[{}] {} source has no candidates configured", sdk_label, source_label)))
}

/// 单候选一次性请求（并行竞速用，不做重试）
async fn fetch_body_once(client: &Client, url: &str, headers: Option<HashMap<String, String>>) -> Result<String> {
    info!(url, "version data request");
    let mut req = client.get(url);
    if let Some(hdrs) = &headers {
        for (k, v) in hdrs {
            req = req.header(k.as_str(), v.as_str());
        }
    }
    let resp = tokio::time::timeout(RESPONSE_TIMEOUT, req.send())
        .await
        .map_err(|_| anyhow::anyhow!("no response within {}s", RESPONSE_TIMEOUT.as_secs()))??;
    let status = resp.status();
    if status == reqwest::StatusCode::FORBIDDEN || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err(anyhow::anyhow!("rate-limited (HTTP {status})"));
    }
    if !status.is_success() {
        return Err(anyhow::anyhow!("HTTP {status}"));
    }
    tokio::time::timeout(BODY_TIMEOUT, resp.text())
        .await
        .map_err(|_| anyhow::anyhow!("response body timeout after {}s", BODY_TIMEOUT.as_secs()))?
        .context("failed to read response body")
}

/// 按候选顺序逐个尝试；`attempts` 由调用方按「有无备援」决定：
/// 有备援传 1（下一个源就是重试），最后兜底才传 LAST_RESORT_ATTEMPTS
#[allow(clippy::too_many_arguments)] // 传输层管线参数天然多（client/候选/头/标签/sink/network/预算），打包反而模糊
async fn try_candidates(
    client: &Client,
    candidates: &[String],
    headers: Option<HashMap<String, String>>,
    sdk_label: &str,
    source_label: &str,
    sink: &dyn EventSink,
    network: &NetworkConfig,
    attempts: u32,
) -> Result<String> {
    let mut last_err: Option<anyhow::Error> = None;
    for (i, url) in candidates.iter().enumerate() {
        if i > 0 {
            sink.warning(format!(
                "[{}] {} source unreachable, trying next mirror...",
                sdk_label, source_label
            ));
        }
        let hdrs = with_github_token_if_api(headers.clone(), url, network);
        match try_url_with_retry(client, url, hdrs, sdk_label, source_label, sink, attempts).await {
            Ok(body) => return Ok(body),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err
        .unwrap_or_else(|| anyhow::anyhow!("[{}] {} source has no candidates configured", sdk_label, source_label)))
}

/// 对单个 URL 进行重试(5xx/网络错误重试,429/403 不重试直接返回错误)
async fn try_url_with_retry(
    client: &Client,
    url: &str,
    headers: Option<HashMap<String, String>>,
    sdk_label: &str,
    source_label: &str,
    sink: &dyn EventSink,
    attempts_budget: u32,
) -> Result<String> {
    for attempt in 0..attempts_budget {
        info!(url, attempt = attempt + 1, "version data request");
        let mut req = client.get(url);
        if let Some(hdrs) = &headers {
            for (k, v) in hdrs {
                req = req.header(k.as_str(), v.as_str());
            }
        }
        let resp = match tokio::time::timeout(RESPONSE_TIMEOUT, req.send()).await {
            Ok(resp) => resp,
            Err(_) => {
                // 响应头超时按网络错误处理：有备援时 attempts=1 直接返回让上层切源
                let msg = format!("no response within {}s", RESPONSE_TIMEOUT.as_secs());
                if attempt + 1 < attempts_budget {
                    let delay = Duration::from_secs((attempt + 1) as u64);
                    sink.warning(format!(
                        "[{}] {} source {}, retrying in {}s... (attempt {}/{})",
                        sdk_label,
                        source_label,
                        msg,
                        delay.as_secs(),
                        attempt + 1,
                        attempts_budget
                    ));
                    tokio::time::sleep(delay).await;
                    continue;
                }
                return Err(anyhow::anyhow!(
                    "[{}] {} source {} after {} attempts",
                    sdk_label,
                    source_label,
                    msg,
                    attempts_budget
                ));
            }
        };

        match resp {
            Ok(resp) if resp.status().is_success() => {
                return resp
                    .text()
                    .await
                    .context(format!("[{}] failed to read {} source response", sdk_label, source_label));
            }
            Ok(resp) => {
                let status = resp.status();
                let status_code = status.as_u16();

                // 速率限制 → 不重试,直接返回错误(让上层切备源或走缓存)
                if status_code == 403 || status_code == 429 {
                    return Err(anyhow::anyhow!(
                        "[{}] {} source rate-limited (HTTP {})",
                        sdk_label,
                        source_label,
                        status
                    ));
                }

                // 5xx 服务器错误 → 重试
                if status.is_server_error() {
                    if attempt + 1 < attempts_budget {
                        let delay = Duration::from_secs((attempt + 1) as u64);
                        sink.warning(format!(
                            "[{}] {} source server error (HTTP {}), retrying in {}s... (attempt {}/{})",
                            sdk_label,
                            source_label,
                            status,
                            delay.as_secs(),
                            attempt + 1,
                            attempts_budget
                        ));
                        tokio::time::sleep(delay).await;
                        continue;
                    }
                    return Err(anyhow::anyhow!(
                        "[{}] {} source server error (HTTP {}) after {} attempts",
                        sdk_label,
                        source_label,
                        status,
                        attempts_budget
                    ));
                }

                // 其他 HTTP 错误 → 不重试
                return Err(anyhow::anyhow!(
                    "[{}] {} source returned HTTP {}",
                    sdk_label,
                    source_label,
                    status
                ));
            }
            Err(e) => {
                // 网络错误 → 重试
                if attempt + 1 < attempts_budget {
                    let delay = Duration::from_secs((attempt + 1) as u64);
                    sink.warning(format!(
                        "[{}] {} source network error, retrying in {}s... (attempt {}/{}): {}",
                        sdk_label,
                        source_label,
                        delay.as_secs(),
                        attempt + 1,
                        attempts_budget,
                        truncate(&e.to_string(), 100)
                    ));
                    tokio::time::sleep(delay).await;
                    continue;
                }
                return Err(anyhow::anyhow!(
                    "[{}] {} source network error after {} attempts: {}",
                    sdk_label,
                    source_label,
                    attempts_budget,
                    truncate(&e.to_string(), 200)
                ));
            }
        }
    }

    bail!("[{}] {} source all retries exhausted", sdk_label, source_label);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_only_attached_to_official_api_host() {
        let network = NetworkConfig {
            github_token: Some("secret".to_string()),
            ..Default::default()
        };
        let direct = with_github_token_if_api(None, "https://api.github.com/repos/a/b/releases", &network)
            .expect("direct API request should carry headers");
        assert_eq!(direct.get("Authorization").map(String::as_str), Some("Bearer secret"));

        let mirrored =
            with_github_token_if_api(None, "https://gh-proxy.com/https://api.github.com/repos/a/b/releases", &network);
        assert!(mirrored.is_none(), "token must not be sent to mirror hosts");
    }
}
