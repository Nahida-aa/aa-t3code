//! 左侧栏：t3code 桌面侧边栏的搜索、项目筛选、线程列表与拖拽宽度。

pub(crate) mod projects_menu;

use crate::theme;
use aa_ui_rune::icons;
use rune::tok::type_;
use rune::{
    Color, Cx, Drag, El, Phase, TextStyle, Tx, col, el, icon, oklch, row, text, text_input,
};
use t3_shared::sidebar_width::{
    DEFAULT_SIDEBAR_WIDTH as SIDEBAR_DEFAULT_W, clamp_sidebar_width, should_collapse_on_drag,
};
use t3_shared::thread_status::{
    SidebarSection, ThreadStatusIcon, ThreadStatusTone, should_recede_thread_list_row,
};

use crate::app::{
    AppState, ProjectRow, TITLEBAR_H, ThreadRow, persist_ui, start_new_thread, thread_visible,
};
use crate::settings;

use crate::chrome::{project_tile, project_tile_for, sidebar_icon_button};

/// t3code `Sidebar.tsx` 项目范围 chip：位于搜索行下方，点击清除项目筛选。
fn sidebar_project_scope_chip(
    s: &AppState,
    st: theme::SidebarStyle,
    palette: &theme::Palette,
    dark: bool,
    visible_count: usize,
    max_w: f32,
) -> Option<El> {
    let scope = s.project_scope.as_deref()?;
    let project = s.projects.iter().find(|p| p.id == scope)?;
    if visible_count == 0 {
        return None;
    }
    let fill = if dark {
        palette.input.alpha(0.32)
    } else {
        palette.surface_overlay
    };
    let hover = if dark {
        palette.input.alpha(0.64)
    } else {
        palette.accent.alpha(0.5)
    };
    let icon_color = palette.muted;
    let chip = row()
        .key("sidebar-project-scope-chip")
        .h(24.0)
        .max_w(max_w)
        .px(7.0)
        .gap(6.0)
        .radius(8.0)
        .items_center()
        .border(1.0, palette.input)
        .fill(fill)
        .hover(hover)
        .press(st.active)
        .role("button")
        .label("Show all projects")
        .help("Show all projects")
        .on_press(|s: &mut AppState, _: &mut Tx| {
            crate::app::select_project_scope(s, "all");
        })
        .child(icon(&icons::LIST_FILTER, 14.0).color(icon_color))
        .child(
            text(project.title.clone())
                .key("sidebar-project-scope-name")
                .font(theme::ui_font(type_::LABEL, false))
                .color(palette.fg)
                .truncate()
                .shrink()
                .min_w(0.0),
        )
        .child(icon(&icons::X, 14.0).color(icon_color));
    Some(
        row()
            .key("sidebar-project-scope-row")
            .w_full()
            .px(8.0)
            .pt(4.0)
            .child(chip),
    )
}

