//! 时间线左侧轮次导航条（对齐 t3code `TimelineMinimap`）。
//!
//! 只渲染在时间线 viewport 左侧 gutter（侧边栏分割线与居中聊天 lane 之间）：
//! - 每个用户消息/轮次对应一条 2pt 高横线；未悬停时 `activeIndex = null`，
//!   全部条落到上游 `scale-x-[0.333]` 的最小宽度 7.992pt 与 `muted/25`；
//!   指针悬停轨道时按 `timeline_minimap_strip_width` 以悬停项为中心做鱼眼
//!   逐级展开（24 / 16 / 10 / 8pt）与渐进高亮；
//! - 悬停时右侧显示 `dropdown-glass` 预览气泡（用户正文单行 + 助手正文 3 行）；
//! - 视口内轮次通过 `on_intersection` 叠加 `foreground/55` 前景高亮；
//! - 点击横线调用 `scroll_into_view_in("timeline", ...)` 跳到对应轮次；
//! - 上个/下个轮次按钮位于轨道两端，默认隐藏、悬停或聚焦时淡入；
//! - gutter 达到 48pt 时常驻显示，否则只在精细指针悬停 8pt 命中区时淡入
//!   （对齐 `resolveTimelineMinimapHasPersistentGutter` / `resolveTimelineMinimapHitStrip`）；
//!   轮次少于 2 条时完全不显示（`TIMELINE_MINIMAP_MIN_ITEMS`）。

use aa_ui_rune::icons;
use rune::{
    Color, El, Icon, PointerEvent, ScrollPos, ScrollSource, TextStyle, Tx, col, el, icon, row, text,
};
use t3_shared::timeline::{
    TimelineFollowEvent, TimelineMinimapItem, TimelineNavigationSource, TimelineRow,
    apply_timeline_navigation, derive_timeline_minimap_items, timeline_minimap_mark_count,
    timeline_minimap_mark_index, timeline_minimap_mark_top, timeline_minimap_preview_text,
    timeline_minimap_rail_height, timeline_minimap_strip_alpha, timeline_minimap_strip_width,
    timeline_minimap_turn_in_view, transition_timeline_follow,
};

use crate::app::AppState;
use crate::theme;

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
/// 上游 `button.tsx` `size="icon-micro"`：20×20pt 按钮 + 12pt chevron。
const NAV_BUTTON_SIZE: f32 = 20.0;
const NAV_ICON_SIZE: f32 = 12.0;
/// 上游 `NAVIGATION_PLACEMENT`：`left-1 -translate-x-1/2` 与轨道两端 6px 间距。
const NAV_CENTER_LEFT: f32 = 4.0;
const NAV_GAP: f32 = 6.0;
/// 上游 `TimelineMinimap.tsx:397`：`left-8 w-80 rounded-xl p-3`。
const PREVIEW_LEFT: f32 = 32.0;
const PREVIEW_WIDTH: f32 = 320.0;
const PREVIEW_RADIUS: f32 = 12.0;
const PREVIEW_PADDING: f32 = 12.0;
const PREVIEW_GLASS_BLUR: f32 = 12.0;
const PREVIEW_GLASS_OPACITY: f32 = 0.8;
/// 上游 `-translate-y-1/2` 按气泡自身高度居中：单行约 41.5pt、双行约 63pt。
const PREVIEW_HALF_HEIGHT_ONE_LINE: f32 = 20.75;
const PREVIEW_HALF_HEIGHT_TWO_LINE: f32 = 31.5;

