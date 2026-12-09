// ──────────────────────────────────────────────────────
// sdkmate 配置系统——结构体、序列化、磁盘读写、配置操作 API
// ──────────────────────────────────────────────────────

#[cfg(unix)]
use crate::env::migrate_env_file;
use crate::report::EventSink;
#[cfg(unix)]
use crate::shell::inject::inject_env_source;
use anyhow::{Context, Result, bail};
use sdkm_util::builtin::{SdkSeed, all_seeds, find_seed, is_builtin_sdk};
use sdkm_util::config_helper::{
    ArchStyle, OsStyle, PLACEHOLDER_SDKM_HOME_DIR, PLACEHOLDER_SDKS_INSTALL_DIR, TemplateRenderer,
};
use sdkm_util::consts::CONFIG_FILE_NAME;
use sdkm_util::path::{
    expand_tilde, get_default_env_file_path, get_default_symlink_dir, get_installed_sdks_dir, get_sdkm_config_path,
    get_sdkm_home,
};
use sdkm_util::region::is_china_mainland_timezone;
use sdkm_util::sdk::SdkId;
use sdkm_util::shell::{Shell, detect_shell};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{debug, warn};

// ── 子模块声明 + 重新导出（pub use 同时满足内部使用和外部访问） ──
pub mod keys;
pub mod snapshot;
pub mod validation;

pub use keys::{ConfigKey, ResetTarget, SdkField, known_keys, parse_config_key, parse_reset_target};
pub use snapshot::{ConfigSnapshot, rollback_config, rollback_config_from_raw, take_config_snapshot};
pub use validation::{
    KeyMeta, ValidatedValue, ValueType, field_type, key_meta, mask_by_type, mask_token, validate_by_type,
};

/// SDK 源地址批量更新（URL 四项：None 或空串 = 清空该字段；bin/extras：None = 不改，
/// Some = 整体替换，空串/空键过滤后落库）
#[derive(Debug, Clone, Default)]
pub struct SdkSourceUpdate {
    pub name: String,
    pub version_url: Option<String>,
    pub version_fallback_url: Option<String>,
    pub download_url: Option<String>,
    pub download_fallback_url: Option<String>,
    /// 二进制子目录（空串归一为 None = 根目录）
    pub bin_dir: Option<String>,
    /// 环境变量表（如 JAVA_HOME={sdk_dir}），整表替换
    pub extra_vars: Option<HashMap<String, String>>,
    /// 额外 PATH 条目（相对 symlink 目录），整表替换
    pub extra_paths: Option<Vec<String>>,
}

/// 中国大陆 init 与 `config reset network` 时启用的 GitHub 镜像前缀。
/// 包下载与 API 版本查询都并行探测选最快，失败自动切换；用户可用 config set 覆盖或清空关闭。
pub const DEFAULT_CN_GITHUB_MIRRORS: &str = "https://gh-proxy.org/, https://edgeone.gh-proxy.com/, https://cdn.gh-proxy.org/, https://gh-proxy.com/, https://ghfast.top/";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)] //ignore unknown fields
pub struct SdkmConfig {
    //sdkm symlink dir：None = 跟随 home（<home>/links），Some = 用户自定义路径
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symlink_dir: Option<String>,
    //托管环境变量文件（仅 Unix）：None = 跟随 home（<home>/sdkm_env.sh|fish），Some = 用户自定义路径
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env_file: Option<String>,
    //日志级别：off/error/warn/info/debug/trace（SDKM_LOG 环境变量优先；文件路径固定随 home）
    #[serde(default = "default_log_level")]
    pub log_level: String,
    //network
    #[serde(default)]
    pub network: NetworkConfig,
    //multi sdk config
    #[serde(default, rename = "sdk")]
    pub sdks: Vec<SdkConfig>,
}

/// 默认日志级别
fn default_log_level() -> String {
    "info".to_string()
}

/// 只读取顶层 `log_level` 键（忽略其余配置），供前端在完整配置解析前初始化日志。
///
/// 文件缺失/语法错误时返回默认值，不阻断启动；完整配置错误仍由业务路径上报。
pub fn load_log_level() -> String {
    #[derive(Deserialize, Default)]
    struct LevelOnly {
        #[serde(default = "default_log_level")]
        log_level: String,
    }

    let Ok(path) = get_sdkm_config_path() else {
        return default_log_level();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return default_log_level();
    };
    toml::from_str::<LevelOnly>(&raw)
        .map(|c| c.log_level)
        .unwrap_or_else(|_| default_log_level())
}

/// [network] network settings
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct NetworkConfig {
    /// Proxy URL, e.g. "http://127.0.0.1:7890"
    #[serde(default)]
    pub proxy: Option<String>,

    /// Verify SSL, default true
    #[serde(default)]
    pub ssl_verify: bool,

    /// Connect timeout in seconds, default 30
    #[serde(default)]
    pub connect_timeout: u32,

    /// Cache TTL in seconds for version API responses, default 3600 (1 hour)
    /// Smaller values = fresher data but more network calls;
    /// Larger values = faster response but potentially stale data.
    #[serde(default = "default_cache_ttl_secs")]
    pub cache_ttl_secs: u32,

    /// GitHub personal access token (optional).
    /// Increases GitHub API rate limit from 60/hr to 5000/hr.
    /// Create at: https://github.com/settings/tokens (no special permissions needed)
    #[serde(default)]
    pub github_token: Option<String>,

    /// GitHub 下载镜像前缀（可选，支持逗号/空白分隔多个前缀，如
    /// "https://gh-proxy.org/, https://gh-proxy.com/"）。
    /// 域名在白名单内（github.com 下载/raw 及 api.github.com 版本查询）的请求拼此前缀加速；
    /// 空 = 关闭。多前缀只是候选顺序，实际由下载器探测最快者，失败自动切换。
    #[serde(default)]
    pub github_download_mirror: Option<String>,
}

/// 可被镜像重写的 GitHub 域名（api.github.com 也纳入：国内直连不稳定，
/// 公共代理可作兜底；token 只注入官方域名，不会随镜像请求外发）
const GITHUB_MIRROR_WHITELIST: &[&str] = &[
    "github.com",
    "api.github.com",
    "raw.githubusercontent.com",
    "objects.githubusercontent.com",
    "codeload.github.com",
    "gist.githubusercontent.com",
];

/// 高校 github-release 镜像：只同步「白名单仓库 + 最新 release」。
/// 实测覆盖：USTC 有 astral-sh（Python/uv），TUNA/BFSU 有 denoland 等；
/// 不覆盖 adoptium（Temurin 走下面的清华 Adoptium 专属镜像）。
const UNIVERSITY_GH_RELEASE_MIRRORS: &[&str] = &[
    "https://mirrors.ustc.edu.cn/github-release/",
    "https://mirrors.tuna.tsinghua.edu.cn/github-release/",
    "https://mirrors.bfsu.edu.cn/github-release/",
];

/// 清华 Adoptium 镜像（Temurin 专用）：路径 `{feature}/jdk/{arch}/{os}/{asset}`，
/// 只保留每个 feature 的最新 patch，旧版本 404 由探测自然跳过。
const TUNA_ADOPTIUM_BASE: &str = "https://mirrors.tuna.tsinghua.edu.cn/Adoptium/";

