//! 侧边栏主体：筛选后的线程列表、货架（Working / Snoozed / Settled）与行状态槽。
//!
//! 对齐 t3code `Sidebar.tsx:4406-4495`、`SidebarThreadRow.tsx`、`CollapsibleSectionHeader` 与
//! `ui/sidebar.tsx`（`SidebarGroup` p-8pt、`SidebarMenu` gap-4pt）。

mod sidebar_thread_row;

use aa_ui_rune::icons;
use rune::{El, Tx, col, el, icon, row, text};
use t3_shared::thread_status::SidebarSection;

use crate::app::{AppState, ThreadRow, thread_visible};
use crate::theme;
use sidebar_thread_row::{list_item, thread_list_row};

/// 上游 `CollapsibleSectionHeader`：32pt 高、muted 12/500 文案、右侧细线 + 计数与折叠箭头。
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
                .font(theme::ui_font(rune::TextStyle::new(12.0, 500.0), false))
                .color(st.muted),
        )
        // 上游 `collapsible-section-header.tsx:38`：`h-px min-w-2 flex-1 bg-sidebar-border/50`。
        .child(
            el().key(format!("shelf-rule-{section:?}"))
                .grow(1.0)
                .h(1.0)
                .fill(st.border.alpha(0.5)),
        )
        .child(
            text(count.to_string())
                .font(theme::ui_font(rune::TextStyle::new(12.0, 400.0), false))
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
    // 上游 `SidebarListMarkers.tsx:135` 外层 `mx-0.5`。
    list_item(
        format!("shelf-item-{section:?}"),
        row().w_full().px(2.0).child(header),
    )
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

    // 对齐上游 `SidebarGroup` 的 `p-[var(--sidebar-content-inset)]` = 8pt 与
    // `SidebarMenu` 的 `gap-1` = 4pt。
    let mut body = col().w_full().grow(1.0).min_h(0.0).px(8.0).py(8.0).gap(4.0);
    if visible_threads.is_empty() {
        body = body.child(
            text("还没有线程")
                .key("sidebar-body-empty")
                .font(theme::ui_font(rune::tok::type_::BODY, false))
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
    body = body.child(el().key("sidebar-body-spacer").grow(1.0));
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
    body.key("sidebar-body").scroll(rune::ScrollSpec {
        stick_bottom: false,
    })
}
