//! 版本模糊匹配 / 各 SDK 版本发现文案

use super::{Msg, msg};

// ── fuzzy ──

pub fn version_not_found_suggest(input: &str, suggest: &str) -> Msg {
    Msg {
        en: format!("version '{input}' not found in available versions, did you mean '{suggest}'?"),
        zh: format!("未找到版本 '{input}'，是否想找 '{suggest}'？"),
    }
}

pub fn version_not_found(input: &str) -> Msg {
    Msg {
        en: format!("version '{input}' not found in available versions"),
        zh: format!("可用版本中未找到 '{input}'"),
    }
}

pub fn unknown_java_vendor(alias: &str) -> Msg {
    Msg {
        en: format!("unknown Java vendor '{alias}'. Valid: tem/temurin, zulu, amzn/corretto, librca/liberica"),
        zh: format!("未知的 Java 供应商 '{alias}'。可选：tem/temurin、zulu、amzn/corretto、librca/liberica"),
    }
}

pub fn missing_version_after_at() -> Msg {
    msg("missing version after '@' (e.g. `zulu@17`)", "'@' 后缺少版本号（如 `zulu@17`）")
}

pub fn conflicting_vendor(input: &str, at_vendor: &str, suffix_vendor: &str) -> Msg {
    Msg {
        en: format!("conflicting vendor spec in '{input}': '@{at_vendor}' vs '-{suffix_vendor}'"),
        zh: format!("'{input}' 中的供应商写法冲突：'@{at_vendor}' 与 '-{suffix_vendor}'"),
    }
}

pub fn vendor_no_versions(input: &str, vendor: &str, installed: &str, suggest: &str) -> Msg {
    Msg {
        en: format!("version '{input}' not found: no installed versions for vendor '{vendor}'{installed}{suggest}"),
        zh: format!("未找到版本 '{input}'：供应商 '{vendor}' 没有已安装版本{installed}{suggest}"),
    }
}

pub fn vendor_installed_list(list: &str) -> Msg {
    Msg {
        en: format!(" (installed: {list})"),
        zh: format!("（已安装：{list}）"),
    }
}

pub fn vendor_try_suggest(v: &str) -> Msg {
    Msg {
        en: format!(", try '{v}'"),
        zh: format!("，可尝试 '{v}'"),
    }
}

pub fn other_vendors_suggest(e: &str, others: &str, suggest: &str) -> Msg {
    Msg {
        en: format!("{e}; other vendors installed: {others} (try '{suggest}')"),
        zh: format!("{e}；其他供应商已安装：{others}（可尝试 '{suggest}'）"),
    }
}

pub fn matched_not_in_pool() -> Msg {
    msg(
        "matched version not found in candidate pool (internal error)",
        "匹配到的版本不在候选池中（内部错误）",
    )
}

// ── discovery ──

pub fn java_invalid_version(input: &str) -> Msg {
    Msg {
        en: format!(
            "'{input}' is not a valid Java version, use a major like 21, exact like 21.0.13, or vendor form like 21-zulu / zulu@21"
        ),
        zh: format!(
            "'{input}' 不是有效的 Java 版本，可用主版本（如 21）、精确版本（如 21.0.13）或供应商写法（如 21-zulu / zulu@21）"
        ),
    }
}

pub fn java_no_builds(vendor: &str, major: u32, os: &str, arch: &str) -> Msg {
    Msg {
        en: format!(
            "[Java version resolve] no {vendor} {major} builds for {os} {arch} — the vendor doesn't ship this version for this platform; try another version or vendor"
        ),
        zh: format!(
            "[Java 版本解析] {vendor} {major} 没有 {os} {arch} 平台的构建 — 该供应商未为此平台发布该版本；请换版本或供应商"
        ),
    }
}

pub fn java_matched_not_in_vendor(version: &str) -> Msg {
    Msg {
        en: format!("[Java version resolve] matched version '{version}' not found in vendor list (internal error)"),
        zh: format!("[Java 版本解析] 匹配到的版本 '{version}' 不在供应商列表中（内部错误）"),
    }
}

pub fn java_majors_fallback(e: &str) -> Msg {
    Msg {
        en: format!("[java] failed to fetch available releases, using default LTS majors: {e}"),
        zh: format!("[java] 拉取可用版本失败，使用默认 LTS 主版本列表：{e}"),
    }
}

pub fn java_all_vendors_failed(errors: &str) -> Msg {
    Msg {
        en: format!("[Java version lookup] all vendor sources failed: {errors}"),
        zh: format!("[Java 版本查询] 全部供应商源失败：{errors}"),
    }
}

pub fn java_one_vendor_failed(e: &str) -> Msg {
    Msg {
        en: format!("[java] one vendor source failed, skipping: {e}"),
        zh: format!("[java] 一个供应商源失败，已跳过：{e}"),
    }
}

pub fn java_task_join_failed(e: &str) -> Msg {
    Msg {
        en: format!("task join failed: {e}"),
        zh: format!("后台任务失败：{e}"),
    }
}

