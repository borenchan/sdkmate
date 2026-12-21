//! 设置页：顶部 tab 锚点 + 纵向堆叠分区（p4 设计图）。
//!
//! - tab 栏只做锚点导航，内容全部纵向排列，默认展示第一个 tab，向下滚动看到其余分区；
//! - 界面偏好即时写入 `gui.toml`（语言/主题/默认页面/密度）；
//! - SDKM 环境 / SDK 源为“可选保存”：点保存才写 config.toml，可重新加载放弃修改。

use crate::app::{
    GuiApp, SetDefaultDiagnostics, SetDefaultOverview, SetDefaultProjects, SetDefaultSdk, SetDefaultSettings,
    SetLogLevel,
};
use crate::components::{BtnSize, BtnVariant, btn, card, empty_state, pager, pill, sdk_icon};
use crate::data::{SdkSourceEntry, TaskId};
use crate::i18n::Lang;
use crate::prefs::{GuiDensity, GuiLang, GuiThemeMode, card_pad, density, set_density};
use crate::theme::tokens;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdkm_core::config::parse_github_mirrors;
use sdkm_util::builtin::is_builtin_sdk;
use sdkm_util::logging::LOG_LEVELS;

/// 每页条数
const PAGE_SIZE: usize = 10;

/// 自定义 SDK 占位符文档（环境变量值支持的 {sdk_dir} 等占位符说明）
const PLACEHOLDER_DOC_URL: &str = "https://github.com/borenchan/sdkmate/blob/master/docs/custom-sdk.md#%E8%B7%AF%E5%BE%84%E7%B1%BB%E5%8D%A0%E4%BD%8D%E7%AC%A6%E7%94%A8%E4%BA%8E%E7%8E%AF%E5%A2%83%E5%8F%98%E9%87%8F%E5%80%BC";

/// SDK 源草稿（弹窗修改，列表底部统一保存；仅内置 SDK）
#[derive(Debug, Clone)]
pub struct SourceDraft {
    pub name: String,
    pub version_url: String,
    pub version_fallback_url: String,
    pub download_url: String,
    pub download_fallback_url: String,
    /// 二进制子目录（空串 = 根目录，仅自定义 SDK 可编辑）
    pub bin_dir: String,
    /// 环境变量表（仅自定义 SDK 可编辑）
    pub extra_vars: Vec<(String, String)>,
    /// 额外 PATH 条目（仅自定义 SDK 可编辑）
    pub extra_paths: Vec<String>,
}

/// 设置页状态
pub struct SettingsState {
    /// 网络表单（ConfigLoad 回填）
    pub proxy: Entity<InputState>,
    pub timeout: Entity<InputState>,
    pub ttl: Entity<InputState>,
    pub token: Entity<InputState>,
    /// GitHub 镜像源草稿标签（保存时按逗号拼接回原字符串配置项）
    pub mirrors: Vec<String>,
    /// 新增镜像源输入框
    pub mirror_input: Entity<InputState>,
    pub ssl_verify: bool,
    /// 表单是否已回填（首次进入时加载）
    pub loaded: bool,
    /// 符号链接目录（只读展示，浏览后写 config.toml）
    pub symlink_dir: String,
    pub picking_symlink: bool,
    /// 日志级别（config.toml 顶层 log_level，下拉选中即写盘）
    pub log_level: String,
    /// SDK 源草稿（4 个地址）
    pub sources: Vec<SourceDraft>,
    pub source_search: Entity<InputState>,
    pub source_keyword: String,
    pub source_page: usize,
    /// 源编辑弹窗缓冲
    pub edit_v: Entity<InputState>,
    pub edit_vfb: Entity<InputState>,
    pub edit_d: Entity<InputState>,
    pub edit_dfb: Entity<InputState>,
    pub edit_bin: Entity<InputState>,
    /// 环境变量行缓冲（key/value 各一个输入框；仅自定义 SDK 弹窗显示）
    pub edit_vars: Vec<(Entity<InputState>, Entity<InputState>)>,
    /// 额外 PATH 行缓冲
    pub edit_paths: Vec<Entity<InputState>>,
    /// 分区滚动句柄（tab 点击锚点跳转）
    pub scroll: ScrollHandle,
    /// 当前 tab 高亮（只影响样式，内容始终全部渲染）
    pub tab: usize,
    /// 自定义 SDK 新增表单展开
    pub add_open: bool,
    pub new_name: Entity<InputState>,
    pub new_version_url: Entity<InputState>,
    pub new_download_url: Entity<InputState>,
    pub new_bin_dir: Entity<InputState>,
}

/// 解析镜像源配置串为去重标签列表（与 core 的分隔/URL 校验规则一致）
fn mirror_tags(raw: &str) -> Vec<String> {
    let mut tags = Vec::new();
    for m in parse_github_mirrors(raw) {
        if !tags.contains(&m) {
            tags.push(m);
        }
    }
    tags
}

/// 把输入草稿中的有效镜像追加进标签列表（忽略非法地址与重复项），返回是否有新增
fn append_mirrors(existing: &mut Vec<String>, draft: &str) -> bool {
    let before = existing.len();
    for m in parse_github_mirrors(draft) {
        if !existing.contains(&m) {
            existing.push(m);
        }
    }
    existing.len() > before
}

impl SettingsState {
    pub fn new(window: &mut Window, cx: &mut Context<GuiApp>, lang: &'static crate::i18n::Lang) -> Self {
        let proxy = cx.new(|cx| InputState::new(window, cx).placeholder(lang.settings.proxy_placeholder));
        let timeout = cx.new(|cx| InputState::new(window, cx));
        let ttl = cx.new(|cx| InputState::new(window, cx));
        let token = cx.new(|cx| InputState::new(window, cx));
        let mirror_input = cx.new(|cx| InputState::new(window, cx).placeholder(lang.settings.mirror_ph));
        let source_search = cx.new(|cx| InputState::new(window, cx).placeholder("SDK..."));
        let edit_v = cx.new(|cx| InputState::new(window, cx));
        let edit_vfb = cx.new(|cx| InputState::new(window, cx));
        let edit_d = cx.new(|cx| InputState::new(window, cx));
        let edit_dfb = cx.new(|cx| InputState::new(window, cx));
        let edit_bin = cx.new(|cx| InputState::new(window, cx).placeholder("bin"));
        let new_name = cx.new(|cx| InputState::new(window, cx).placeholder(lang.settings.new_name_placeholder));
        let new_version_url = cx.new(|cx| InputState::new(window, cx).placeholder("https://.../releases"));
        let new_download_url = cx.new(|cx| InputState::new(window, cx).placeholder("https://.../{version}/..."));
        let new_bin_dir = cx.new(|cx| InputState::new(window, cx).placeholder("bin"));
        Self {
            proxy,
            timeout,
            ttl,
            token,
            mirrors: Vec::new(),
            mirror_input,
            ssl_verify: true,
            loaded: false,
            symlink_dir: String::new(),
            picking_symlink: false,
            log_level: "info".to_string(),
            sources: Vec::new(),
            source_search,
            source_keyword: String::new(),
            source_page: 0,
            edit_v,
            edit_vfb,
            edit_d,
            edit_dfb,
            edit_bin,
            edit_vars: Vec::new(),
            edit_paths: Vec::new(),
            scroll: ScrollHandle::new(),
            tab: 0,
            add_open: false,
            new_name,
            new_version_url,
            new_download_url,
            new_bin_dir,
        }
    }

