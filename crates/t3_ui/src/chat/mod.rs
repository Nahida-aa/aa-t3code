//! 聊天主区域：统计行、timeline 与 composer 的组合。

use crate::theme;
use rune::tok::type_;
use rune::{El, col, row, text};

use crate::app::AppState;

mod composer;
mod timeline;

use self::composer::composer;
use self::timeline::timeline;

pub(crate) fn chat_view(s: &AppState, theme: &theme::Theme) -> El {
    let t = theme.tok();
    col()
        .key("chat-view")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(12.0)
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
            col()
                .key("chat-width")
                .max_w(match s.chat_width.as_str() {
                    "wide" => 1024.0,
                    "full" => f32::MAX,
                    _ => 768.0,
                })
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .center()
                .child(
                    row()
                        .key("content")
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .gap(10.0)
                        .child(timeline(s, theme)),
                )
                .child(composer(s, theme)),
        )
}
