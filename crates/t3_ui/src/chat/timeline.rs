//! 会话 timeline：按 `t3_shared::timeline` 派生的行类型渲染消息与工作项。
//!
//! 对齐 t3code `MessagesTimeline` 的首个渲染层切片：
//! - 用户消息右对齐气泡、助手消息无卡片正文、过程类工作项紧凑卡片；
//! - 计划高亮卡片、命令/文件/diff 用 Markdown（代码围栏复用 rune-kit diff/sh 高亮）；
//! - 系统提示居中分隔、错误使用 destructive 语义色；流式行显示 Streaming 状态；
//! - 行 key 使用稳定 `source_item_id`（`turn-item-{id}`），避免流式更新重建整行。

use crate::app::AppState;
use crate::chat::draft_hero::draft_hero;
use crate::theme;
use rune::tok::type_;
use rune::{Color, El, col, row, text};
use rune_kit::{Markdown, MarkdownStyle};
use t3_shared::timeline::{
    TimelineFollow, TimelineNavigationSource, TimelineRow, TimelineRowKind, attachment_chip_label,
    derive_timeline_minimap_items, is_steer_intent, resolve_assistant_message_copy_state,
    worked_for_label, working_for_label,
};

use super::timeline_minimap::{observe_timeline_scroll, observe_turn_visibility};

const USER_BUBBLE_MAX_W: f32 = 560.0;

pub(crate) fn timeline(s: &AppState, theme: &theme::Theme, rows: &[TimelineRow]) -> El {
    let kit = theme::kit(&theme.palette);
    // Typography：`font_size_code` / `word_wrap` 真正作用于代码块与内联代码。
    let code_font = theme::code_font_style(kit.ty.mono, s.font_size_code);
    let md_style = MarkdownStyle::from_kit(&kit).code_block_font(code_font);
    let mut col_el = col()
        .key("timeline")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(4.0)
        .py(4.0);
    if rows.is_empty() {
        // 空草稿线程不占据剩余高度，由 `chat_view` 将 hero + composer 一起垂直居中。
        return col().key("timeline").w_full().child(draft_hero(s, theme));
    }
    if s.history_cursor.is_some() {
        col_el = col_el.child(load_earlier_row(theme));
    }
    let now_ms = crate::app::now_ms();
    let minimap_items = derive_timeline_minimap_items(rows);
    for (row_index, row) in rows.iter().enumerate() {
        let item_index = minimap_items
            .iter()
            .position(|item| item.row_index == row_index);
        col_el = col_el.child(observe_turn_visibility(
            row_el(
                row,
                theme,
                &md_style,
                s.word_wrap,
                s.copied_message.as_deref(),
                now_ms,
            ),
            item_index,
        ));
    }
    if let Some(phase) = t3_shared::thread_status::resolve_thread_sync_phase(
        !s.threads.is_empty(),
        !s.timeline.items.is_empty(),
        s.thread_sync_synchronizing,
        s.thread_sync_error,
    ) {
        col_el = col_el.child(sync_status_row(phase, theme));
    }
    let stick_bottom = s.timeline_follow == TimelineFollow::Following;
    if !stick_bottom && let Some(thread_key) = s.selected_thread.clone() {
        let saved = s
            .remembered_timeline_positions
            .get(&thread_key)
            .filter(|pos| !pos.at_end)
            .map(|pos| pos.scroll_offset);
        if let Some(offset) = saved {
            // 每个线程首次挂载时恢复该线程记忆的滚动偏移（上游 `useTimelinePositionRestore`）。
            col_el = col_el.child(
                rune::el()
                    .key(format!("timeline-restore-{thread_key}"))
                    .on_mount(move |_: &mut AppState, tx: &mut rune::Tx| {
                        tx.scroll_to_instant("timeline", 0.0, offset);
                    }),
            );
        }
    }
    // 对齐 `CHAT_TIMELINE_ANCHOR_OFFSET = 24` / `TIMELINE_MINIMAP_TARGET_OFFSET = 24`：
    // 标题栏渐隐高度对应的视口 reveal inset，minimap/锚定跳转均留出该余量。
    observe_timeline_scroll(
        col_el
            .scroll(rune::ScrollSpec { stick_bottom })
            .scroll_margin(t3_shared::timeline::CHAT_TIMELINE_ANCHOR_OFFSET)
            .on_key(
                |s: &mut AppState, event: &rune::KeyEvent, _: &mut rune::Tx| {
                    use rune::Key;
                    let source = match event.key {
                        Key::Up | Key::PageUp | Key::Home => Some(TimelineNavigationSource::KeyUp),
                        Key::Down | Key::PageDown | Key::End => {
                            Some(TimelineNavigationSource::KeyDown)
                        }
                        _ => None,
                    };
                    if let Some(source) = source {
                        let at_end = s.minimap.scroll_max <= 0.0
                            || s.minimap.scroll_offset >= s.minimap.scroll_max - 24.0;
                        s.timeline_follow = t3_shared::timeline::apply_timeline_navigation(
                            s.timeline_follow,
                            source,
                            s.minimap.scroll_offset > 0.5,
                            !at_end,
                            at_end,
                        );
                    }
                    // 返回 false 让 Rune 继续执行原生滚动。
                    false
                },
            ),
    )
}