    /// 应用网络配置回填
    #[allow(clippy::too_many_arguments)]
    pub fn apply_values(
        &mut self,
        proxy: String,
        ssl_verify: bool,
        timeout: u32,
        ttl: u32,
        token: String,
        mirror: String,
        symlink_dir: String,
        log_level: String,
        window: &mut Window,
        cx: &mut Context<GuiApp>,
    ) {
        self.proxy.update(cx, |s, cx| s.set_value(&proxy, window, cx));
        self.timeout.update(cx, |s, cx| s.set_value(timeout.to_string(), window, cx));
        self.ttl.update(cx, |s, cx| s.set_value(ttl.to_string(), window, cx));
        self.token.update(cx, |s, cx| s.set_value(&token, window, cx));
        // 与 core 相同的分隔/URL 校验规则拆成去重标签
        self.mirrors = mirror_tags(&mirror);
        self.ssl_verify = ssl_verify;
        self.symlink_dir = symlink_dir;
        self.log_level = log_level;
        self.loaded = true;
    }

    /// 添加镜像源标签：忽略空值、非法地址与重复项，有新增时清空输入框
    pub fn add_mirror(&mut self, window: &mut Window, cx: &mut Context<GuiApp>) {
        let draft = self.mirror_input.read(cx).value().trim().to_string();
        if append_mirrors(&mut self.mirrors, &draft) {
            self.mirror_input.update(cx, |s, cx| s.set_value("", window, cx));
        }
        cx.notify();
    }

    /// 输入草稿是否可添加（含至少一个有效且未存在的镜像）
    pub fn can_add_mirror(&self, cx: &App) -> bool {
        let value = self.mirror_input.read(cx).value();
        parse_github_mirrors(value.as_ref()).iter().any(|m| !self.mirrors.contains(m))
    }

    /// 语言切换后刷新常驻输入框占位符
    pub fn refresh_lang(&mut self, lang: &'static Lang, window: &mut Window, cx: &mut Context<GuiApp>) {
        self.proxy
            .update(cx, |s, cx| s.set_placeholder(lang.settings.proxy_placeholder, window, cx));
        self.new_name
            .update(cx, |s, cx| s.set_placeholder(lang.settings.new_name_placeholder, window, cx));
        self.mirror_input
            .update(cx, |s, cx| s.set_placeholder(lang.settings.mirror_ph, window, cx));
    }

    /// 应用 SDK 源回填：重建草稿列表
    pub fn apply_sources(&mut self, items: Vec<SdkSourceEntry>, window: &mut Window, cx: &mut Context<GuiApp>) {
        self.sources = items
            .into_iter()
            .map(|e| SourceDraft {
                name: e.name,
                version_url: e.version_url.unwrap_or_default(),
                version_fallback_url: e.version_fallback_url.unwrap_or_default(),
                download_url: e.download_url.unwrap_or_default(),
                download_fallback_url: e.download_fallback_url.unwrap_or_default(),
                bin_dir: e.bin_dir.unwrap_or_default(),
                extra_vars: e.extra_vars,
                extra_paths: e.extra_paths,
            })
            .collect();
        self.source_keyword.clear();
        self.source_page = 0;
        self.source_search.update(cx, |s, cx| s.set_value("", window, cx));
    }

    /// 按关键字过滤后的内置 SDK 源草稿（保留原索引，便于弹窗回写）
    ///
    /// 与自定义 SDK 卡互斥：这里只保留种子表里的内置 SDK，自定义条目归自定义卡管理。
    fn filtered_sources(&self) -> Vec<(usize, &SourceDraft)> {
        let kw = self.source_keyword.to_lowercase();
        self.sources
            .iter()
            .enumerate()
            .filter(|(_, s)| is_builtin_sdk(&s.name))
            .filter(|(_, s)| kw.is_empty() || s.name.to_lowercase().contains(&kw))
            .collect()
    }
}

/// 设置页 tab（标签固定带“设置”二字，按设计图顺序）
fn tab_labels(t: &crate::i18n::Lang) -> [(&'static str, IconName); 4] {
    [
        (t.settings.tab_interface, IconName::Monitor),
        (t.settings.tab_env, IconName::Globe),
        (t.settings.tab_sources, IconName::Package),
        (t.settings.tab_custom, IconName::Puzzle),
    ]
}

/// tab 对应的分区索引（内容卡顺序：界面/网络/日志/目录/源/自定义）
const TAB_SECTION: [usize; 4] = [0, 1, 4, 5];

/// 渲染设置页（tab 锚点栏 + 单一滚动容器堆叠全部分区）
pub fn render(app: &GuiApp, cx: &Context<GuiApp>) -> impl IntoElement {
    let t = app.lang;
    let theme = cx.theme();
    let st = &app.settings;
    let tabs = tab_labels(t);

    let tab_bar = h_flex()
        .id("settings-tabs")
        .gap_1()
        .border_b_1()
        .border_color(theme.border)
        .children(tabs.iter().enumerate().map(|(i, (label, icon))| {
            let selected = st.tab == i;
            let target = TAB_SECTION[i];
            h_flex()
                .id(ElementId::Name(format!("settings-tab-{i}").into()))
                .gap_2()
                .items_center()
                .px_4()
                .py_2p5()
                .cursor_pointer()
                .border_b_2()
                .when(selected, |el| el.border_color(theme.primary).text_color(theme.primary))
                .when(!selected, |el| {
                    el.border_color(theme.transparent)
                        .text_color(theme.muted_foreground)
                        .hover(|s| s.text_color(theme.foreground))
                })
                .on_click(cx.listener(move |app, _, _, cx| {
                    app.settings.tab = i;
                    app.settings.scroll.scroll_to_top_of_item(target);
                    cx.notify();
                }))
                .child(Icon::new(*icon).small())
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).child((*label).to_string()))
        }));

    // 滚动容器的直接子元素 = 6 个分区卡（顺序与 TAB_SECTION 对应）
    let sections: Vec<AnyElement> = vec![
        interface_card(app, cx).into_any_element(),
        network_card(app, cx).into_any_element(),
        general_card(app, cx).into_any_element(),
        dirs_card(app, cx).into_any_element(),
        sources_card(app, cx).into_any_element(),
        custom_card(app, cx).into_any_element(),
    ];

    let pad_x = density().page_pad_x();

    v_flex()
        .size_full()
        .gap_4()
        .child(
            v_flex()
                .gap_4()
                // 顶部区保留页面左右内边距；滚动容器铺满整宽，滚动条才能落在窗口外缘
                .px(px(pad_x))
                .child(crate::components::page_header(
                    IconName::Settings,
                    t.settings.title,
                    t.settings.subtitle,
                    cx,
                ))
                .child(tab_bar),
        )
        .child(
            // 滚动条挂在外层固定容器上（不要挂在滚动元素自身，否则会随内容一起滚走）；
            // 滚动容器铺满整宽、卡片用页内边距留白，滚动条落窗口最右缘
            v_flex()
                .id("settings-scroll-wrap")
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(
                    v_flex()
                        .id("settings-scroll")
                        .size_full()
                        .gap_4()
                        .pb_4()
                        .px(px(pad_x))
                        .overflow_y_scroll()
                        .track_scroll(&st.scroll)
                        .children(sections),
                )
                .vertical_scrollbar(&st.scroll),
        )
}

/// 分组卡头部（左图标 + 组名 + 描述）
fn group_head(icon: IconName, title: &'static str, desc: &'static str, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let tks = crate::theme::tokens(cx);
    h_flex()
        .w(px(200.))
        .flex_shrink_0()
        .gap_2()
        .items_start()
        .child(
            h_flex()
                .size(px(36.))
                .rounded(px(10.))
                .justify_center()
                .bg(tks.primary_soft_bg)
                .child(Icon::new(icon).large().text_color(tks.primary_soft_fg)),
        )
        .child(
            v_flex()
                .gap_0p5()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.foreground)
                        .child(title.to_string()),
                )
                .child(div().text_xs().text_color(theme.muted_foreground).child(desc.to_string())),
        )
}