fn sidebar_search_row(s: &AppState, st: theme::SidebarStyle) -> El {
    let query = s.sidebar_search.text.to_lowercase();
    let mut search = row()
        .key("sidebar-search")
        .grow(1.0)
        .h(32.0)
        .min_w(0.0)
        .px(8.0)
        .gap(6.0)
        .radius(6.0)
        .items_center()
        .fill(Color::TRANSPARENT)
        .hover(st.hover)
        .child(icon(&icons::SEARCH, 16.0).color(st.muted))
        .child(
            text_input(&s.sidebar_search, TextStyle::new(13.0, 400.0))
                .key("sidebar-search-input")
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .color(st.fg)
                .placeholder("Search", st.muted)
                .label("Search threads")
                .on_edit(|s: &mut AppState| &mut s.sidebar_search),
        );
    if !query.is_empty() {
        search = search.child(
            row()
                .key("sidebar-search-clear")
                .w(20.0)
                .h(20.0)
                .radius(4.0)
                .center()
                .hover(st.hover)
                .role("button")
                .label("清除搜索")
                .on_press(|s: &mut AppState, _: &mut Tx| {
                    s.sidebar_search.text.clear();
                    s.sidebar_search.set_caret(0);
                })
                .child(icon(&icons::X, 12.0).color(st.muted)),
        );
    }

    let scoped: Vec<&ProjectRow> = match s.project_scope.as_deref() {
        Some(id) => s.projects.iter().filter(|p| p.id == id).collect(),
        None => Vec::new(),
    };
    let mut projects_btn = row()
        .key("sidebar-projects")
        .size(28.0, 28.0)
        .radius(6.0)
        .center()
        .hover(st.hover)
        .press(st.active)
        .role("button")
        .label("Projects")
        .help("Projects")
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.projects_menu_open = !s.projects_menu_open;
        });
    if scoped.len() > 1 {
        // t3code：多选项目时最多展示两个重叠的项目图标（`-ml-1 rounded-[25%] ring-sidebar`）。
        projects_btn = projects_btn
            .child(project_tile(scoped[0], 16.0))
            .child(project_tile(scoped[1], 16.0));
    } else if let Some(project) = scoped.first() {
        projects_btn = projects_btn.child(project_tile(project, 16.0));
    } else {
        projects_btn = projects_btn.child(icon(&icons::LIST_FILTER, 16.0).color(st.muted));
    }
    if !scoped.is_empty() {
        // t3code：筛选生效时右上角显示告警圆点。
        projects_btn = projects_btn.child(
            el().key("sidebar-projects-dot")
                .pin(Some(20.0), Some(3.0), None, None)
                .size(6.0, 6.0)
                .radius(3.0)
                .fill(oklch(0.75, 0.14, 75.0)),
        );
    }

    let new_thread_btn = row()
        .key("sidebar-new-thread")
        .size(28.0, 28.0)
        .radius(6.0)
        .center()
        .hover(st.hover)
        .press(st.active)
        .role("button")
        .label("New Thread")
        .help("新建会话")
        .on_press(|s: &mut AppState, _: &mut Tx| start_new_thread(s))
        .child(icon(&icons::SQUARE_PEN_1, 16.0).color(st.muted));

    row()
        .key("sidebar-search-row")
        .w_full()
        .h(32.0)
        .px(8.0)
        .gap(4.0)
        .items_center()
        .child(search)
        .child(projects_btn)
        .child(new_thread_btn)
}

/// t3code `TOP_STATUS_ICONS` / `text-*-foreground` 的 Rune 映射。
fn status_icon(icon: ThreadStatusIcon) -> &'static rune::Icon {
    match icon {
        ThreadStatusIcon::Connection => &icons::UNPLUG,
        ThreadStatusIcon::Working => &icons::CIRCLE_DASHED,
        ThreadStatusIcon::Waiting => &icons::CIRCLE_DOT_DASHED,
        ThreadStatusIcon::Input => &icons::CIRCLE_HELP_FILLED,
        ThreadStatusIcon::Action => &icons::USER_ALERT_FILLED,
        ThreadStatusIcon::Request => &icons::USER_FILLED,
        ThreadStatusIcon::Approval => &icons::SHIELD_ALERT_FILLED,
        ThreadStatusIcon::Failed => &icons::CIRCLE_ALERT_FILLED,
        ThreadStatusIcon::Done => &icons::CIRCLE_CHECK_FILLED,
        ThreadStatusIcon::Woke => &icons::ALARM_CLOCK_FILLED,
    }
}

fn status_tone_color(palette: &theme::Palette, tone: ThreadStatusTone) -> Color {
    match tone {
        ThreadStatusTone::Info => palette.info_foreground,
        ThreadStatusTone::Muted => palette.muted,
        ThreadStatusTone::Warning => palette.warning_foreground,
        ThreadStatusTone::Indigo => palette.indigo_foreground,
        ThreadStatusTone::Guest => palette.guest_foreground,
        ThreadStatusTone::Error => palette.error_foreground,
        ThreadStatusTone::Success => palette.success_foreground,
    }
}

