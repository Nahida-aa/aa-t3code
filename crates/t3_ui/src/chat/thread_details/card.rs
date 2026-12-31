//! 聊天区线程详情卡容器（对齐上游 `ThreadDetailsCard.tsx`）。
//!
//! 负责密度测量与回传、玻璃卡片与滚动、内联 `<aside>` / popover 双形态、
//! 关闭例外（Escape 拖拽、查找栏）；内容行由 `panel.rd`（`ThreadDetailsPanel.tsx`）注入。

use rune::{Align, El, Side, Tx, el, row, text};
use rune_kit::{PopupItem, PopupList};
use t3_shared::sidebar_width::clamp_sidebar_width;
use t3_shared::thread_details::{
    THREAD_DETAILS_CARD_GAP, THREAD_DETAILS_PANEL_WIDTH, ThreadDetailsCardPlacement,
    ThreadDetailsDensity, ThreadPanelVisibility, resolve_card_density,
    resolve_thread_details_card_layout,
};

use crate::app::{AppState, TITLEBAR_H, persist_ui};
use crate::chat::thread_details::items_menu::items_menu;
use crate::chat::thread_details::panel::build_items;
use crate::theme::{Theme, kit};

const TOGGLE_KEY: &str = "titlebar-thread-details-toggle";
pub(crate) const POPOVER_KEY: &str = "thread-details-popover";
pub(crate) const VISIBILITY_KEY: &str = "thread-details-inline-card";
pub(crate) const ITEMS_MENU_KEY: &str = "thread-details-items-menu";
pub(crate) const CHOOSE_KEY: &str = "thread-details-choose-items";

// 上游 `ThreadDetailsControl` / `ThreadDetailsSection` / `ThreadDetailsCard` 的内部样式：
// 卡片 dropdown-glass + rounded-2xl(16pt)，行 h-8(32pt) + gap-2.5(10pt) + px-2.5(10pt)，
// 行文本 13pt/500 text-foreground/80，分区标题 2xs(11pt)/500 muted。
pub(crate) const DETAILS_ROW_HEIGHT: f32 = 32.0;
// rune-kit `PopupRow` 自带 px(8)；外层补 2pt 对齐上游 `ThreadDetailsControl` 的 px-2.5(10pt)。
pub(crate) const DETAILS_LIST_PADDING: f32 = 10.0;
const DETAILS_CARD_RADIUS: f32 = 16.0;
const DETAILS_GLASS_BLUR: f32 = 12.0;
const DETAILS_GLASS_OPACITY: f32 = 0.8;
const DETAILS_SECTION_HEADER_HEIGHT: f32 = 24.0;
const DETAILS_DIVIDER_HEIGHT: f32 = 9.0;
/// 上游 `ThreadDetailsCard.tsx:89` 的 popover 高度：`container.height - 52`。
const POPOVER_HEIGHT_OFFSET: f32 = 52.0;

pub(crate) fn main_width(s: &AppState, viewport_w: f32) -> f32 {
    let sidebar_w = if s.sidebar_open {
        clamp_sidebar_width(s.sidebar_width, viewport_w, s.interface_font_size)
    } else {
        0.0
    };
    let right_panel_w = if s.right_panel_open {
        crate::chrome::right_panel::panel_width(s)
    } else {
        0.0
    };
    (viewport_w - sidebar_w - right_panel_w).max(0.0)
}

/// 与 `view` 中 `chat_view` 高度一致的聊天容器高度（窗口高 - 标题栏）。
pub(crate) fn placement_for(
    s: &AppState,
    viewport_w: f32,
    viewport_h: f32,
) -> Option<ThreadDetailsCardPlacement> {
    resolve_thread_details_card_layout(main_width(s, viewport_w), viewport_h - TITLEBAR_H)
}

/// 当前视口下是否处于内联模式（上游 `detailsCardMode === "inline"`）。
pub(crate) fn is_inline_mode(s: &AppState, viewport_w: f32, viewport_h: f32) -> bool {
    placement_for(s, viewport_w, viewport_h).is_some()
}

/// 上游 `ChatView.tsx:4245` 的 popover anchor：聊天列 header（不是标题栏切换按钮）。
fn popover_anchor_rect(s: &AppState, viewport_w: f32) -> [f32; 4] {
    let sidebar_w = if s.sidebar_open {
        clamp_sidebar_width(s.sidebar_width, viewport_w, s.interface_font_size)
    } else {
        0.0
    };
    let right_panel_w = if s.right_panel_open {
        crate::chrome::right_panel::panel_width(s)
    } else {
        0.0
    };
    let main_w = (viewport_w - sidebar_w - right_panel_w).max(0.0);
    [sidebar_w, 0.0, main_w, TITLEBAR_H]
}