/// 设置行（label + 描述 在左，控件在右）
fn setting_row(label: &'static str, desc: &'static str, control: impl IntoElement) -> Div {
    h_flex()
        .items_center()
        .justify_between()
        .gap_4()
        .py_1p5()
        .child(
            v_flex()
                .gap_0p5()
                .min_w_0()
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(label.to_string()))
                .child(div().text_xs().text_color(gpui_kit::rgb(0x64748b)).child(desc.to_string())),
        )
        .child(control)
}

/// 固定宽度输入容器
fn input_w(w: f32, input: impl IntoElement) -> Div {
    div().w(px(w)).child(input)
}

/// 表单字段（小标题 + 控件）
fn form_field(label: &'static str, input: impl IntoElement, w: f32, cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .gap_1()
        .w(px(w))
        .child(div().text_xs().text_color(theme.muted_foreground).child(label.to_string()))
        .child(input)
}

/// 设置分区选择 chip（选中蓝描边）
fn setting_chip<F>(
    id: &'static str,
    label: &'static str,
    selected: bool,
    icon: Option<IconName>,
    cx: &Context<GuiApp>,
    on: F,
) -> impl IntoElement
where
    F: Fn(&mut GuiApp, &mut Window, &mut Context<GuiApp>) + 'static,
{
    let theme = cx.theme();
    div()
        .id(ElementId::Name(format!("{id}-{label}").into()))
        .px_3()
        .py_1p5()
        .rounded(px(6.))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .when(selected, |el| {
            el.border_1()
                .border_color(theme.primary)
                .bg(theme.sidebar_accent)
                .text_color(theme.primary)
        })
        .when(!selected, |el| {
            el.bg(theme.popover)
                .border_1()
                .border_color(theme.border)
                .text_color(theme.foreground)
                .hover(|s| s.border_color(theme.sidebar_accent_foreground))
        })
        .on_click(cx.listener(move |app, _, window, cx| on(app, window, cx)))
        .child(
            h_flex()
                .gap_1p5()
                .items_center()
                .when_some(icon, |el, ic| {
                    el.child(Icon::new(ic).small().text_color(if selected {
                        theme.primary
                    } else {
                        theme.muted_foreground
                    }))
                })
                .child(label.to_string()),
        )
}

/// 分区卡外壳（左组头 + 右内容）
fn section_card(
    id: &'static str,
    icon: IconName,
    title: &'static str,
    desc: &'static str,
    content: impl IntoElement,
    cx: &Context<GuiApp>,
) -> Stateful<Div> {
    card(id, cx).flex().flex_col().p(px(card_pad())).child(
        h_flex()
            .gap_4()
            .items_start()
            .child(group_head(icon, title, desc, cx))
            .child(div().flex_1().min_w_0().child(content)),
    )
}

/// 默认页面下拉（选项 > 3 用下拉，替代 chip 组）
fn default_page_dropdown(app: &GuiApp) -> impl IntoElement {
    let t = app.lang;
    let current = match app.prefs.default_page.as_str() {
        "sdk" => t.common.nav_sdk,
        "projects" => t.common.nav_projects,
        "settings" => t.common.nav_settings,
        "diagnostics" => t.common.nav_diagnostics,
        _ => t.common.nav_overview,
    };
    Button::new("default-page-btn")
        .outline()
        .small()
        .w(px(160.))
        .icon(IconName::House)
        .label(current)
        .dropdown_caret(true)
        .dropdown_menu_with_anchor(Anchor::TopRight, |menu, _, _| {
            menu.menu(t.common.nav_overview, Box::new(SetDefaultOverview))
                .menu(t.common.nav_sdk, Box::new(SetDefaultSdk))
                .menu(t.common.nav_projects, Box::new(SetDefaultProjects))
                .menu(t.common.nav_settings, Box::new(SetDefaultSettings))
                .menu(t.common.nav_diagnostics, Box::new(SetDefaultDiagnostics))
        })
}

/// 界面偏好卡（语言/主题/默认页面/密度——gui.toml 即时生效）
fn interface_card(app: &GuiApp, cx: &Context<GuiApp>) -> impl IntoElement {
    let t = app.lang;

    let lang_row = setting_row(
        t.settings.lbl_lang,
        t.settings.lbl_lang_desc,
        h_flex()
            .gap_2()
            .child(setting_chip(
                "lang-zh",
                "中文",
                app.prefs.lang == GuiLang::Zh,
                None,
                cx,
                |app, window, cx| app.set_lang(GuiLang::Zh, window, cx),
            ))
            .child(setting_chip(
                "lang-en",
                "English",
                app.prefs.lang == GuiLang::En,
                None,
                cx,
                |app, window, cx| app.set_lang(GuiLang::En, window, cx),
            )),
    );

    let theme_row = setting_row(
        t.settings.lbl_theme,
        t.settings.lbl_theme_desc,
        h_flex()
            .gap_2()
            .child(setting_chip(
                "theme-light",
                t.common.theme_light,
                app.prefs.theme_mode == GuiThemeMode::Light,
                Some(IconName::Sun),
                cx,
                |app, _, cx| app.set_theme(GuiThemeMode::Light, cx),
            ))
            .child(setting_chip(
                "theme-dark",
                t.common.theme_dark,
                app.prefs.theme_mode == GuiThemeMode::Dark,
                Some(IconName::Moon),
                cx,
                |app, _, cx| app.set_theme(GuiThemeMode::Dark, cx),
            ))
            .child(setting_chip(
                "theme-system",
                t.common.theme_system,
                app.prefs.theme_mode == GuiThemeMode::System,
                Some(IconName::Monitor),
                cx,
                |app, _, cx| app.set_theme(GuiThemeMode::System, cx),
            )),
    );

    let page_row = setting_row(
        t.settings.lbl_default_page,
        t.settings.lbl_default_page_desc,
        default_page_dropdown(app),
    );

    let density_row = setting_row(
        t.settings.lbl_density,
        t.settings.lbl_density_desc,
        h_flex()
            .gap_2()
            .child(setting_chip(
                "density-standard",
                t.settings.density_standard,
                app.prefs.density == GuiDensity::Standard,
                None,
                cx,
                |app, _, cx| {
                    app.prefs.density = GuiDensity::Standard;
                    set_density(GuiDensity::Standard);
                    app.prefs.save();
                    cx.notify();
                },
            ))
            .child(setting_chip(
                "density-compact",
                t.settings.density_compact,
                app.prefs.density == GuiDensity::Compact,
                None,
                cx,
                |app, _, cx| {
                    app.prefs.density = GuiDensity::Compact;
                    set_density(GuiDensity::Compact);
                    app.prefs.save();
                    cx.notify();
                },
            )),
    );

    // 关闭到托盘开关（仅 Windows 有隐藏窗口能力，其余平台关闭即退出）
    #[cfg(windows)]
    let tray_row = setting_row(t.settings.lbl_close_to_tray, t.settings.lbl_close_to_tray_desc, {
        let theme = cx.theme();
        Switch::new("tray-toggle")
            .checked(app.prefs.close_to_tray)
            .color(theme.success)
            .accessibility_label(t.settings.lbl_close_to_tray)
            .on_click(cx.listener(|app, on, _, cx| {
                app.set_close_to_tray(*on, cx);
            }))
    });

    #[cfg(windows)]
    let rows = v_flex()
        .gap_1()
        .child(lang_row)
        .child(theme_row)
        .child(page_row)
        .child(density_row)
        // 托盘创建失败时不显示该开关（开关此时不生效，避免承诺做不到的行为）
        .when(app.tray.is_some(), |rows| rows.child(tray_row));

    #[cfg(not(windows))]
    let rows = v_flex()
        .gap_1()
        .child(lang_row)
        .child(theme_row)
        .child(page_row)
        .child(density_row);

    section_card(
        "settings-interface",
        IconName::Monitor,
        t.settings.grp_interface,
        t.settings.grp_interface_desc,
        rows,
        cx,
    )
}

