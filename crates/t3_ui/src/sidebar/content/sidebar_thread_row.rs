//! 侧边栏线程行卡片：对齐 t3code `SidebarThreadRow.tsx`（卡片行布局、间距与状态槽）。
//!
//! 上游几何（`SidebarThreadRow.tsx:2277-2419`、`635-649`、`index.css:136,143`）：
//! - 外层 `<li>` `py-0.5` = 2pt，卡片 `rounded-md` = 6pt、`overflow-hidden`；
//! - 内容区 `px-(--sidebar-row-content-inset)` = 10pt、`py-(--sidebar-content-inset)` = 8pt；
//! - top 行 `h-5 gap-1.5` = 20pt / 6pt，middle 行 `mt-1` = 4pt，bottom 行 `mt-0.5` = 2pt；
//! - 默认无第三行时卡片总高 78pt，有第三行时 96pt；
//! - 标题 14pt（`text-sm`），`shouldRecede` 时 400 字重，否则 500 字重；
//! - 行元数据（项目名、环境标签、活动时间）用 12/400 `secondary-label`，设备图标 14pt `icon-muted`，
//!   非 active 行项目图标 `opacity-40`，hover / focus 恢复。

use aa_ui_rune::icons;
use rune::{Color, El, TextStyle, Tx, col, el, icon, row, text};
use t3_shared::thread_status::{ThreadStatusIcon, ThreadStatusTone, should_recede_thread_list_row};

use crate::app::{AppState, ThreadRow};
use crate::chrome::project_tile_for_dimmed;
use crate::shared::environment_machine_icon::EnvironmentMachineIcon;
use crate::theme;

/// `<li>` 外层 `py-0.5` = 2pt（上游 `SidebarThreadRow.tsx:2242`）。
pub(super) fn list_item(key: String, card: El) -> El {
    row().key(key).w_full().py(2.0).child(card)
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
/// 上游 `text-xs` 12/400 + `tabular-nums` + `text-secondary-label`（未读徽标用语义色）。
fn row_status_slot(row_data: &ThreadRow, palette: &theme::Palette) -> El {
    let label_font = theme::ui_font(TextStyle::new(12.0, 400.0), false);
    let Some(badge) = &row_data.badge else {
        return text(row_data.updated_at.clone())
            .font(label_font)
            .color(palette.secondary_label);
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
                .font(theme::ui_font(TextStyle::new(12.0, 500.0), false))
                .color(color),
        );
    if let Some(duration) = &row_data.duration_label {
        slot = slot.child(
            text(duration.clone())
                .key(format!("status-duration-{}", row_data.id))
                .font(label_font)
                .color(color),
        );
    }
    slot
}

/// 上游默认线程行：`top: [projectIcon, projectName, spacer, time/status]`、`middle: [title]`、
/// `bottom: [environment:wide]`（环境标签存在时始终显示第三行，SidebarThreadRow.tsx:1680）。
pub(super) fn thread_list_row(
    s: &AppState,
    row_data: &ThreadRow,
    st: theme::SidebarStyle,
    theme: &theme::Theme,
) -> El {
    let selected = s.selected_thread.as_deref() == Some(row_data.id.as_str());
    let hovered = s.sidebar_hovered_thread.as_deref() == Some(row_data.id.as_str());
    let recede = should_recede_thread_list_row(
        row_data.status,
        row_data.is_unread,
        row_data.is_woke,
        selected,
        selected,
    );
    let title_font = theme::ui_font(
        TextStyle::new(14.0, if recede { 400.0 } else { 500.0 }),
        false,
    );
    // 上游 `SidebarThreadRow.tsx:1466`：recede 标题 hover / focus 恢复 `text-sidebar-foreground`。
    let title_color = if recede && !hovered {
        st.fg.alpha(0.75)
    } else {
        st.fg
    };
    let id = row_data.id.clone();
    let hover_id = row_data.id.clone();
    let meta_font = theme::ui_font(TextStyle::new(12.0, 400.0), false);
    let meta_color = theme.palette.secondary_label;
    // 上游 `DIMMED_PROJECT_ICON_CLASS_NAME`：非 active 行 opacity-40，hover / focus 恢复。
    let dimmed_project = !selected && !hovered;
    let mut lines = col()
        .key(format!("sidebar-row-lines-{}", row_data.id))
        .w_full()
        .gap(0.0)
        .child(
            row()
                .w_full()
                .h(20.0)
                .gap(6.0)
                .items_center()
                .child(project_tile_for_dimmed(
                    s,
                    &row_data.project_id,
                    &row_data.project_title,
                    16.0,
                    dimmed_project,
                ))
                .child(
                    text(row_data.project_title.clone())
                        .font(meta_font)
                        .color(meta_color),
                )
                .child(el().grow(1.0))
                .child(row_status_slot(row_data, &theme.palette)),
        )
        // 上游 middle 行 `mt-1` = 4pt。
        .child(el().h(4.0))
        .child(
            row().w_full().h(20.0).items_center().child(
                text(row_data.title.clone())
                    .font(title_font)
                    .color(title_color)
                    .truncate(),
            ),
        );
    if let Some(label) = s.environment_label.as_deref().filter(|l| !l.is_empty()) {
        // 上游 bottom 行 `mt-0.5` = 2pt；`EnvironmentMachineIcon size-3.5 text-icon-muted`
        // （行内是 14pt，hover 详情卡里的 `size-3` 才是 12pt）。
        lines = lines.child(el().h(2.0)).child(
            row()
                .w_full()
                .min_h(16.0)
                .gap(6.0)
                .items_center()
                .child(
                    EnvironmentMachineIcon::new(s.server_info.machine_kind)
                        .size(14.0)
                        .color(theme.palette.icon_muted)
                        .build(&theme::kit(&theme.palette)),
                )
                .child(text(label.to_owned()).font(meta_font).color(meta_color)),
        );
    }
    list_item(
        format!("sidebar-row-item-{}", row_data.id),
        col()
            .key(format!("thread-{}", row_data.id))
            .w_full()
            .px(10.0)
            .py(8.0)
            .radius(6.0)
            .fill(if selected {
                st.selected
            } else {
                Color::TRANSPARENT
            })
            .hover(st.hover)
            .press(st.active)
            .on_hover_change(move |s: &mut AppState, is_hovered: bool, _: &mut Tx| {
                if is_hovered {
                    s.sidebar_hovered_thread = Some(hover_id.clone());
                } else if s.sidebar_hovered_thread.as_deref() == Some(hover_id.as_str()) {
                    s.sidebar_hovered_thread = None;
                }
            })
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                s.select_thread(Some(id.clone()));
            })
            .child(lines),
    )
}
