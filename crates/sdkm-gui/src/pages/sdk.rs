//! SDK 管理页：搜索 + 筛选 + 公共 SDK 表格 + 右侧版本管理详情（切换/卸载/导入 + 进度）
//!
//! SDK 行数据与概览页共用（app.sdk_rows）；安装走「安装新版本」tab 的远程列表
//! （点列表行安装，元数据已解析，直接 install + 进度事件驱动进度条）；卸载内联确认条。

use crate::app::GuiApp;
use crate::components::{
    BtnSize, BtnVariant, SdkTableAction, btn, card, empty_state, filter_chip, fmt_bytes, pager, pill, pill_dot,
    sdk_icon, sdk_table, segmented_tabs,
};
use crate::data::{RemoteItem, SdkListItem, TaskId};
use crate::i18n::Lang;
use crate::prefs::card_pad;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::Path;

/// SDK 列表筛选
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SdkFilter {
    All,
    Installed,
    RemoteSupported,
    LocalOnly,
    Custom,
}

/// 详情页版本 tab
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionTab {
    Local,
    Remote,
}

/// 每页条数
const PAGE_SIZE: usize = 10;
/// 远程版本每页条数
const REMOTE_PAGE_SIZE: usize = 6;

/// 导入确认弹窗当前选中的方式（弹窗局部状态，cell 共享；确认时读取）
#[derive(Clone)]
struct ImportModeCell(std::rc::Rc<std::cell::Cell<sdkm_core::import::ImportMode>>);

/// SDK 管理页状态（SDK 行在 app.sdk_rows 共享；此处只管筛选/选中/详情交互）
pub struct SdkPageState {
    /// 搜索框
    pub search: Entity<InputState>,
    pub keyword: String,
    pub filter: SdkFilter,
    /// 选中项（app.sdk_rows 全量索引）
    pub selected: Option<usize>,
    /// 版本管理 tab（本地/远程）
    pub version_tab: VersionTab,
    /// 远程版本列表（按需加载）
    pub remote: Option<Vec<RemoteItem>>,
    /// 远程列表加载中
    pub remote_loading: bool,
    /// 手动刷新得到的当前选中 SDK 占用（不覆盖概览统计）
    pub selected_size: Option<(String, u64)>,
    /// 操作执行中（禁用冲突按钮）
    pub busy: bool,
    /// 手动刷新页面数据中（按钮显示 loading）
    pub refreshing: bool,
    /// 导入本地版本：目录选择中（禁用导入按钮，避免叠加系统弹窗）
    pub import_picking: bool,
    /// 导入本地版本：点击导入时锁定的 SDK 名（选择框期间切换选中不影响目标）
    pub import_sdk: Option<String>,
    /// 当前页（每页 8 条）
    pub page: usize,
    /// 远程版本搜索框
    pub remote_search: Entity<InputState>,
    pub remote_keyword: String,
    pub remote_page: usize,
}

impl SdkPageState {
    pub fn new(window: &mut Window, cx: &mut Context<GuiApp>, lang: &'static crate::i18n::Lang) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(lang.sdk.search_placeholder));
        Self {
            search,
            keyword: String::new(),
            filter: SdkFilter::All,
            selected: None,
            version_tab: VersionTab::Local,
            remote: None,
            remote_loading: false,
            selected_size: None,
            busy: false,
            refreshing: false,
            import_picking: false,
            import_sdk: None,
            page: 0,
            remote_search: cx.new(|cx| InputState::new(window, cx).placeholder(lang.sdk.remote_search_placeholder)),
            remote_keyword: String::new(),
            remote_page: 0,
        }
    }

    /// 语言切换后刷新常驻搜索框占位符
    pub fn refresh_lang(&mut self, lang: &'static Lang, window: &mut Window, cx: &mut Context<GuiApp>) {
        self.search
            .update(cx, |s, cx| s.set_placeholder(lang.sdk.search_placeholder, window, cx));
        self.remote_search
            .update(cx, |s, cx| s.set_placeholder(lang.sdk.remote_search_placeholder, window, cx));
    }

    /// 应用远程列表结果（当前选中匹配检查在 app.handle_event 完成）
    pub fn apply_remote(
        &mut self,
        result: Result<Vec<RemoteItem>, String>,
        window: &mut Window,
        cx: &mut Context<GuiApp>,
    ) {
        match result {
            Ok(items) => self.remote = Some(items),
            Err(_) => self.remote = Some(Vec::new()),
        }
        self.remote_loading = false;
        self.remote_page = 0;
        self.remote_keyword.clear();
        self.remote_search.update(cx, |s, cx| s.set_value("", window, cx));
    }

    /// 按筛选与关键字过滤（返回 (全量索引, 行) 对，保持索引对齐）
    fn filtered<'a>(&self, rows: &'a [SdkListItem]) -> Vec<(usize, &'a SdkListItem)> {
        let kw = self.keyword.to_lowercase();
        rows.iter()
            .enumerate()
            .filter(|(_, it)| match self.filter {
                SdkFilter::All => true,
                SdkFilter::Installed => it.installed,
                SdkFilter::RemoteSupported => it.has_version_url,
                SdkFilter::LocalOnly => !it.has_version_url,
                SdkFilter::Custom => !it.is_builtin,
            })
            .filter(|(_, it)| kw.is_empty() || it.name.to_lowercase().contains(&kw))
            .collect()
    }

    /// 刷新后按 SDK 名称恢复选中项；原选中项不存在时回到当前筛选下的第一项
    pub fn reconcile_rows(&mut self, rows: &[SdkListItem], previous: Option<&str>) {
        let visible = self.filtered(rows);
        if visible.is_empty() {
            self.selected = None;
            self.page = 0;
            self.remote = None;
            self.remote_loading = false;
            self.remote_keyword.clear();
            return;
        }
        let position = previous
            .and_then(|name| visible.iter().position(|(_, it)| it.name == name))
            .unwrap_or(0);
        let selected = visible[position].0;
        let changed = self.selected != Some(selected);
        self.selected = Some(selected);
        self.page = position / PAGE_SIZE;
        if changed {
            self.remote = None;
            self.remote_loading = false;
            self.remote_keyword.clear();
            self.remote_page = 0;
        }
    }

    fn count(&self, rows: Option<&Vec<SdkListItem>>, f: SdkFilter) -> usize {
        rows.map(|rows| {
            rows.iter()
                .filter(|it| match f {
                    SdkFilter::All => true,
                    SdkFilter::Installed => it.installed,
                    SdkFilter::RemoteSupported => it.has_version_url,
                    SdkFilter::LocalOnly => !it.has_version_url,
                    SdkFilter::Custom => !it.is_builtin,
                })
                .count()
        })
        .unwrap_or(0)
    }
}

