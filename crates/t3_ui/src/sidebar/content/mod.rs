//! 侧边栏主体：筛选后的线程列表、货架（Working / Snoozed / Settled）与行状态槽。
//!
//! 对齐 t3code `Sidebar.tsx:4406-4495` 与 `SidebarThreadRow.tsx`。

use aa_ui_rune::icons;
use rune::tok::type_;
use rune::{Color, El, Tx, col, el, icon, row, text};
use t3_shared::thread_status::{
    SidebarSection, ThreadStatusIcon, ThreadStatusTone, should_recede_thread_list_row,
};

use crate::app::{AppState, ThreadRow, thread_visible};
use crate::chrome::project_tile_for;
use crate::shared::environment_machine_icon::EnvironmentMachineIcon;
use crate::theme;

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
                    EnvironmentMachineIcon::new(s.server_info.machine_kind)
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

/// 滚动主体：Pinned / Active 主列表 + Working / Snoozed / Settled 货架。
pub(crate) fn body(s: &AppState, theme: &theme::Theme) -> El {
    let st = theme.sidebar;
    let query = s.sidebar_search.text.to_lowercase();
    let visible_threads: Vec<&ThreadRow> = s
        .threads
        .iter()
        .filter(|t| thread_visible(s, t, &query))
        .collect();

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
    body.scroll(rune::ScrollSpec {
        stick_bottom: false,
    })
}