/// 内联卡片占据的右侧宽度（上游 `liveCardReserve`），未打开或 popover 模式为 0。
pub(crate) fn inline_reserve(s: &AppState, viewport_w: f32, viewport_h: f32) -> f32 {
    let Some(p) = placement_for(s, viewport_w, viewport_h) else {
        return 0.0;
    };
    if visibility_for(s).for_mode(true) {
        p.width + p.right + t3_shared::thread_details::DETAILS_CARD_CLEARANCE
    } else {
        0.0
    }
}

pub(crate) fn visibility_for(s: &AppState) -> ThreadPanelVisibility {
    s.thread_details_prefs
        .panel_visibility
        .get(s.selected_thread.as_deref().unwrap_or(""))
        .copied()
        .unwrap_or(ThreadPanelVisibility::DEFAULT)
}

/// 对齐上游 `updateThreadPanelVisibilityMap`：回到默认可见性时删除显式覆写条目。
pub(crate) fn set_visibility(s: &mut AppState, next: ThreadPanelVisibility) {
    let key = s.selected_thread.clone().unwrap_or_default();
    if next.is_default_override() {
        s.thread_details_prefs.panel_visibility.remove(&key);
    } else {
        s.thread_details_prefs.panel_visibility.insert(key, next);
    }
}

pub(crate) fn is_open(s: &AppState, inline: bool) -> bool {
    visibility_for(s).for_mode(inline)
}

/// 标题栏切换按钮：内联模式切换 `inlineOpen`，popover 模式切换 `popoverOpen`。
pub(crate) fn toggle_open(s: &mut AppState, inline: bool) {
    let next = visibility_for(s).with_mode(inline, !is_open(s, inline));
    set_visibility(s, next);
    if !inline {
        s.thread_details_items_open = false;
    }
    persist_ui(s);
}

/// 上游 `THREAD_DETAILS_PANEL_CONTROL_CLASS`：13pt/500，`text-foreground/80`。
pub(crate) fn details_label(theme: &Theme, label: &str, key: impl Into<String>) -> rune::El {
    text(label.to_owned())
        .key(key.into())
        .font(crate::theme::ui_font(
            rune::TextStyle::new(13.0, 500.0),
            false,
        ))
        .color(theme.palette.fg.alpha(0.8))
}

/// 上游 `ThreadDetailsSection` 的分区标题：2xs(11pt)/500，`text-muted-foreground`。
pub(crate) fn section(id: &str, title: &str, theme: &Theme) -> PopupItem {
    PopupItem::section_header(id, title)
        .height(DETAILS_SECTION_HEADER_HEIGHT)
        .label_with(
            text(title.to_owned())
                .key(format!("thread-details-section-{id}"))
                .font(crate::theme::ui_font(
                    rune::TextStyle::new(11.0, 500.0),
                    false,
                ))
                .color(theme.palette.muted),
        )
}

/// 上游 `ThreadDetailsBlocks` 的分区分隔线：`border-border/65`，相邻分区间 9pt 呼吸。
pub(crate) fn details_divider(theme: &Theme, id: &str) -> PopupItem {
    PopupItem::new(id, "")
        .label_with(
            row()
                .key(format!("thread-details-divider-{id}"))
                .h(1.0)
                .fill(theme.palette.border.alpha(0.65)),
        )
        .height(DETAILS_DIVIDER_HEIGHT)
        .disabled(true)
}

pub(crate) fn choose_action(s: &mut AppState, id: &str, viewport_w: f32, viewport_h: f32) {
    if id == "choose" || id == "choose-open" {
        s.thread_details_items_open = !s.thread_details_items_open;
    } else {
        let next = visibility_for(s).with_mode(is_inline_mode(s, viewport_w, viewport_h), false);
        set_visibility(s, next);
        s.thread_details_items_open = false;
    }
}

/// 上游 `dropdown-glass` + `ThreadDetailsCard` 的专属 Kit：32pt 行高、8pt 行圆角、
/// `rounded-2xl` 表面、`--glass-opacity 80%` 与 `blur(12px)`。
pub(crate) fn details_kit(theme: &Theme) -> rune_kit::Kit {
    let mut k = kit(&theme.palette);
    k.metrics.popup_row = Some(rune_kit::PopupRowMetrics {
        height: DETAILS_ROW_HEIGHT,
        radius: 8.0,
        selected_fill: None,
    });
    k.metrics.popover = Some(rune_kit::PopoverMetrics {
        min_width: 200.0,
        max_width: 320.0,
        border_width: 1.0,
        border_color: Some(theme.palette.border.alpha(0.65)),
    });
    k.metrics.popup_backdrop = Some(rune_kit::PopupBackdrop {
        sigma: DETAILS_GLASS_BLUR,
        fill_alpha: DETAILS_GLASS_OPACITY,
        fill: None,
    });
    k
}

