//! 会话 timeline：t3code `Timeline` 的静态消息区（统计行 + 线程行）。

use crate::theme;
use rune::tok::type_;
use rune::{El, col, text};
use rune_kit::Markdown;

use crate::app::AppState;

pub(crate) fn timeline(s: &AppState, theme: &theme::Theme) -> El {
    let t = theme.tok();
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
    let kit = theme::kit(&theme.palette);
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
