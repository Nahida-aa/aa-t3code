//! 时间线左侧轮次导航条（对齐 t3code `TimelineMinimap`）。
//!
//! 只渲染在时间线 viewport 左侧 gutter（侧边栏分割线与居中聊天 lane 之间）：
//! - 每个用户消息/轮次对应一条 2pt 高横线；未悬停时 `activeIndex = null`，
//!   全部条落到上游 `scale-x-[0.333]` 的最小宽度 7.992pt 与 `muted/25`；
//!   指针悬停轨道时按 `timeline_minimap_strip_width` 以悬停项为中心做鱼眼
//!   逐级展开（24 / 16 / 10 / 8pt）与渐进高亮；
//! - 点击横线调用 `scroll_into_view_in("timeline", ...)` 跳到对应轮次；
//! - 上个/下个轮次按钮位于轨道两端（对齐上游 `TimelineMinimapNavigationButton`）；
//! - 当前激活轮次（点击或默认最后一轮）高亮；
//! - gutter 窄于 48pt 或轮次少于 2 条时不常驻显示（对齐 t3code 的 persistent gutter 与
//!   `TIMELINE_MINIMAP_MIN_ITEMS` 阈值）。

use aa_ui_rune::icons;
use rune::{El, Icon, PointerEvent, Tx, el, icon, row};

use crate::app::AppState;
use crate::theme;
use t3_shared::timeline::{
    TimelineMinimapItem, TimelineRow, derive_timeline_minimap_items, timeline_minimap_mark_top,
    timeline_minimap_rail_height, timeline_minimap_strip_alpha, timeline_minimap_strip_width,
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
/// 上游 `NAVIGATION_PLACEMENT`：`left-1 -translate-x-1/2` 与轨道两端 6px 间距。
const NAV_CENTER_LEFT: f32 = 4.0;
const NAV_GAP: f32 = 6.0;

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
    // 上游 TimelineMinimap.tsx:358-376：未悬停时 activeIndex = null，
    // activeDistance = null → 所有条 scale-x-[0.333]（7.992pt）与 muted/25；
    // 悬停时以悬停项为中心鱼眼展开 24 / 16 / 10 / 8pt 并渐进高亮。
    let fisheye_idx = s.timeline_minimap_hover.filter(|idx| *idx < items.len());
    let item_count = items.len();

    let rail_h_total = rail_h + MARK_HIT_HEIGHT;
    let mut rail = el()
        .key("timeline-minimap-rail")
        .w(hit_width)
        .h(rail_h_total)
        .on_hover_change(|s: &mut AppState, hovered: bool, _tx: &mut Tx| {
            if !hovered {
                s.timeline_minimap_hover = None;
            }
        })
        .on_pointer_move_local(move |s: &mut AppState, ev: PointerEvent, tx: &mut Tx| {
            let idx = pointer_to_mark_index(ev.y, rail_h_total, item_count);
            if s.timeline_minimap_hover != idx {
                s.timeline_minimap_hover = idx;
                tx.live_only();
            }
        });
    for (idx, item) in items.iter().enumerate() {
        let top = timeline_minimap_mark_top(idx, items.len(), rail_h);
        let (strip_w, alpha) = match fisheye_idx {
            Some(hover_idx) => {
                let distance = idx.abs_diff(hover_idx);
                (
                    timeline_minimap_strip_width(distance),
                    timeline_minimap_strip_alpha(distance),
                )
            }
            None => (t3_shared::timeline::TIMELINE_MINIMAP_IDLE_STRIP_WIDTH, 0.25),
        };
        let bar = el()
            .key(format!("timeline-minimap-bar-{idx}"))
            .w(strip_w)
            .h(MARK_HEIGHT)
            .radius(1.0)
            .fill(p.muted.alpha(alpha));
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
    // 上游 `left-1 -translate-x-1/2`：箭头中心在条左侧 +4pt；
    // 16pt 按钮左缘比条左侧早 4pt，故容器左移 4pt 避免 overflow 告警。
    let nav_overhang = NAV_BUTTON_SIZE / 2.0 - NAV_CENTER_LEFT;
    let stage_left = (hit_left - nav_overhang).max(0.0);
    let rail_x = hit_left - stage_left;
    let nav_band = NAV_GAP + NAV_BUTTON_SIZE;
    let stage_h = if show_nav {
        rail_h_total + 2.0 * nav_band
    } else {
        rail_h_total
    };
    let rail_y = if show_nav { nav_band } else { 0.0 };

    let mut stage = el().w(hit_width + nav_overhang).h(stage_h).child(
        row()
            .absolute(rail_x, rail_y)
            .w(hit_width)
            .h(rail_h_total)
            .child(rail),
    );
    if show_nav {
        stage = stage
            .child(nav_button(
                "timeline-minimap-prev",
                "Previous turn",
                &icons::CHEVRON_UP,
                prev_item,
                p,
                0.0,
                0.0,
            ))
            .child(nav_button(
                "timeline-minimap-next",
                "Next turn",
                &icons::CHEVRON_DOWN,
                next_item,
                p,
                0.0,
                nav_band + rail_h_total + NAV_GAP,
            ));
    }

    el().key("timeline-minimap").w(gutter_w).h_full().child(
        row()
            .w_full()
            .h_full()
            .pl(stage_left)
            .items_center()
            .justify_center()
            .child(stage),
    )
}

fn nav_button(
    key: &str,
    label: &str,
    nav_icon: &'static Icon,
    target: Option<&TimelineMinimapItem>,
    p: &theme::Palette,
    left: f32,
    top: f32,
) -> El {
    let mut el = el()
        .key(key)
        .absolute(left, top)
        .w(NAV_BUTTON_SIZE)
        .h(NAV_BUTTON_SIZE)
        .items_center()
        .justify_center()
        .radius(4.0)
        .role("button")
        .label(label)
        .child(icon(nav_icon, 16.0).color(if target.is_some() {
            p.fg.alpha(0.9)
        } else {
            p.fg.alpha(0.25)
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

/// 对齐 `MessagesTimeline.logic.ts:432-447` 的 `resolveTimelineMinimapIndexFromPointer`。
fn pointer_to_mark_index(pointer_y: f32, rail_h: f32, item_count: usize) -> Option<usize> {
    if rail_h <= 0.0 || item_count == 0 {
        return None;
    }
    if item_count == 1 {
        return Some(0);
    }
    let progress = (pointer_y / rail_h).clamp(0.0, 1.0);
    Some((progress * (item_count - 1) as f32).round() as usize)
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