/// SDKM 环境卡（网络表单 + 可选保存）
fn network_card(app: &GuiApp, cx: &Context<GuiApp>) -> impl IntoElement {
    let t = app.lang;
    let theme = cx.theme();
    let st = &app.settings;

    let content = v_flex()
        .gap_1()
        .child(setting_row(
            t.settings.lbl_proxy,
            t.settings.lbl_proxy_desc,
            input_w(420., Input::new(&st.proxy)),
        ))
        .child(setting_row(
            t.settings.lbl_ssl,
            t.settings.lbl_ssl_desc,
            Switch::new("ssl-toggle")
                .checked(st.ssl_verify)
                .color(theme.success)
                .accessibility_label(t.settings.lbl_ssl)
                .on_click(cx.listener(|app, on, _, cx| {
                    app.settings.ssl_verify = *on;
                    cx.notify();
                })),
        ))
        .child(setting_row(
            t.settings.lbl_timeout,
            t.settings.lbl_timeout_desc,
            input_w(160., Input::new(&st.timeout)),
        ))
        .child(setting_row(
            t.settings.lbl_cache_ttl,
            t.settings.lbl_cache_ttl_desc,
            input_w(160., Input::new(&st.ttl)),
        ))
        .child(setting_row(
            t.settings.lbl_token,
            t.settings.lbl_token_desc,
            input_w(420., Input::new(&st.token)),
        ))
        .child(setting_row(
            t.settings.lbl_mirror,
            t.settings.lbl_mirror_desc,
            div().w(px(420.)).child(mirror_editor(app, cx)),
        ))
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .pt_2()
                .border_t_1()
                .border_color(theme.border)
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(t.settings.save_hint.to_string()),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(btn(
                            "network-reset",
                            BtnVariant::Outline,
                            BtnSize::Small,
                            t.settings.btn_reset,
                            Some(IconName::RotateCcw),
                            false,
                            false,
                            cx.listener(|app, _, window, cx| {
                                open_reset_network_confirm(app, window, cx);
                            }),
                            cx,
                        ))
                        .child(btn(
                            "network-reload",
                            BtnVariant::Outline,
                            BtnSize::Small,
                            t.settings.btn_reload,
                            Some(IconName::RefreshCw),
                            false,
                            false,
                            cx.listener(|app, _, _, cx| {
                                app.settings.loaded = false;
                                app.dispatch(TaskId::ConfigReload, cx);
                            }),
                            cx,
                        ))
                        .child(btn(
                            "network-save",
                            BtnVariant::Primary,
                            BtnSize::Small,
                            t.settings.btn_save,
                            Some(IconName::Save),
                            false,
                            false,
                            cx.listener(|app, _, window, cx| {
                                // 保存前把输入框里尚未点添加的草稿一并收进标签
                                app.settings.add_mirror(window, cx);
                                let proxy = app.settings.proxy.read(cx).value().trim().to_string();
                                let timeout = app.settings.timeout.read(cx).value().trim().parse::<u32>().unwrap_or(30);
                                let ttl = app.settings.ttl.read(cx).value().trim().parse::<u32>().unwrap_or(3600);
                                let token = app.settings.token.read(cx).value().trim().to_string();
                                let mirror = app.settings.mirrors.join(", ");
                                let ne = |s: String| if s.is_empty() { None } else { Some(s) };
                                app.dispatch(
                                    TaskId::ConfigSaveNetwork {
                                        proxy: ne(proxy),
                                        ssl_verify: app.settings.ssl_verify,
                                        timeout,
                                        ttl,
                                        token: ne(token),
                                        mirror: Some(mirror),
                                    },
                                    cx,
                                );
                            }),
                            cx,
                        )),
                ),
        );

    section_card(
        "settings-network",
        IconName::Globe,
        t.settings.grp_network,
        t.settings.grp_network_desc,
        content,
        cx,
    )
}

/// GitHub 镜像源标签编辑器：已有镜像显示为可移除标签，下方输入框 + 添加按钮
fn mirror_editor(app: &GuiApp, cx: &Context<GuiApp>) -> impl IntoElement {
    let lang = app.lang;
    let theme = cx.theme();
    let tks = tokens(cx);
    let st = &app.settings;

    let tags: AnyElement = if st.mirrors.is_empty() {
        div()
            .text_xs()
            .text_color(theme.muted_foreground)
            .child(lang.settings.mirror_empty.to_string())
            .into_any_element()
    } else {
        h_flex()
            .flex_wrap()
            .gap_1p5()
            .children(st.mirrors.iter().enumerate().map(|(i, m)| {
                h_flex()
                    .gap_1()
                    .items_center()
                    .pl_2p5()
                    .pr_2()
                    .py_1()
                    .rounded_full()
                    .bg(tks.primary_soft_bg)
                    .border_1()
                    .border_color(theme.ring)
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(tks.primary_soft_fg)
                    .child(m.clone())
                    .child(
                        div()
                            .id(ElementId::NamedInteger("mirror-tag-x".into(), i as u64))
                            .cursor_pointer()
                            .rounded_full()
                            .hover(|s| s.text_color(theme.danger))
                            .on_click(cx.listener(move |app, _, _, cx| {
                                if i < app.settings.mirrors.len() {
                                    app.settings.mirrors.remove(i);
                                    cx.notify();
                                }
                            }))
                            .child(Icon::new(IconName::X).with_size(px(13.))),
                    )
            }))
            .into_any_element()
    };

    // 无可添加的有效镜像时按钮置灰
    let can_add = st.can_add_mirror(cx);

    v_flex().gap_2().child(tags).child(
        h_flex()
            .gap_2()
            .items_center()
            .child(div().flex_1().min_w_0().child(Input::new(&st.mirror_input).small()))
            .child(btn(
                "mirror-add",
                BtnVariant::Outline,
                BtnSize::Small,
                lang.settings.btn_add,
                Some(IconName::Plus),
                !can_add,
                false,
                cx.listener(|app, _, window, cx| app.settings.add_mirror(window, cx)),
                cx,
            )),
    )
}

/// 通用卡（config.toml 顶层配置项；日志等级下拉选中即写盘并热切换当前进程）
fn general_card(app: &GuiApp, cx: &Context<GuiApp>) -> impl IntoElement {
    let t = app.lang;

    let content = v_flex().gap_1().child(setting_row(
        t.settings.lbl_log_level,
        t.settings.lbl_log_level_desc,
        h_flex().gap_2().child(log_level_dropdown(app)).child(
            // 打开日志目录（logs/，文件管理器定位 sdkm.log）
            Button::new("open-log-dir")
                .ghost()
                .small()
                .icon(IconName::FolderOpen)
                .on_click(cx.listener(|app, _, _, cx| {
                    if let Ok(dir) = sdkm_util::logging::log_dir() {
                        let path = dir.display().to_string();
                        app.dispatch(TaskId::OpenFile { path }, cx);
                    }
                })),
        ),
    ));

    section_card(
        "settings-general",
        IconName::SlidersHorizontal,
        t.settings.grp_general,
        t.settings.grp_general_desc,
        content,
        cx,
    )
}

/// 日志级别下拉（6 档，当前项打勾；写盘成功后热切换当前进程级别）
fn log_level_dropdown(app: &GuiApp) -> impl IntoElement {
    let current = app.settings.log_level.clone();
    Button::new("log-level-btn")
        .outline()
        .small()
        .w(px(160.))
        .icon(IconName::FileText)
        .label(level_label(&current))
        .dropdown_caret(true)
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
            LOG_LEVELS.iter().fold(menu, |m, lv| {
                m.menu_with_check(level_label(lv), *lv == current, Box::new(SetLogLevel { level: lv.to_string() }))
            })
        })
}

