//! 下载规划器：把“已解析版本”映射为可执行的下载计划。
//!
//! 版本发现负责回答“有哪些版本”，下载规划器负责回答“这个版本从哪里下载”。
//! 规划器只决定主源/备源的最终 URL，不执行网络请求。选择依据是运行时数据，
//! 而不是 SDK 名字：
//! - 版本源已产出资产直链（GitHub Releases、Flutter 归档等）→ 直链规划
//! - 配置/种子提供下载模板（镜像站、官方 CDN 等）→ 模板规划
//! - 两者皆无 → 本地 switch-only，明确报错

use super::download_url::build_download_url;
use crate::config::SdkConfig;
use crate::version::ResolvedVersion;
use anyhow::{Result, anyhow};
use sdkm_util::builtin::find_seed_by_dedicated;
use sdkm_util::sdk::SdkId;

/// 一次下载计划所需的全部上下文。
pub struct DownloadContext<'a> {
    pub sdk: &'a SdkId,
    pub sdk_config: &'a SdkConfig,
    pub resolved: &'a ResolvedVersion,
}

/// 下载计划：主源 + 可选备源（均已渲染为最终 URL）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadPlan {
    pub primary_url: String,
    pub fallback_url: Option<String>,
}

/// 下载规划器：只负责产出下载计划，不执行网络请求。
pub trait DownloadPlanner: Send + Sync {
    fn plan(&self, ctx: &DownloadContext<'_>) -> Result<DownloadPlan>;
}

/// 按运行时数据选择规划器；同一规划器可服务内置与自定义 SDK。
pub fn select_download_planner(sdk_config: &SdkConfig, resolved: &ResolvedVersion) -> Box<dyn DownloadPlanner> {
    if non_empty(resolved.download_url.as_deref()) {
        Box::new(DirectDownloadPlanner)
    } else if non_empty(sdk_config.download_url.as_deref()) {
        Box::new(TemplateDownloadPlanner)
    } else {
        Box::new(UnavailableDownloadPlanner)
    }
}

/// 版本发现已给出资产直链（如 GitHub Releases / Flutter 归档）。
struct DirectDownloadPlanner;

impl DownloadPlanner for DirectDownloadPlanner {
    fn plan(&self, ctx: &DownloadContext<'_>) -> Result<DownloadPlan> {
        let primary_url = ctx
            .resolved
            .download_url
            .clone()
            .filter(|url| !url.trim().is_empty())
            .ok_or_else(|| anyhow!("[Download] direct URL is missing for `{}`", ctx.sdk))?;
        Ok(DownloadPlan {
            primary_url,
            fallback_url: render_fallback(ctx),
        })
    }
}

/// 配置/种子提供 URL 模板（镜像站、官方 CDN 等）。
struct TemplateDownloadPlanner;

impl DownloadPlanner for TemplateDownloadPlanner {
    fn plan(&self, ctx: &DownloadContext<'_>) -> Result<DownloadPlan> {
        let template = ctx
            .sdk_config
            .download_url
            .as_deref()
            .filter(|url| !url.trim().is_empty())
            .ok_or_else(|| unavailable_error(ctx))?;
        Ok(DownloadPlan {
            primary_url: build_download_url(ctx.sdk, ctx.sdk_config, template, ctx.resolved)?,
            fallback_url: render_fallback(ctx),
        })
    }
}

/// 无版本直链、无下载模板：本地 switch-only。
struct UnavailableDownloadPlanner;

impl DownloadPlanner for UnavailableDownloadPlanner {
    fn plan(&self, ctx: &DownloadContext<'_>) -> Result<DownloadPlan> {
        Err(unavailable_error(ctx))
    }
}

fn render_fallback(ctx: &DownloadContext<'_>) -> Option<String> {
    let template = match ctx.sdk_config.download_fallback_url.as_deref() {
        // 显式配置优先；空串表示用户关闭备源，不再回退种子默认值。
        Some(raw) if raw.trim().is_empty() => return None,
        Some(raw) => raw.to_string(),
        None => ctx
            .sdk
            .dedicated()
            .and_then(find_seed_by_dedicated)
            .and_then(|seed| seed.download_fallback_url)
            .map(str::to_string)?,
    };
    // 与历史行为保持一致：备源模板渲染失败时保留原始模板，交给下载探测处理。
    Some(build_download_url(ctx.sdk, ctx.sdk_config, &template, ctx.resolved).unwrap_or(template))
}

fn unavailable_error(ctx: &DownloadContext<'_>) -> anyhow::Error {
    let sdk_name = ctx.sdk;
    let version = &ctx.resolved.full_version;
    anyhow!(
        "`{}` has no download_url configured and cannot be installed remotely. \
         This is a local switch-only SDK — place the version dir at `store/{}/{}` manually, \
         or set a download_url via `sdkm config set sdk.{}.download_url <url>`.",
        sdk_name,
        sdk_name,
        version,
        sdk_name
    )
}

fn non_empty(value: Option<&str>) -> bool {
    value.is_some_and(|value| !value.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn config(name: &str, download_url: Option<&str>, fallback: Option<&str>) -> SdkConfig {
        SdkConfig {
            name: name.to_string(),
            version_url: Some("https://example.com/versions.json".to_string()),
            version_fallback_url: None,
            download_url: download_url.map(str::to_string),
            download_fallback_url: fallback.map(str::to_string),
            current_version: None,
            bin_dir: None,
            extra_vars: HashMap::new(),
            extra_paths: Vec::new(),
            os_style: None,
            arch_style: None,
            add_to_path: None,
        }
    }

    fn resolved(version: &str, direct: Option<&str>) -> ResolvedVersion {
        ResolvedVersion {
            full_version: version.to_string(),
            feature_version: version.split('.').next().map(str::to_string),
            release_tag: None,
            download_url: direct.map(str::to_string),
            fuzzy_matched: false,
        }
    }

    fn plan(sdk: &SdkId, config: &SdkConfig, resolved: &ResolvedVersion) -> DownloadPlan {
        select_download_planner(config, resolved)
            .plan(&DownloadContext {
                sdk,
                sdk_config: config,
                resolved,
            })
            .unwrap()
    }

    #[test]
    fn direct_url_wins_over_template() {
        let sdk = SdkId::new("tool");
        let config = config("tool", Some("https://mirror.example/{version}.zip"), None);
        let resolved = resolved("1.2.3", Some("https://github.com/acme/tool/releases/download/v1.2.3/tool.zip"));
        let plan = plan(&sdk, &config, &resolved);
        assert_eq!(
            plan.primary_url,
            "https://github.com/acme/tool/releases/download/v1.2.3/tool.zip"
        );
        assert_eq!(plan.fallback_url, None);
    }

    #[test]
    fn template_engine_renders_primary_and_fallback() {
        let sdk = SdkId::new("tool");
        let config = config(
            "tool",
            Some("https://mirror.example/{version}.zip"),
            Some("https://upstream.example/{version}.zip"),
        );
        let resolved = resolved("1.2.3", None);
        let plan = plan(&sdk, &config, &resolved);
        assert_eq!(plan.primary_url, "https://mirror.example/1.2.3.zip");
        assert_eq!(plan.fallback_url.as_deref(), Some("https://upstream.example/1.2.3.zip"));
    }

    #[test]
    fn unavailable_engine_reports_switch_only() {
        let sdk = SdkId::new("local-only");
        let config = config("local-only", None, None);
        let resolved = resolved("1.2.3", None);
        let error = select_download_planner(&config, &resolved)
            .plan(&DownloadContext {
                sdk: &sdk,
                sdk_config: &config,
                resolved: &resolved,
            })
            .unwrap_err()
            .to_string();
        assert!(error.contains("local switch-only SDK"), "{error}");
        assert!(error.contains("store/local-only/1.2.3"), "{error}");
    }

    #[test]
    fn empty_configured_fallback_disables_seed_fallback() {
        let sdk = SdkId::new("maven");
        let config = config(
            "maven",
            Some("https://mirrors.huaweicloud.com/maven/maven-{version}.zip"),
            Some(""),
        );
        let resolved = resolved("3.9.9", None);
        let plan = plan(&sdk, &config, &resolved);
        assert_eq!(plan.fallback_url, None);
    }
}