/// 行右上角槽位：有状态徽标时显示 `icon + label(+ duration)`，否则显示活动时间。
fn row_status_slot(row_data: &ThreadRow, st: theme::SidebarStyle, palette: &theme::Palette) -> El {
    let Some(badge) = &row_data.badge else {
        return text(row_data.updated_at.clone())
            .font(theme::ui_font(type_::LABEL, false))
            .color(st.muted);
    };
    let color = status_tone_color(palette, badge.tone);
    let mut slot = row()
        .key(format!("status-slot-{}", row_data.id))
        .gap(4.0)
        .items_center()
        .child(
            icon(status_icon(badge.icon), 14.0)
                .key(format!("status-icon-{}", row_data.id))
                .color(color),
        )
        .child(
            text(badge.label)
                .key(format!("status-label-{}", row_data.id))
                .font(theme::ui_font(type_::LABEL, false))
                .color(color),
        );
    if let Some(duration) = &row_data.duration_label {
        slot = slot.child(
            text(duration.clone())
                .key(format!("status-duration-{}", row_data.id))
                .font(theme::ui_font(type_::LABEL, false))
                .color(color),
        );
    }
    slot
}

/// 上游 `CollapsibleSectionHeader`：32pt 高、muted 12/500 文案、右侧计数与折叠箭头。
/// 空货架不可点击（上游 `expanded={count > 0 ? ... : undefined}`）。
fn shelf_header(
    label: &'static str,
    section: SidebarSection,
    count: usize,
    expanded: bool,
    st: theme::SidebarStyle,
) -> El {
    let mut header = row()
        .key(format!("shelf-header-{section:?}"))
        .w_full()
        .h(32.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .child(
            text(label)
                .font(theme::ui_font(type_::LABEL, false))
                .color(st.muted),
        )
        .child(el().grow(1.0))
        .child(
            text(count.to_string())
                .font(theme::ui_font(type_::LABEL, false))
                .color(st.muted),
        );
    if count > 0 {
        header = header
            .child(
                icon(
                    if expanded {
                        &icons::CHEVRON_DOWN
                    } else {
                        &icons::CHEVRON_RIGHT
                    },
                    12.0,
                )
                .color(st.muted),
            )
            .hover(st.hover)
            .press(st.active)
            .on_press(move |s: &mut AppState, _: &mut Tx| s.toggle_shelf(section));
    }
    header
}

/// 上游默认线程行：`top: [projectIcon, projectName, spacer, time/status]`、`middle: [title]`。
fn thread_list_row(
    s: &AppState,
    row_data: &ThreadRow,
    st: theme::SidebarStyle,
    theme: &theme::Theme,
) -> El {
    let selected = s.selected_thread.as_deref() == Some(row_data.id.as_str());
    let recede = should_recede_thread_list_row(
        row_data.status,
        row_data.is_unread,
        row_data.is_woke,
        selected,
        selected,
    );
    let title_color = if recede { st.fg.alpha(0.75) } else { st.fg };
    let id = row_data.id.clone();
    let mut card = col()
        .key(format!("thread-{}", row_data.id))
        .w_full()
        .px(8.0)
        .py(6.0)
        .gap(2.0)
        .radius(5.0)
        .fill(if selected {
            st.selected
        } else {
            Color::TRANSPARENT
        })
        .hover(st.hover)
        .press(st.active)
        .on_press(move |s: &mut AppState, _: &mut Tx| {
            s.selected_thread = Some(id.clone());
            s.timeline.clear();
            if let Some(handle) = &s.handle {
                handle.select_thread(Some(id.clone()));
            }
        })
        .child(
            row()
                .w_full()
                .gap(4.0)
                .items_center()
                .child(project_tile_for(
                    s,
                    &row_data.project_id,
                    &row_data.project_title,
                    16.0,
                ))
                .child(
                    text(row_data.project_title.clone())
                        .font(theme::ui_font(type_::LABEL, false))
                        .color(st.muted),
                )
                .child(el().grow(1.0))
                .child(row_status_slot(row_data, st, &theme.palette)),
        )
        .child(
            text(row_data.title.clone())
                .font(theme::ui_font(type_::BODY, false))
                .color(title_color),
        )
        // 上游默认行布局 bottom = [environment:wide, spacer, terminals, subagents,
        // pullRequest, issues, agents]；环境标签存在时始终显示第三行（SidebarThreadRow.tsx:1680）。
        ;
    if let Some(label) = s.environment_label.as_deref().filter(|l| !l.is_empty()) {
        card = card.child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                // 对齐 SidebarThreadRow.tsx:398 的 EnvironmentMachineIcon size-3：
                // 与 Settings 共用同一构造器，不写死 SERVER。
                .child(
                    crate::shared::environment_machine_icon::EnvironmentMachineIcon::new(
                        s.server_info.machine_kind,
                    )
                    .size(12.0)
                    .color(st.muted)
                    .build(&theme::kit(&theme.palette)),
                )
                .child(
                    text(label.to_owned())
                        .font(theme::ui_font(type_::LABEL, false))
                        .color(st.muted),
                ),
        );
    }
    card
}