/// 时间线顶部「加载更早消息」（对齐上游 `Load earlier turns` 触发 history 分页）。
fn load_earlier_row(theme: &theme::Theme) -> El {
    row()
        .key("thread-load-earlier")
        .w_full()
        .py(8.0)
        .center()
        .child(
            text("Load earlier messages")
                .font(theme::ui_font(type_::LABEL, false))
                .color(theme.tok().text_secondary)
                .role("button")
                .label("Load earlier messages")
                .on_press(|s: &mut AppState, _: &mut rune::Tx| {
                    if let Some(handle) = s.handle.as_ref() {
                        handle.load_thread_history();
                    }
                }),
        )
}

/// 时间线末尾同步提示（对齐上游 `threadSyncLabel` / `ThreadScreen.tsx:1253`）。
fn sync_status_row(phase: t3_shared::thread_status::ThreadSyncPhase, theme: &theme::Theme) -> El {
    let color = if phase == t3_shared::thread_status::ThreadSyncPhase::Failed {
        theme.palette.destructive
    } else {
        theme.tok().text_secondary
    };
    row()
        .key("thread-sync-status")
        .w_full()
        .py(8.0)
        .center()
        .child(
            text(phase.label())
                .font(theme::ui_font(type_::LABEL, false))
                .color(color),
        )
}

/// 上游 `MessagesTimeline.tsx:2196-2218` 的行底间距：`message && groupedWithNext` 用 `pb-1`，
/// 普通用户消息用 `pb-4`，其余工作项/助手行用 `pb-2`。
fn row_bottom_pad(timeline_row: &TimelineRow) -> f32 {
    match timeline_row.kind {
        TimelineRowKind::UserMessage if timeline_row.grouped_with_next => 4.0,
        TimelineRowKind::UserMessage => 16.0,
        _ => 8.0,
    }
}

