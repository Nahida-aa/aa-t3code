//! 时间线左侧轮次导航条（对齐 t3code `TimelineMinimap`）。
//!
//! 只渲染在时间线 viewport 左侧 gutter（侧边栏分割线与居中聊天 lane 之间）：
//! - 每个用户消息/轮次对应一条 2pt 高横线，激活条 24pt 宽，邻近条按
//!   `timeline_minimap_strip_width` 逐级收窄（16 / 10 / 8pt），间距 8pt；
//! - 点击横线调用 `scroll_into_view_in("timeline", ...)` 跳到对应轮次；
//! - 上个/下个轮次按钮位于轨道两端（对齐上游 `TimelineMinimapNavigationButton`）；
//! - 当前激活轮次（点击或默认最后一轮）高亮；
//! - gutter 窄于 48pt 或轮次少于 2 条时不常驻显示（对齐 t3code 的 persistent gutter 与
//!   `TIMELINE_MINIMAP_MIN_ITEMS` 阈值）。

use aa_ui_rune::icons;
use rune::{El, Icon, Tx, col, el, icon, row};

use crate::app::AppState;
use crate::theme;
use t3_shared::timeline::{
    TimelineMinimapItem, TimelineRow, derive_timeline_minimap_items, timeline_minimap_mark_top,
    timeline_minimap_rail_height, timeline_minimap_strip_width,
};

/// t3code `TIMELINE_MINIMAP_PERSISTENT_GUTTER`：聊天 lane 两侧留白达到该宽度才常驻。
pub(crate) const PERSISTENT_GUTTER: f32 = 48.0;
/// t3code `TIMELINE_MINIMAP_MIN_ITEMS`：少于 2 个轮次不显示导航条。
pub(crate) const MIN_ITEMS: usize = 2;

/// t3code `TIMELINE_MINIMAP_HIT_STRIP_LEFT` / `MAX_WIDTH` / `NAVIGATION_REACH`。
const HIT_STRIP_LEFT: f32 = 32.0;
const HIT_STRIP_MAX_WIDTH: f32 = 40.0;
const NAVIGATION_REACH: f32 = 14.0;
const MARK_HEIGHT: f32 = 2.0;
const MARK_HIT_HEIGHT: f32 = 12.0;
const NAV_BUTTON_SIZE: f32 = 16.0;

pub(crate) fn timeline_minimap(
    s: &AppState,
    theme: &theme::Theme,
    rows: &[TimelineRow],
    gutter_w: f32,
) -> El {
    let items = derive_timeline_minimap_items(rows);
    if items.len() < MIN_ITEMS {
        return el().key("timeline-minimap").w(gutter_w);
    }
    let p = &theme.palette;
    let rail_h = timeline_minimap_rail_height(items.len());
    let hit_left = HIT_STRIP_LEFT;
    let hit_width = (gutter_w - HIT_STRIP_LEFT).clamp(0.0, HIT_STRIP_MAX_WIDTH);
    let active_idx = s
        .timeline_minimap_active
        .as_ref()
        .and_then(|id| items.iter().position(|item| &item.id == id))
        .unwrap_or(items.len() - 1);

    let mut rail = el()
        .key("timeline-minimap-rail")
        .w(hit_width)
        .h(rail_h + MARK_HIT_HEIGHT);
    for (idx, item) in items.iter().enumerate() {
        let top = timeline_minimap_mark_top(idx, items.len(), rail_h);
        let active_distance = idx.abs_diff(active_idx);
        let strip_w = timeline_minimap_strip_width(active_distance);
        let bar = el()
            .key(format!("timeline-minimap-bar-{idx}"))
            .w(strip_w)
            .h(MARK_HEIGHT)
            .radius(1.0)
            .fill(if active_distance == 0 {
                p.muted.alpha(0.60)
            } else {
                p.muted.alpha(0.25)
            });
        let item_id = item.id.clone();
        let target_key = rows
            .get(item.row_index)
            .map(TimelineRow::dom_key)
            .unwrap_or_default();
        let label = mark_label(item);
        rail = rail.child(
            row()
                .key(format!("timeline-minimap-mark-{idx}"))
                .absolute(0.0, top)
                .w(hit_width)
                .h(MARK_HIT_HEIGHT)
                .role("button")
                .label(label)
                .on_press(move |s: &mut AppState, tx: &mut Tx| {
                    select_turn(s, tx, &item_id, &target_key);
                })
                .child(bar),
        );
    }

    let prev_item = active_idx.checked_sub(1).and_then(|idx| items.get(idx));
    let next_item = items.get(active_idx + 1);
    let show_nav = hit_width >= NAVIGATION_REACH;

    let mut stack = col().items_center().gap(4.0);
    if show_nav {
        stack = stack.child(nav_button(
            "timeline-minimap-prev",
            "Previous turn",
            &icons::CHEVRON_UP,
            prev_item,
            p,
        ));
    }
    stack = stack.child(rail);
    if show_nav {
        stack = stack.child(nav_button(
            "timeline-minimap-next",
            "Next turn",
            &icons::CHEVRON_DOWN,
            next_item,
            p,
        ));
    }

    el().key("timeline-minimap").w(gutter_w).h_full().child(
        row()
            .w_full()
            .h_full()
            .pl(hit_left)
            .items_center()
            .justify_center()
            .child(stack),
    )
}

fn nav_button(
    key: &str,
    label: &str,
    nav_icon: &'static Icon,
    target: Option<&TimelineMinimapItem>,
    p: &theme::Palette,
) -> El {
    let mut el = el()
        .key(key)
        .w(HIT_STRIP_MAX_WIDTH)
        .h(NAV_BUTTON_SIZE)
        .items_center()
        .justify_center()
        .radius(4.0)
        .role("button")
        .label(label)
        .child(icon(nav_icon, 12.0).color(if target.is_some() {
            p.muted
        } else {
            p.muted.alpha(0.25)
        }));
    if let Some(item) = target {
        let item_id = item.id.clone();
        el = el.on_press(move |s: &mut AppState, tx: &mut Tx| {
            select_turn(s, tx, &item_id, &item_id);
        });
    }
    el
}

fn select_turn(s: &mut AppState, tx: &mut Tx, item_id: &str, target_key: &str) {
    s.timeline_minimap_active = Some(item_id.to_owned());
    if !target_key.is_empty() {
        tx.scroll_into_view_in("timeline", target_key.to_owned());
    }
}

fn mark_label(item: &TimelineMinimapItem) -> String {
    let user: String = item.user_text.trim().chars().take(80).collect();
    match item.assistant_text.as_deref() {
        Some(text) if !text.trim().is_empty() => {
            let assistant: String = text.trim().chars().take(120).collect();
            format!("{user} — {assistant}")
        }
        _ => user,
    }
}
