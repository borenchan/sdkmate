//! 通用 + 导航文案

/// 通用文案
pub struct CommonLang {
    pub app_subtitle: &'static str,
    pub nav_overview: &'static str,
    pub nav_sdk: &'static str,
    pub nav_projects: &'static str,
    pub nav_settings: &'static str,
    pub nav_diagnostics: &'static str,
    pub running: &'static str,
    pub lang_name: &'static str,
    pub theme_light: &'static str,
    pub theme_dark: &'static str,
    pub theme_system: &'static str,
    pub btn_cancel: &'static str,
    pub btn_ok: &'static str,
    pub btn_confirm: &'static str,
    pub btn_save: &'static str,
    pub btn_refresh: &'static str,
    pub btn_prev: &'static str,
    pub btn_next: &'static str,
    pub loading: &'static str,
    pub empty_list: &'static str,
    pub no_results: &'static str,
    pub op_running: &'static str,
    pub busy_hint: &'static str,
    pub op_done: &'static str,
    pub op_failed: &'static str,
    pub err_title: &'static str,
    pub retry: &'static str,
    /// 托盘菜单：打开主界面
    pub tray_open: &'static str,
    /// 托盘菜单：直达设置页
    pub tray_settings: &'static str,
    /// 托盘菜单：快速切换版本
    pub tray_switch: &'static str,
    /// 托盘菜单：重启应用
    pub tray_restart: &'static str,
    /// 托盘菜单：退出
    pub tray_quit: &'static str,
}

/// 简体中文
pub const ZH: CommonLang = CommonLang {
    app_subtitle: "SDK 版本管理器",
    nav_overview: "概览",
    nav_sdk: "SDK管理",
    nav_projects: "项目管理",
    nav_settings: "设置",
    nav_diagnostics: "诊断与维护",
    running: "运行正常",
    lang_name: "中文",
    theme_light: "浅色",
    theme_dark: "深色",
    theme_system: "跟随系统",
    btn_cancel: "取消",
    btn_ok: "确定",
    btn_confirm: "确认",
    btn_save: "保存",
    btn_refresh: "刷新",
    btn_prev: "上一页",
    btn_next: "下一页",
    loading: "加载中...",
    empty_list: "暂无数据",
    no_results: "无匹配结果",
    op_running: "正在执行",
    busy_hint: "有操作正在进行，请稍后再试",
    op_done: "完成",
    op_failed: "失败",
    err_title: "出错了",
    retry: "重试",
    tray_open: "打开主界面",
    tray_settings: "设置",
    tray_switch: "快速切换",
    tray_restart: "重启应用",
    tray_quit: "退出 sdkm",
};

/// English
pub const EN: CommonLang = CommonLang {
    app_subtitle: "SDK Manager",
    nav_overview: "Overview",
    nav_sdk: "SDK Manager",
    nav_projects: "Projects",
    nav_settings: "Settings",
    nav_diagnostics: "Diagnostics",
    running: "Running",
    lang_name: "English",
    theme_light: "Light",
    theme_dark: "Dark",
    theme_system: "System",
    btn_cancel: "Cancel",
    btn_ok: "OK",
    btn_confirm: "Confirm",
    btn_save: "Save",
    btn_refresh: "Refresh",
    btn_prev: "Prev",
    btn_next: "Next",
    loading: "Loading...",
    empty_list: "No data",
    no_results: "No results",
    op_running: "Running",
    busy_hint: "Another operation is in progress; try again later",
    op_done: "Done",
    op_failed: "Failed",
    err_title: "Error",
    retry: "Retry",
    tray_open: "Open Main Window",
    tray_settings: "Settings",
    tray_switch: "Quick Switch",
    tray_restart: "Restart App",
    tray_quit: "Quit sdkm",
};

