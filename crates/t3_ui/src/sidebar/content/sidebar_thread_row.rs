//! 侧边栏线程行卡片：对齐 t3code `SidebarThreadRow.tsx`（卡片行布局、间距与状态槽）。
//!
//! 上游几何（`SidebarThreadRow.tsx:2277-2419`、`635-649`、`index.css:136,143`）：
//! - 外层 `<li>` `py-0.5` = 2pt，卡片 `rounded-md` = 6pt、`overflow-hidden`；
//! - 内容区 `px-(--sidebar-row-content-inset)` = 10pt、`py-(--sidebar-content-inset)` = 8pt；
//! - top 行 `h-5 gap-1.5` = 20pt / 6pt，middle 行 `mt-1` = 4pt，bottom 行 `mt-0.5` = 2pt；
//! - 默认无第三行时卡片总高 78pt，有第三行时 96pt；
//! - 标题 14pt（`text-sm`），`shouldRecede` 时 400 字重，否则 500 字重。

use aa_ui_rune::icons;
use rune::tok::type_;
use rune::{Color, El, TextStyle, Tx, col, el, icon, row, text};
use t3_shared::thread_status::{ThreadStatusIcon, ThreadStatusTone, should_recede_thread_list_row};

use crate::app::{AppState, ThreadRow};
use crate::chrome::project_tile_for;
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
/// 上游 `text-xs` 12/500 + `tabular-nums` + `text-secondary-label`。
fn row_status_slot(row_data: &ThreadRow, st: theme::SidebarStyle, palette: &theme::Palette) -> El {
    let label_font = theme::ui_font(TextStyle::new(12.0, 500.0), false);
    let Some(badge) = &row_data.badge else {
        return text(row_data.updated_at.clone())
            .font(label_font)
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
                .font(label_font)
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
    let title_color = if recede { st.fg.alpha(0.75) } else { st.fg };
    let id = row_data.id.clone();
    let label_font = theme::ui_font(type_::LABEL, false);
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
                .child(project_tile_for(
                    s,
                    &row_data.project_id,
                    &row_data.project_title,
                    16.0,
                ))
                .child(
                    text(row_data.project_title.clone())
                        .font(label_font)
                        .color(st.muted),
                )
                .child(el().grow(1.0))
                .child(row_status_slot(row_data, st, &theme.palette)),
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
        // 上游 bottom 行 `mt-0.5` = 2pt。
        lines = lines.child(el().h(2.0)).child(
            row()
                .w_full()
                .min_h(16.0)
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
                .child(text(label.to_owned()).font(label_font).color(st.muted)),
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
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                s.select_thread(Some(id.clone()));
            })
            .child(lines),
    )
}
