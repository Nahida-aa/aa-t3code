//! 聊天主区域：统计行、居中聊天 lane、timeline/composer 与左侧轮次导航条。

use crate::theme;
use rune::tok::type_;
use rune::{El, col, el, row, text};
use t3_shared::timeline::derive_timeline_rows;

use crate::app::AppState;

mod composer;
mod draft_hero;
mod timeline;
mod timeline_minimap;

use self::composer::composer;
use self::timeline::timeline;
use self::timeline_minimap::timeline_minimap;

const CHAT_PAD: f32 = 12.0;

pub(crate) fn chat_view(s: &AppState, main_width: f32, theme: &theme::Theme) -> El {
    let t = theme.tok();
    let inner_w = (main_width - CHAT_PAD * 2.0).max(0.0);
    let lane_max = match s.chat_width.as_str() {
        "wide" => 1024.0,
        "full" => f32::MAX,
        _ => 768.0,
    };
    let lane_w = inner_w.min(lane_max);
    let side_gutter = ((inner_w - lane_w) / 2.0).max(0.0);
    let rows = derive_timeline_rows(&s.timeline.items);
    let show_minimap = !rows.is_empty() && side_gutter >= timeline_minimap::PERSISTENT_GUTTER;

    col()
        .key("chat-view")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(CHAT_PAD)
        .py(10.0)
        .gap(10.0)
        .child({
            let mut stats = text(format!(
                "项目 {} · 线程 {} · 时间线 {} 项",
                s.projects.len(),
                s.threads.len(),
                s.timeline.items.len()
            ))
            .font(theme::ui_font(type_::LABEL, false))
            .color(t.text_secondary);
            // proof 脚本等待 shell 快照真正到达：WS 握手偶发慢时静态 UI 已可见，
            // 只有拿到线程列表才挂上该 key，避免脚本在空快照上继续点击。
            if !s.threads.is_empty() {
                stats = stats.key("shell-ready");
            }
            stats
        })
        .child(
            row()
                .key("chat-stage")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(if show_minimap {
                    timeline_minimap(s, theme, &rows, side_gutter)
                } else {
                    el().w(side_gutter)
                })
                .child(
                    col()
                        .key("chat-width")
                        .w(lane_w)
                        .h_full()
                        .min_h(0.0)
                        .min_w(0.0)
                        .center()
                        .child(
                            row()
                                .key("content")
                                .w_full()
                                .grow(1.0)
                                .min_h(0.0)
                                .gap(10.0)
                                .child(timeline(s, theme, &rows)),
                        )
                        .child(composer(s, theme)),
                )
                .child(el().w(side_gutter)),
        )
}
