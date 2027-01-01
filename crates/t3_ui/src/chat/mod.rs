//! 聊天主区域：居中聊天 lane、timeline/composer 与左侧轮次导航条。

use crate::theme;
use rune::{El, col, el, row};
use t3_shared::timeline::{derive_timeline_rows, timeline_row_hidden_by_tool_call_visibility};

use crate::app::AppState;

pub(crate) mod composer;
mod draft_hero;
pub(crate) mod provider_model_picker;
pub(crate) mod thread_details;
mod timeline;
pub(crate) mod timeline_minimap;

use self::composer::composer;
use self::timeline::timeline;
use self::timeline_minimap::timeline_minimap;

/// 上游 `index.css:3002-3016`：`sm:` 以上 `.messages-timeline-scroll` 左右各 `3rem`，
/// 手机档回落 `0.75rem`。上游 `sideGutter` 含这段基线内边距，因此桌面端不会
/// 因为窗口稍窄就跌破 48 而收起 minimap。
const CHAT_PAD_DESKTOP: f32 = 48.0;
const CHAT_PAD_COMPACT: f32 = 12.0;
/// 上游 `isDraftHeroState` 时标题绝对定位在 composer 上方（`pb-4` = 16pt），
/// 不占据布局高度；这里以等同标题+间距的底部余量抵消，使 composer 中心落在画布中点。
const DRAFT_HERO_GAP: f32 = 16.0;
const DRAFT_HERO_BOTTOM_SPACER: f32 = 64.0;

pub(crate) struct ChatViewport {
    pub main_width: f32,
    pub reserved_right: f32,
    pub main_x: f32,
    pub titlebar_h: f32,
    pub viewport_h: f32,
    pub viewport_w: f32,
}

pub(crate) fn chat_view(
    s: &AppState,
    vp: ChatViewport,
    theme: &theme::Theme,
    layer: &mut Vec<El>,
) -> El {
    // 上游 `chatCanvasLayout` 的 `liveCardReserve`：内联详情卡占据右侧宽度，
    // 聊天 lane 在剩余区域居中，避免与详情卡重叠。
    let available = (vp.main_width - vp.reserved_right).max(0.0);
    let chat_pad = if vp.viewport_w >= 640.0 {
        CHAT_PAD_DESKTOP
    } else {
        CHAT_PAD_COMPACT
    };
    let inner_w = (available - chat_pad * 2.0).max(0.0);
    // 上游 `--chat-content-max-width`：comfortable 46rem(736)、wide 72rem(1152)、full 100%。
    let lane_max = match s.chat_width.as_str() {
        "wide" => 1152.0,
        "full" => f32::MAX,
        _ => 736.0,
    };
    let lane_w = inner_w.min(lane_max);
    let centering_gutter = ((inner_w - lane_w) / 2.0).max(0.0);
    // 上游 `MessagesTimeline.tsx:1391-1393` 的 `sideGutter = lane.left - viewport.left`，
    // 含 `chat_pad` 基线；`resolveTimelineMinimapHasPersistentGutter` 用 round 抗缩放误差。
    let side_gutter = chat_pad + centering_gutter;
    let visibility = &s.chat_prefs.tool_call_visibility;
    let rows: Vec<_> = derive_timeline_rows(&s.timeline.items)
        .into_iter()
        .filter(|row| !timeline_row_hidden_by_tool_call_visibility(row.kind, visibility))
        .collect();
    // 对齐上游 `resolveDraftHeroState`：空草稿线程 composer 垂直居中，有消息时贴底。
    let is_draft_hero = rows.is_empty();
    // 上游只要轮次 ≥ MIN_ITEMS 就挂载 minimap；非持久 gutter 由悬停淡入接管。
    let show_minimap = !is_draft_hero;
    // 上游 minimap 高度相对时间线视口（不含标题栏与 composer）；
    // composer 默认约 100pt，按此估算即可，仅用于限制 rail 上限。
    let timeline_viewport_h = (vp.viewport_h - vp.titlebar_h - 10.0 * 2.0 - 100.0).max(1.0);

    let minimap_el = if show_minimap {
        timeline_minimap(
            s,
            theme,
            &rows,
            timeline_minimap::MinimapLayout {
                gutter_w: chat_pad + centering_gutter,
                side_gutter,
                chat_pad: 0.0,
                viewport_w: vp.viewport_w,
                timeline_viewport_h,
                main_x: vp.main_x,
                titlebar_h: vp.titlebar_h,
            },
            layer,
        )
        .absolute(0.0, 0.0)
    } else {
        el()
    };

    col()
        .key("chat-view")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .py(10.0)
        // proof 脚本等待 shell 快照真正到达：WS 握手偶发慢时静态 UI 已可见，
        // 只有拿到线程列表才挂上该 key，避免脚本在空快照上继续点击。
        .child(if !s.threads.is_empty() {
            el().key("shell-ready")
        } else {
            el()
        })
        .child(
            row()
                .key("chat-stage")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .pl(chat_pad)
                .child(minimap_el)
                .child(el().w(centering_gutter))
                .child(
                    col()
                        .key("chat-width")
                        .w(lane_w)
                        .h_full()
                        .min_h(0.0)
                        .min_w(0.0)
                        .center()
                        .child(if is_draft_hero {
                            timeline(s, theme, &rows).mb(DRAFT_HERO_GAP)
                        } else {
                            row()
                                .key("content")
                                .w_full()
                                .grow(1.0)
                                .min_h(0.0)
                                .gap(10.0)
                                .child(timeline(s, theme, &rows))
                        })
                        .child(composer(s, theme, layer))
                        .child(if is_draft_hero {
                            el().h(DRAFT_HERO_BOTTOM_SPACER)
                        } else {
                            el()
                        }),
                )
                .child(el().w(centering_gutter)),
        )
}