/// 渲染 SDK 管理页（顶部操作行 + 筛选 + 表格 + 右详情）
pub fn render(app: &GuiApp, cx: &Context<GuiApp>) -> impl IntoElement {
    let t = app.lang;
    let theme = cx.theme();
    let state = &app.sdk_page;

    // ── 顶部操作行：搜索 + 刷新 + 安装 SDK ──
    let toolbar = h_flex()
        .gap_3()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(Input::new(&state.search).prefix(Icon::new(IconName::Search).small())),
        )
        .child(btn(
            "sdk-refresh",
            BtnVariant::Ghost,
            BtnSize::Medium,
            "",
            (!app.sdk_page.refreshing).then_some(IconName::RefreshCw),
            app.sdk_page.busy || app.sdk_page.refreshing,
            app.sdk_page.refreshing,
            cx.listener(|app, _, window, cx| {
                app.refresh_sdk_page(window, cx);
            }),
            cx,
        ))
        .child(btn(
            "sdk-add-custom",
            BtnVariant::Primary,
            BtnSize::Medium,
            t.sdk.btn_add_custom,
            Some(IconName::Plus),
            false,
            false,
            cx.listener(open_add_custom_dialog),
            cx,
        ));

    // ── 筛选 chips ──
    let chips = filter_tabs(app, cx);

    // ── 表格（公共组件，行点击选中）──
    let table_card = card("sdk-table", cx)
        .flex()
        .flex_col()
        .p(px(card_pad()))
        .gap_3()
        .flex_1()
        .min_w_0()
        .child(chips)
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(match app.sdk_rows.as_ref() {
                    None => v_flex()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .child(
                            h_flex().gap_2().items_center().child(Spinner::new().small()).child(
                                div()
                                    .text_sm()
                                    .text_color(theme.muted_foreground)
                                    .child(t.common.loading.to_string()),
                            ),
                        )
                        .into_any_element(),
                    Some(rows) if state.filtered(rows).is_empty() => {
                        empty_state(IconName::SearchX, t.common.empty_list, t.sdk.search_placeholder, cx)
                            .into_any_element()
                    }
                    Some(rows) => {
                        let filtered = state.filtered(rows);
                        let total = filtered.len();
                        let pages = total.div_ceil(PAGE_SIZE).max(1);
                        let page = state.page.min(pages - 1);
                        let start = page * PAGE_SIZE;
                        let slice = &filtered[start..(start + PAGE_SIZE).min(total)];
                        v_flex()
                            .gap_2()
                            .child(sdk_table(app, slice, SdkTableAction::Select, cx))
                            .when(pages > 1, |el| {
                                el.child(crate::components::pager(
                                    "sdk-pager",
                                    page,
                                    pages,
                                    t.common.btn_prev,
                                    t.common.btn_next,
                                    cx,
                                    |app, cx| {
                                        app.sdk_page.page = app.sdk_page.page.saturating_sub(1);
                                        cx.notify();
                                    },
                                    |app, cx| {
                                        app.sdk_page.page += 1;
                                        cx.notify();
                                    },
                                ))
                            })
                            .into_any_element()
                    }
                })
                .when(app.sdk_page.refreshing && app.sdk_rows.is_some(), |el| {
                    el.child(
                        v_flex()
                            .absolute()
                            .inset_0()
                            .items_center()
                            .justify_center()
                            .rounded(px(8.))
                            .bg(theme.popover)
                            .child(
                                h_flex().gap_2().items_center().child(Spinner::new().small()).child(
                                    div()
                                        .text_sm()
                                        .text_color(theme.muted_foreground)
                                        .child(t.sdk.refreshing.to_string()),
                                ),
                            ),
                    )
                }),
        );

    // ── 右详情 ──
    let detail_card = card("sdk-detail", cx)
        .flex()
        .flex_col()
        .p(px(card_pad()))
        .gap_3()
        // 弹性宽度：约占内容区 28%，窗口越宽详情越宽；420px 保底（版本行单行放得下
        // 「版本名 + 使用中/软链接徽标 + 切换/卸载」）、520px 封顶，
        // 小窗不挤压表格、全屏不至于一条窄柱（列表 flex_1 吃掉其余空间）
        .w(gpui::DefiniteLength::Fraction(0.28))
        .min_w(px(420.))
        .max_w(px(520.))
        .flex_shrink_0()
        .child(
            match state.selected.and_then(|i| app.sdk_rows.as_ref().and_then(|r| r.get(i))) {
                None => empty_state(IconName::MousePointerClick, t.common.empty_list, "", cx).into_any_element(),
                Some(row) => sdk_detail(app, row, cx).into_any_element(),
            },
        );

    v_flex()
        .gap_3()
        .child(toolbar)
        .child(h_flex().gap_4().items_start().child(table_card).child(detail_card))
}

