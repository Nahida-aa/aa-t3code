//! 聊天主区域：居中聊天 lane、timeline/composer 与左侧轮次导航条。

use crate::theme;
use rune::{El, col, el, row};
use t3_shared::timeline::derive_timeline_rows;

use crate::app::AppState;

mod composer;
mod draft_hero;
pub(crate) mod thread_details;
mod timeline;
pub(crate) mod timeline_minimap;

use self::composer::composer;
use self::timeline::timeline;
use self::timeline_minimap::timeline_minimap;

const CHAT_PAD: f32 = 12.0;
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
    let inner_w = (available - CHAT_PAD * 2.0).max(0.0);
    let lane_max = match s.chat_width.as_str() {
        "wide" => 1024.0,
        "full" => f32::MAX,
        _ => 768.0,
    };
    let lane_w = inner_w.min(lane_max);
    let side_gutter = ((inner_w - lane_w) / 2.0).max(0.0);
    let rows = derive_timeline_rows(&s.timeline.items);
    // 对齐上游 `resolveDraftHeroState`：空草稿线程 composer 垂直居中，有消息时贴底。
    let is_draft_hero = rows.is_empty();
    let show_minimap = !is_draft_hero && side_gutter >= timeline_minimap::PERSISTENT_GUTTER;
    // 上游 minimap 高度相对时间线视口（不含标题栏与 composer）；
    // composer 默认约 100pt，按此估算即可，仅用于限制 rail 上限。
    let timeline_viewport_h = (vp.viewport_h - vp.titlebar_h - 10.0 * 2.0 - 100.0).max(1.0);

    let minimap_el = if show_minimap {
        timeline_minimap(
            s,
            theme,
            &rows,
            timeline_minimap::MinimapLayout {
                gutter_w: side_gutter,
                timeline_viewport_h,
                main_x: vp.main_x,
                titlebar_h: vp.titlebar_h,
            },
            layer,
        )
    } else {
        el().w(side_gutter)
    };

    col()
        .key("chat-view")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(CHAT_PAD)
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
                .child(minimap_el)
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
                .child(el().w(side_gutter)),
        )
}