/// minimap 的交互状态，按当前可见轮次与指针位置驱动。
#[derive(Default)]
pub(crate) struct MinimapState {
    /// 指针悬停的标记索引（仅悬停时启用 fisheye 与预览气泡）。
    pub(crate) hover: Option<usize>,
    /// 指针是否悬停在轨道上。
    pub(crate) rail_hover: bool,
    /// 指针是否悬停在上/下导航按钮上（控制箭头显隐，优先于轨道）。
    pub(crate) nav_hover: Option<MinimapControl>,
    /// 时间线滚动视口在窗口中的矩形 `[x, y, w, h]`。
    pub(crate) timeline_rect: Option<[f32; 4]>,
    /// 每个轮次用户行在窗口中的矩形（按 minimap item 索引）。
    pub(crate) turn_rects: Vec<[f32; 4]>,
    /// 滚动偏移与视口高度，驱动 `currentIndex` 与 in-view 判定。
    pub(crate) scroll_offset: f32,
    pub(crate) scroll_max: f32,
    pub(crate) scroll_viewport_h: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MinimapControl {
    #[default]
    Rail,
    Previous,
    Next,
}

pub(crate) struct MinimapLayout {
    /// `chat-stage` 左侧供居中 gutter 的宽度（不含 `chat_pad`）。
    pub gutter_w: f32,
    /// 上游 `lane.left - viewport.left`（含 `chat_pad` 基线），驱动持久判定与命中区。
    pub side_gutter: f32,
    pub chat_pad: f32,
    pub viewport_w: f32,
    pub timeline_viewport_h: f32,
    pub main_x: f32,
    pub titlebar_h: f32,
}

pub(crate) fn timeline_minimap(
    s: &AppState,
    theme: &theme::Theme,
    rows: &[TimelineRow],
    layout: MinimapLayout,
    layer: &mut Vec<El>,
) -> El {
    let gutter_w = layout.gutter_w;
    let side_gutter = layout.side_gutter;
    let chat_pad = layout.chat_pad;
    let timeline_viewport_h = layout.timeline_viewport_h;
    let main_x = layout.main_x;
    let titlebar_h = layout.titlebar_h;
    let items = derive_timeline_minimap_items(rows);
    if items.len() < MIN_ITEMS {
        return el().key("timeline-minimap").w(gutter_w);
    }
    let p = &theme.palette;
    // 上游 `resolveTimelineMinimapHasPersistentGutter`：round 容忍缩放下半像素误差。
    let persistent = side_gutter.round() >= PERSISTENT_GUTTER;
    // 上游 `resolveTimelineMinimapHitStrip`：窄 gutter 时保留 `min(8, sideGutter)` 命中区
    // 支持精细指针悬停淡入。上游手柄在命中区右侧，本端 `sidebar-resize` 手柄跨过
    // `main_x` 右缘 ~7.5pt，故把命中区右移到手柄之后，避免被手柄吞掉 hover。
    let (hit_left, hit_width) = if side_gutter < HIT_STRIP_LEFT + NAVIGATION_REACH {
        let left = 8.0_f32.min(side_gutter);
        (left, 8.0_f32.min(side_gutter - left))
    } else {
        (
            HIT_STRIP_LEFT,
            (side_gutter - HIT_STRIP_LEFT).min(HIT_STRIP_MAX_WIDTH),
        )
    };
    // 非持久 gutter 下默认 `opacity-0`，仅指针悬停命中区时淡入绘制层。
    let painted = persistent || s.minimap.rail_hover || s.minimap.nav_hover.is_some();
    let rail_h = timeline_minimap_rail_height(items.len(), timeline_viewport_h);
    let mark_count = timeline_minimap_mark_count(items.len(), rail_h);
    let item_count = items.len();
    let fisheye_idx = s.minimap.hover.filter(|idx| *idx < items.len());

    // 上游 `data-in-view`：轮次的可见区间由用户行 y 至下一个用户行 y，
    // 与滚动视口 `[y, y+h]` 相交即点亮前景（对齐 `isTimelineMinimapTurnVisible`）。
    let visible_start = s.minimap.timeline_rect.map(|r| r[1]).unwrap_or(0.0);
    let visible_end = s
        .minimap
        .timeline_rect
        .map(|r| r[1] + r[3])
        .unwrap_or(timeline_viewport_h);
    let in_view: Vec<usize> = (0..item_count)
        .filter(|&idx| {
            s.minimap.turn_rects.get(idx).is_some_and(|rect| {
                let next_top = s.minimap.turn_rects.get(idx + 1).map(|next| next[1]);
                timeline_minimap_turn_in_view(rect[1], next_top, visible_start, visible_end)
            })
        })
        .collect();

    // 上游 `resolveTimelineMinimapCurrentIndex`：优先取第一个可见轮次，
    // 否则回退到点击轮次或最后一轮。
    let current_idx = in_view
        .first()
        .copied()
        .or_else(|| {
            s.timeline_minimap_active
                .as_ref()
                .and_then(|id| items.iter().position(|item| &item.id == id))
        })
        .unwrap_or(items.len() - 1);
    let prev_item = current_idx.checked_sub(1).and_then(|idx| items.get(idx));
    let next_item = items.get(current_idx + 1);
    let show_nav = hit_width >= NAVIGATION_REACH;

    // 上游 painted 层左缘为聊天列左缘（不含 `.messages-timeline-scroll` 的 padding），
    // 条条左缘 = main_x + hit_left；箭头 `left-1 -translate-x-1/2` 中心在条左 +4pt。
    let nav_overhang = NAV_BUTTON_SIZE / 2.0 - NAV_CENTER_LEFT;
    let stage_left = (hit_left - nav_overhang - chat_pad).max(0.0);
    let rail_x = hit_left - chat_pad - stage_left;
    let nav_left = rail_x - nav_overhang;
    // 上游箭头相对 rail（高度 = rail_h）两端各 6pt：`bottom/top-[calc(100%+6px)]`。
    let nav_band = NAV_BUTTON_SIZE + NAV_GAP;
    let stage_h = if show_nav {
        rail_h + 2.0 * nav_band
    } else {
        rail_h
    };
    let rail_y = if show_nav { nav_band } else { 0.0 };

    // 鱼眼展开时最长 24pt；容器留足宽度，避免窄 gutter 下条条触发布局溢出警告。
    let rail_w = hit_width.max(24.0);
    let mut rail = el()
        .key("timeline-minimap-rail")
        .w(rail_w)
        .h(rail_h)
        .on_hover_change(|s: &mut AppState, hovered: bool, _tx: &mut Tx| {
            if !hovered {
                s.minimap.hover = None;
                s.minimap.rail_hover = false;
                s.minimap.nav_hover = None;
            }
        })
        .on_pointer_move_local(move |s: &mut AppState, ev: PointerEvent, _tx: &mut Tx| {
            let idx = pointer_to_mark_index(ev.y, rail_h, item_count);
            s.minimap.rail_hover = true;
            s.minimap.hover = idx;
        });

    let mut marks: Vec<Vec<&TimelineMinimapItem>> = vec![Vec::new(); mark_count];
    for (idx, item) in items.iter().enumerate() {
        marks[timeline_minimap_mark_index(idx, item_count, mark_count)].push(item);
    }

    for (mark_idx, mark_items) in marks.iter().enumerate() {
        let top = timeline_minimap_mark_top(mark_idx, mark_count, rail_h);
        let active_distance = fisheye_idx.map(|hover_idx| {
            let hover_mark = timeline_minimap_mark_index(hover_idx, item_count, mark_count);
            mark_idx.abs_diff(hover_mark)
        });
        let (strip_w, alpha) = match active_distance {
            Some(distance) => (
                timeline_minimap_strip_width(distance),
                timeline_minimap_strip_alpha(distance, false),
            ),
            None => (
                t3_shared::timeline::TIMELINE_MINIMAP_IDLE_STRIP_WIDTH,
                timeline_minimap_strip_alpha(usize::MAX, false),
            ),
        };
        // 上游 `data-in-view`：长会话多条共用一条 strip 时任一条可见即点亮前景。
        let mark_in_view = in_view.iter().any(|&item_idx| {
            timeline_minimap_mark_index(item_idx, item_count, mark_count) == mark_idx
        });
        let bar = el()
            .key(format!("timeline-minimap-bar-{mark_idx}"))
            .w(strip_w)
            .h(MARK_HEIGHT)
            .radius(1.0)
            .opacity(if painted { 1.0 } else { 0.0 })
            .fill(p.muted.alpha(alpha))
            .child(if mark_in_view {
                el().w_full().h_full().radius(1.0).fill(p.fg.alpha(0.55))
            } else {
                el()
            });
        let first = mark_items[0];
        let item_id = first.id.clone();
        let target_key = rows
            .get(first.row_index)
            .map(TimelineRow::dom_key)
            .unwrap_or_default();
        let label = mark_label(first);
        rail = rail.child(
            row()
                .key(format!("timeline-minimap-mark-{mark_idx}"))
                // 上游 strip 用 `-translate-y-1/2` 以 top% 为中心；命中区上下各扩 4pt。
                .absolute(0.0, top - MARK_HIT_HEIGHT / 2.0)
                .w(rail_w)
                .h(MARK_HIT_HEIGHT)
                .items_center()
                .role("button")
                .label(label)
                .on_press(move |s: &mut AppState, tx: &mut Tx| {
                    select_turn(s, tx, &item_id, &target_key);
                })
                .child(bar),
        );
    }

    let mut stage = el().w(rail_w + nav_overhang).h(stage_h).child(
        row()
            .absolute(rail_x, rail_y)
            .w(rail_w)
            .h(rail_h)
            .child(rail),
    );
    if show_nav {
        let visible = painted;
        stage = stage
            .child(nav_button(
                NavButtonSpec {
                    key: "timeline-minimap-prev",
                    label: "Previous turn",
                    nav_icon: &icons::CHEVRON_UP,
                    control: MinimapControl::Previous,
                    target: prev_item,
                    visible,
                    pressed: s.minimap.nav_hover == Some(MinimapControl::Previous),
                    left: nav_left,
                    top: 0.0,
                },
                p,
            ))
            .child(nav_button(
                NavButtonSpec {
                    key: "timeline-minimap-next",
                    label: "Next turn",
                    nav_icon: &icons::CHEVRON_DOWN,
                    control: MinimapControl::Next,
                    target: next_item,
                    visible,
                    pressed: s.minimap.nav_hover == Some(MinimapControl::Next),
                    left: nav_left,
                    top: rail_y + rail_h + NAV_GAP,
                },
                p,
            ));
    }

    // 悬停预览气泡：对齐上游 `left-8 w-80 rounded-xl p-3 dropdown-glass shadow-xl shadow-black/25`，
    // 绘制在 layer 上避免被 gutter 宽度裁切，位置相对聊天列左缘 + 32pt。
    if let Some(hover_idx) = fisheye_idx.filter(|_| painted) {
        let item = &items[hover_idx];
        let user_text = timeline_minimap_preview_text(&item.user_text)
            .unwrap_or_else(|| "User message".to_owned());
        let assistant_text = item
            .assistant_text
            .as_deref()
            .and_then(timeline_minimap_preview_text);
        let top_percent = timeline_minimap_mark_top(hover_idx, item_count, 1.0);
        // 上游 `top: activeTopPercent%` 相对 rail 高度，气泡中心 `-translate-y-1/2`。
        let bubble_center =
            titlebar_h + (timeline_viewport_h - rail_h) / 2.0 + rail_h * top_percent;
        let bubble_top = bubble_center
            - if assistant_text.is_some() {
                PREVIEW_HALF_HEIGHT_TWO_LINE
            } else {
                PREVIEW_HALF_HEIGHT_ONE_LINE
            };
        // 上游是 `block` 垂直布局：用户正文在上（单行截断），助手正文在下（最多 3 行）。
        let bubble_w =
            PREVIEW_WIDTH.min((layout.viewport_w - main_x - PREVIEW_LEFT - 8.0).max(0.0));
        let bubble = col()
            .key("timeline-minimap-preview")
            .pin(Some(main_x + PREVIEW_LEFT), Some(bubble_top), None, None)
            .w(bubble_w)
            .fill(p.surface_overlay.alpha(PREVIEW_GLASS_OPACITY))
            .backdrop_blur(PREVIEW_GLASS_BLUR)
            .border(1.0, p.border.alpha(0.65))
            .radius(PREVIEW_RADIUS)
            .shadow(20.0, 40.0, Color::BLACK.alpha(0.25))
            .padding(PREVIEW_PADDING)
            .gap(4.0)
            .child(
                text(user_text)
                    .font(theme::ui_font(TextStyle::new(14.0, 500.0), false))
                    .color(p.fg)
                    .max_lines(1)
                    .truncate(),
            );
        let bubble = if let Some(assistant) = assistant_text {
            bubble.child(
                text(assistant)
                    .font(theme::ui_font(TextStyle::new(14.0, 400.0), false))
                    .color(p.muted)
                    .max_lines(3),
            )
        } else {
            bubble
        };
        layer.push(bubble);
    }

    // 窄 gutter 下 stage 可能比 chat_pad+centering_gutter 宽，避免布局溢出警告。
    let root_w = gutter_w.max(stage_left + rail_w + nav_overhang);
    el().key("timeline-minimap").w(root_w).h_full().child(
        row()
            .w_full()
            .h_full()
            .pl(stage_left)
            .items_center()
            .child(stage),
    )
}

struct NavButtonSpec<'a> {
    key: &'static str,
    label: &'static str,
    nav_icon: &'static Icon,
    control: MinimapControl,
    target: Option<&'a TimelineMinimapItem>,
    visible: bool,
    pressed: bool,
    left: f32,
    top: f32,
}