/// 筛选 chips 行（真实计数 + 选中蓝底）
fn filter_tabs(app: &GuiApp, cx: &Context<GuiApp>) -> impl IntoElement {
    let t = app.lang;

    let defs = [
        (SdkFilter::All, t.overview.filter_all),
        (SdkFilter::Installed, t.overview.filter_installed),
        (SdkFilter::RemoteSupported, t.overview.filter_remote),
        (SdkFilter::LocalOnly, t.overview.filter_local_only),
        (SdkFilter::Custom, t.overview.filter_custom),
    ];

    defs.iter().fold(h_flex().gap_2(), |acc, (f, label)| {
        let f = *f;
        let selected = app.sdk_page.filter == f;
        let count = app.sdk_page.count(app.sdk_rows.as_ref(), f);
        acc.child(filter_chip(
            ElementId::Name(format!("sdk-tab-{:?}", f).into()),
            format!("{label} ({count})"),
            selected,
            cx.listener(move |app, _, _, cx| {
                app.sdk_page.filter = f;
                app.sdk_page.page = 0;
                cx.notify();
            }),
            cx,
        ))
    })
}

/// 右侧详情面板（行数据来自共享 sdk_rows）
fn sdk_detail(app: &GuiApp, it: &SdkListItem, cx: &Context<GuiApp>) -> AnyElement {
    let t = app.lang;
    let theme = cx.theme();
    let tks = crate::theme::tokens(cx);

    let mut col = v_flex().gap_3();

    // ── SDK 头部 ──
    let (tag_bg, tag_fg) = if it.installed {
        (tks.success_bg, tks.success_fg)
    } else {
        (theme.muted, theme.muted_foreground)
    };
    col = col.child(
        h_flex()
            .gap_3()
            .items_center()
            .child(sdk_icon(&it.name, 44., cx))
            .child(
                v_flex()
                    .gap_0p5()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.foreground)
                            .child(it.name.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(crate::i18n::sdk_desc(&it.name, app.prefs.lang)),
                    ),
            )
            .child(div().ml_auto().child(pill_dot(
                if it.installed {
                    t.overview.status_installed
                } else {
                    t.overview.status_not_installed
                },
                if it.installed {
                    theme.success
                } else {
                    theme.muted_foreground
                },
                tag_bg,
                tag_fg,
            ))),
    );

    // ── 当前激活版本卡（版本号 + 全局 tag；切换入口在版本行）──
    col = col.child(
        v_flex()
            .gap_1p5()
            .rounded(px(8.))
            .bg(theme.muted)
            .p_3()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(t.sdk.current_active.to_string()),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        // 长版本号截断，避免顶掉“全局”标签
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.foreground)
                            .min_w_0()
                            .truncate()
                            .child(it.current.clone().unwrap_or_else(|| "—".into())),
                    )
                    .when(it.current.is_some(), |el| {
                        el.child(pill(t.sdk.scope_global, tks.primary_soft_bg, tks.primary_soft_fg))
                    }),
            )
            .when(it.current.is_some(), |el| {
                let home_dir = app.sys_info.home_path.clone();
                let link_dir = it.link_dir.clone();
                let copy_link_dir = link_dir.clone();
                let open_link_dir = link_dir.clone();
                let link_display = relative_dir(&home_dir, &link_dir);
                let version_dir = it.version_dir.clone().unwrap_or_default();
                let version_display = relative_dir(&home_dir, &version_dir);
                let open_dir = version_dir.clone();
                let copy_version_dir = version_dir.clone();
                el.child(
                    // 链接目录：显示相对 SDKM_HOME 的路径，复制时使用完整绝对路径
                    h_flex()
                        .gap_1()
                        .min_w_0()
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!("{}:", t.sdk.link_dir)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .text_color(theme.foreground)
                                .truncate()
                                .child(link_display),
                        )
                        .child(
                            div()
                                .id(ElementId::Name(format!("open-sdk-link-{}", it.name).into()))
                                .flex_shrink_0()
                                .cursor_pointer()
                                .text_color(theme.muted_foreground)
                                .hover(|s| s.text_color(theme.primary))
                                .tooltip(move |window, cx| Tooltip::new(t.sdk.open_dir_tip).build(window, cx))
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    app.dispatch(
                                        TaskId::OpenFile {
                                            path: open_link_dir.clone(),
                                        },
                                        cx,
                                    );
                                }))
                                .child(Icon::new(IconName::FolderOpen).small()),
                        )
                        .child(
                            div()
                                .id(ElementId::Name(format!("copy-sdk-link-{}", it.name).into()))
                                .flex_shrink_0()
                                .cursor_pointer()
                                .text_color(theme.muted_foreground)
                                .hover(|s| s.text_color(theme.primary))
                                .tooltip(move |window, cx| Tooltip::new(t.sdk.copy_link_tip).build(window, cx))
                                .on_click(cx.listener(move |app, _, window, cx| {
                                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(copy_link_dir.clone()));
                                    app.notify_success(app.lang.sdk.toast_link_copied.to_string(), window, cx);
                                }))
                                .child(Icon::new(IconName::Copy).small()),
                        ),
                )
                .child(
                    // 版本目录：显示相对 SDKM_HOME 的路径，复制完整路径；文件夹按钮打开真实目录
                    h_flex()
                        .gap_1()
                        .min_w_0()
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!("{}:", t.sdk.version_dir)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .text_color(theme.foreground)
                                .truncate()
                                .child(version_display),
                        )
                        .child(
                            div()
                                .id(ElementId::Name(format!("open-sdk-dir-{}", it.name).into()))
                                .flex_shrink_0()
                                .cursor_pointer()
                                .text_color(theme.muted_foreground)
                                .hover(|s| s.text_color(theme.primary))
                                .tooltip(move |window, cx| Tooltip::new(t.sdk.open_dir_tip).build(window, cx))
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    app.dispatch(TaskId::OpenFile { path: open_dir.clone() }, cx);
                                }))
                                .child(Icon::new(IconName::FolderOpen).small()),
                        )
                        .child(
                            div()
                                .id(ElementId::Name(format!("copy-sdk-version-{}", it.name).into()))
                                .flex_shrink_0()
                                .cursor_pointer()
                                .text_color(theme.muted_foreground)
                                .hover(|s| s.text_color(theme.primary))
                                .tooltip(move |window, cx| Tooltip::new(t.sdk.copy_version_tip).build(window, cx))
                                .on_click(cx.listener(move |app, _, window, cx| {
                                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                        copy_version_dir.clone(),
                                    ));
                                    app.notify_success(app.lang.sdk.toast_version_copied.to_string(), window, cx);
                                }))
                                .child(Icon::new(IconName::Copy).small()),
                        ),
                )
            }),
    );

    // ── 本地版本数 / 占用空间（优先使用手动刷新结果，否则回退概览缓存）──
    let disk = app
        .sdk_page
        .selected_size
        .as_ref()
        .filter(|(name, _)| name == &it.name)
        .map(|(_, size)| *size)
        .or_else(|| app.overview.sizes.get(&it.name).copied())
        .filter(|size| *size > 0)
        .map(fmt_bytes)
        .unwrap_or_else(|| "—".into());
    col = col.child(
        h_flex()
            .gap_3()
            .child(info_tile(
                "tile-count",
                IconName::Layers,
                t.sdk.local_version_count,
                it.versions.len().to_string(),
                t.sdk.local_version_count_desc,
                cx,
            ))
            .child(info_tile(
                "tile-disk",
                IconName::HardDrive,
                t.sdk.disk_usage,
                disk,
                t.sdk.disk_usage_desc,
                cx,
            )),
    );

    // ── 版本管理 segmented tabs ──
    col = col.child(
        v_flex()
            .gap_2()
            .child(segmented_tabs(
                "version-tabs",
                &[("local", t.sdk.tab_installed), ("remote", t.sdk.tab_remote)],
                match app.sdk_page.version_tab {
                    VersionTab::Local => 0,
                    VersionTab::Remote => 1,
                },
                cx,
                |app, i, cx| {
                    app.sdk_page.version_tab = match i {
                        1 => VersionTab::Remote,
                        _ => VersionTab::Local,
                    };
                    app.sdk_page.remote_page = 0;
                    // 首次切远程 tab 且 SDK 支持时拉取远程列表
                    if app.sdk_page.version_tab == VersionTab::Remote
                        && app.sdk_page.remote.is_none()
                        && !app.sdk_page.remote_loading
                    {
                        if let Some(name) = selected_sdk_name(app) {
                            let supported = app
                                .sdk_rows
                                .iter()
                                .flatten()
                                .find(|it| it.name == name)
                                .map(|it| it.has_version_url)
                                .unwrap_or(false);
                            if supported {
                                app.sdk_page.remote_loading = true;
                                app.dispatch(TaskId::SdkRemoteList { name }, cx);
                                return;
                            }
                        }
                        // 不支持远程：空态
                        app.sdk_page.remote = Some(Vec::new());
                    }
                    cx.notify();
                },
            ))
            .child(match app.sdk_page.version_tab {
                VersionTab::Local => version_rows(app, it, cx).into_any_element(),
                VersionTab::Remote => remote_rows(app, it, cx).into_any_element(),
            }),
    );

    // ── 底部操作行：导入本地版本（唯一主入口，Primary 突出）──
    // 手输版本弹窗已移除（2026-12-08 用户裁定）：安装统一走「安装新版本」tab 的远程列表，
    // 用户先看得到可装版本再点安装，不再盲输版本号
    // flex_wrap：英文等长文案超出面板宽度时换行兜底，不横向溢出
    col = col.child(h_flex().gap_2().flex_wrap().child(btn(
        "import-local",
        BtnVariant::Primary,
        BtnSize::Large,
        t.sdk.btn_import_local,
        Some(IconName::FolderDown),
        app.sdk_page.busy || app.sdk_page.import_picking,
        app.sdk_page.import_picking,
        cx.listener(open_import_pick),
        cx,
    )));

    col.into_any_element()
}

