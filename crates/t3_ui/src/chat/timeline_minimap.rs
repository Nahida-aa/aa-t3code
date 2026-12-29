//! 时间线左侧轮次导航条（对齐 t3code `TimelineMinimap`）。
//!
//! 只渲染在时间线 viewport 左侧 gutter（侧边栏分割线与居中聊天 lane 之间）：
//! - 每个用户消息/轮次对应一条 24×2px 横线，间距 8pt；
//! - 点击横线调用 `scroll_into_view` 跳到对应轮次；
//! - 当前激活轮次（点击或默认最后一轮）高亮；
//! - gutter 窄于 48pt 时不常驻显示（对齐 t3code 的 persistent gutter 阈值）。

use crate::app::AppState;
use crate::theme;
use rune::{El, Tx, el, row};

use t3_shared::timeline::{
    TimelineMinimapItem, TimelineRow, derive_timeline_minimap_items, timeline_minimap_mark_top,
    timeline_minimap_rail_height,
};

/// t3code `TIMELINE_MINIMAP_PERSISTENT_GUTTER`：聊天 lane 两侧留白达到该宽度才常驻。
pub(crate) const PERSISTENT_GUTTER: f32 = 48.0;

const RAIL_WIDTH: f32 = 24.0;
const RAIL_LEFT: f32 = 32.0;
const MARK_HEIGHT: f32 = 2.0;
const MARK_HIT_HEIGHT: f32 = 12.0;

pub(crate) fn timeline_minimap(
    s: &AppState,
    theme: &theme::Theme,
    rows: &[TimelineRow],
    gutter_w: f32,
) -> El {
    let items = derive_timeline_minimap_items(rows);
    if items.is_empty() {
        return el().key("timeline-minimap").w(gutter_w);
    }
    let p = &theme.palette;
    let rail_h = timeline_minimap_rail_height(items.len());
    let rail_left = if gutter_w >= RAIL_LEFT + RAIL_WIDTH {
        RAIL_LEFT
    } else {
        ((gutter_w - RAIL_WIDTH) / 2.0).max(0.0)
    };
    let active_idx = s
        .timeline_minimap_active
        .as_ref()
        .and_then(|id| items.iter().position(|item| &item.id == id))
        .unwrap_or(items.len() - 1);

    let mut rail = el()
        .key("timeline-minimap-rail")
        .w(RAIL_WIDTH)
        .h(rail_h + MARK_HIT_HEIGHT);
    for (idx, item) in items.iter().enumerate() {
        let top = timeline_minimap_mark_top(idx, items.len(), rail_h);
        let active = idx == active_idx;
        let bar = el()
            .w(RAIL_WIDTH)
            .h(MARK_HEIGHT)
            .radius(1.0)
            .fill(if active {
                p.muted.alpha(0.85)
            } else {
                p.muted.alpha(0.32)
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
                .w(RAIL_WIDTH)
                .h(MARK_HIT_HEIGHT)
                .items_center()
                .justify_center()
                .role("button")
                .label(label)
                .on_press(move |s: &mut AppState, tx: &mut Tx| {
                    s.timeline_minimap_active = Some(item_id.clone());
                    if !target_key.is_empty() {
                        tx.scroll_into_view(target_key.clone());
                    }
                })
                .child(bar),
        );
    }

    el().key("timeline-minimap").w(gutter_w).h_full().child(
        row()
            .w_full()
            .h_full()
            .pl(rail_left)
            .items_center()
            .child(rail),
    )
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