/// 内置 SDK 一句话简介（GUI 展示用，中文 ≤10 字；与种子表同名对齐）
const BUILTIN_DESCS: &[(&str, &str, &str)] = &[
    ("java", "Java 开发工具包", "Java Development Kit"),
    ("node", "JS 运行时", "JavaScript runtime"),
    ("python", "Python 解释器", "Python interpreter"),
    ("go", "Go 语言工具链", "Go toolchain"),
    ("flutter", "跨平台 UI 框架", "Cross-platform UI toolkit"),
    ("deno", "JS/TS 运行时", "JS/TS runtime"),
    ("maven", "Java 构建工具", "Java build tool"),
    ("gradle", "自动化构建工具", "Build automation tool"),
    ("cmake", "跨平台构建工具", "Cross-platform build system"),
    ("uv", "Python 包管理器", "Python package manager"),
    ("bun", "JS 运行时与工具", "JS runtime & toolkit"),
    ("pnpm", "Node 包管理器", "Node package manager"),
    ("helm", "K8s 包管理器", "Kubernetes package manager"),
    ("terraform", "基础设施即代码", "Infrastructure as code"),
    ("packer", "镜像构建工具", "Machine image builder"),
    ("golangci-lint", "Go 代码检查", "Go linter runner"),
    ("just", "命令运行器", "Command runner"),
    ("task", "任务运行器", "Task runner"),
    ("watchexec", "文件变更执行", "Run commands on file changes"),
    ("helmfile", "Helm 批量部署", "Declarative Helm deploys"),
    ("ripgrep", "极速文本搜索", "Fast text search"),
    ("fzf", "模糊查找器", "Fuzzy finder"),
    ("lazygit", "Git 终端界面", "Terminal UI for Git"),
    ("gh", "GitHub CLI", "GitHub CLI"),
    ("k9s", "K8s 终端管理", "Kubernetes terminal UI"),
    ("claude-code", "Claude 编码助手", "Claude coding agent"),
    ("fd", "极速文件查找", "Fast file finder"),
    ("bat", "带高亮的 cat", "cat with syntax highlighting"),
    ("eza", "现代 ls 替代", "Modern ls replacement"),
    ("delta", "Git 差异美化", "Git diff viewer"),
    ("starship", "跨 Shell 提示符", "Cross-shell prompt"),
    ("lazydocker", "Docker 终端界面", "Terminal UI for Docker"),
    ("stern", "K8s 日志聚合", "Kubernetes log tailing"),
    ("dive", "镜像分层分析", "Docker image explorer"),
    ("grpcurl", "gRPC 调试工具", "gRPC debugging tool"),
    ("temporal", "工作流引擎", "Workflow engine"),
    ("age", "文件加密工具", "File encryption tool"),
    ("codex", "OpenAI 编码助手", "OpenAI coding agent"),
    ("opencode", "AI 编码助手", "AI coding agent"),
    ("pi", "AI 编码助手", "AI coding agent"),
    ("tomcat", "Java Web 容器", "Java web container"),
    ("caddy", "自动 HTTPS 服务器", "Web server with auto HTTPS"),
    ("traefik", "云原生反向代理", "Cloud-native reverse proxy"),
    ("etcd", "分布式键值存储", "Distributed key-value store"),
    ("consul", "服务发现与配置", "Service discovery & config"),
    ("vault", "密钥安全管理", "Secrets management"),
    ("duckdb", "嵌入式分析数据库", "Embedded analytics database"),
    ("nacos", "注册与配置中心", "Service registry & config"),
];

/// SDK 类型描述（GUI 文案，非统计数据）
///
/// 内置 SDK 全部登记一句话简介；未登记的内置回退「内置 SDK」，自定义统一「自定义 SDK」。
pub fn sdk_desc(name: &str, lang: crate::prefs::GuiLang) -> &'static str {
    use sdkm_util::builtin::find_seed;
    let zh = matches!(lang, crate::prefs::GuiLang::Zh);
    if let Some((_, zh_desc, en_desc)) = BUILTIN_DESCS.iter().find(|(n, _, _)| *n == name) {
        return if zh { zh_desc } else { en_desc };
    }
    match name {
        "docker" => {
            if zh {
                "容器化工具"
            } else {
                "Container Tool"
            }
        }
        "git" => {
            if zh {
                "版本控制工具"
            } else {
                "Version Control"
            }
        }
        _ if find_seed(name).is_some() => {
            if zh {
                "内置 SDK"
            } else {
                "Built-in SDK"
            }
        }
        _ => {
            if zh {
                "自定义 SDK"
            } else {
                "Custom SDK"
            }
        }
    }
}