/// 选中 SDK 名（从共享数据）
fn selected_sdk_name(app: &GuiApp) -> Option<String> {
    app.sdk_page
        .selected
        .and_then(|i| app.sdk_rows.as_ref().and_then(|rows| rows.get(i)))
        .map(|it| it.name.clone())
}

/// 展示相对 SDKM_HOME 的路径（如 links/java、store/java/21.0.5），复制仍使用完整路径
fn relative_dir(home: &str, path: &str) -> String {
    let home = Path::new(home);
    let path_ref = Path::new(path);
    if let Ok(rel) = path_ref.strip_prefix(home) {
        let parts: Vec<_> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        if !parts.is_empty() {
            return parts.join("/");
        }
    }
    path.to_string()
}

/// 详情小信息块（本地版本数 / 占用空间）
fn info_tile(
    id: &'static str,
    icon: IconName,
    label: &str,
    value: String,
    sub: &str,
    cx: &Context<GuiApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let tks = crate::theme::tokens(cx);
    v_flex()
        .id(ElementId::Name(id.into()))
        .flex_1()
        .gap_1()
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .p_2p5()
        .child(
            // 图标 + 标签（设计图 p2：蓝图标 + 灰标签）
            h_flex()
                .gap_1p5()
                .items_center()
                .child(Icon::new(icon).small().text_color(tks.primary_soft_fg))
                .child(div().text_xs().text_color(theme.muted_foreground).child(label.to_string())),
        )
        .child(
            div()
                .text_size(px(18.))
                .font_weight(FontWeight::BOLD)
                .text_color(theme.foreground)
                .child(value),
        )
        .child(div().text_xs().text_color(theme.muted_foreground).child(sub.to_string()))
}

