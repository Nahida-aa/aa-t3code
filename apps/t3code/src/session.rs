//! 会话主区域：统计行、timeline 与 composer 的组合。

use rune::tok::{self, type_};
use rune::{El, col, row, text};
use rune_kit::{Kit, Markdown};
use t3_ui::theme;

use crate::app::AppState;

use crate::composer::composer;

fn timeline(s: &AppState, t: &tok::Theme) -> El {
    let mut col_el = col()
        .key("timeline")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(4.0)
        .py(4.0)
        .gap(10.0);
    if s.timeline.items.is_empty() {
        return col_el.child(
            text("选择一个线程，时间线将在 subscribeThread 快照到达后显示")
                .font(theme::ui_font(type_::BODY, false))
                .color(t.text_secondary),
        );
    }
    let kit = Kit::neutral(true);
    for (idx, item) in s.timeline.items.iter().enumerate() {
        let label = item.item.label().to_owned();
        let md = item.item.markdown();
        let mut label_el = text(label)
            .font(theme::ui_font(type_::LABEL, false))
            .color(t.indicator);
        if s.word_wrap {
            label_el = label_el.wrap();
        }
        let mut card = col()
            .key(format!("turn-item-{idx}"))
            .w_full()
            .px(12.0)
            .py(8.0)
            .fill(t.card)
            .gap(4.0)
            .child(label_el);
        card = if md.trim().is_empty() {
            card.child(
                text("—")
                    .font(theme::ui_font(type_::BODY, false))
                    .color(t.text_secondary),
            )
        } else {
            card.child(Markdown::new(md).selectable(true).build(&kit))
        };
        col_el = col_el.child(card);
    }
    col_el.scroll(rune::ScrollSpec {
        stick_bottom: false,
    })
}

pub(crate) fn session_view(s: &AppState, t: &tok::Theme) -> El {
    col()
        .key("session-view")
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
                        .child(timeline(s, t)),
                )
                .child(composer(s, t)),
        )
}