/// 密度由内容测量高度与可用高度决定；Rune 无 DOM ResizeObserver，
/// 以可见项数与区块行数估算 full/compact 内容高度，并按上游公式选档。
fn density_for(s: &AppState, height: f32) -> ThreadDetailsDensity {
    let full = (s
        .thread_details_prefs
        .items
        .values()
        .filter(|v| **v)
        .count() as f32)
        * DETAILS_ROW_HEIGHT;
    let compact = full * 0.55;
    resolve_card_density(height, (full, compact))
}

/// 渲染当前视口下的线程详情：内联卡片或 popover。
pub(crate) fn thread_details_card(
    s: &AppState,
    theme: &Theme,
    viewport_w: f32,
    viewport_h: f32,
    layer: &mut Vec<El>,
) {
    let placement = placement_for(s, viewport_w, viewport_h);
    let inline = placement.is_some();
    if !visibility_for(s).for_mode(inline) {
        return;
    }
    let kit = details_kit(theme);
    // 上游 ThreadDetailsCard.tsx:89：popover 高度 = container.height - 52。
    let height = placement
        .map(|p| p.height)
        .unwrap_or_else(|| (viewport_h - TITLEBAR_H - POPOVER_HEIGHT_OFFSET).max(0.0));
    let density = density_for(s, height);
    let items = build_items(s, theme, density);

    if inline {
        let p = placement.unwrap();
        let right_panel_w = if s.right_panel_open {
            crate::chrome::right_panel::panel_width(s)
        } else {
            0.0
        };
        let card_left = viewport_w - right_panel_w - p.right - p.width;
        // 内联卡按聊天 canvas 的专属 placement 定位，不锚定标题栏按钮。
        let card = PopupList::<AppState>::new(VISIBILITY_KEY, "")
            .items(items)
            .width(p.width)
            .max_height(p.height)
            .padding(DETAILS_LIST_PADDING)
            .label("Thread details")
            .on_choose(move |s: &mut AppState, id: &str, _: &mut Tx| {
                choose_action(s, id, viewport_w, viewport_h);
            })
            .build_list(&kit);
        let surface = el()
            .key("thread-details-inline-surface")
            .pin(Some(card_left), Some(TITLEBAR_H + p.y), None, None)
            .w(p.width)
            .max_h(p.height)
            .fill(theme.palette.surface_overlay.alpha(DETAILS_GLASS_OPACITY))
            .backdrop_blur(DETAILS_GLASS_BLUR)
            .border(1.0, theme.palette.border.alpha(0.65))
            .radius(DETAILS_CARD_RADIUS)
            .padding(DETAILS_LIST_PADDING)
            .child(card);
        layer.push(surface);
    } else {
        // 上游 popover.tsx:130：`min(var(--thread-details-panel-width)+16, anchor-8)` = 296pt；
        // anchor 是聊天列 header 而非切换按钮，弹层按 header 右对齐并下移 gap。
        let anchor_rect = popover_anchor_rect(s, viewport_w);
        let popup_w = (THREAD_DETAILS_PANEL_WIDTH + 16.0).min(anchor_rect[2] - 8.0);
        PopupList::<AppState>::new(POPOVER_KEY, TOGGLE_KEY)
            .anchored_rect(
                anchor_rect,
                Side::Bottom,
                Align::End,
                THREAD_DETAILS_CARD_GAP,
            )
            .width(popup_w)
            .max_height(height)
            .padding(DETAILS_LIST_PADDING)
            .open(true)
            .non_blocking_dismiss(true)
            .label("Thread details")
            .items(items)
            .exclude_dismiss_key(ITEMS_MENU_KEY)
            .exclude_dismiss_key(TOGGLE_KEY)
            .on_choose(move |s: &mut AppState, id: &str, _: &mut Tx| {
                choose_action(s, id, viewport_w, viewport_h);
            })
            .on_close(|s: &mut AppState| {
                let next = visibility_for(s).with_mode(false, false);
                set_visibility(s, next);
                s.thread_details_items_open = false;
            })
            .build(&kit, layer);
    }

    if s.thread_details_items_open {
        items_menu(s, theme, layer);
    }
}