/// 本地版本行（版本号 + 激活 tag + 切换/卸载）
fn version_rows(app: &GuiApp, it: &SdkListItem, cx: &Context<GuiApp>) -> AnyElement {
    let t = app.lang;
    let theme = cx.theme();
    let tks = crate::theme::tokens(cx);

    if it.versions.is_empty() {
        // switch-only SDK 没有远程安装入口，引导导入本地目录
        let desc = if it.can_install {
            t.sdk.local_empty_desc
        } else {
            t.sdk.local_empty_desc_import
        };
        return empty_state(IconName::PackageOpen, t.sdk.local_empty, desc, cx).into_any_element();
    }

    let rows = it.versions.iter().enumerate().fold(v_flex().gap_1(), |acc, (i, item)| {
        let ver = &item.version;
        let active = it.current.as_deref() == Some(ver.as_str());
        let broken = item.is_broken;
        let is_link = item.link_target.is_some();
        // 拷贝值进 listener（listener 要求 'static；两个按钮各自持有一份）
        let (sw_name, sw_ver) = (it.name.clone(), ver.clone());
        let (un_name, un_ver) = (it.name.clone(), ver.clone());
        let link_tip = item.link_target.clone().unwrap_or_default();
        acc.child(
            h_flex()
                .id(ElementId::NamedInteger("ver-row".into(), i as u64))
                .items_center()
                .gap_2()
                .px_3()
                .py_2()
                .rounded(px(8.))
                .border_1()
                .border_color(theme.border)
                .hover(|s| s.bg(theme.muted))
                .child(
                    // 版本名可收缩截断：超长自定义版本名优先让位给徽标与按钮
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.foreground)
                        .min_w_0()
                        .truncate()
                        .child(ver.clone()),
                )
                .when(active, |el| {
                    el.child(
                        div()
                            .flex_shrink_0()
                            .child(pill(t.sdk.active_badge, tks.success_bg, tks.success_fg)),
                    )
                })
                // Link 导入徽标：🔗 图标 + 描边样式（与「使用中」实心填充区分）；
                // 软链接 = 主题色描边，已失效 = 红描边 + 断链图标；tooltip 显示外部目录路径，
                // 图标可点击打开外部目录（断链目标已不存在，不给点击）
                .when(is_link, |el| {
                    let (label, icon, fg) = if broken {
                        (t.sdk.link_broken_badge, IconName::Link2Off, tks.danger_fg)
                    } else {
                        (t.sdk.link_badge, IconName::Link, tks.primary_soft_fg)
                    };
                    let tip_path = link_tip.clone();
                    let open_target = link_tip.clone();
                    let icon_el = div()
                        .id(ElementId::NamedInteger("ver-link-open".into(), i as u64))
                        .when(!broken, |el| {
                            let open_target = open_target.clone();
                            el.cursor_pointer().on_click(cx.listener(move |app, _, _, cx| {
                                app.dispatch(
                                    TaskId::OpenFile {
                                        path: open_target.clone(),
                                    },
                                    cx,
                                );
                            }))
                        })
                        .child(Icon::new(icon).with_size(px(11.)).text_color(fg));
                    el.child(
                        div()
                            .id(ElementId::NamedInteger("ver-link-badge".into(), i as u64))
                            .flex_shrink_0()
                            .tooltip(move |window, cx| Tooltip::new(tip_path.clone()).build(window, cx))
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_1()
                                    .px_2()
                                    .py_1()
                                    .rounded_full()
                                    .border_1()
                                    .border_color(fg.opacity(0.45))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(fg)
                                    .child(icon_el)
                                    .child(label.to_string()),
                            ),
                    )
                })
                .child(
                    // 操作按钮靠右（统一叫「卸载」，链接版本的确认文案说明只删链接）
                    h_flex()
                        .ml_auto()
                        .flex_shrink_0()
                        .gap_1p5()
                        .child(btn(
                            ElementId::NamedInteger("ver-switch".into(), i as u64),
                            BtnVariant::Outline,
                            BtnSize::Small,
                            t.sdk.btn_switch,
                            None,
                            app.sdk_page.busy || active || broken,
                            false,
                            cx.listener(move |app, _, _, cx| {
                                app.dispatch(
                                    TaskId::SdkSwitch {
                                        name: sw_name.clone(),
                                        version: sw_ver.clone(),
                                    },
                                    cx,
                                );
                            }),
                            cx,
                        ))
                        .child(btn(
                            ElementId::NamedInteger("ver-un".into(), i as u64),
                            BtnVariant::Danger,
                            BtnSize::Small,
                            t.sdk.btn_uninstall,
                            None,
                            app.sdk_page.busy || active,
                            false,
                            cx.listener(move |app, _, window, cx| {
                                open_uninstall_confirm(
                                    app,
                                    window,
                                    cx,
                                    un_name.clone(),
                                    un_ver.clone(),
                                    is_link,
                                    broken,
                                );
                            }),
                            cx,
                        )),
                ),
        )
    });

    rows.into_any_element()
}

