//! 候选源并行探测的公共机制。
//!
//! 下载器用它并行测 Range 首块速度，版本查询用它并行竞速 API 响应；
//! 具体探测动作由调用方传入，这里只负责并发调度与“首个成功即取消其余”的收尾。

use std::future::Future;

use tokio::task::JoinSet;

/// URL 展示用主机名（解析失败时回退原串），日志/进度里避免打印完整长 URL。
pub fn url_host(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| url.to_string())
}

/// 并行执行全部候选，按完成顺序返回 `(候选下标, 结果)`。
///
/// - `stop_on_first_ok = false`：等全部完成，调用方可自行排序（下载测速）。
/// - `stop_on_first_ok = true`：首个 `Ok` 返回后立即 break，`JoinSet` 析构会取消
///   其余任务（版本 API 竞速）。
pub async fn probe_parallel<V, E, F, Fut>(
    candidates: &[String],
    stop_on_first_ok: bool,
    probe: F,
) -> Vec<(usize, Result<V, E>)>
where
    V: Send + 'static,
    E: Send + 'static,
    F: Fn(usize, String) -> Fut + Clone + Send + 'static,
    Fut: Future<Output = Result<V, E>> + Send + 'static,
{
    let mut set = JoinSet::new();
    for (idx, url) in candidates.iter().enumerate() {
        let probe = probe.clone();
        let url = url.clone();
        set.spawn(async move { (idx, probe(idx, url).await) });
    }

    let mut results = Vec::with_capacity(candidates.len());
    while let Some(joined) = set.join_next().await {
        let Ok((idx, result)) = joined else {
            continue;
        };
        let succeeded = result.is_ok();
        results.push((idx, result));
        if stop_on_first_ok && succeeded {
            break;
        }
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn urls(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("https://mirror{i}.example/")).collect()
    }

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap()
    }

    #[test]
    fn stop_on_first_ok_cancels_slow_candidates() {
        runtime().block_on(async {
            let candidates = urls(3);
            let started = std::time::Instant::now();
            let results = probe_parallel(&candidates, true, |idx, _url| async move {
                // idx=2 故意拖 2s：若未取消其余任务，总耗时会超过 1s 断言
                let delay = if idx == 2 {
                    Duration::from_secs(2)
                } else {
                    Duration::from_millis(10 * (idx as u64 + 1))
                };
                tokio::time::sleep(delay).await;
                Ok::<usize, ()>(idx)
            })
            .await;
            assert_eq!(results.first().map(|(idx, _)| *idx), Some(0));
            assert!(started.elapsed() < Duration::from_secs(1));
        });
    }

    #[test]
    fn collect_all_keeps_completion_order() {
        runtime().block_on(async {
            let candidates = urls(3);
            let results = probe_parallel(&candidates, false, |idx, _url| async move {
                tokio::time::sleep(Duration::from_millis(10 * (3 - idx) as u64)).await;
                Ok::<usize, ()>(idx)
            })
            .await;
            let order: Vec<usize> = results.into_iter().map(|(idx, _)| idx).collect();
            assert_eq!(order, vec![2, 1, 0]);
        });
    }
}