/// 左侧栏：对齐 t3code 桌面侧边栏——
/// 独立背景（`theme.sidebar.bg`）与 1px 全高分割线、固定顶部 chrome 与底部 footer，
/// 仅项目/线程列表滚动；右缘 rail 可拖拽宽度（双击复位、拖过阈值折叠）。
pub(crate) fn sidebar(s: &AppState, cx: &mut Cx<AppState>, theme: &theme::Theme) -> El {
    let viewport_w = cx.window_size().0;
    let width = clamp_sidebar_width(s.sidebar_width, viewport_w, s.interface_font_size);
    let st = theme.sidebar;
    let panel_w = (width - 1.0).max(0.0);
    // 对齐 t3code `body` + `bg-sidebar surface-grain`：底色之上叠两层上游
    // feTurbulence 256px 平铺噪点（仅侧边栏可见；主画布的 grain 被不透明子层覆盖）。
    let grain = crate::surface_grain::pixels();
    let tile = [crate::surface_grain::TILE, crate::surface_grain::TILE];
    let mut panel = col()
        .key("sidebar")
        .w(panel_w)
        .h_full()
        .fill(st.bg)
        .gap(0.0);
    for layer in 0..crate::surface_grain::LAYERS {
        panel = panel.child(
            el().key(format!("sidebar-surface-grain-{layer}"))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .pixels_tile(&grain, tile),
        );
    }

    // 顶栏保留拖拽区域；左侧窗口按钮与 SidebarTrigger 由 root 顶层
    // `sidebar-control` overlay 固定绘制（对齐上游 `data-sidebar-control`），
    // 不在侧边栏折叠/展开时卸载重建。
    let header = row()
        .key("sidebar-topbar")
        .w_full()
        .h(TITLEBAR_H)
        .window_drag();
    panel = panel.child(header).child(sidebar_search_row(s, st));

    let query = s.sidebar_search.text.to_lowercase();
    let visible_threads: Vec<&ThreadRow> = s
        .threads
        .iter()
        .filter(|t| thread_visible(s, t, &query))
        .collect();
    if let Some(chip) = sidebar_project_scope_chip(
        s,
        st,
        &theme.palette,
        theme.appearance == theme::Appearance::Dark,
        visible_threads.len(),
        (panel_w - 16.0).max(0.0),
    ) {
        panel = panel.child(chip);
    }

    let mut body = col().w_full().grow(1.0).min_h(0.0).px(8.0).py(6.0).gap(4.0);
    if visible_threads.is_empty() {
        body = body.child(
            text("还没有线程")
                .font(theme::ui_font(type_::BODY, false))
                .color(st.muted),
        );
    }
    // 上游分区顺序（Sidebar.tsx:4406-4495）：Pinned / Active 主列表，随后
    // Working / Snoozed / Settled 三个货架标题（带计数与折叠箭头）。
    for row_data in &visible_threads {
        if matches!(
            row_data.section,
            SidebarSection::Pinned | SidebarSection::Active
        ) {
            body = body.child(thread_list_row(s, row_data, st, theme));
        }
    }
    // 上游 `Sidebar.tsx:2607-2615`：Working / Snoozed 仅有线程时显示标题，Settled 始终显示；
    // `Sidebar.tsx:4452` 的 `mt-auto` 在货架前插入弹性空白，主列表短时货架贴底。
    body = body.child(el().grow(1.0));
    for (label, section) in [
        ("Working", SidebarSection::Working),
        ("Snoozed", SidebarSection::Snoozed),
        ("Settled", SidebarSection::Settled),
    ] {
        let members: Vec<&&ThreadRow> = visible_threads
            .iter()
            .filter(|t| t.section == section)
            .collect();
        if members.is_empty() && section != SidebarSection::Settled {
            continue;
        }
        body = body.child(shelf_header(
            label,
            section,
            members.len(),
            s.shelf_expanded(section),
            st,
        ));
        if s.shelf_expanded(section) {
            for row_data in members {
                body = body.child(thread_list_row(s, row_data, st, theme));
            }
        }
    }
    panel = panel.child(body.scroll(rune::ScrollSpec {
        stick_bottom: false,
    }));

    let footer = row()
        .key("sidebar-footer")
        .w_full()
        .px(8.0)
        .pt(4.0)
        .pb(8.0)
        .gap(4.0)
        .items_center()
        .child(sidebar_icon_button(
            "sidebar-settings",
            &icons::SETTINGS,
            "设置",
            "打开设置",
            st,
            &theme.palette,
            |s: &mut AppState, _: &mut Tx| settings::open(s),
        ));
    panel = panel.child(footer);

    // 1px 分割线属于侧边栏布局；拖拽 rail 是根视图 overlay（以分割线中心对齐，见 `resize_handle`）。
    let divider = el().key("sidebar-divider").w(1.0).h_full().fill(st.border);
    row().w(width).h_full().gap(0.0).child(panel).child(divider)
}