/// 远程版本行（版本号 + 状态 + 安装按钮）
fn remote_rows(app: &GuiApp, it: &SdkListItem, cx: &Context<GuiApp>) -> AnyElement {
    let t = app.lang;
    let theme = cx.theme();
    let tks = crate::theme::tokens(cx);

    // 不支持远程发现的 SDK
    if !it.has_version_url {
        return empty_state(IconName::CloudOff, t.sdk.remote_empty, t.sdk.remote_empty_desc, cx).into_any_element();
    }
    // 加载中（列表区域居中 loading，文案 i18n）
    if app.sdk_page.remote_loading {
        return v_flex()
            .flex_1()
            .min_h(px(120.))
            .items_center()
            .justify_center()
            .child(
                h_flex().gap_2().items_center().child(Spinner::new().small()).child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(t.common.loading.to_string()),
                ),
            )
            .into_any_element();
    }
    let Some(remote) = &app.sdk_page.remote else {
        return div().into_any_element();
    };
    if remote.is_empty() {
        return empty_state(IconName::CloudOff, t.common.empty_list, t.sdk.remote_empty_desc, cx).into_any_element();
    }

    let kw = app.sdk_page.remote_keyword.to_lowercase();
    let filtered: Vec<&RemoteItem> = remote
        .iter()
        .filter(|r| kw.is_empty() || r.full_version.to_lowercase().contains(&kw))
        .collect();
    let total = filtered.len();
    let pages = total.div_ceil(REMOTE_PAGE_SIZE).max(1);
    let page = app.sdk_page.remote_page.min(pages - 1);
    let start = page * REMOTE_PAGE_SIZE;
    let slice = &filtered[start..(start + REMOTE_PAGE_SIZE).min(total)];

    let mut body = v_flex().gap_2().child(Input::new(&app.sdk_page.remote_search).small());
    if total == 0 {
        body = body.child(empty_state(IconName::SearchX, t.common.no_results, t.sdk.remote_empty_desc, cx));
    } else {
        let rows = slice.iter().enumerate().fold(v_flex().gap_1(), |acc, (i, r)| {
            let name = it.name.clone();
            let resolved = r.resolved.clone();
            let installed = r.installed;
            acc.child(
                h_flex()
                    .id(ElementId::NamedInteger("rver-row".into(), i as u64))
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme.border)
                    .child(
                        // 版本名可收缩截断：超长版本名不把右侧按钮挤出容器
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.foreground)
                            .min_w_0()
                            .truncate()
                            .child(r.full_version.clone()),
                    )
                    // 状态 pill 跟在版本号后：使用中（绿）/ 已安装（蓝）；未安装不显示 pill
                    .when(r.active, |el| {
                        el.child(pill(t.sdk.active_badge, tks.success_bg, tks.success_fg))
                    })
                    .when(!r.active && installed, |el| {
                        el.child(pill(t.overview.status_installed, tks.primary_soft_bg, tks.primary_soft_fg))
                    })
                    // 已安装（含使用中）不显示安装按钮，只保留状态 pill
                    .when(!installed, |el| {
                        el.child(div().ml_auto().child(btn(
                            ElementId::NamedInteger("rver-install".into(), i as u64),
                            BtnVariant::Primary,
                            BtnSize::Small,
                            t.sdk.btn_confirm_install,
                            None,
                            app.sdk_page.busy,
                            false,
                            cx.listener(move |app, _, window, cx| {
                                let title =
                                    format!("{} {name} {}", app.lang.sdk.install_running, resolved.full_version);
                                let processing = app.lang.sdk.processing;
                                app.open_progress_dialog(title, processing, window, cx);
                                app.dispatch(
                                    TaskId::SdkInstallExec {
                                        name: name.clone(),
                                        resolved: resolved.clone(),
                                    },
                                    cx,
                                );
                            }),
                            cx,
                        )))
                    }),
            )
        });
        body = body.child(rows);
        if pages > 1 {
            body = body.child(pager(
                "remote-pager",
                page,
                pages,
                t.common.btn_prev,
                t.common.btn_next,
                cx,
                |app, cx| {
                    app.sdk_page.remote_page = app.sdk_page.remote_page.saturating_sub(1);
                    cx.notify();
                },
                |app, cx| {
                    app.sdk_page.remote_page += 1;
                    cx.notify();
                },
            ));
        }
    }
    body.into_any_element()
}

/// 卸载确认弹窗（统一居中弹窗；确认后开进度弹窗并派发卸载任务——删目录可能秒级）。
/// 按钮/标题统一叫「卸载」（与 mise/vfox 一致）；链接版本仅描述文案说明只删链接、外部安装保留。
fn open_uninstall_confirm(
    app: &mut GuiApp,
    window: &mut Window,
    cx: &mut Context<GuiApp>,
    name: String,
    version: String,
    is_link: bool,
    broken: bool,
) {
    let t = app.lang;
    let view = cx.entity();
    let title = format!("{}: {name} {version}", t.sdk.uninstall_confirm_title);
    let desc = if is_link && broken {
        t.sdk.uninstall_broken_link_desc
    } else if is_link {
        t.sdk.uninstall_link_desc
    } else {
        t.sdk.uninstall_confirm_desc
    };
    let ok_text = t.sdk.btn_uninstall;
    window.open_alert_dialog(cx, move |alert, _, _| {
        alert
            .title(title.clone())
            .description(desc)
            .confirm()
            .ok_text(ok_text)
            .cancel_text(t.common.btn_cancel)
            .ok_variant(ButtonVariant::Danger)
            .on_ok({
                let view = view.clone();
                let name = name.clone();
                let version = version.clone();
                move |_, window, cx| {
                    view.update(cx, |app, cx| {
                        app.dispatch(
                            TaskId::SdkUninstall {
                                name: name.clone(),
                                version: version.clone(),
                            },
                            cx,
                        );
                    });
                    // 进度弹窗在确认框退出后再开：on_ok 里直接开会被确认框的
                    // 延迟关闭（关的是最顶层弹窗）连带关掉
                    let deferred = view.clone();
                    let d_name = name.clone();
                    let d_ver = version.clone();
                    window.defer(cx, move |window, cx| {
                        deferred.update(cx, |app, cx| {
                            // 瞬时操作可能已完成：已完成不再弹窗（避免残留）
                            if !app.sdk_page.busy {
                                return;
                            }
                            let running = app.lang.sdk.uninstall_running;
                            let title = format!("{running} {d_name} {d_ver}");
                            let processing = app.lang.sdk.processing;
                            app.open_progress_dialog(title, processing, window, cx);
                        });
                    });
                    true
                }
            })
    });
}

/// 「导入本地版本」入口：先选目录（系统弹窗），选中后由 ImportDirPicked 事件弹版本名确认框
fn open_import_pick(app: &mut GuiApp, _: &ClickEvent, _window: &mut Window, cx: &mut Context<GuiApp>) {
    if app.sdk_page.import_picking || app.sdk_page.busy {
        return;
    }
    // 锁定发起时的选中 SDK：选择框期间用户切了选中项，导入仍然落在原 SDK 上
    app.sdk_page.import_sdk = selected_sdk_name(app);
    app.sdk_page.import_picking = true;
    app.dispatch(
        TaskId::PickImportDir {
            title: app.lang.sdk.btn_import_local.to_string(),
        },
        cx,
    );
}