/// 日志级别展示名（首字母大写；未知值原样展示）
fn level_label(level: &str) -> String {
    match level {
        "off" => "Off".to_string(),
        "error" => "Error".to_string(),
        "warn" => "Warn".to_string(),
        "info" => "Info".to_string(),
        "debug" => "Debug".to_string(),
        "trace" => "Trace".to_string(),
        other => other.to_string(),
    }
}

/// 目录设置卡（Home/存储只读，符号链接目录可浏览选择）
fn dirs_card(app: &GuiApp, cx: &Context<GuiApp>) -> impl IntoElement {
    let t = app.lang;
    let theme = cx.theme();
    let tks = crate::theme::tokens(cx);
    let st = &app.settings;

    let path_row = |label: &'static str, desc: &'static str, path: String, action: Option<AnyElement>| -> Div {
        setting_row(
            label,
            desc,
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .max_w(px(560.))
                        .text_sm()
                        .text_color(theme.foreground)
                        .truncate()
                        .child(path),
                )
                .children(action),
        )
    };

    let open_dir = |id: &'static str, path: String, cx: &Context<GuiApp>| {
        div()
            .id(ElementId::Name(id.into()))
            .cursor_pointer()
            .text_color(tks.primary_soft_fg)
            .hover(|s| s.text_color(theme.primary))
            .on_click(cx.listener(move |app, _, _, cx| {
                app.dispatch(TaskId::OpenFile { path: path.clone() }, cx);
            }))
            .child(Icon::new(IconName::FolderOpen).small())
            .into_any_element()
    };

    let symlink_display = if st.symlink_dir.is_empty() {
        format!("{} ({})", t.settings.symlink_follow_home, app.sys_info.home_path)
    } else {
        st.symlink_dir.clone()
    };

    let symlink_action = h_flex()
        .gap_1()
        .when(!st.symlink_dir.is_empty(), |el| {
            el.child(btn(
                "symlink-follow-home",
                BtnVariant::Ghost,
                BtnSize::Small,
                t.settings.symlink_follow_home,
                None,
                false,
                false,
                cx.listener(|app, _, _, cx| {
                    app.dispatch(TaskId::ConfigSaveSymlink { path: String::new() }, cx);
                }),
                cx,
            ))
        })
        .child(btn(
            "symlink-pick",
            BtnVariant::Outline,
            BtnSize::Small,
            t.settings.btn_browse,
            Some(IconName::FolderOpen),
            false,
            st.picking_symlink,
            cx.listener(|app, _, _, cx| {
                app.settings.picking_symlink = true;
                app.dispatch(
                    TaskId::PickSymlinkDir {
                        title: t.settings.symlink_pick_title.to_string(),
                    },
                    cx,
                );
            }),
            cx,
        ))
        .into_any_element();

    let content = v_flex()
        .gap_1()
        .child(path_row(
            t.settings.lbl_home,
            t.settings.lbl_home_desc,
            app.sys_info.home_path.clone(),
            Some(open_dir("open-home", app.sys_info.home_path.clone(), cx)),
        ))
        .child(path_row(
            t.settings.lbl_store,
            t.settings.lbl_store_desc,
            app.sys_info.store_path.clone(),
            Some(open_dir("open-store", app.sys_info.store_path.clone(), cx)),
        ))
        .child(path_row(
            t.settings.lbl_symlink,
            t.settings.lbl_symlink_desc,
            symlink_display,
            Some(symlink_action),
        ))
        .child(
            // 修改风险提示
            h_flex()
                .gap_1p5()
                .items_start()
                .pl_1()
                .child(Icon::new(IconName::CircleAlert).small().text_color(theme.warning))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.warning)
                        .child(t.settings.symlink_warning.to_string()),
                ),
        );

    section_card(
        "settings-dirs",
        IconName::FolderOpen,
        t.settings.grp_dirs_title,
        t.settings.grp_dirs_desc,
        content,
        cx,
    )
}

/// 内置 SDK 设置卡（搜索 + 分页 + 弹窗编辑 4 个地址 + 底部统一保存 + 重置）
fn sources_card(app: &GuiApp, cx: &Context<GuiApp>) -> impl IntoElement {
    let t = app.lang;
    let theme = cx.theme();
    let st = &app.settings;

    let filtered = st.filtered_sources();
    let total = filtered.len();
    let pages = total.div_ceil(PAGE_SIZE).max(1);
    let page = st.source_page.min(pages - 1);
    let page_items: Vec<(usize, &SourceDraft)> = filtered
        .iter()
        .skip(page * PAGE_SIZE)
        .take(PAGE_SIZE)
        .map(|(i, d)| (*i, *d))
        .collect();

    let show = |s: &str| -> String {
        if s.trim().is_empty() {
            "—".to_string()
        } else {
            s.to_string()
        }
    };

    let mut content = v_flex().gap_2();

    // 搜索行
    content = content.child(
        h_flex()
            .justify_between()
            .items_center()
            .gap_3()
            .child(div().w(px(220.)).child(Input::new(&st.source_search).small()))
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!("{} {}", total, t.settings.sources_count_suffix)),
            ),
    );

    if total == 0 {
        let (icon, title) = if st.source_keyword.trim().is_empty() {
            (IconName::Package, t.common.empty_list)
        } else {
            (IconName::Search, t.common.no_results)
        };
        content = content.child(empty_state(icon, title, "", cx));
    } else {
        let rows = page_items
            .iter()
            .map(|(idx, d)| {
                let idx = *idx;
                // 重置弹窗需要 'static：提前拷出名称
                let reset_name = d.name.clone();
                h_flex()
                    .id(ElementId::NamedInteger("src-row".into(), idx as u64))
                    .gap_3()
                    .items_center()
                    .py_2()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        h_flex()
                            .w(px(160.))
                            .flex_shrink_0()
                            .gap_2()
                            .items_center()
                            .child(sdk_icon(&d.name, 26., cx))
                            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(d.name.clone())),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(div().text_xs().text_color(theme.muted_foreground).truncate().child(format!(
                                "{}: {}",
                                t.settings.lbl_version_primary,
                                show(&d.version_url)
                            )))
                            .child(div().text_xs().text_color(theme.muted_foreground).truncate().child(format!(
                                "{}: {}",
                                t.settings.lbl_download_primary,
                                show(&d.download_url)
                            ))),
                    )
                    .child(btn(
                        ElementId::NamedInteger("src-reset".into(), idx as u64),
                        BtnVariant::Outline,
                        BtnSize::Small,
                        t.settings.btn_reset,
                        Some(IconName::RotateCcw),
                        false,
                        false,
                        cx.listener(move |app, _, window, cx| {
                            open_reset_sdk_confirm(app, window, cx, reset_name.clone());
                        }),
                        cx,
                    ))
                    .child(btn(
                        ElementId::NamedInteger("src-edit".into(), idx as u64),
                        BtnVariant::Outline,
                        BtnSize::Small,
                        t.settings.btn_edit,
                        Some(IconName::Pencil),
                        false,
                        false,
                        cx.listener(move |app, _, window, cx| {
                            open_source_edit(app, window, cx, idx);
                        }),
                        cx,
                    ))
            })
            .collect::<Vec<_>>();

        content = content.child(v_flex().gap_1().children(rows)).child(pager(
            "sources-pager",
            page,
            pages,
            t.common.btn_prev,
            t.common.btn_next,
            cx,
            |app, cx| {
                app.settings.source_page = app.settings.source_page.saturating_sub(1);
                cx.notify();
            },
            |app, cx| {
                app.settings.source_page += 1;
                cx.notify();
            },
        ));
    }

    // 底部提示 + 重新加载 + 统一保存（与自定义 SDK 卡共用同一份草稿；内置卡额外提供整组重置）
    content = content.child(sources_footer("sources", true, app, cx));

    section_card(
        "settings-sources",
        IconName::Package,
        t.settings.grp_sources,
        t.settings.grp_sources_desc,
        content,
        cx,
    )
}