/// 侧边栏右缘拖拽 rail：以 1px 分割线中心（`width - 0.5`）对齐，叠在根视图最上层。
pub(crate) fn resize_handle(s: &AppState, viewport_w: f32, theme: &theme::Theme) -> El {
    let width = clamp_sidebar_width(s.sidebar_width, viewport_w, s.interface_font_size);
    super::chrome::panel_resize::vertical_resize_handle(
        "sidebar-resize",
        "拖动调整侧边栏宽度",
        width - 0.5,
        theme.sidebar.border,
        move |s: &mut AppState, d: &mut Drag, _: &mut Tx| match d.phase {
            Phase::Down => d.data = s.sidebar_width,
            Phase::Move => {
                // 渲染宽度限幅；原始宽度保存在 d.data + d.dx，供拖过阈值折叠判断。
                s.sidebar_width =
                    clamp_sidebar_width(d.data + d.dx, viewport_w, s.interface_font_size);
            }
            Phase::Up => {
                // 双击复位宽度（aacode SidebarResetWidth）；拖动过 4pt 不会计为双击。
                if d.clicks == 2 {
                    s.sidebar_width = SIDEBAR_DEFAULT_W;
                } else if should_collapse_on_drag(d.data + d.dx, s.interface_font_size) {
                    s.sidebar_open = false;
                }
                persist_ui(s);
            }
        },
    )
}