fn row_el(
    timeline_row: &TimelineRow,
    theme: &theme::Theme,
    md_style: &MarkdownStyle,
    word_wrap: bool,
    copied_message: Option<&str>,
    now_ms: i64,
) -> El {
    let t = theme.tok();
    let p = &theme.palette;
    let key = timeline_row.dom_key();
    let md = timeline_row.markdown();
    let pad_bottom = row_bottom_pad(timeline_row);
    let inner = match timeline_row.kind {
        TimelineRowKind::UserMessage => {
            // 连续用户消息收紧圆角（上游 `TimelineUserMessageRow.tsx:829-830`）。
            let radius = if timeline_row.grouped_with_previous || timeline_row.grouped_with_next {
                6.0
            } else {
                14.0
            };
            let mut bubble = col()
                .max_w(USER_BUBBLE_MAX_W)
                .px(14.0)
                .py(10.0)
                .radius(radius)
                .fill(p.card)
                .gap(4.0);
            if let t3_contracts::TurnItem::UserMessage {
                attachments,
                input_intent,
                ..
            } = &timeline_row.item
            {
                if is_steer_intent(input_intent.as_deref()) {
                    bubble = bubble.child(label_text("Steer".to_owned(), p.accent));
                }
                for attachment in attachments {
                    let glyph = match attachment {
                        t3_contracts::ChatAttachment::Image { .. } => "▣",
                        t3_contracts::ChatAttachment::File { .. } => "◫",
                        t3_contracts::ChatAttachment::Other => "•",
                    };
                    bubble = bubble.child(
                        row()
                            .gap(6.0)
                            .items_center()
                            .px(8.0)
                            .py(4.0)
                            .radius(6.0)
                            .fill(p.surface_raised)
                            .child(label_text(glyph.to_owned(), t.text_secondary))
                            .child(label_text(
                                attachment_chip_label(attachment),
                                t.text_secondary,
                            )),
                    );
                }
            }
            row().w_full().justify_end().child(bubble.child(content_el(
                &md,
                md_style,
                word_wrap,
                t.text_secondary,
            )))
        }
        TimelineRowKind::AssistantMessage => {
            // 上游 `MessageAuthorHeading` 是 `<h3 class="sr-only">T3 Code</h3>`，无可见作者文字。
            let mut assistant = col().w_full().gap(4.0).help("T3 Code");
            if timeline_row.streaming {
                assistant = assistant.child(row_header(
                    timeline_row,
                    t.text_secondary,
                    t.indicator,
                    now_ms,
                ));
            }
            assistant = assistant.child(content_el(&md, md_style, word_wrap, t.text_secondary));
            if let Some(copy_text) =
                resolve_assistant_message_copy_state(&md, true, timeline_row.streaming)
            {
                let meta_key = format!("{}-assistant-meta", key);
                let copy_key = format!("{}-copy", key);
                let copied = copied_message == Some(key.as_str());
                let row_key = key.clone();
                assistant = assistant.child(
                    row().key(meta_key).gap(6.0).items_center().child(
                        row()
                            .key(copy_key)
                            .gap(4.0)
                            .items_center()
                            .px(6.0)
                            .py(2.0)
                            .radius(6.0)
                            .cursor(rune::Cursor::Pointer)
                            .help(if copied { "Copied" } else { "Copy message" })
                            .on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
                                tx.copy_rich(rune::ClipboardContent::new(copy_text.clone()));
                                s.copied_message = Some(row_key.clone());
                                s.copied_until_ms = crate::app::now_ms() + 1500;
                                tx.wake_after(std::time::Duration::from_millis(1500));
                            })
                            .child(label_text(
                                if copied { "Copied" } else { "Copy" }.to_owned(),
                                if copied { p.accent } else { t.text_secondary },
                            )),
                    ),
                );
            }
            assistant
        }
        TimelineRowKind::Reasoning => {
            // 思考过程是过程类工作项：低对比度紧凑卡片。
            col()
                .w_full()
                .px(10.0)
                .py(7.0)
                .radius(8.0)
                .fill(p.surface_raised)
                .gap(3.0)
                .child(row_header(
                    timeline_row,
                    t.text_secondary,
                    t.indicator,
                    now_ms,
                ))
                .child(content_el(&md, md_style, word_wrap, t.text_secondary))
        }
        TimelineRowKind::ProposedPlan => col()
            .w_full()
            .px(12.0)
            .py(9.0)
            .radius(10.0)
            .border(1.0, p.accent.alpha(0.55))
            .fill(p.accent_surface)
            .gap(4.0)
            .child(row_header(timeline_row, p.accent, p.accent, now_ms))
            .child(content_el(&md, md_style, word_wrap, t.text_secondary)),
        TimelineRowKind::TodoList
        | TimelineRowKind::FileChange
        | TimelineRowKind::CommandExecution => col()
            .w_full()
            .px(10.0)
            .py(7.0)
            .radius(8.0)
            .fill(p.card)
            .gap(3.0)
            .child(row_header(
                timeline_row,
                t.text_secondary,
                t.indicator,
                now_ms,
            ))
            .child(content_el(&md, md_style, word_wrap, t.text_secondary)),
        TimelineRowKind::Notification => col()
            .w_full()
            .px(12.0)
            .py(8.0)
            .radius(8.0)
            .border(1.0, p.border)
            .fill(p.surface_overlay)
            .gap(3.0)
            .child(row_header(
                timeline_row,
                t.text_secondary,
                t.indicator,
                now_ms,
            ))
            .child(content_el(&md, md_style, word_wrap, t.text_secondary)),
        TimelineRowKind::SystemNotice => row().w_full().justify_center().child(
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
            .w_full()
            .px(12.0)
            .py(8.0)
            .radius(8.0)
            .border(1.0, p.destructive.alpha(0.55))
            .fill(p.destructive.alpha(0.08))
            .gap(3.0)
            .child(row_header(
                timeline_row,
                p.destructive,
                p.destructive,
                now_ms,
            ))
            .child(content_el(&md, md_style, word_wrap, t.text_secondary)),
        TimelineRowKind::WorkToggle => {
            let group = timeline_row.work_group.as_ref();
            let mut summary = group
                .map(|g| g.summary.clone())
                .unwrap_or_else(|| timeline_row.label().to_owned());
            let expanded = group.is_some_and(|g| g.expanded);
            if !expanded && timeline_row.created_at_ms.is_some() {
                summary.push_str(&format!(
                    " · {}",
                    worked_for_label(timeline_row.created_at_ms, now_ms, false)
                ));
            }
            let chevron = if expanded { "▾" } else { "▸" };
            let toggle_key = group
                .map(|g| format!("{}-toggle", g.group_id))
                .unwrap_or_else(|| format!("{}-toggle", timeline_row.dom_key()));
            let group_id = group
                .map(|g| g.group_id.clone())
                .unwrap_or_else(|| format!("work-toggle:{}", timeline_row.id));
            col()
                .w_full()
                .px(10.0)
                .py(7.0)
                .radius(8.0)
                .fill(p.surface_raised)
                .gap(3.0)
                .child(row_header(
                    timeline_row,
                    t.text_secondary,
                    t.indicator,
                    now_ms,
                ))
                .child(
                    row()
                        .key(toggle_key)
                        .gap(6.0)
                        .items_center()
                        .cursor(rune::Cursor::Pointer)
                        .on_press(move |s: &mut AppState, _: &mut rune::Tx| {
                            if !s.expanded_work_groups.remove(&group_id) {
                                s.expanded_work_groups.insert(group_id.clone());
                            }
                        })
                        .child(label_text(format!("{chevron} {summary}"), t.text_secondary)),
                )
        }
        TimelineRowKind::Other => col()
            .w_full()
            .px(10.0)
            .py(7.0)
            .radius(8.0)
            .fill(p.card)
            .gap(3.0)
            .child(row_header(
                timeline_row,
                t.text_secondary,
                t.indicator,
                now_ms,
            ))
            .child(content_el(&md, md_style, word_wrap, t.text_secondary)),
    };
    row().key(key).w_full().pb(pad_bottom).child(inner)
}

fn row_header(
    timeline_row: &TimelineRow,
    label_color: Color,
    streaming_color: Color,
    now_ms: i64,
) -> El {
    let mut header = row()
        .gap(6.0)
        .items_center()
        .child(label_text(timeline_row.label().to_owned(), label_color));
    if timeline_row.streaming {
        let label = if timeline_row.kind == TimelineRowKind::AssistantMessage {
            working_for_label(timeline_row.created_at_ms, now_ms)
        } else {
            "Streaming…".to_owned()
        };
        header = header.child(
            text(label)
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

fn content_el(md: &str, md_style: &MarkdownStyle, word_wrap: bool, empty_color: Color) -> El {
    if md.trim().is_empty() {
        label_text("—".to_owned(), empty_color)
    } else {
        Markdown::new(md.to_owned())
            .selectable(true)
            .wrap_code(word_wrap)
            .render(md_style)
    }
}