pub fn java_unsupported_arch(arch: &str) -> Msg {
    Msg {
        en: format!("[Java version resolve] unsupported arch '{arch}' for vendor APIs"),
        zh: format!("[Java 版本解析] 供应商 API 不支持架构 '{arch}'"),
    }
}

pub fn corretto_no_win_arm() -> Msg {
    msg(
        "[Java version resolve] Corretto does not publish Windows aarch64 builds; try another vendor (tem/zulu/librca)",
        "[Java 版本解析] Corretto 不发布 Windows aarch64 构建；请换供应商（tem/zulu/librca）",
    )
}

pub fn tomcat_no_versions(root: &str) -> Msg {
    Msg {
        en: format!(
            "[Tomcat version lookup] no tomcat versions found at {root} — the mirror must expose an Apache-style HTML directory listing"
        ),
        zh: format!("[Tomcat 版本查询] {root} 未找到任何 tomcat 版本 — 镜像必须提供 Apache 风格的 HTML 目录列表"),
    }
}

pub fn tomcat_matched_not_in_entries() -> Msg {
    msg(
        "[Tomcat version lookup] matched version not found in entries (internal error)",
        "[Tomcat 版本查询] 匹配到的版本不在条目中（内部错误）",
    )
}

pub fn generic_parser_unreachable() -> Msg {
    msg(
        "this SDK uses a dedicated multi-request discovery path; the generic parser is unreachable",
        "该 SDK 使用专属的多请求版本发现路径，不应进入通用解析器",
    )
}

pub fn parse_failed(label: &str, what: &str) -> Msg {
    Msg {
        en: format!("[{label}] failed to parse {what}"),
        zh: format!("[{}] 解析{what}失败", label_zh(label)),
    }
}

/// 诊断标签的中文对照（错误串前缀；未收录的标签原样保留）
fn label_zh(label: &str) -> &str {
    match label {
        "Java version lookup" => "Java 版本查询",
        "Java version resolve" => "Java 版本解析",
        "Tomcat version lookup" => "Tomcat 版本查询",
        "Node version lookup" => "Node 版本查询",
        "Python version sniff" => "Python 版本探测",
        "Maven version lookup" => "Maven 版本查询",
        "Gradle version lookup" => "Gradle 版本查询",
        "Go version lookup" => "Go 版本查询",
        "Flutter version lookup" => "Flutter 版本查询",
        "GitHub Releases" => "GitHub Releases",
        other => other,
    }
}

pub fn maven_no_stable() -> Msg {
    msg(
        "[Maven version lookup] no stable versions found in maven-metadata.xml",
        "[Maven 版本查询] maven-metadata.xml 中没有稳定版本",
    )
}

pub fn gradle_no_stable() -> Msg {
    msg(
        "[Gradle version lookup] no stable Gradle versions found in version data",
        "[Gradle 版本查询] 版本数据中没有稳定的 Gradle 版本",
    )
}

pub fn not_flat_string_array() -> Msg {
    msg("not a flat string array", "不是扁平的字符串数组")
}

pub fn not_object_array() -> Msg {
    msg("not an object array with version field", "不是含 version 字段的对象数组")
}

pub fn python_unsupported_platform(os: &str, arch: &str) -> Msg {
    Msg {
        en: format!("Unsupported platform for python-build-standalone: os={os}, arch={arch}"),
        zh: format!("python-build-standalone 不支持该平台：os={os}，arch={arch}"),
    }
}

pub fn github_releases_parse_failed() -> Msg {
    msg(
        "[GitHub Releases] failed to parse releases JSON",
        "[GitHub Releases] 解析 releases JSON 失败",
    )
}

pub fn uv_unsupported_platform(triple: &str) -> Msg {
    Msg {
        en: format!("[Python version sniff] unsupported platform '{triple}' for uv metadata"),
        zh: format!("[Python 版本探测] uv 元数据不支持平台 '{triple}'"),
    }
}

pub fn flutter_unsupported_platform(os: &str, arch: &str) -> Msg {
    Msg {
        en: format!("[Flutter version lookup] Flutter does not publish official archives for os='{os}' arch='{arch}'"),
        zh: format!("[Flutter 版本查询] Flutter 未发布 os='{os}' arch='{arch}' 的官方归档"),
    }
}

pub fn flutter_no_stable(os: &str, arch: &str) -> Msg {
    Msg {
        en: format!("[Flutter version lookup] no stable Flutter archive found for os='{os}' arch='{arch}'"),
        zh: format!("[Flutter 版本查询] 未找到 os='{os}' arch='{arch}' 的稳定版 Flutter 归档"),
    }
}

pub fn custom_sdk_parse_failed() -> Msg {
    msg(
        "[Custom SDK version validate] failed to auto-parse version data from configured version_url.              Supported formats: flat string array, objects with 'version' field, or GitHub Releases array",
        "[自定义 SDK 版本校验] 无法自动解析所配置 version_url 的版本数据。支持的格式：扁平字符串数组、含 'version' 字段的对象数组、GitHub Releases 数组",
    )
}

pub fn python_not_json() -> Msg {
    msg(
        "[Python version sniff] response is not valid JSON",
        "[Python 版本探测] 响应不是有效的 JSON",
    )
}