/// 草稿底部操作条（提示 + 重新加载 + 保存）：SDK 源卡与自定义 SDK 卡共用同一份草稿数据
/// `reset_all` = 显示「重置全部内置」入口（仅内置 SDK 卡）
fn sources_footer(id: &'static str, reset_all: bool, app: &GuiApp, cx: &Context<GuiApp>) -> impl IntoElement {
    let t = app.lang;
    let theme = cx.theme();
    h_flex()
        .justify_between()
        .items_center()
        .pt_2()
        .border_t_1()
        .border_color(theme.border)
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(t.settings.sources_hint.to_string()),
        )
        .child(
            h_flex()
                .gap_2()
                .when(reset_all, |el| {
                    el.child(btn(
                        format!("{id}-reset-all"),
                        BtnVariant::Outline,
                        BtnSize::Small,
                        t.settings.btn_reset_all,
                        Some(IconName::RotateCcw),
                        false,
                        false,
                        cx.listener(|app, _, window, cx| {
                            open_reset_all_sdks_confirm(app, window, cx);
                        }),
                        cx,
                    ))
                })
                .child(btn(
                    format!("{id}-reload"),
                    BtnVariant::Outline,
                    BtnSize::Small,
                    t.settings.btn_reload,
                    Some(IconName::RefreshCw),
                    false,
                    false,
                    cx.listener(|app, _, _, cx| {
                        app.dispatch(TaskId::SdkSourcesReload, cx);
                    }),
                    cx,
                ))
                .child(btn(
                    format!("{id}-save"),
                    BtnVariant::Primary,
                    BtnSize::Small,
                    t.settings.btn_save_sources,
                    Some(IconName::Save),
                    false,
                    false,
                    cx.listener(|app, _, _, cx| {
                        let entries = app
                            .settings
                            .sources
                            .iter()
                            .map(|d| SdkSourceEntry {
                                name: d.name.clone(),
                                version_url: ne_opt(d.version_url.clone()),
                                version_fallback_url: ne_opt(d.version_fallback_url.clone()),
                                download_url: ne_opt(d.download_url.clone()),
                                download_fallback_url: ne_opt(d.download_fallback_url.clone()),
                                bin_dir: ne_opt(d.bin_dir.clone()),
                                extra_vars: d.extra_vars.clone(),
                                extra_paths: d.extra_paths.clone(),
                            })
                            .collect();
                        app.dispatch(TaskId::SdkSourcesSaveFull { entries }, cx);
                    }),
                    cx,
                )),
        )
}

fn ne_opt(s: String) -> Option<String> {
    if s.trim().is_empty() {
        None
    } else {
        Some(s.trim().to_string())
    }
}

/// 打开 SDK 源编辑弹窗（4 个地址；自定义 SDK 附带 bin_dir/环境变量/额外 PATH；确定后只写草稿，底部保存统一生效）
fn open_source_edit(app: &mut GuiApp, window: &mut Window, cx: &mut Context<GuiApp>, idx: usize) {
    let t = app.lang;
    let Some(d) = app.settings.sources.get(idx).cloned() else {
        return;
    };
    app.settings.edit_v.update(cx, |s, cx| s.set_value(&d.version_url, window, cx));
    app.settings
        .edit_vfb
        .update(cx, |s, cx| s.set_value(&d.version_fallback_url, window, cx));
    app.settings.edit_d.update(cx, |s, cx| s.set_value(&d.download_url, window, cx));
    app.settings
        .edit_dfb
        .update(cx, |s, cx| s.set_value(&d.download_fallback_url, window, cx));
    app.settings.edit_bin.update(cx, |s, cx| s.set_value(&d.bin_dir, window, cx));
    // 环境变量/额外 PATH 行缓冲按草稿重建
    app.settings.edit_vars = d
        .extra_vars
        .iter()
        .map(|(k, v)| {
            let ke = cx.new(|cx| InputState::new(window, cx).placeholder(t.settings.var_key_ph));
            let ve = cx.new(|cx| InputState::new(window, cx).placeholder(t.settings.var_val_ph));
            ke.update(cx, |s, cx| s.set_value(k, window, cx));
            ve.update(cx, |s, cx| s.set_value(v, window, cx));
            (ke, ve)
        })
        .collect();
    app.settings.edit_paths = d
        .extra_paths
        .iter()
        .map(|p| {
            let pe = cx.new(|cx| InputState::new(window, cx).placeholder(t.settings.path_ph));
            pe.update(cx, |s, cx| s.set_value(p, window, cx));
            pe
        })
        .collect();

    let view = cx.entity();
    let content_view = view.clone();
    let ok_view = view.clone();
    let title = format!("{}: {}", t.settings.source_dialog_title, d.name);
    window.open_alert_dialog(cx, move |alert, _, _cx| {
        alert
            .width(px(660.))
            .title(title.clone())
            .content({
                let view = content_view.clone();
                move |content, _, cx| {
                    // Entity 先克隆释放 cx 借用，后续 extra_rows_card 需要可变借用
                    let (edit_v, edit_vfb, edit_d, edit_dfb, edit_bin, edit_vars, edit_paths) = {
                        let st = &view.read(cx).settings;
                        (
                            st.edit_v.clone(),
                            st.edit_vfb.clone(),
                            st.edit_d.clone(),
                            st.edit_dfb.clone(),
                            st.edit_bin.clone(),
                            st.edit_vars.clone(),
                            st.edit_paths.clone(),
                        )
                    };
                    content.child(
                        v_flex()
                            .gap_3()
                            .w_full()
                            .child(form_field(t.settings.lbl_version_primary, Input::new(&edit_v), 580., cx))
                            .child(form_field(t.settings.lbl_version_fallback, Input::new(&edit_vfb), 580., cx))
                            .child(form_field(t.settings.lbl_download_primary, Input::new(&edit_d), 580., cx))
                            .child(form_field(t.settings.lbl_download_fallback, Input::new(&edit_dfb), 580., cx))
                            // 内置/自定义统一开放：二进制目录、环境变量、额外 PATH
                            .child(form_field(t.settings.lbl_bin_dir, Input::new(&edit_bin), 580., cx))
                            .child(extra_rows_card(t, &edit_vars, &edit_paths, &view, cx))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(t.settings.edit_extra_hint.to_string()),
                            )
                            .child({
                                // 占位符文档外链（点击打开浏览器）
                                let link_fg = cx.theme().link;
                                let hover_fg = cx.theme().foreground;
                                div()
                                    .id("extra-placeholder-doc")
                                    .text_xs()
                                    .text_color(link_fg)
                                    .cursor_pointer()
                                    .hover(move |s| s.text_color(hover_fg))
                                    .on_click(|_, _, cx| cx.open_url(PLACEHOLDER_DOC_URL))
                                    .child(t.settings.placeholder_doc_link.to_string())
                            })
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(t.settings.source_dialog_hint.to_string()),
                            ),
                    )
                }
            })
            .confirm()
            .ok_text(t.common.btn_save)
            .cancel_text(t.common.btn_cancel)
            .on_ok({
                let view = ok_view.clone();
                move |_, _, cx| {
                    let values = {
                        let app = view.read(cx);
                        let st = &app.settings;
                        let vars = st
                            .edit_vars
                            .iter()
                            .map(|(k, v)| {
                                (k.read(cx).value().trim().to_string(), v.read(cx).value().trim().to_string())
                            })
                            .filter(|(k, _)| !k.is_empty())
                            // 同名变量保留最后一行，与落库 HashMap 语义一致，避免草稿显示与实际保存不一致
                            .fold(Vec::new(), |mut acc: Vec<(String, String)>, (k, v)| {
                                if let Some(slot) = acc.iter_mut().find(|(ek, _)| *ek == k) {
                                    slot.1 = v;
                                } else {
                                    acc.push((k, v));
                                }
                                acc
                            });
                        let paths = st
                            .edit_paths
                            .iter()
                            .map(|p| p.read(cx).value().trim().to_string())
                            .filter(|p| !p.is_empty())
                            .collect::<Vec<_>>();
                        (
                            st.edit_v.read(cx).value().to_string(),
                            st.edit_vfb.read(cx).value().to_string(),
                            st.edit_d.read(cx).value().to_string(),
                            st.edit_dfb.read(cx).value().to_string(),
                            st.edit_bin.read(cx).value().trim().to_string(),
                            vars,
                            paths,
                        )
                    };
                    view.update(cx, |app, _cx| {
                        if let Some(d) = app.settings.sources.get_mut(idx) {
                            d.version_url = values.0;
                            d.version_fallback_url = values.1;
                            d.download_url = values.2;
                            d.download_fallback_url = values.3;
                            d.bin_dir = values.4;
                            d.extra_vars = values.5;
                            d.extra_paths = values.6;
                        }
                    });
                    true
                }
            })
    });
}