/// 导入确认弹窗（源目录只读展示 + 版本名输入 + 三方式单选；版本名唯一性由 core 校验）。
/// 默认「链接」（零拷贝，mise/vfox 哲学）；顺序：链接 → 复制 → 移动；「移动」标红警示删源。
pub(crate) fn open_import_confirm(app: &mut GuiApp, window: &mut Window, cx: &mut Context<GuiApp>, src_dir: String) {
    let t = app.lang;
    // 优先用点击导入时锁定的 SDK，缺失才回退当前选中
    let name = app.sdk_page.import_sdk.take().or_else(|| selected_sdk_name(app));
    let Some(name) = name else {
        app.sdk_page.import_picking = false;
        return;
    };
    // 版本名预填源目录最后一段，用户可改
    let preset = Path::new(&src_dir)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let input = cx.new(|cx| InputState::new(window, cx).placeholder(t.sdk.import_version_ph));
    input.update(cx, |s, cx| s.set_value(preset, window, cx));
    // 方式选择：弹窗局部共享 cell（content 闭包渲染选中态，on_ok 读取），
    // 默认 Link（零拷贝，mise/vfox 哲学；与 CLI 默认一致）
    let mode_cell = ImportModeCell(std::rc::Rc::new(std::cell::Cell::new(sdkm_core::import::ImportMode::Link)));

    let view = cx.entity();
    let title = format!("{} · {name}", t.sdk.btn_import_local);
    let ok_text = t.sdk.btn_confirm_import;
    window.open_alert_dialog(cx, move |alert, _, _| {
        let content_input = input.clone();
        let onok_input = input.clone();
        let content_mode = mode_cell.clone();
        let onok_mode = mode_cell.clone();
        alert
            .width(px(560.))
            .title(title.clone())
            .content({
                let src_dir = src_dir.clone();
                move |content, _, cx| {
                    let selected = content_mode.0.get();
                    content.child(
                        v_flex()
                            .gap_3()
                            .p_1()
                            .w_full()
                            .child(
                                v_flex()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(t.sdk.import_source_dir.to_string()),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_xs()
                                            .text_color(gpui_kit::rgb(0x64748b))
                                            .child(src_dir.clone()),
                                    ),
                            )
                            .child(form_field(t.sdk.import_version_label, Input::new(&content_input)))
                            .child(
                                v_flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(t.sdk.import_mode_label.to_string()),
                                    )
                                    .child(import_mode_option(
                                        "mode-link",
                                        ImportModeOption {
                                            mode: sdkm_core::import::ImportMode::Link,
                                            selected,
                                            label: t.sdk.import_mode_link,
                                            desc: t.sdk.import_mode_link_desc,
                                        },
                                        false,
                                        content_mode.clone(),
                                        cx,
                                    ))
                                    .child(import_mode_option(
                                        "mode-copy",
                                        ImportModeOption {
                                            mode: sdkm_core::import::ImportMode::Copy,
                                            selected,
                                            label: t.sdk.import_mode_copy,
                                            desc: t.sdk.import_mode_copy_desc,
                                        },
                                        false,
                                        content_mode.clone(),
                                        cx,
                                    ))
                                    .child(import_mode_option(
                                        "mode-move",
                                        ImportModeOption {
                                            mode: sdkm_core::import::ImportMode::Move,
                                            selected,
                                            label: t.sdk.import_mode_move,
                                            desc: t.sdk.import_mode_move_desc,
                                        },
                                        true,
                                        content_mode.clone(),
                                        cx,
                                    )),
                            ),
                    )
                }
            })
            .confirm()
            .ok_text(ok_text)
            .cancel_text(t.common.btn_cancel)
            .on_ok({
                let view = view.clone();
                let src_dir = src_dir.clone();
                let name = name.clone();
                move |_, window, cx| {
                    let version = onok_input.read(cx).value().trim().to_string();
                    if version.is_empty() {
                        return false;
                    }
                    let mode = onok_mode.0.get();
                    // 选择框打开期间可能已发起别的操作：派发前复查，忙碌则提示并保留弹窗
                    if view.read(cx).sdk_page.busy {
                        let hint = view.read(cx).lang.common.busy_hint;
                        view.update(cx, |app, cx| app.notify_warning(hint, window, cx));
                        return false;
                    }
                    view.update(cx, |app, cx| {
                        app.dispatch(
                            TaskId::SdkImportLocal {
                                name: name.clone(),
                                version: version.clone(),
                                src_dir: src_dir.clone(),
                                mode,
                            },
                            cx,
                        );
                    });
                    // 进度弹窗延后到确认框退出后（同卸载：避免被延迟关闭连带关掉）
                    let deferred = view.clone();
                    let d_name = name.clone();
                    window.defer(cx, move |window, cx| {
                        deferred.update(cx, |app, cx| {
                            if !app.sdk_page.busy {
                                return;
                            }
                            let title = format!("{} {d_name} {version}", app.lang.sdk.importing);
                            let processing = app.lang.sdk.processing;
                            app.open_progress_dialog(title, processing, window, cx);
                        });
                    });
                    true
                }
            })
    });
}