impl NetworkConfig {
    /// 解析镜像前缀列表（逗号/空白分隔，过滤空项与非法 URL）
    pub fn github_mirrors(&self) -> Vec<String> {
        let Some(raw) = self.github_download_mirror.as_deref() else {
            return Vec::new();
        };
        raw.split([',', ' ', '\t', '\r', '\n'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .filter(|s| url::Url::parse(s).is_ok())
            .map(|s| s.to_string())
            .collect()
    }

    /// 是否配置了代理（有代理时直连 GitHub 走代理，通常优于再绕第三方镜像）
    fn has_proxy(&self) -> bool {
        self.proxy.as_deref().is_some_and(|p| !p.trim().is_empty())
    }

    /// 是否配置了 GitHub token（仅注入官方 API 域名）
    fn has_github_token(&self) -> bool {
        self.github_token.as_deref().is_some_and(|t| !t.trim().is_empty())
    }

    /// 为单个原始 URL 生成候选下载地址（按尝试优先级）。
    ///
    /// - 非 GitHub 白名单域名：只有原 URL 一个候选
    /// - GitHub API 且配置了 token：仅直连（官方配额充足，无需探测镜像）
    /// - 配置了代理：直连优先，镜像作兜底（代理已能直达 GitHub，不必绕镜像）
    /// - 未配代理：镜像按配置顺序在前，直连兜底（镜像全挂时 GitHub 偶尔仍可直连）
    ///
    /// 去重保序；调用方负责探测/切换/续传。
    pub fn download_candidates(&self, url: &str) -> Vec<String> {
        let mut out = Vec::new();
        let Ok(parsed) = url::Url::parse(url) else {
            out.push(url.to_string());
            return out;
        };
        let mirrorable = parsed.host_str().is_some_and(|h| GITHUB_MIRROR_WHITELIST.contains(&h));
        let mirrors = self.github_mirrors();
        // API + token：只走官方直连；token 配额 5000/hr，镜像匿名配额反而不可靠
        if parsed.host_str() == Some("api.github.com") && self.has_github_token() {
            out.push(url.to_string());
            return out;
        }
        if !mirrorable || (mirrors.is_empty() && !self.has_proxy()) {
            out.push(url.to_string());
            return out;
        }

        let mut push = |u: String| {
            if !u.is_empty() && !out.contains(&u) {
                out.push(u);
            }
        };
        let use_university = !mirrors.is_empty();
        let prefix_mirrors = mirrors.into_iter().map(|m| {
            // 尾斜杠归一化："https://gh-proxy.com" 等价带 "/"
            let sep = if m.ends_with('/') { "" } else { "/" };
            format!("{}{}{}", m, sep, url)
        });
        let university = if use_university {
            university_release_candidates(&parsed)
        } else {
            Vec::new()
        };
        // Temurin 的 GitHub 资产可映射到清华 Adoptium 镜像（白名单外，独立规则）
        let adoptium = tuna_adoptium_candidate(&parsed);

        if self.has_proxy() {
            push(url.to_string());
            for m in prefix_mirrors {
                push(m);
            }
            if let Some(m) = adoptium {
                push(m);
            }
            for m in university {
                push(m);
            }
        } else {
            for m in prefix_mirrors {
                push(m);
            }
            if let Some(m) = adoptium {
                push(m);
            }
            for m in university {
                push(m);
            }
            push(url.to_string());
        }
        out
    }
}

/// GitHub Release 资产 URL → 高校 github-release 镜像候选。
/// 仅处理 `github.com/{owner}/{repo}/releases/download/{tag}/{asset}` 形态；
/// 这些镜像只保留最新 release，旧版本会 404，由探测/切换逻辑自然跳过。
fn university_release_candidates(parsed: &url::Url) -> Vec<String> {
    if parsed.host_str() != Some("github.com") {
        return Vec::new();
    }
    let path = parsed.path();
    let Some(rest) = path.strip_prefix('/') else {
        return Vec::new();
    };
    // owner/repo/releases/download/tag/asset...（tag 与资产名保留原始百分号编码）
    let parts: Vec<&str> = rest.splitn(6, '/').collect();
    if parts.len() < 6 || parts[2] != "releases" || parts[3] != "download" {
        return Vec::new();
    }
    let (owner, repo, tag, asset) = (parts[0], parts[1], parts[4], parts[5]);
    if owner.is_empty() || repo.is_empty() || tag.is_empty() || asset.is_empty() {
        return Vec::new();
    }
    // Temurin 走清华 Adoptium 专属镜像（高校 github-release 实测不覆盖 adoptium）
    if owner == "adoptium" {
        return Vec::new();
    }
    UNIVERSITY_GH_RELEASE_MIRRORS
        .iter()
        .map(|base| format!("{}{}/{}/{}/{}", base, owner, repo, tag, asset))
        .collect()
}

/// Temurin GitHub Release 资产 → 清华 Adoptium 镜像候选。
/// 仅处理 `github.com/adoptium/temurin{N}-binaries/releases/download/{tag}/{asset}`；
/// 资产名形如 `OpenJDK21U-jdk_x64_windows_hotspot_21.0.13.1_2.zip`，
/// 镜像目录为 `Adoptium/{N}/{jdk|jre}/{arch}/{os}/{asset}`（os 用 mac，不是 macos）。
fn tuna_adoptium_candidate(parsed: &url::Url) -> Option<String> {
    if parsed.host_str() != Some("github.com") {
        return None;
    }
    let rest = parsed.path().strip_prefix('/')?;
    let parts: Vec<&str> = rest.splitn(6, '/').collect();
    if parts.len() < 6 || parts[0] != "adoptium" || parts[2] != "releases" || parts[3] != "download" {
        return None;
    }
    let feature = parts[1].strip_prefix("temurin")?.strip_suffix("-binaries")?;
    if feature.is_empty() || !feature.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let asset = parts[5];
    // OpenJDK{feature}U-{image}_{arch}_{os}_hotspot_{version}.{ext}
    let mut segs = asset.split('_');
    let image = segs.next()?.rsplit_once('-')?.1;
    let arch = segs.next()?;
    let os = segs.next()?;
    if !matches!(image, "jdk" | "jre") || !matches!(arch, "x64" | "aarch64") {
        return None;
    }
    if !matches!(os, "windows" | "linux" | "mac") {
        return None;
    }
    Some(format!("{TUNA_ADOPTIUM_BASE}{feature}/{image}/{arch}/{os}/{asset}"))
}

fn default_cache_ttl_secs() -> u32 {
    3600
}

impl Default for NetworkConfig {
    fn default() -> Self {
        NetworkConfig {
            proxy: None,
            ssl_verify: true,
            connect_timeout: 30,
            cache_ttl_secs: default_cache_ttl_secs(),
            github_token: None,
            github_download_mirror: None,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdkConfig {
    //sdk unique name
    pub name: String,
    //版本发现主源 URL
    #[serde(default)]
    pub version_url: Option<String>,
    //版本发现备源 URL（主源失败时回退）
    #[serde(default)]
    pub version_fallback_url: Option<String>,
    //下载主源 URL 模板（可选：None = 本地 switch-only SDK，仅切版本不远程安装）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub download_url: Option<String>,
    //下载备源 URL 模板（下载主源失败时回退）
    #[serde(default)]
    pub download_fallback_url: Option<String>,
    //current active version
    #[serde(default)]
    pub current_version: Option<String>,
    //二进制目录名，None 表示二进制在 SDK 根目录（如 Node.js）
    #[serde(default)]
    pub bin_dir: Option<String>,
    //extra env vars
    pub extra_vars: HashMap<String, String>,
    //extra paths relative to sdk symlink dir
    #[serde(default)]
    pub extra_paths: Vec<String>,
    //下载模板 {os} 占位符的命名风格（default/short/adoptium；None = default）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os_style: Option<String>,
    //下载模板 {arch} 占位符的命名风格（default/adoptium/python/go；None = default）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arch_style: Option<String>,
    //是否把 bin 目录加入 PATH（None = true；false = 仅设 extra_vars 不注入 PATH，如 Tomcat）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub add_to_path: Option<bool>,
}
impl SdkConfig {
    /// bin 目录是否加入 PATH（字段缺省视为 true，兼容老配置）
    pub fn add_to_path(&self) -> bool {
        self.add_to_path.unwrap_or(true)
    }

    /// 是否具备远程安装能力（唯一口径：CLI/GUI 判断"能否装版本"一律走这里）
    ///
    /// 有下载模板 = 可用模板渲染下载；仅有版本发现源 = 版本发现可产出资产直链
    /// （GitHub Releases 形态）。两者皆无 = 本地 switch-only，只能托管已有目录。
    pub fn can_install_remotely(&self) -> bool {
        let non_empty = |v: &Option<String>| v.as_deref().is_some_and(|s| !s.trim().is_empty());
        non_empty(&self.download_url) || non_empty(&self.version_url)
    }

    /// 构造 SdkConfig，bin_dir 传 None 表示二进制在 SDK 根目录
    pub fn new(name: String, version_url: String, download_url: String, bin_dir: Option<String>) -> SdkConfig {
        SdkConfig {
            name,
            version_url: Some(version_url),
            version_fallback_url: None,
            download_url: Some(download_url),
            download_fallback_url: None,
            bin_dir,
            current_version: None,
            extra_vars: HashMap::with_capacity(0),
            extra_paths: Vec::new(),
            os_style: None,
            arch_style: None,
            add_to_path: None,
        }
    }

    pub fn get_actual_extra_vars(&self, dynamic_val: &HashMap<&str, &str>) -> Result<HashMap<String, String>> {
        let mut renderer = TemplateRenderer::new();
        renderer = renderer
            .vars(dynamic_val)
            .var(PLACEHOLDER_SDKM_HOME_DIR, get_sdkm_home()?.to_string_lossy())
            .var(PLACEHOLDER_SDKS_INSTALL_DIR, get_installed_sdks_dir()?.to_string_lossy());
        let mut actual_extra_vars = HashMap::with_capacity(self.extra_vars.len());
        for (k, v) in &self.extra_vars {
            let val = renderer.render(v)?;
            actual_extra_vars.insert(k.to_string(), val);
        }
        Ok(actual_extra_vars)
    }
}
impl Default for SdkmConfig {
    fn default() -> SdkmConfig {
        SdkmConfig {
            // None = 跟随 home（运行时 resolve 成 <home>/links）；exe 移动后自动跟随
            symlink_dir: None,
            // None = 跟随 home（<home>/sdkm_env.sh|fish）；仅 Unix 生效
            env_file: None,
            log_level: default_log_level(),
            network: NetworkConfig::default(),
            sdks: Self::get_default_builtin_sdks(),
        }
    }
}

impl SdkmConfig {
    pub fn get_default_builtin_sdks() -> Vec<SdkConfig> {
        all_seeds().map(|s| seed_to_config(s)).collect()
    }

    /// 与编译期种子表对齐（返回是否有改动）：
    ///
    /// - 补全缺失的内置 SDK 条目（新版本新增的内置 SDK）
    /// - 已有条目只填充**未设置**的源地址字段（新版本给老 SDK 新增的版本源/备源）
    ///
    /// 已有非空值一律保留——默认值变更不在这里猜，用户用 `sdkm config reset` 显式恢复。
    ///
    /// 处于每次读配置的常驻路径（含 shell hook 的 `sdkm env`）：只做名字比对 + 字符串引用，
    /// 常态零分配；只有真要补条目/补字段时才构造并写回一次。
    fn merge_seed_defaults(&mut self) -> bool {
        let mut changed = false;
        for seed in all_seeds() {
            match self.sdks.iter().position(|s| s.name == seed.name) {
                None => {
                    self.sdks.push(seed_to_config(seed));
                    changed = true;
                }
                Some(index) => {
                    let conf = &mut self.sdks[index];
                    // None = 老配置缺字段，补种子默认值；空串 = 用户显式关闭该源，保留。
                    let fill = |dst: &mut Option<String>, src: &str| {
                        if !src.is_empty() && dst.is_none() {
                            *dst = Some(src.to_string());
                            true
                        } else {
                            false
                        }
                    };
                    changed |= fill(&mut conf.version_url, seed.version_url);
                    changed |= fill(&mut conf.version_fallback_url, seed.version_fallback_url.unwrap_or(""));
                    changed |= fill(&mut conf.download_url, seed.download_url.unwrap_or(""));
                    changed |= fill(&mut conf.download_fallback_url, seed.download_fallback_url.unwrap_or(""));
                }
            }
        }
        changed
    }

    pub fn read_from_disk() -> Result<SdkmConfig> {
        if let Ok(raw) = fs::read_to_string(get_sdkm_config_path()?) {
            let mut config: SdkmConfig =
                toml::from_str(raw.as_str()).context("Failed to parse toml file,please check config.toml syntax!")?;
            // 默认值补全（静默）：补全缺失内置 SDK / 老配置缺的新源地址字段，有改动才写回一次
            if config.merge_seed_defaults() {
                config.atomic_write_to_disk()?;
            }
            return Ok(config);
        }
        anyhow::bail!("Failed to read sdkm config! please try again after executing `sdkm init` in sdkm home dir")
    }

    /// 解析 symlink_dir 实际路径：None → 跟随 home（`<home>/links`）；Some → 用户自定义值。
    ///
    /// 让 symlink_dir 默认跟随 sdkm home：exe 移到哪 links 就在哪，跨平台一致、
    /// 用户级可写、绿色便携。用户显式 `config set` 才脱离跟随。
    pub fn resolved_symlink_dir(&self) -> Result<String> {
        match self.symlink_dir {
            Some(ref s) if !s.is_empty() => Ok(s.clone()),
            _ => Ok(get_default_symlink_dir()?.to_string_lossy().into_owned()),
        }
    }

    /// 解析托管环境文件实际路径：None → 跟随 home（`<home>/sdkm_env.sh|fish`）；
    /// Some → 用户自定义值（展开 `~`）。仅 Unix 生效，Windows 返回空串（注册表机制）。
    pub fn resolved_env_file(&self) -> Result<String> {
        match self.env_file {
            Some(ref s) if !s.is_empty() => Ok(expand_tilde(s)),
            _ => {
                if cfg!(windows) {
                    return Ok(String::new());
                }
                let is_fish = detect_shell() == Shell::Fish;
                Ok(get_default_env_file_path(is_fish)?.to_string_lossy().into_owned())
            }
        }
    }

    /// 将配置写入磁盘（兼容旧调用，内部使用原子写入）
    pub fn write_to_disk(&self) -> Result<()> {
        self.atomic_write_to_disk()
    }

    /// 原子写入配置到磁盘（写入-重命名模式）
    ///
    /// 1. 序列化为 TOML
    /// 2. 写入同目录下的临时文件 config.toml.tmp.{timestamp}
    /// 3. fs::rename 临时文件 → 正式文件（POSIX 原子，Windows 同卷安全）
    /// 4. 失败时清理临时文件
    pub fn atomic_write_to_disk(&self) -> Result<()> {
        let config_path = get_sdkm_config_path()?;
        let dir = config_path.parent().context("config file has no parent directory")?;

        // 序列化为 TOML
        let content = toml::to_string_pretty(self).context("Failed to serialize config to TOML")?;

        // 生成临时文件名（基于时间戳，防并发冲突）
        let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let tmp_name = format!("{}.tmp.{:016x}", CONFIG_FILE_NAME, ts & 0xFFFFFFFFFFFFFFFF);
        let tmp_path = dir.join(&tmp_name);

        // 写临时 + rename，任一步失败都清理临时文件
        let result = fs::write(&tmp_path, &content)
            .context("Failed to write temporary config file")
            .and_then(|()| {
                fs::rename(&tmp_path, &config_path).context("Failed to rename temporary config to final path")
            });
        if let Err(e) = result {
            let _ = fs::remove_file(&tmp_path); // 尽力清理
            warn!(path = %config_path.display(), error = %format!("{e:#}"), "config atomic write failed");
            return Err(e);
        }

        debug!(path = %config_path.display(), "config written atomically");
        Ok(())
    }

    pub fn find_sdk(&self, sdk: &SdkId) -> Option<&SdkConfig> {
        self.sdks.iter().find(|s| s.name == sdk.as_str())
    }
    pub fn find_sdk_mut(&mut self, sdk: &SdkId) -> Option<&mut SdkConfig> {
        self.sdks.iter_mut().find(|s| s.name == sdk.as_str())
    }
    pub fn find_sdk_ok(&self, sdk: &SdkId) -> Result<&SdkConfig> {
        self.find_sdk(sdk)
            .ok_or_else(|| anyhow::anyhow!("Unregistered SDK:`{}` please check config!", sdk))
    }
    pub fn find_sdk_mut_ok(&mut self, sdk: &SdkId) -> Result<&mut SdkConfig> {
        self.find_sdk_mut(sdk)
            .ok_or_else(|| anyhow::anyhow!("Unregistered SDK:`{}` please check config!", sdk))
    }
    pub fn exist_sdk(&self, sdk: &SdkId) -> bool {
        self.find_sdk(sdk).is_some()
    }

    // ── 配置操作 API ──

    /// 获取配置键的当前值（返回脱敏后的字符串表示）
    pub fn get_value(&self, key: &ConfigKey) -> Result<String> {
        let ty = field_type(key);
        let raw = self.get_raw_value(key)?;
        Ok(mask_by_type(&raw, &ty))
    }

    /// 获取配置键的原始值（不脱敏）
    fn get_raw_value(&self, key: &ConfigKey) -> Result<String> {
        match key {
            ConfigKey::SymlinkDir => self.resolved_symlink_dir(),
            ConfigKey::EnvFile => self.resolved_env_file(),
            ConfigKey::LogLevel => Ok(self.log_level.clone()),
            ConfigKey::NetworkProxy => Ok(self.network.proxy.clone().unwrap_or_default()),
            ConfigKey::NetworkSslVerify => Ok(self.network.ssl_verify.to_string()),
            ConfigKey::NetworkConnectTimeout => Ok(self.network.connect_timeout.to_string()),
            ConfigKey::NetworkCacheTtlSecs => Ok(self.network.cache_ttl_secs.to_string()),
            ConfigKey::NetworkGithubToken => Ok(self.network.github_token.clone().unwrap_or_default()),
            ConfigKey::NetworkGithubDownloadMirror => {
                Ok(self.network.github_download_mirror.clone().unwrap_or_default())
            }
            ConfigKey::Sdk { name, field } => {
                let sdk = self.find_sdk_by_name(name)?;
                match field {
                    SdkField::VersionUrl => Ok(sdk.version_url.clone().unwrap_or_default()),
                    SdkField::VersionFallbackUrl => Ok(sdk.version_fallback_url.clone().unwrap_or_default()),
                    SdkField::DownloadUrl => Ok(sdk.download_url.clone().unwrap_or_default()),
                    SdkField::DownloadFallbackUrl => Ok(sdk.download_fallback_url.clone().unwrap_or_default()),
                    SdkField::CurrentVersion => Ok(sdk.current_version.clone().unwrap_or_default()),
                    SdkField::BinDir => Ok(sdk.bin_dir.clone().unwrap_or_default()),
                    SdkField::OsStyle => Ok(sdk.os_style.clone().unwrap_or_default()),
                    SdkField::ArchStyle => Ok(sdk.arch_style.clone().unwrap_or_default()),
                    SdkField::AddToPath => Ok(sdk.add_to_path().to_string()),
                }
            }
            ConfigKey::SdkExtraVar { name, var_key } => {
                let sdk = self.find_sdk_by_name(name)?;
                Ok(sdk.extra_vars.get(var_key).cloned().unwrap_or_default())
            }
            ConfigKey::SdkExtraPath { name, index } => {
                let sdk = self.find_sdk_by_name(name)?;
                Ok(sdk.extra_paths.get(*index).cloned().unwrap_or_default())
            }
        }
    }

    /// 设置配置键的值（修改内存 + 原子写入磁盘 + 回滚保障；回滚告警经 sink 发事件）
    pub fn set_value(&mut self, key: &ConfigKey, validated: ValidatedValue, sink: &dyn EventSink) -> Result<()> {
        let snapshot = take_config_snapshot()?;
        // env_file 变更前记录旧路径：写盘成功后迁移托管块，避免 PATH/环境变量条目丢失
        let old_env_file = self.env_file_snapshot(key);
        // env_file 必须是文件路径：拒绝已存在的目录（空串 = 恢复默认，放行）
        if matches!(key, ConfigKey::EnvFile) {
            let raw = validated.as_str_ref();
            if !raw.is_empty() {
                let candidate = PathBuf::from(expand_tilde(raw));
                if candidate.is_dir() {
                    bail!("`env_file` must be a file path, but `{}` is a directory", candidate.display());
                }
            }
        }

        // 修改内存中的配置
        self.apply_set_value(key, validated);

        // 原子写入磁盘，失败时自动回滚
        if let Err(e) = self.atomic_write_to_disk() {
            sink.warning("Failed to write config, rolling back...".to_string());
            if rollback_config(&snapshot).is_err() {
                if rollback_config_from_raw(&snapshot).is_err() {
                    sink.warning("Config rollback failed! Your config file may be corrupted.".to_string());
                    sink.detail("Manual recovery may be needed. Re-run `sdkm init --force` to reset.".to_string());
                }
            }
            return Err(sdkm_util::consts::BugReportError::wrap(e));
        }

        self.migrate_env_file_on_change(key, &old_env_file, sink);
        Ok(())
    }

    /// env_file 变更前捕获旧解析路径（其他键返回空串，变更后跳过迁移）
    fn env_file_snapshot(&self, key: &ConfigKey) -> String {
        if matches!(key, ConfigKey::EnvFile) {
            self.resolved_env_file().unwrap_or_default()
        } else {
            String::new()
        }
    }

    /// env_file 变更后：迁移托管块内容 + 把 profile 的 source 行重定向到新路径（仅 Unix）。
    ///
    /// 两步必须一起做（只迁内容不重定向 = 迁了但没接上；只重定向不迁内容 = 新文件空/旧条目丢失）。
    /// 失败仅 warning，不阻断配置写入（用户可重跑 `sdkm init` 自愈）。
    fn migrate_env_file_on_change(&self, key: &ConfigKey, old: &str, sink: &dyn EventSink) {
        if !matches!(key, ConfigKey::EnvFile) {
            return;
        }
        let new = self.resolved_env_file().unwrap_or_default();
        if new.is_empty() || new == old {
            return;
        }
        #[cfg(unix)]
        {
            if let Err(e) = migrate_env_file(old, &new) {
                sink.warning(format!("Failed to migrate env file content: {e}"));
                sink.detail("Re-run `sdkm init` and switch SDKs again to rebuild it.".to_string());
            }
            // 重定向 profile source 行（复用 init 的精准注入：删旧 sdkm 块 + 插入新路径块）
            if let Err(e) = inject_env_source(sink) {
                sink.warning(format!("Failed to update env file source line in profile: {e}"));
            }
        }
        #[cfg(not(unix))]
        let _ = sink;
    }

    /// 将已校验的值应用到内存中的配置
    fn apply_set_value(&mut self, key: &ConfigKey, validated: ValidatedValue) {
        let value = validated.into_string();
        match key {
            ConfigKey::SymlinkDir => self.symlink_dir = if value.is_empty() { None } else { Some(value) },
            ConfigKey::EnvFile => self.env_file = if value.is_empty() { None } else { Some(value) },
            ConfigKey::LogLevel => self.log_level = value,
            ConfigKey::NetworkProxy => self.network.proxy = Some(value),
            ConfigKey::NetworkSslVerify => self.network.ssl_verify = value == "true",
            ConfigKey::NetworkConnectTimeout => self.network.connect_timeout = value.parse().unwrap_or(30),
            ConfigKey::NetworkCacheTtlSecs => self.network.cache_ttl_secs = value.parse().unwrap_or(3600),
            ConfigKey::NetworkGithubToken => self.network.github_token = Some(value),
            // 空串 = 关闭镜像（存 None），与 delete 语义一致
            ConfigKey::NetworkGithubDownloadMirror => {
                self.network.github_download_mirror = if value.is_empty() { None } else { Some(value) }
            }
            ConfigKey::Sdk { name, field } => {
                if let Some(sdk) = self.find_sdk_mut_by_name(name) {
                    match field {
                        SdkField::VersionUrl => sdk.version_url = Some(value),
                        SdkField::VersionFallbackUrl => sdk.version_fallback_url = Some(value),
                        SdkField::DownloadUrl => sdk.download_url = Some(value),
                        SdkField::DownloadFallbackUrl => sdk.download_fallback_url = Some(value),
                        SdkField::CurrentVersion => sdk.current_version = Some(value),
                        SdkField::BinDir => sdk.bin_dir = Some(value),
                        SdkField::OsStyle => sdk.os_style = Some(value),
                        SdkField::ArchStyle => sdk.arch_style = Some(value),
                        SdkField::AddToPath => sdk.add_to_path = Some(value == "true"),
                    }
                }
            }
            ConfigKey::SdkExtraVar { name, var_key } => {
                if let Some(sdk) = self.find_sdk_mut_by_name(name) {
                    sdk.extra_vars.insert(var_key.clone(), value);
                }
            }
            ConfigKey::SdkExtraPath { name, index } => {
                if let Some(sdk) = self.find_sdk_mut_by_name(name) {
                    if let Some(path_entry) = sdk.extra_paths.get_mut(*index) {
                        *path_entry = value;
                    }
                }
            }
        }
    }

    /// 批量更新 SDK 的版本/下载源（None 或空串 = 清空；内置 SDK 同样允许）
    ///
    /// 先校验全部 SDK 存在，再一次性改内存 + 一次原子写；失败统一回滚。
    pub fn set_sdk_sources(&mut self, updates: &[SdkSourceUpdate], sink: &dyn EventSink) -> Result<()> {
        for u in updates {
            if self.find_sdk_by_name(&u.name).is_err() {
                bail!("SDK '{}' not found in config", u.name);
            }
            // bin_dir 与 CLI 一致：只允许单级目录名（禁止路径分隔符），空串 = SDK 根目录
            if let Some(bin) = &u.bin_dir {
                let trimmed = bin.trim();
                if !trimmed.is_empty() {
                    validate_by_type(trimmed, &ValueType::FreeString)
                        .with_context(|| format!("Invalid bin_dir '{}' for SDK '{}'", trimmed, u.name))?;
                }
            }
        }
        let snapshot = take_config_snapshot()?;
        let norm = |v: &Option<String>| v.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        for u in updates {
            if let Some(sdk) = self.find_sdk_mut_by_name(&u.name) {
                sdk.version_url = norm(&u.version_url);
                sdk.version_fallback_url = norm(&u.version_fallback_url);
                sdk.download_url = norm(&u.download_url);
                sdk.download_fallback_url = norm(&u.download_fallback_url);
                if let Some(bin) = &u.bin_dir {
                    let b = Some(bin.clone());
                    sdk.bin_dir = norm(&b);
                }
                if let Some(vars) = &u.extra_vars {
                    sdk.extra_vars = vars
                        .iter()
                        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
                        .filter(|(k, _)| !k.is_empty())
                        .collect();
                }
                if let Some(paths) = &u.extra_paths {
                    sdk.extra_paths = paths.iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
                }
            }
        }
        if let Err(e) = self.atomic_write_to_disk() {
            sink.warning("Failed to write config, rolling back...".to_string());
            if rollback_config(&snapshot).is_err() && rollback_config_from_raw(&snapshot).is_err() {
                sink.warning("Config rollback failed! Your config file may be corrupted.".to_string());
                sink.detail("Manual recovery may be needed. Re-run `sdkm init --force` to reset.".to_string());
            }
            return Err(sdkm_util::consts::BugReportError::wrap(e));
        }
        Ok(())
    }

    /// 删除配置键的值（恢复为默认值/None + 原子写入磁盘 + 回滚保障；回滚告警经 sink 发事件）
    /// 内置 SDK 字段和不可删除字段返回错误
    pub fn delete_value(&mut self, key: &ConfigKey, sink: &dyn EventSink) -> Result<()> {
        // 检查是否可删除
        let meta = self.key_meta_for(key);
        if !meta.deletable {
            bail!(
                "Cannot delete config key '{}'. It is a required field or belongs to a built-in SDK.\nUse `sdkm config set {} <value>` to modify it instead.",
                key.display(),
                key.display()
            );
        }

        let snapshot = take_config_snapshot()?;
        // env_file 回到默认路径前记录旧路径，写盘成功后迁移托管块
        let old_env_file = self.env_file_snapshot(key);

        // 恢复为默认值
        self.apply_delete_value(key, &meta);

        // 原子写入磁盘
        if let Err(e) = self.atomic_write_to_disk() {
            sink.warning("Failed to write config, rolling back...".to_string());
            if rollback_config(&snapshot).is_err() {
                if rollback_config_from_raw(&snapshot).is_err() {
                    sink.warning("Config rollback failed! Your config file may be corrupted.".to_string());
                }
            }
            return Err(sdkm_util::consts::BugReportError::wrap(e));
        }

        self.migrate_env_file_on_change(key, &old_env_file, sink);
        Ok(())
    }

    /// 将 delete 操作应用到内存中的配置（恢复为默认值/None）
    fn apply_delete_value(&mut self, key: &ConfigKey, _meta: &KeyMeta) {
        match key {
            ConfigKey::SymlinkDir => self.symlink_dir = None,
            ConfigKey::EnvFile => self.env_file = None,
            ConfigKey::NetworkProxy => self.network.proxy = None,
            ConfigKey::NetworkGithubToken => self.network.github_token = None,
            ConfigKey::NetworkGithubDownloadMirror => self.network.github_download_mirror = None,
            ConfigKey::Sdk { name, field } => {
                if let Some(sdk) = self.find_sdk_mut_by_name(name) {
                    match field {
                        SdkField::VersionUrl => sdk.version_url = None,
                        SdkField::VersionFallbackUrl => sdk.version_fallback_url = None,
                        SdkField::DownloadFallbackUrl => sdk.download_fallback_url = None,
                        SdkField::DownloadUrl => sdk.download_url = None,
                        SdkField::OsStyle => sdk.os_style = None,
                        SdkField::ArchStyle => sdk.arch_style = None,
                        SdkField::AddToPath => sdk.add_to_path = None,
                        SdkField::CurrentVersion => sdk.current_version = None,
                        SdkField::BinDir => {
                            // bin_dir 不可删除（已在 delete_value 中校验，不应到达）
                        }
                    }
                }
            }
            ConfigKey::SdkExtraVar { name, var_key } => {
                if let Some(sdk) = self.find_sdk_mut_by_name(name) {
                    sdk.extra_vars.remove(var_key);
                }
            }
            ConfigKey::SdkExtraPath { name, index } => {
                if let Some(sdk) = self.find_sdk_mut_by_name(name) {
                    if *index < sdk.extra_paths.len() {
                        sdk.extra_paths.remove(*index);
                    }
                }
            }
            // 不可删除的顶层键不应到达此处
            ConfigKey::NetworkSslVerify
            | ConfigKey::NetworkConnectTimeout
            | ConfigKey::NetworkCacheTtlSecs
            | ConfigKey::LogLevel => {}
        }
    }

    // ── reset：恢复内置默认值 ──

    /// 把配置目标恢复为内置默认值（返回真正发生变化的键及新值，已脱敏）。
    ///
    /// - `network`：proxy/ssl_verify/connect_timeout/cache_ttl_secs/镜像恢复默认，
    ///   镜像按地区（中国大陆 = 内置镜像列表）；`github_token` 是凭据，不随网络设置重置。
    /// - `sdks`：全部内置 SDK 整条恢复种子默认（自定义/未识别条目跳过），保留 `current_version`。
    /// - `sdk.<name>`：整条恢复编译期种子默认，保留 `current_version` 运行状态。
    /// - 单键/单字段：只恢复该键。
    ///
    /// 先规划目标（校验通过才动手），改动走快照 + 一次性原子写；失败回滚。
    pub fn reset_value(&mut self, target: &ResetTarget, sink: &dyn EventSink) -> Result<Vec<(String, String)>> {
        // 先取旧值：只展示真正发生变化的键
        let watched = self.reset_watched_keys(target)?;
        let before: Vec<String> = watched.iter().map(|k| self.get_raw_value(k).unwrap_or_default()).collect();

        let snapshot = take_config_snapshot()?;
        self.apply_reset(target, is_china_mainland_timezone())?;

        if let Err(e) = self.atomic_write_to_disk() {
            sink.warning("Failed to write config, rolling back...".to_string());
            if rollback_config(&snapshot).is_err() && rollback_config_from_raw(&snapshot).is_err() {
                sink.warning("Config rollback failed! Your config file may be corrupted.".to_string());
                sink.detail("Manual recovery may be needed. Re-run `sdkm init --force` to reset.".to_string());
            }
            return Err(sdkm_util::consts::BugReportError::wrap(e));
        }

        let mut changes = Vec::new();
        for (key, old) in watched.iter().zip(before) {
            let new = self.get_raw_value(key)?;
            if new != old {
                changes.push((key.display(), mask_by_type(&new, &field_type(key))));
            }
        }
        Ok(changes)
    }

    /// 校验 reset 目标，产出需要观测变化的键集合
    fn reset_watched_keys(&self, target: &ResetTarget) -> Result<Vec<ConfigKey>> {
        Ok(match target {
            ResetTarget::Network => network_reset_keys(),
            ResetTarget::NetworkKey(key) => vec![key.clone()],
            ResetTarget::Sdks => {
                // 只有编译期种子里的 SDK 有默认值；自定义/未识别条目直接跳过
                let mut keys = Vec::new();
                for seed in all_seeds() {
                    if self.sdks.iter().any(|s| s.name == seed.name) {
                        keys.extend(sdk_entry_keys(seed.name));
                    }
                }
                keys
            }
            ResetTarget::Sdk(name) => {
                self.ensure_builtin_entry(name)?;
                sdk_entry_keys(name)
            }
            ResetTarget::SdkField { name, field } => {
                self.ensure_builtin_entry(name)?;
                if matches!(field, SdkField::CurrentVersion) {
                    bail!(
                        "`sdk.{}.current_version` is runtime state maintained by `sdkm switch` and cannot be reset.",
                        name
                    );
                }
                vec![ConfigKey::Sdk {
                    name: name.clone(),
                    field: field.clone(),
                }]
            }
        })
    }

    /// 把默认值写回内存（china_tz 决定镜像默认：中国大陆启用内置镜像列表）
    fn apply_reset(&mut self, target: &ResetTarget, china_tz: bool) -> Result<()> {
        match target {
            ResetTarget::Network => {
                self.network.proxy = None;
                self.network.ssl_verify = true;
                self.network.connect_timeout = 30;
                self.network.cache_ttl_secs = default_cache_ttl_secs();
                self.network.github_download_mirror = default_download_mirror(china_tz);
            }
            ResetTarget::NetworkKey(key) => match key {
                ConfigKey::NetworkProxy => self.network.proxy = None,
                ConfigKey::NetworkSslVerify => self.network.ssl_verify = true,
                ConfigKey::NetworkConnectTimeout => self.network.connect_timeout = 30,
                ConfigKey::NetworkCacheTtlSecs => self.network.cache_ttl_secs = default_cache_ttl_secs(),
                ConfigKey::NetworkGithubToken => self.network.github_token = None,
                ConfigKey::NetworkGithubDownloadMirror => {
                    self.network.github_download_mirror = default_download_mirror(china_tz);
                }
                _ => bail!("`{}` is not a network setting", key.display()),
            },
            ResetTarget::Sdks => {
                // 跳过自定义 SDK（无种子默认）；保留各 SDK 的 current_version 运行状态
                for seed in all_seeds() {
                    if let Some(cur) = self.find_sdk_mut_by_name(seed.name) {
                        let current_version = cur.current_version.take();
                        *cur = SdkConfig {
                            current_version,
                            ..seed_to_config(seed)
                        };
                    }
                }
            }
            ResetTarget::Sdk(name) => {
                let seed = self.seed_sdk_entry(name)?;
                if let Some(cur) = self.find_sdk_mut_by_name(name) {
                    // current_version 是 switch 维护的运行状态，整条恢复时保留
                    let current_version = cur.current_version.take();
                    *cur = SdkConfig {
                        current_version,
                        ..seed
                    };
                }
            }
            ResetTarget::SdkField { name, field } => {
                let seed = self.seed_sdk_entry(name)?;
                if let Some(cur) = self.find_sdk_mut_by_name(name) {
                    match field {
                        SdkField::VersionUrl => cur.version_url = seed.version_url,
                        SdkField::VersionFallbackUrl => cur.version_fallback_url = seed.version_fallback_url,
                        SdkField::DownloadUrl => cur.download_url = seed.download_url,
                        SdkField::DownloadFallbackUrl => cur.download_fallback_url = seed.download_fallback_url,
                        SdkField::BinDir => cur.bin_dir = seed.bin_dir,
                        SdkField::OsStyle => cur.os_style = seed.os_style,
                        SdkField::ArchStyle => cur.arch_style = seed.arch_style,
                        SdkField::AddToPath => cur.add_to_path = seed.add_to_path,
                        SdkField::CurrentVersion => bail!("`current_version` cannot be reset"),
                    }
                }
            }
        }
        Ok(())
    }

    /// reset 目标校验：配置里必须存在该 SDK，且必须有编译期种子（自定义 SDK 无默认值可恢复）
    fn ensure_builtin_entry(&self, name: &str) -> Result<()> {
        self.find_sdk_by_name(name)?;
        if !is_builtin_sdk(name) {
            bail!(
                "SDK '{}' is a custom SDK with no built-in defaults. Use `sdkm config set` / `sdkm config delete` to adjust it.",
                name
            );
        }
        Ok(())
    }

    /// 编译期种子 → config 条目（reset 的默认值来源）
    fn seed_sdk_entry(&self, name: &str) -> Result<SdkConfig> {
        find_seed(name)
            .map(seed_to_config)
            .with_context(|| format!("SDK '{}' has no built-in seed", name))
    }

    /// 获取键名元数据（内置 SDK 字段不可删除）
    pub fn key_meta_for(&self, key: &ConfigKey) -> KeyMeta {
        let is_builtin = match key {
            ConfigKey::Sdk { name, .. } => is_builtin_sdk(name),
            ConfigKey::SdkExtraVar { name, .. } => is_builtin_sdk(name),
            ConfigKey::SdkExtraPath { name, .. } => is_builtin_sdk(name),
            _ => false,
        };
        key_meta(key, is_builtin)
    }

    /// 列出所有配置键及其当前值（脱敏后的）
    pub fn list_all_values(&self) -> Vec<(String, String)> {
        let mut entries = Vec::new();

        // 顶层键（symlink_dir 显示 resolved 实际生效路径）
        entries.push(("symlink_dir".to_string(), self.resolved_symlink_dir().unwrap_or_default()));
        entries.push(("env_file".to_string(), {
            let resolved = self.resolved_env_file().unwrap_or_default();
            if resolved.is_empty() {
                "(unix only)".to_string()
            } else {
                resolved
            }
        }));
        entries.push(("log_level".to_string(), self.log_level.clone()));

        // network 子表
        entries.push((
            "network.proxy".to_string(),
            self.network.proxy.clone().unwrap_or("(none)".to_string()),
        ));
        entries.push(("network.ssl_verify".to_string(), self.network.ssl_verify.to_string()));
        entries.push(("network.connect_timeout".to_string(), self.network.connect_timeout.to_string()));
        entries.push(("network.cache_ttl_secs".to_string(), self.network.cache_ttl_secs.to_string()));
        entries.push((
            "network.github_token".to_string(),
            mask_token(&self.network.github_token.clone().unwrap_or_default()),
        ));
        entries.push((
            "network.github_download_mirror".to_string(),
            self.network.github_download_mirror.clone().unwrap_or("(none)".to_string()),
        ));

        // SDK 子表（按 name 字母序排列）
        let mut sorted_sdks: Vec<&SdkConfig> = self.sdks.iter().collect();
        sorted_sdks.sort_by(|a, b| a.name.cmp(&b.name));

        for sdk in &sorted_sdks {
            let prefix = format!("sdk.{}", sdk.name);

            entries.push((
                format!("{}.version_url", prefix),
                sdk.version_url.clone().unwrap_or("(none)".to_string()),
            ));
            entries.push((
                format!("{}.version_fallback_url", prefix),
                sdk.version_fallback_url.clone().unwrap_or("(none)".to_string()),
            ));
            entries.push((
                format!("{}.download_url", prefix),
                sdk.download_url.clone().unwrap_or_else(|| "(none)".to_string()),
            ));
            entries.push((
                format!("{}.download_fallback_url", prefix),
                sdk.download_fallback_url.clone().unwrap_or("(none)".to_string()),
            ));
            entries.push((
                format!("{}.current_version", prefix),
                sdk.current_version.clone().unwrap_or("(none)".to_string()),
            ));
            entries.push((
                format!("{}.bin_dir", prefix),
                sdk.bin_dir.clone().unwrap_or("(root dir)".to_string()),
            ));
            entries.push((
                format!("{}.os_style", prefix),
                sdk.os_style.clone().unwrap_or("default".to_string()),
            ));
            entries.push((
                format!("{}.arch_style", prefix),
                sdk.arch_style.clone().unwrap_or("default".to_string()),
            ));

            // extra_vars
            for (var_key, var_val) in &sdk.extra_vars {
                entries.push((format!("{}.extra_vars.{}", prefix, var_key), var_val.clone()));
            }
            // extra_paths
            for (i, path) in sdk.extra_paths.iter().enumerate() {
                entries.push((format!("{}.extra_paths.{}", prefix, i), path.clone()));
            }
        }

        entries
    }

    /// 新增自定义 SDK 条目（原子写入 + 回滚保障；回滚告警经 sink 发事件）
    /// 校验：name 不与已有 SDK 重名
    pub fn add_sdk(&mut self, sdk_config: SdkConfig, sink: &dyn EventSink) -> Result<()> {
        // 检查是否重名
        if self.sdks.iter().any(|s| s.name == sdk_config.name) {
            bail!(
                "SDK '{}' already exists in config. Use `sdkm config set sdk.{}.xxx <value>` to modify it.",
                sdk_config.name,
                sdk_config.name
            );
        }

        let snapshot = take_config_snapshot()?;
        self.sdks.push(sdk_config);

        if let Err(e) = self.atomic_write_to_disk() {
            sink.warning("Failed to write config, rolling back...".to_string());
            if rollback_config(&snapshot).is_err() {
                if rollback_config_from_raw(&snapshot).is_err() {
                    sink.warning("Config rollback failed!".to_string());
                }
            }
            return Err(sdkm_util::consts::BugReportError::wrap(e));
        }

        Ok(())
    }

    /// 移除 SDK 条目（内置 SDK 不可移除；回滚告警经 sink 发事件）
    pub fn remove_sdk(&mut self, name: &str, sink: &dyn EventSink) -> Result<()> {
        // 内置 SDK 不可移除
        if is_builtin_sdk(name) {
            bail!(
                "Cannot remove built-in SDK '{}'. Use `sdkm config set` to modify its fields.",
                name
            );
        }

        // 检查 SDK 是否存在
        let index = self.sdks.iter().position(|s| s.name == name);
        if index.is_none() {
            bail!("SDK '{}' not found in config.", name);
        }

        let snapshot = take_config_snapshot()?;
        self.sdks.remove(index.unwrap());

        if let Err(e) = self.atomic_write_to_disk() {
            sink.warning("Failed to write config, rolling back...".to_string());
            if rollback_config(&snapshot).is_err() {
                if rollback_config_from_raw(&snapshot).is_err() {
                    sink.warning("Config rollback failed!".to_string());
                }
            }
            return Err(sdkm_util::consts::BugReportError::wrap(e));
        }

        Ok(())
    }

    // ── 内部辅助方法 ──

    /// 按 SDK name 字符串查找
    pub fn find_sdk_by_name(&self, name: &str) -> Result<&SdkConfig> {
        self.sdks
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| anyhow::anyhow!("SDK '{}' not found in config.", name))
    }

    /// 按 SDK name 字符串可变查找
    fn find_sdk_mut_by_name(&mut self, name: &str) -> Option<&mut SdkConfig> {
        self.sdks.iter_mut().find(|s| s.name == name)
    }
}

/// network 整组 reset 覆盖的键（github_token 是凭据，需单独 reset）
fn network_reset_keys() -> Vec<ConfigKey> {
    vec![
        ConfigKey::NetworkProxy,
        ConfigKey::NetworkSslVerify,
        ConfigKey::NetworkConnectTimeout,
        ConfigKey::NetworkCacheTtlSecs,
        ConfigKey::NetworkGithubDownloadMirror,
    ]
}

/// 单个内置 SDK 整条 reset 观测的键集合
fn sdk_entry_keys(name: &str) -> Vec<ConfigKey> {
    sdk_reset_fields()
        .into_iter()
        .map(|field| ConfigKey::Sdk {
            name: name.to_string(),
            field,
        })
        .collect()
}

/// SDK 整条 reset 会恢复的字段（current_version 是运行状态，不在此列）
fn sdk_reset_fields() -> Vec<SdkField> {
    vec![
        SdkField::VersionUrl,
        SdkField::VersionFallbackUrl,
        SdkField::DownloadUrl,
        SdkField::DownloadFallbackUrl,
        SdkField::BinDir,
        SdkField::OsStyle,
        SdkField::ArchStyle,
        SdkField::AddToPath,
    ]
}

/// 镜像默认值：中国大陆时区 = 内置镜像列表；其他地区 = 不启用镜像
fn default_download_mirror(china_tz: bool) -> Option<String> {
    china_tz.then(|| DEFAULT_CN_GITHUB_MIRRORS.to_string())
}

/// 内置种子 → config 条目（统一注册表到 [[sdk]] 的物化）
///
/// os_style/arch_style/v 前缀加工是"下载模板"的属性：模板型 SDK（maven/go/helm/terraform 等）
/// 从种子透传写入 config（用户可 config set 覆盖）；直链型 SDK（bun/pnpm 等）无模板，留空
fn seed_to_config(seed: &SdkSeed) -> SdkConfig {
    // 风格字符串化（与 build_download_url 的 parse_*_style 取值约定一致）
    let os_style = match seed.os_style {
        OsStyle::Default => None,
        OsStyle::Short => Some("short".to_string()),
        OsStyle::Adoptium => Some("adoptium".to_string()),
    };
    let arch_style = match seed.arch_style {
        ArchStyle::Default => None,
        ArchStyle::Adoptium => Some("adoptium".to_string()),
        ArchStyle::Python => Some("python".to_string()),
        ArchStyle::Go => Some("go".to_string()),
    };

    let mut extra_vars = HashMap::with_capacity(seed.extra_vars.len());
    for (k, v) in seed.extra_vars {
        extra_vars.insert(k.to_string(), v.to_string());
    }
    let extra_paths = seed.extra_paths.iter().map(|s| s.to_string()).collect();

    SdkConfig {
        name: seed.name.to_string(),
        version_url: if seed.version_url.is_empty() {
            None
        } else {
            Some(seed.version_url.to_string())
        },
        version_fallback_url: seed.version_fallback_url.map(|u| u.to_string()),
        download_url: seed.download_url.map(|u| u.to_string()),
        download_fallback_url: seed.download_fallback_url.map(|u| u.to_string()),
        current_version: None,
        bin_dir: seed.bin_dir.map(|s| s.to_string()),
        extra_vars,
        extra_paths,
        os_style,
        arch_style,
        // true 不落盘（省一行）；false 才物化，语义即"关闭 PATH 注入"
        add_to_path: if seed.add_to_path { None } else { Some(false) },
    }
}

#[cfg(test)]
mod mirror_tests {
    use super::*;

    const GH_ASSET: &str = "https://github.com/a/b/releases/download/v1/x.zip";

    /// 关闭态（None/空串）只有一个直连候选
    #[test]
    fn test_mirror_disabled() {
        let mut n = NetworkConfig::default();
        assert_eq!(n.download_candidates(GH_ASSET), vec![GH_ASSET.to_string()]);
        n.github_download_mirror = Some(String::new());
        assert_eq!(n.download_candidates(GH_ASSET), vec![GH_ASSET.to_string()]);
    }

    /// 白名单域名：前缀镜像在前、直连兜底；release 资产额外获得高校镜像候选
    #[test]
    fn test_mirror_whitelist() {
        let mut n = NetworkConfig::default();
        n.github_download_mirror = Some("https://gh-proxy.com".to_string());
        let c = n.download_candidates(GH_ASSET);
        assert_eq!(
            c.first().unwrap(),
            "https://gh-proxy.com/https://github.com/a/b/releases/download/v1/x.zip"
        );
        assert!(c.contains(&"https://mirrors.ustc.edu.cn/github-release/a/b/v1/x.zip".to_string()));
        assert!(c.contains(&"https://mirrors.tuna.tsinghua.edu.cn/github-release/a/b/v1/x.zip".to_string()));
        assert!(c.contains(&"https://mirrors.bfsu.edu.cn/github-release/a/b/v1/x.zip".to_string()));
        assert_eq!(c.last().unwrap(), GH_ASSET);

        // 非 release 资产（raw / codeload）不含高校镜像，只拼前缀 + 直连
        let raw = "https://raw.githubusercontent.com/a/b/main/c.json";
        let c = n.download_candidates(raw);
        assert_eq!(
            c,
            vec![
                "https://gh-proxy.com/https://raw.githubusercontent.com/a/b/main/c.json".to_string(),
                raw.to_string()
            ]
        );
        n.github_download_mirror = Some("https://gh-proxy.com/".to_string());
        let codeload = "https://codeload.github.com/a/b/tar.gz/refs/tags/v1";
        let c = n.download_candidates(codeload);
        assert_eq!(c.first().unwrap(), &format!("https://gh-proxy.com/{}", codeload));
    }

    /// 多个镜像按配置顺序；空白/逗号混排均可
    #[test]
    fn test_multiple_mirrors() {
        let mut n = NetworkConfig::default();
        n.github_download_mirror = Some("https://a.example/, https://b.example  https://c.example".to_string());
        let c = n.download_candidates(GH_ASSET);
        assert_eq!(c[0], format!("https://a.example/{}", GH_ASSET));
        assert_eq!(c[1], format!("https://b.example/{}", GH_ASSET));
        assert_eq!(c[2], format!("https://c.example/{}", GH_ASSET));
        assert_eq!(c.last().unwrap(), GH_ASSET);
    }

    /// 配置代理时直连优先（走梯子），镜像仍作兜底
    #[test]
    fn test_proxy_prefers_direct() {
        let mut n = NetworkConfig::default();
        n.github_download_mirror = Some("https://gh-proxy.com/".to_string());
        n.proxy = Some("http://127.0.0.1:7890".to_string());
        let c = n.download_candidates(GH_ASSET);
        assert_eq!(c.first().unwrap(), GH_ASSET);
        assert!(c[1..].iter().any(|u| u.starts_with("https://gh-proxy.com/")));
    }

    /// api.github.com 版本查询同样走镜像链（国内直连不稳定）
    #[test]
    fn test_api_github_mirrors() {
        let n = NetworkConfig {
            github_download_mirror: Some("https://gh-proxy.com".to_string()),
            ..Default::default()
        };
        let api = "https://api.github.com/repos/a/b/releases?per_page=100";
        let c = n.download_candidates(api);
        assert_eq!(c.first().unwrap(), &format!("https://gh-proxy.com/{}", api));
        assert_eq!(c.last().unwrap(), api);
    }

    /// 配置 token 时 API 只走官方直连，不探测镜像
    #[test]
    fn test_api_github_token_uses_direct_only() {
        let n = NetworkConfig {
            github_download_mirror: Some("https://gh-proxy.com".to_string()),
            github_token: Some("token".to_string()),
            ..Default::default()
        };
        let api = "https://api.github.com/repos/a/b/releases";
        let c = n.download_candidates(api);
        assert_eq!(c, vec![api.to_string()]);
    }

    /// token 只影响 API 域名；Release 资产下载仍走镜像
    #[test]
    fn test_release_downloads_still_use_mirrors_with_token() {
        let n = NetworkConfig {
            github_download_mirror: Some("https://gh-proxy.com".to_string()),
            github_token: Some("token".to_string()),
            ..Default::default()
        };
        let c = n.download_candidates(GH_ASSET);
        assert_eq!(
            c.first().unwrap(),
            "https://gh-proxy.com/https://github.com/a/b/releases/download/v1/x.zip"
        );
    }

    /// 高校镜像转换保留 tag 的百分号编码（如 jdk-21.0.13.1%2B2 形态）
    #[test]
    fn test_university_release_transform() {
        let n = NetworkConfig {
            github_download_mirror: Some("https://gh-proxy.com/".to_string()),
            ..Default::default()
        };
        let url = "https://github.com/a/b/releases/download/jdk-21.0.13.1%2B2/x.zip";
        let c = n.download_candidates(url);
        assert!(c.contains(&"https://mirrors.ustc.edu.cn/github-release/a/b/jdk-21.0.13.1%2B2/x.zip".to_string()));
        // 非标准 release 路径不生成高校候选
        assert!(
            university_release_candidates(&url::Url::parse("https://github.com/a/b/archive/v1.zip").unwrap())
                .is_empty()
        );
        // Temurin 不生成高校候选（改走清华 Adoptium 镜像）
        let adoptium = "https://github.com/adoptium/temurin21-binaries/releases/download/jdk-21.0.13.1%2B2/x.zip";
        assert!(university_release_candidates(&url::Url::parse(adoptium).unwrap()).is_empty());
    }

    /// Temurin 资产映射到清华 Adoptium 镜像（仅 jdk/jre + 已知平台）
    #[test]
    fn test_tuna_adoptium_candidate() {
        let n = NetworkConfig {
            github_download_mirror: Some("https://gh-proxy.com/".to_string()),
            ..Default::default()
        };
        let win = "https://github.com/adoptium/temurin21-binaries/releases/download/jdk-21.0.13.1%2B2/OpenJDK21U-jdk_x64_windows_hotspot_21.0.13.1_2.zip";
        let c = n.download_candidates(win);
        assert!(c.contains(
            &"https://mirrors.tuna.tsinghua.edu.cn/Adoptium/21/jdk/x64/windows/OpenJDK21U-jdk_x64_windows_hotspot_21.0.13.1_2.zip"
                .to_string()
        ));

        let mac = "https://github.com/adoptium/temurin21-binaries/releases/download/jdk-21.0.13.1%2B2/OpenJDK21U-jdk_aarch64_mac_hotspot_21.0.13.1_2.tar.gz";
        assert!(
            n.download_candidates(mac)
                .iter()
                .any(|u| u.starts_with("https://mirrors.tuna.tsinghua.edu.cn/Adoptium/21/jdk/aarch64/mac/"))
        );

        // 非 release 形态 / 非 Temurin 仓库不生成候选
        assert!(
            tuna_adoptium_candidate(
                &url::Url::parse("https://github.com/adoptium/temurin21-binaries/archive/refs/tags/x.zip").unwrap()
            )
            .is_none()
        );
        assert!(
            tuna_adoptium_candidate(
                &url::Url::parse("https://github.com/BurntSushi/ripgrep/releases/download/14.1.1/x.zip").unwrap()
            )
            .is_none()
        );
    }

    /// 非白名单域名不重写
    #[test]
    fn test_mirror_excluded() {
        let mut n = NetworkConfig::default();
        n.github_download_mirror = Some("https://gh-proxy.com/".to_string());
        assert_eq!(
            n.download_candidates("https://nodejs.org/dist/v20/node.zip"),
            vec!["https://nodejs.org/dist/v20/node.zip".to_string()]
        );
        // evil-github.com 这类前缀伪装不命中（host 精确比对）
        assert_eq!(
            n.download_candidates("https://evil-github.com/a.zip"),
            vec!["https://evil-github.com/a.zip".to_string()]
        );
    }

    /// 畸形 URL 不 panic 原样返回
    #[test]
    fn test_mirror_malformed() {
        let mut n = NetworkConfig::default();
        n.github_download_mirror = Some("https://gh-proxy.com/".to_string());
        assert_eq!(n.download_candidates("not a url"), vec!["not a url".to_string()]);
    }
}

#[cfg(test)]
mod reset_tests {
    use super::*;

    fn find<'a>(config: &'a SdkmConfig, name: &str) -> &'a SdkConfig {
        config.sdks.iter().find(|s| s.name == name).expect("builtin sdk missing")
    }

    /// reset 目标解析：network / network.<key> / sdks / sdk.<name> / sdk.<name>.<field>
    #[test]
    fn parse_reset_target_variants() {
        assert!(matches!(parse_reset_target("network").unwrap(), ResetTarget::Network));
        assert!(matches!(parse_reset_target("sdks").unwrap(), ResetTarget::Sdks));
        assert!(matches!(
            parse_reset_target("network.github_download_mirror").unwrap(),
            ResetTarget::NetworkKey(ConfigKey::NetworkGithubDownloadMirror)
        ));
        assert!(matches!(parse_reset_target("sdk.maven").unwrap(), ResetTarget::Sdk(n) if n == "maven"));
        assert!(matches!(
            parse_reset_target("sdk.maven.download_url").unwrap(),
            ResetTarget::SdkField { name, field: SdkField::DownloadUrl } if name == "maven"
        ));
        // 非网络/非 SDK 字段不属于 reset 目标
        assert!(parse_reset_target("symlink_dir").is_err());
        assert!(parse_reset_target("sdk.maven.extra_vars.JAVA_HOME").is_err());
        assert!(parse_reset_target("network.proxy.extra").is_err());
    }

    /// network 全组恢复：连通性设置回到默认，凭据 github_token 保留
    #[test]
    fn reset_network_keeps_token() {
        let mut config = SdkmConfig::default();
        config.network.proxy = Some("http://127.0.0.1:7890".to_string());
        config.network.ssl_verify = false;
        config.network.connect_timeout = 5;
        config.network.cache_ttl_secs = 0;
        config.network.github_token = Some("ghp_xxx".to_string());
        config.network.github_download_mirror = Some("https://my-mirror.example/".to_string());

        config.apply_reset(&ResetTarget::Network, true).unwrap();

        assert!(config.network.proxy.is_none());
        assert!(config.network.ssl_verify);
        assert_eq!(config.network.connect_timeout, 30);
        assert_eq!(config.network.cache_ttl_secs, 3600);
        assert_eq!(config.network.github_token.as_deref(), Some("ghp_xxx"));
        assert_eq!(
            config.network.github_download_mirror.as_deref(),
            Some(DEFAULT_CN_GITHUB_MIRRORS)
        );

        // 非中国大陆：镜像默认关闭
        let mut non_cn = SdkmConfig::default();
        non_cn.network.github_download_mirror = Some("https://my-mirror.example/".to_string());
        non_cn
            .apply_reset(&ResetTarget::NetworkKey(ConfigKey::NetworkGithubDownloadMirror), false)
            .unwrap();
        assert!(non_cn.network.github_download_mirror.is_none());
    }

    /// 单键 reset：token 可单独清除，其他键不受影响
    #[test]
    fn reset_single_network_key() {
        let mut config = SdkmConfig::default();
        config.network.github_token = Some("ghp_xxx".to_string());
        config.network.proxy = Some("http://127.0.0.1:7890".to_string());

        config
            .apply_reset(&ResetTarget::NetworkKey(ConfigKey::NetworkGithubToken), true)
            .unwrap();

        assert!(config.network.github_token.is_none());
        assert_eq!(config.network.proxy.as_deref(), Some("http://127.0.0.1:7890"));
    }

    /// 整条 SDK reset：源地址/附加项恢复种子默认，current_version 保留
    #[test]
    fn reset_sdk_entry_restores_seed_and_keeps_current_version() {
        let mut config = SdkmConfig::default();
        let sdk = config.sdks.iter_mut().find(|s| s.name == "maven").unwrap();
        sdk.download_url = Some("https://my.example/maven.zip".to_string());
        sdk.version_url = None;
        sdk.bin_dir = Some("wrong".to_string());
        sdk.current_version = Some("3.9.9".to_string());

        config.apply_reset(&ResetTarget::Sdk("maven".to_string()), true).unwrap();

        let seed = find_seed("maven").unwrap();
        let maven = find(&config, "maven");
        assert_eq!(maven.download_url.as_deref(), seed.download_url);
        assert_eq!(maven.version_url.as_deref(), Some(seed.version_url));
        assert_eq!(maven.bin_dir.as_deref(), seed.bin_dir);
        assert_eq!(maven.current_version.as_deref(), Some("3.9.9"));
    }

    /// sdks 整组：内置 SDK 全部回种子默认，自定义条目跳过，current_version 保留
    #[test]
    fn reset_sdks_skips_custom_and_keeps_current_version() {
        let mut config = SdkmConfig::default();
        for sdk in &mut config.sdks {
            if sdk.name == "maven" || sdk.name == "node" {
                sdk.download_url = Some("https://my.example/x.zip".to_string());
            }
        }
        let maven = config.sdks.iter_mut().find(|s| s.name == "maven").unwrap();
        maven.current_version = Some("3.9.9".to_string());
        config.sdks.push(SdkConfig::new(
            "mytool".to_string(),
            String::new(),
            "https://my.example/mytool.zip".to_string(),
            None,
        ));

        config.apply_reset(&ResetTarget::Sdks, true).unwrap();

        assert_eq!(
            find(&config, "maven").download_url.as_deref(),
            find_seed("maven").unwrap().download_url
        );
        assert_eq!(
            find(&config, "node").download_url.as_deref(),
            find_seed("node").unwrap().download_url
        );
        assert_eq!(find(&config, "maven").current_version.as_deref(), Some("3.9.9"));
        // 自定义 SDK 原样保留
        assert_eq!(
            find(&config, "mytool").download_url.as_deref(),
            Some("https://my.example/mytool.zip")
        );
    }

    /// 单字段 reset + 校验：自定义 SDK 无默认可恢复；current_version 拒绝 reset
    #[test]
    fn reset_sdk_field_validations() {
        let mut config = SdkmConfig::default();
        let maven = config.sdks.iter_mut().find(|s| s.name == "maven").unwrap();
        maven.download_url = Some("https://my.example/maven.zip".to_string());

        config
            .apply_reset(
                &ResetTarget::SdkField {
                    name: "maven".to_string(),
                    field: SdkField::DownloadUrl,
                },
                true,
            )
            .unwrap();
        assert_eq!(
            find(&config, "maven").download_url.as_deref(),
            find_seed("maven").unwrap().download_url
        );

        // 自定义 SDK 无种子默认
        config
            .sdks
            .push(SdkConfig::new("mytool".to_string(), String::new(), String::new(), None));
        assert!(config.reset_watched_keys(&ResetTarget::Sdk("mytool".to_string())).is_err());

        // current_version 是运行状态，不允许 reset
        assert!(
            config
                .reset_watched_keys(&ResetTarget::SdkField {
                    name: "maven".to_string(),
                    field: SdkField::CurrentVersion,
                })
                .is_err()
        );
    }

    /// 读取时补全：缺失内置 SDK 补条目；老配置缺失的新源地址字段补种子值；用户改过的值保留
    #[test]
    fn merge_seed_defaults_fills_missing_only() {
        let mut config = SdkmConfig::default();
        config.sdks.retain(|s| s.name != "uv");
        let maven = config.sdks.iter_mut().find(|s| s.name == "maven").unwrap();
        maven.version_url = None;
        maven.version_fallback_url = None;
        maven.download_url = Some("https://my.example/maven.zip".to_string());

        assert!(config.merge_seed_defaults());
        assert!(config.sdks.iter().any(|s| s.name == "uv"));

        let seed = find_seed("maven").unwrap();
        let maven = find(&config, "maven");
        assert_eq!(maven.version_url.as_deref(), Some(seed.version_url));
        assert_eq!(maven.version_fallback_url.as_deref(), seed.version_fallback_url);
        // 用户自定义的下载源不被覆盖
        assert_eq!(maven.download_url.as_deref(), Some("https://my.example/maven.zip"));

        // 幂等：再跑无改动
        assert!(!config.merge_seed_defaults());
    }

    #[test]
    fn merge_seed_defaults_preserves_explicit_empty_strings() {
        let mut config = SdkmConfig::default();
        let maven = config.sdks.iter_mut().find(|s| s.name == "maven").unwrap();
        maven.version_fallback_url = None;
        maven.download_fallback_url = Some(String::new());

        assert!(config.merge_seed_defaults());

        let seed = find_seed("maven").unwrap();
        let maven = find(&config, "maven");
        assert_eq!(maven.version_fallback_url.as_deref(), seed.version_fallback_url);
        // 空串是显式关闭备源，不能被种子回填
        assert_eq!(maven.download_fallback_url.as_deref(), Some(""));
    }
}

#[cfg(test)]
mod log_tests {
    use super::*;
    use crate::report::NullSink;

    /// log.level 键：解析、校验归一化、get/list 可见
    #[test]
    fn log_level_key_normalizes_and_lists() {
        let mut config = SdkmConfig::default();
        assert_eq!(config.get_value(&ConfigKey::LogLevel).unwrap(), "info");
        assert!(matches!(parse_config_key("log_level").unwrap(), ConfigKey::LogLevel));

        let validated = validate_by_type("DEBUG", &ValueType::LogLevel).unwrap();
        config.apply_set_value(&ConfigKey::LogLevel, validated);
        assert_eq!(config.log_level, "debug");
        assert!(config.list_all_values().iter().any(|(k, v)| k == "log_level" && v == "debug"));

        assert!(validate_by_type("noisy", &ValueType::LogLevel).is_err());
        assert!(validate_by_type("", &ValueType::LogLevel).is_err());
        // warning 是 warn 的合法别名（与 SDKM_LOG 环境变量解析一致）
        assert_eq!(validate_by_type("WARNING", &ValueType::LogLevel).unwrap().into_string(), "warn");
    }

    /// log_level 不允许删除（恢复默认走 config set）
    #[test]
    fn log_level_is_not_deletable() {
        let mut config = SdkmConfig::default();
        let before = config.log_level.clone();
        assert!(config.delete_value(&ConfigKey::LogLevel, &NullSink).is_err());
        assert_eq!(config.log_level, before);
    }
}