/// 环境变量/额外 PATH 的动态行编辑区（弹窗内；增删行直接改草稿缓冲 Vec）
fn extra_rows_card(
    t: &crate::i18n::Lang,
    vars: &[(Entity<InputState>, Entity<InputState>)],
    paths: &[Entity<InputState>],
    view: &Entity<GuiApp>,
    cx: &mut App,
) -> AnyElement {
    // 词条值本身是 &'static str，提前提出供 'static 闭包捕获
    let add_label = t.settings.btn_add_row;
    let var_key_ph = t.settings.var_key_ph;
    let var_val_ph = t.settings.var_val_ph;
    let path_ph = t.settings.path_ph;
    v_flex()
        .gap_2()
        .rounded(px(8.))
        .border_1()
        .border_color(cx.theme().border)
        .p_2()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .child(t.settings.lbl_extra_vars.to_string()),
        )
        .children(
            vars.iter()
                .enumerate()
                .map(|(i, (k, v))| {
                    let view = view.clone();
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(Input::new(k).small().flex_1())
                        .child(Input::new(v).small().flex_1())
                        .child(btn(
                            ("var-del", i),
                            BtnVariant::Danger,
                            BtnSize::Small,
                            "",
                            Some(IconName::Trash),
                            false,
                            false,
                            move |_, _, cx| {
                                view.update(cx, |app, cx| {
                                    if i < app.settings.edit_vars.len() {
                                        app.settings.edit_vars.remove(i);
                                    }
                                    cx.notify();
                                });
                            },
                            cx,
                        ))
                })
                .collect::<Vec<_>>(),
        )
        .child({
            let view = view.clone();
            btn(
                "var-add",
                BtnVariant::Outline,
                BtnSize::Small,
                add_label,
                Some(IconName::Plus),
                false,
                false,
                move |_, window, cx| {
                    let ke = cx.new(|cx| InputState::new(window, cx).placeholder(var_key_ph));
                    let ve = cx.new(|cx| InputState::new(window, cx).placeholder(var_val_ph));
                    view.update(cx, |app, cx| {
                        app.settings.edit_vars.push((ke, ve));
                        cx.notify();
                    });
                },
                cx,
            )
        })
        .child(
            div()
                .mt_2()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .child(t.settings.lbl_extra_paths.to_string()),
        )
        .children(
            paths
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let view = view.clone();
                    h_flex().gap_2().items_center().child(Input::new(p).small().flex_1()).child(btn(
                        ("path-del", i),
                        BtnVariant::Danger,
                        BtnSize::Small,
                        "",
                        Some(IconName::Trash),
                        false,
                        false,
                        move |_, _, cx| {
                            view.update(cx, |app, cx| {
                                if i < app.settings.edit_paths.len() {
                                    app.settings.edit_paths.remove(i);
                                }
                                cx.notify();
                            });
                        },
                        cx,
                    ))
                })
                .collect::<Vec<_>>(),
        )
        .child({
            let view = view.clone();
            btn(
                "path-add",
                BtnVariant::Outline,
                BtnSize::Small,
                add_label,
                Some(IconName::Plus),
                false,
                false,
                move |_, window, cx| {
                    let pe = cx.new(|cx| InputState::new(window, cx).placeholder(path_ph));
                    view.update(cx, |app, cx| {
                        app.settings.edit_paths.push(pe);
                        cx.notify();
                    });
                },
                cx,
            )
        })
        .into_any_element()
}