/// 添加自定义 SDK 表单弹窗（名称必填；GitHub Releases 只填名称 + version_url 即可）
fn open_add_custom_dialog(app: &mut GuiApp, _: &ClickEvent, window: &mut Window, cx: &mut Context<GuiApp>) {
    let t = app.lang;
    let tx = app.tx.clone();
    // 表单输入（弹窗局部创建）
    let f_name = cx.new(|cx| InputState::new(window, cx).placeholder(t.sdk.form_name_ph));
    let f_version_url = cx.new(|cx| InputState::new(window, cx).placeholder(t.sdk.form_version_url_ph));
    let f_download_url = cx.new(|cx| InputState::new(window, cx).placeholder(t.sdk.form_download_url_ph));
    let f_bin_dir = cx.new(|cx| InputState::new(window, cx).placeholder(t.sdk.form_bin_dir_ph));

    let (n, v, d, b) = (f_name.clone(), f_version_url.clone(), f_download_url.clone(), f_bin_dir.clone());
    window.open_alert_dialog(cx, move |alert, _, _cx| {
        let content_fields = (n.clone(), v.clone(), d.clone(), b.clone());
        alert
            .width(px(560.))
            .title(t.sdk.btn_add_custom.to_string())
            .content({
                let (n, v, d, b) = content_fields;
                move |content, _, _cx| {
                    content.child(
                        v_flex()
                            .gap_3()
                            .p_1()
                            .w_full()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(gpui_kit::rgb(0x64748b))
                                    .child(t.sdk.form_hint.to_string()),
                            )
                            .child(form_field(t.sdk.form_name, Input::new(&n)))
                            .child(form_field(t.sdk.form_version_url, Input::new(&v)))
                            .child(form_field(t.sdk.form_download_url, Input::new(&d)))
                            .child(form_field(t.sdk.form_bin_dir, Input::new(&b))),
                    )
                }
            })
            .confirm()
            .ok_text(t.sdk.form_submit)
            .cancel_text(t.common.btn_cancel)
            .on_ok({
                let tx = tx.clone();
                let (n, v, d, b) = (n.clone(), v.clone(), d.clone(), b.clone());
                move |_, _, cx| {
                    let (n, v, d, b) = (
                        n.read(cx).value().trim().to_string(),
                        v.read(cx).value().trim().to_string(),
                        d.read(cx).value().trim().to_string(),
                        b.read(cx).value().trim().to_string(),
                    );
                    if n.is_empty() {
                        return false;
                    }
                    crate::data::spawn_task(
                        tx.clone(),
                        TaskId::ConfigAddSdk {
                            name: n,
                            version_url: non_empty(v),
                            download_url: non_empty(d),
                            bin_dir: non_empty(b),
                        },
                    );
                    true
                }
            })
    });
}

/// 表单字段行（label + 控件）
fn form_field(label: &str, control: Input) -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(label.to_string()))
        .child(control)
}

/// 导入方式单选项的展示数据（mode = 本项方式；selected = 当前选中方式）
struct ImportModeOption {
    mode: sdkm_core::import::ImportMode,
    selected: sdkm_core::import::ImportMode,
    label: &'static str,
    desc: &'static str,
}

/// 导入方式单选项（点击选中 → 更新共享 cell 并触发弹窗重绘；danger = 移动模式警示色）
fn import_mode_option(
    id: &'static str,
    opt: ImportModeOption,
    danger: bool,
    cell: ImportModeCell,
    cx: &App,
) -> impl IntoElement {
    let ImportModeOption {
        mode,
        selected,
        label,
        desc,
    } = opt;
    let theme = cx.theme();
    let tks = crate::theme::tokens(cx);
    let is_selected = mode == selected;
    let border = if is_selected { theme.primary } else { theme.border };
    let dot_color = if is_selected {
        theme.primary
    } else {
        theme.muted_foreground
    };
    let label_color = if danger { tks.danger_fg } else { theme.foreground };
    let label = label.to_string();
    let desc = desc.to_string();
    // 破坏性选项的描述尾段（括号警示，如「（不可恢复）」）标红：
    // StyledText 高亮按字节 Range 作用于同一文本流，折行由 whitespace_normal 统一处理
    let warn_range = if danger {
        desc.find(['（', '(']).map(|idx| idx..desc.len())
    } else {
        None
    };
    let warn_color = tks.danger_fg;
    h_flex()
        .id(id)
        .items_start()
        .gap_2()
        .px_3()
        .py_2()
        .rounded(px(8.))
        .border_1()
        .border_color(border)
        .cursor_pointer()
        .hover(|s| s.bg(theme.muted))
        .when(is_selected, |el| el.bg(tks.primary_soft_bg))
        .on_click(move |_, window, _| {
            cell.0.set(mode);
            window.refresh();
        })
        .child(
            // 单选圆点：选中实心主题色，未选空心灰
            div()
                .mt(px(3.))
                .size(px(12.))
                .rounded_full()
                .border_2()
                .border_color(dot_color)
                .when(is_selected, |el| el.bg(theme.primary)),
        )
        .child(
            v_flex()
                .gap_0p5()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(label_color)
                        .child(label),
                )
                .child(
                    // 长描述在选项宽度内自动折行（gpui 文本默认 nowrap，须显式 whitespace_normal；
                    // 文本列须 flex_1 + min_w_0 占满剩余宽度，否则按内容固有宽度撑破容器）
                    div()
                        .w_full()
                        .text_xs()
                        .whitespace_normal()
                        .text_color(theme.muted_foreground)
                        .child(StyledText::new(desc).with_highlights(warn_range.into_iter().map(|range| {
                            (
                                range,
                                HighlightStyle {
                                    color: Some(warn_color),
                                    font_weight: Some(FontWeight::SEMIBOLD),
                                    ..Default::default()
                                },
                            )
                        }))),
                ),
        )
}

/// 空字符串转 None（表单可选项）
fn non_empty(s: String) -> Option<String> {
    if s.is_empty() { None } else { Some(s) }
}

#[cfg(test)]
mod tests {
    use super::relative_dir;
    use std::path::Path;

    #[test]
    fn relative_dir_strips_home_prefix() {
        let home = Path::new("sdkm-home");
        let version_dir = home.join("store").join("java").join("21.0.5");
        assert_eq!(
            relative_dir(&home.to_string_lossy(), &version_dir.to_string_lossy()),
            "store/java/21.0.5"
        );
    }

    #[test]
    fn relative_dir_falls_back_outside_home() {
        let home = Path::new("sdkm-home");
        let external = Path::new("outside").join("java");
        assert_eq!(
            relative_dir(&home.to_string_lossy(), &external.to_string_lossy()),
            external.to_string_lossy().as_ref()
        );
    }
}
