//! 会话 timeline：按 `t3_shared::timeline` 派生的行类型渲染消息与工作项。
//!
//! 对齐 t3code `MessagesTimeline` 的首个渲染层切片：
//! - 用户消息右对齐气泡、助手消息无卡片正文、过程类工作项紧凑卡片；
//! - 计划高亮卡片、命令/文件/diff 用 Markdown（代码围栏复用 rune-kit diff/sh 高亮）；
//! - 系统提示居中分隔、错误使用 destructive 语义色；流式行显示 Streaming 状态；
//! - 行 key 使用稳定 `source_item_id`（`turn-item-{id}`），避免流式更新重建整行。

use crate::app::AppState;
use crate::theme;
use rune::tok::type_;
use rune::{Color, El, col, row, text};
use rune_kit::{Kit, Markdown};
use t3_shared::timeline::{TimelineRow, TimelineRowKind, derive_timeline_rows};

const USER_BUBBLE_MAX_W: f32 = 560.0;

pub(crate) fn timeline(s: &AppState, theme: &theme::Theme) -> El {
    let t = theme.tok();
    let kit = theme::kit(&theme.palette);
    let mut col_el = col()
        .key("timeline")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(4.0)
        .py(4.0)
        .gap(10.0);
    let rows = derive_timeline_rows(&s.timeline.items);
    if rows.is_empty() {
        return col_el.child(
            text("选择一个线程，时间线将在 subscribeThread 快照到达后显示")
                .font(theme::ui_font(type_::BODY, false))
                .color(t.text_secondary),
        );
    }
    for row in &rows {
        col_el = col_el.child(row_el(row, theme, &kit));
    }
    col_el.scroll(rune::ScrollSpec {
        stick_bottom: false,
    })
}

fn row_el(timeline_row: &TimelineRow, theme: &theme::Theme, kit: &Kit) -> El {
    let t = theme.tok();
    let p = &theme.palette;
    let key = timeline_row.dom_key();
    let md = timeline_row.markdown();
    match timeline_row.kind {
        TimelineRowKind::UserMessage => {
            // 用户消息：右对齐气泡（连续用户消息用更紧凑的圆角？当前先保持统一）。
            row().key(key).w_full().justify_end().child(
                col()
                    .max_w(USER_BUBBLE_MAX_W)
                    .px(14.0)
                    .py(10.0)
                    .radius(14.0)
                    .fill(p.card)
                    .gap(4.0)
                    .child(content_el(&md, kit, t.text_secondary)),
            )
        }
        TimelineRowKind::AssistantMessage => col()
            .key(key)
            .w_full()
            .gap(4.0)
            .child(row_header(timeline_row, t.text_secondary, t.indicator))
            .child(content_el(&md, kit, t.text_secondary)),
        TimelineRowKind::Reasoning => {
            // 思考过程是过程类工作项：低对比度紧凑卡片。
            col()
                .key(key)
                .w_full()
                .px(10.0)
                .py(7.0)
                .radius(8.0)
                .fill(p.surface_raised)
                .gap(3.0)
                .child(row_header(timeline_row, t.text_secondary, t.indicator))
                .child(content_el(&md, kit, t.text_secondary))
        }
        TimelineRowKind::ProposedPlan => col()
            .key(key)
            .w_full()
            .px(12.0)
            .py(9.0)
            .radius(10.0)
            .border(1.0, p.accent.alpha(0.55))
            .fill(p.accent_surface)
            .gap(4.0)
            .child(row_header(timeline_row, p.accent, p.accent))
            .child(content_el(&md, kit, t.text_secondary)),
        TimelineRowKind::TodoList
        | TimelineRowKind::FileChange
        | TimelineRowKind::CommandExecution => col()
            .key(key)
            .w_full()
            .px(10.0)
            .py(7.0)
            .radius(8.0)
            .fill(p.card)
            .gap(3.0)
            .child(row_header(timeline_row, t.text_secondary, t.indicator))
            .child(content_el(&md, kit, t.text_secondary)),
        TimelineRowKind::Notification => col()
            .key(key)
            .w_full()
            .px(12.0)
            .py(8.0)
            .radius(8.0)
            .border(1.0, p.border)
            .fill(p.surface_overlay)
            .gap(3.0)
            .child(row_header(timeline_row, t.text_secondary, t.indicator))
            .child(content_el(&md, kit, t.text_secondary)),
        TimelineRowKind::SystemNotice => row().key(key).w_full().justify_center().child(
            label_text(
                if md.trim().is_empty() {
                    timeline_row.label().to_owned()
                } else {
                    md.trim().to_owned()
                },
                t.text_secondary,
            )
            .wrap(),
        ),
        TimelineRowKind::Error => col()
            .key(key)
            .w_full()
            .px(12.0)
            .py(8.0)
            .radius(8.0)
            .border(1.0, p.destructive.alpha(0.55))
            .fill(p.destructive.alpha(0.08))
            .gap(3.0)
            .child(row_header(timeline_row, p.destructive, p.destructive))
            .child(content_el(&md, kit, t.text_secondary)),
        TimelineRowKind::Other => col()
            .key(key)
            .w_full()
            .px(10.0)
            .py(7.0)
            .radius(8.0)
            .fill(p.card)
            .gap(3.0)
            .child(row_header(timeline_row, t.text_secondary, t.indicator))
            .child(content_el(&md, kit, t.text_secondary)),
    }
}

fn row_header(timeline_row: &TimelineRow, label_color: Color, streaming_color: Color) -> El {
    let mut header = row()
        .gap(6.0)
        .items_center()
        .child(label_text(timeline_row.label().to_owned(), label_color));
    if timeline_row.streaming {
        header = header.child(
            text("Streaming…")
                .font(theme::ui_font(type_::LABEL, false))
                .color(streaming_color),
        );
    }
    header
}

fn label_text(value: String, color: Color) -> El {
    text(value)
        .font(theme::ui_font(type_::LABEL, false))
        .color(color)
}

fn content_el(md: &str, kit: &Kit, empty_color: Color) -> El {
    if md.trim().is_empty() {
        label_text("—".to_owned(), empty_color)
    } else {
        Markdown::new(md.to_owned()).selectable(true).build(kit)
    }
}