fn nav_button(spec: NavButtonSpec<'_>, p: &theme::Palette) -> El {
    let NavButtonSpec {
        key,
        label,
        nav_icon,
        control,
        target,
        visible,
        pressed,
        left,
        top,
    } = spec;
    let active = pressed && target.is_some();
    let mut el = el()
        .key(key)
        .absolute(left, top)
        .w(NAV_BUTTON_SIZE)
        .h(NAV_BUTTON_SIZE)
        .items_center()
        .justify_center()
        .radius(4.0)
        .fill(if active { p.hover } else { p.bg.alpha(0.0) })
        .role("button")
        .label(label)
        .on_pointer_move_local(move |s: &mut AppState, _ev: PointerEvent, _tx: &mut Tx| {
            if s.minimap.nav_hover != Some(control) {
                s.minimap.nav_hover = Some(control);
            }
        })
        .on_hover(move |s: &mut AppState| {
            s.minimap.nav_hover = Some(control);
        })
        .on_hover_change(move |s: &mut AppState, is_hovered: bool, _tx: &mut Tx| {
            if is_hovered {
                s.minimap.nav_hover = Some(control);
            } else if s.minimap.nav_hover == Some(control) {
                s.minimap.nav_hover = None;
            }
        })
        .child(
            icon(nav_icon, NAV_ICON_SIZE)
                .opacity(if visible { 1.0 } else { 0.0 })
                .color(if target.is_some() {
                    p.fg.alpha(if active { 1.0 } else { 0.9 })
                } else {
                    p.fg.alpha(0.25)
                }),
        );
    if let Some(item) = target {
        let item_id = item.id.clone();
        el = el.on_press(move |s: &mut AppState, tx: &mut Tx| {
            select_turn(s, tx, &item_id, &item_id);
        });
    }
    el
}