/// 自定义 SDK 卡（列表 + 编辑/移除 + 新增表单）
fn custom_card(app: &GuiApp, cx: &Context<GuiApp>) -> impl IntoElement {
    let t = app.lang;
    let theme = cx.theme();
    let tks = crate::theme::tokens(cx);
    let st = &app.settings;

    let customs: Vec<_> = app.sdk_rows.iter().flatten().filter(|it| !it.is_builtin).collect();

    let mut content = v_flex().gap_2().child(
        h_flex()
            .justify_between()
            .items_center()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(t.settings.custom_sdk_desc.to_string()),
            )
            .child(btn(
                "custom-add-toggle",
                BtnVariant::Outline,
                BtnSize::Small,
                t.settings.btn_add_custom,
                Some(IconName::Plus),
                false,
                false,
                cx.listener(|app, _, _, cx| {
                    app.settings.add_open = !app.settings.add_open;
                    cx.notify();
                }),
                cx,
            )),
    );

    // 新增表单（带必填标识）
    if st.add_open {
        content = content.child(
            v_flex()
                .gap_2()
                .rounded(px(8.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.muted)
                .p_3()
                .child(
                    h_flex()
                        .gap_3()
                        .child(form_field(
                            t.settings.new_name_required,
                            Input::new(&st.new_name).small(),
                            140.,
                            cx,
                        ))
                        .child(form_field(
                            t.settings.new_version_url,
                            Input::new(&st.new_version_url).small(),
                            300.,
                            cx,
                        ))
                        .child(form_field(
                            t.settings.new_bin_dir,
                            Input::new(&st.new_bin_dir).small(),
                            100.,
                            cx,
                        )),
                )
                .child(form_field(
                    t.settings.new_download_url,
                    Input::new(&st.new_download_url).small(),
                    560.,
                    cx,
                ))
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(t.settings.required_hint.to_string()),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .child(btn(
                                    "custom-add-cancel",
                                    BtnVariant::Ghost,
                                    BtnSize::Small,
                                    t.common.btn_cancel,
                                    None,
                                    false,
                                    false,
                                    cx.listener(|app, _, _, cx| {
                                        app.settings.add_open = false;
                                        cx.notify();
                                    }),
                                    cx,
                                ))
                                .child(btn(
                                    "custom-add-submit",
                                    BtnVariant::Primary,
                                    BtnSize::Small,
                                    t.settings.btn_add,
                                    Some(IconName::Plus),
                                    false,
                                    false,
                                    cx.listener(|app, _, window, cx| {
                                        let name = app.settings.new_name.read(cx).value().trim().to_string();
                                        if name.is_empty() {
                                            app.notify_error(t.settings.name_required, window, cx);
                                            return;
                                        }
                                        let vurl = ne_opt(app.settings.new_version_url.read(cx).value().to_string());
                                        let durl = ne_opt(app.settings.new_download_url.read(cx).value().to_string());
                                        let bin = ne_opt(app.settings.new_bin_dir.read(cx).value().to_string());
                                        app.settings.add_open = false;
                                        app.dispatch(
                                            TaskId::ConfigAddSdk {
                                                name,
                                                version_url: vurl,
                                                download_url: durl,
                                                bin_dir: bin,
                                            },
                                            cx,
                                        );
                                    }),
                                    cx,
                                )),
                        ),
                ),
        );
    }

    // 已注册自定义 SDK 列表
    if customs.is_empty() {
        content = content.child(
            v_flex()
                .items_center()
                .py_6()
                .gap_1()
                .child(
                    Icon::new(IconName::Puzzle)
                        .with_size(px(36.))
                        .text_color(theme.muted_foreground),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(t.settings.custom_empty.to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(t.settings.custom_empty_desc.to_string()),
                ),
        );
    } else {
        let rows = customs
            .iter()
            .enumerate()
            .map(|(i, it)| {
                let name = it.name.clone();
                let edit_name = name.clone();
                h_flex()
                    .id(ElementId::NamedInteger("custom-row".into(), i as u64))
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .child(sdk_icon(&it.name, 32., cx))
                    .child(
                        // SDK 名可收缩截断：长名称不把右侧按钮挤出行
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.foreground)
                            .min_w_0()
                            .truncate()
                            .child(it.name.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(crate::i18n::sdk_desc(&it.name, app.prefs.lang)),
                    )
                    .when(it.installed, |el| {
                        el.child(pill(t.overview.status_installed, tks.success_bg, tks.success_fg))
                    })
                    .child(
                        h_flex()
                            .ml_auto()
                            .gap_2()
                            .child(btn(
                                ElementId::NamedInteger("custom-edit".into(), i as u64),
                                BtnVariant::Outline,
                                BtnSize::Small,
                                t.settings.btn_edit,
                                Some(IconName::Pencil),
                                false,
                                false,
                                cx.listener(move |app, _, window, cx| {
                                    if let Some(idx) = app.settings.sources.iter().position(|d| d.name == edit_name) {
                                        open_source_edit(app, window, cx, idx);
                                    }
                                }),
                                cx,
                            ))
                            .child(btn(
                                ElementId::NamedInteger("custom-remove".into(), i as u64),
                                BtnVariant::Danger,
                                BtnSize::Small,
                                t.settings.btn_remove,
                                Some(IconName::Trash),
                                false,
                                false,
                                cx.listener(move |app, _, window, cx| {
                                    open_remove_confirm(app, window, cx, name.clone());
                                }),
                                cx,
                            )),
                    )
            })
            .collect::<Vec<_>>();
        content = content.child(v_flex().gap_1().children(rows));
    }

    // 底部提示 + 重新加载 + 保存（与内置 SDK 卡共用同一份草稿）
    content = content.child(sources_footer("custom", false, app, cx));

    section_card(
        "settings-custom",
        IconName::Puzzle,
        t.settings.tab_custom,
        t.settings.custom_sdk_desc,
        content,
        cx,
    )
}

/// 网络设置恢复默认确认弹窗
fn open_reset_network_confirm(app: &mut GuiApp, window: &mut Window, cx: &mut Context<GuiApp>) {
    let t = app.lang;
    let tx = app.tx.clone();
    window.open_alert_dialog(cx, move |alert, _, _| {
        alert
            .title(t.settings.reset_network_title.to_string())
            .description(t.settings.reset_network_desc)
            .confirm()
            .ok_text(t.settings.btn_reset)
            .cancel_text(t.common.btn_cancel)
            .ok_variant(ButtonVariant::Danger)
            .on_ok({
                let tx = tx.clone();
                move |_, _, _| {
                    crate::data::spawn_task(tx.clone(), TaskId::ConfigResetNetwork);
                    true
                }
            })
    });
}

/// 全部内置 SDK 恢复默认确认弹窗
fn open_reset_all_sdks_confirm(app: &mut GuiApp, window: &mut Window, cx: &mut Context<GuiApp>) {
    let t = app.lang;
    let tx = app.tx.clone();
    window.open_alert_dialog(cx, move |alert, _, _| {
        alert
            .title(t.settings.reset_all_title.to_string())
            .description(t.settings.reset_all_desc)
            .confirm()
            .ok_text(t.settings.btn_reset)
            .cancel_text(t.common.btn_cancel)
            .ok_variant(ButtonVariant::Danger)
            .on_ok({
                let tx = tx.clone();
                move |_, _, _| {
                    crate::data::spawn_task(tx.clone(), TaskId::ConfigResetAllSdks);
                    true
                }
            })
    });
}

/// 单个内置 SDK 恢复默认确认弹窗
fn open_reset_sdk_confirm(app: &mut GuiApp, window: &mut Window, cx: &mut Context<GuiApp>, name: String) {
    let t = app.lang;
    let tx = app.tx.clone();
    let title = format!("{}: {name}", t.settings.reset_sdk_title);
    window.open_alert_dialog(cx, move |alert, _, _| {
        alert
            .title(title.clone())
            .description(t.settings.reset_sdk_desc)
            .confirm()
            .ok_text(t.settings.btn_reset)
            .cancel_text(t.common.btn_cancel)
            .ok_variant(ButtonVariant::Danger)
            .on_ok({
                let tx = tx.clone();
                let name = name.clone();
                move |_, _, _| {
                    crate::data::spawn_task(tx.clone(), TaskId::ConfigResetSdk { name: name.clone() });
                    true
                }
            })
    });
}

/// 移除自定义 SDK 确认弹窗
fn open_remove_confirm(app: &mut GuiApp, window: &mut Window, cx: &mut Context<GuiApp>, name: String) {
    let t = app.lang;
    let tx = app.tx.clone();
    let title = format!("{}: {name}", t.settings.btn_remove);
    let desc = t.settings.custom_sdk_desc;
    window.open_alert_dialog(cx, move |alert, _, _| {
        alert
            .title(title.clone())
            .description(desc)
            .confirm()
            .ok_text(t.settings.btn_remove)
            .cancel_text(t.common.btn_cancel)
            .ok_variant(ButtonVariant::Danger)
            .on_ok({
                let tx = tx.clone();
                let name = name.clone();
                move |_, _, _| {
                    crate::data::spawn_task(tx.clone(), TaskId::ConfigRemoveSdk { name: name.clone() });
                    true
                }
            })
    });
}

#[cfg(test)]
mod tests {
    use super::{append_mirrors, mirror_tags};

    #[test]
    fn mirror_tags_split_trim_dedupe() {
        assert_eq!(
            mirror_tags("https://a.example/, https://b.example/  https://a.example/"),
            vec!["https://a.example/".to_string(), "https://b.example/".to_string()]
        );
    }

    #[test]
    fn mirror_tags_ignore_invalid_urls() {
        assert!(mirror_tags("not-a-url, ,  ").is_empty());
        assert_eq!(
            mirror_tags("not-a-url, https://ok.example/"),
            vec!["https://ok.example/".to_string()]
        );
    }

    #[test]
    fn append_mirrors_adds_only_new_valid() {
        let mut tags = vec!["https://a.example/".to_string()];
        assert!(!append_mirrors(&mut tags, "https://a.example/"));
        assert!(!append_mirrors(&mut tags, "not-a-url"));
        assert!(append_mirrors(&mut tags, "https://b.example/, https://a.example/"));
        assert_eq!(tags, vec!["https://a.example/".to_string(), "https://b.example/".to_string()]);
    }
}