/// 记录单个轮次用户行在窗口中的矩形，供 `data-in-view` 判定使用。
pub(crate) fn observe_turn_visibility(el: El, item_index: Option<usize>) -> El {
    let Some(item_index) = item_index else {
        return el;
    };
    el.on_layout_tx(move |s: &mut AppState, rect: [f32; 4], tx: &mut Tx| {
        if s.minimap.turn_rects.len() <= item_index {
            s.minimap.turn_rects.resize(item_index + 1, [0.0; 4]);
        }
        s.minimap.turn_rects[item_index] = rect;
        tx.live_only();
    })
}

/// 在时间线滚动视口上观察视口矩形与滚动偏移，驱动 in-view、当前轮次与 `TimelineFollow`。
pub(crate) fn observe_timeline_scroll(el: El) -> El {
    el.on_layout_tx(|s: &mut AppState, rect: [f32; 4], tx: &mut Tx| {
        s.minimap.timeline_rect = Some(rect);
        tx.live_only();
    })
    .on_scroll_offset_state(|s: &mut AppState, pos: ScrollPos, tx: &mut Tx| {
        let at_end = pos.max[1] <= 0.0 || pos.offset[1] >= pos.max[1] - FOLLOW_END_BAND_PT;
        let scrolls_up = pos.offset[1] < s.minimap.scroll_offset - 0.5;
        let can_scroll_up = pos.offset[1] > 0.5;
        let away_from_end = !at_end;
        // 对齐 `timelineViewport.ts:299-361`：
        // Direct = wheel/key/pointer/touch（按滚动方向与末端带区分），
        // Momentum = scroll 惯性，Programmatic/None 不释放跟随。
        let before = s.timeline_follow;
        match pos.source {
            ScrollSource::Direct => {
                let source = if scrolls_up {
                    TimelineNavigationSource::WheelUp
                } else {
                    TimelineNavigationSource::WheelDown
                };
                s.timeline_follow =
                    apply_timeline_navigation(before, source, can_scroll_up, away_from_end, at_end);
            }
            ScrollSource::Momentum => {
                s.timeline_follow = apply_timeline_navigation(
                    before,
                    TimelineNavigationSource::Scroll,
                    can_scroll_up,
                    away_from_end,
                    at_end,
                );
            }
            _ => {}
        }
        s.minimap.scroll_offset = pos.offset[1];
        s.minimap.scroll_max = pos.max[1];
        s.minimap.scroll_viewport_h = pos.viewport[1];
        if before == s.timeline_follow {
            tx.live_only();
        }
    })
}

/// 对齐上游 `LEGEND_LIST_END_BAND` 的 24pt 末端判定带。
const FOLLOW_END_BAND_PT: f32 = 24.0;

fn select_turn(s: &mut AppState, tx: &mut Tx, item_id: &str, target_key: &str) {
    s.timeline_minimap_active = Some(item_id.to_owned());
    if !target_key.is_empty() {
        s.timeline_follow =
            transition_timeline_follow(s.timeline_follow, TimelineFollowEvent::Navigated);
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
