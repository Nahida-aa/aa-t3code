//! 底部消息输入框与主操作按钮（对齐上游 `ComposerSurface` / `ComposerPrimaryActions`）。

use aa_ui_rune::icons;
use rune::{Cursor, El, Key, KeyEvent, TextStyle, Tx, col, icon, row, text_input};
use t3_shared::chat_settings::{
    DEFAULT_COMPOSER_PLACEHOLDER, enter_submission_intent, resolve_composer_dispatch_mode,
};

use crate::app::AppState;
use crate::theme;

const SEND_BUTTON_SIZE: f32 = 32.0;
const ARROW_ICON_SIZE: f32 = 14.0;
/// 上游 `min-h-[round(up,calc(2lh+--spacing(2)),1px)]`（2 行 + 8pt）。
const COMPOSER_MIN_HEIGHT: f32 = 44.0;
/// 上游 `max-h-52`。
const COMPOSER_MAX_HEIGHT: f32 = 208.0;

pub(crate) fn composer(s: &AppState, theme: &theme::Theme) -> El {
    let p = theme.palette;
    let can_send = !s.composer.text.trim().is_empty() && s.selected_thread.is_some();

    let input = text_input(
        &s.composer,
        theme::ui_font_slot(
            TextStyle::new(s.font_size_prompt as f32, 400.0),
            theme::FontSlot::Prompt,
        ),
    )
    .key("composer")
    .grow(1.0)
    // 上游 `composer-tiptap`：`min-h-[2lh+8px]`、`max-h-52`（208pt）、多行。
    .min_h(COMPOSER_MIN_HEIGHT)
    .max_h(COMPOSER_MAX_HEIGHT)
    .padding(8.0)
    .radius(12.0)
    .color(p.fg)
    .placeholder(DEFAULT_COMPOSER_PLACEHOLDER, p.muted)
    .label("Message")
    .on_edit(|s: &mut AppState| &mut s.composer)
    .animate_edit_layout()
    .on_key_preview(handle_composer_key)
    // Rune 文本框自身的 Return 提交也走同一套快捷键判定，避免 `mod-enter` 被绕过。
    .on_submit(|s: &mut AppState, tx: &mut Tx| {
        handle_composer_key(
            s,
            &KeyEvent {
                key: Key::Enter,
                mods: rune::Mods::default(),
            },
            tx,
        );
    });

    // 上游 `ComposerPrimaryActions` 的发送按钮：`h-8 w-8 rounded-full`、
    // `bg-message-action text-message-action-foreground`、14pt 向上箭头；
    // 禁用态 `bg-foreground/12 text-muted-foreground`。
    let send_fill = if can_send { p.action } else { p.fg.alpha(0.12) };
    let send_fg = if can_send { p.action_fg } else { p.muted };
    let mut send = row()
        .key("send")
        .size(SEND_BUTTON_SIZE, SEND_BUTTON_SIZE)
        .shrink()
        .center()
        .radius(999.0)
        .role("button")
        .label("Send")
        .fill(send_fill)
        .child(icon(&icons::ARROW_UP, ARROW_ICON_SIZE).color(send_fg));
    if can_send {
        send = send
            .cursor(Cursor::Pointer)
            .selection_enabled(false)
            .on_press(|s: &mut AppState, tx: &mut Tx| submit_message(s, tx, false));
    }

    let surface = row()
        .key("composer-surface")
        .w_full()
        .gap(8.0)
        .items_end()
        .px(10.0)
        .py(8.0)
        .radius(16.0)
        .border(1.0, p.border)
        // 上游 `--chat-composer-glass-surface`：深色 `surface-raised`，浅色 `card`。
        .fill(if theme::is_dark(p.bg) {
            p.surface_raised
        } else {
            p.card
        })
        .child(input)
        .child(send);

    col().key("composer-dock").w_full().pb(6.0).child(surface)
}

/// 上游 `composerSubmissionIntentForKey` + `composerRequiresModifier` 的 Rune 键映射。
/// 返回 `Some(alternate)` 表示这次 Enter 应发送，`None` 表示仅换行。
pub(crate) fn composer_submit_key(
    event: &KeyEvent,
    send_shortcut: &str,
    prompt: &str,
    repeat: bool,
) -> Option<bool> {
    if event.key != Key::Enter || repeat {
        return None;
    }
    let primary_mod = if cfg!(target_os = "macos") {
        event.mods.cmd
    } else {
        event.mods.ctrl
    };
    enter_submission_intent(
        send_shortcut,
        prompt,
        primary_mod,
        event.mods.shift || event.mods.alt,
    )
}

/// 命中发送快捷键时消费按键，避免 Rune 文本输入再插入换行。
fn handle_composer_key(s: &mut AppState, event: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(alternate) = composer_submit_key(
        event,
        &s.chat_prefs.send_shortcut,
        &s.composer.text,
        tx.key_repeat(),
    ) else {
        return false;
    };
    submit_message(s, tx, alternate);
    true
}

fn submit_message(s: &mut AppState, tx: &mut Tx, alternate: bool) {
    let text = s.composer.text.trim().to_owned();
    let (Some(handle), Some(thread_id)) = (&s.handle, s.selected_thread.clone()) else {
        return;
    };
    if text.is_empty() {
        return;
    }
    // 当前客户端尚未投影活跃 run 的 `runId` / `phase`，因此以时间线中存在
    // streaming 项近似「agent 运行中」；能 steer 的判定待 run 状态接入后细化。
    let running = s.timeline.items.iter().any(|item| {
        matches!(
            &item.item,
            t3_contracts::TurnItem::AssistantMessage {
                streaming: true,
                ..
            } | t3_contracts::TurnItem::Reasoning {
                streaming: true,
                ..
            }
        )
    });
    let mode =
        resolve_composer_dispatch_mode(running, true, &s.chat_prefs.follow_up_behavior, alternate);
    s.composer.text.clear();
    s.composer.set_caret(0);
    let command_id = t3_client::commands::new_command_id();
    let message_id = t3_client::commands::new_command_id();
    handle.dispatch_command(t3_client::commands::send_user_message_with_dispatch(
        &command_id,
        &thread_id,
        &message_id,
        &text,
        mode,
    ));
    s.status = format!("已发送命令 {command_id}");
    tx.request_poll();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enter(mods: rune::Mods) -> KeyEvent {
        KeyEvent {
            key: Key::Enter,
            mods,
        }
    }

    fn primary_mod() -> rune::Mods {
        let mut mods = rune::Mods::default();
        if cfg!(target_os = "macos") {
            mods.cmd = true;
        } else {
            mods.ctrl = true;
        }
        mods
    }

    #[test]
    fn composer_submit_key_matches_rune_key_events() {
        let none = rune::Mods::default();
        assert_eq!(
            composer_submit_key(&enter(none), "enter", "hi", false),
            Some(false)
        );
        assert_eq!(
            composer_submit_key(&enter(primary_mod()), "enter", "hi", false),
            Some(true)
        );
        assert_eq!(
            composer_submit_key(&enter(none), "mod-enter", "hi", false),
            None
        );
        assert_eq!(
            composer_submit_key(&enter(primary_mod()), "mod-enter", "hi", false),
            Some(true)
        );
        assert_eq!(
            composer_submit_key(&enter(primary_mod()), "enter", "hi", true),
            None,
            "按住 Enter 的重复按键不应重复发送"
        );
        let mut shift = none;
        shift.shift = true;
        assert_eq!(
            composer_submit_key(&enter(shift), "enter", "hi", false),
            None,
            "Shift + Enter 应插入换行"
        );
        assert_eq!(
            composer_submit_key(
                &KeyEvent {
                    key: Key::Text("a".into()),
                    mods: none,
                },
                "enter",
                "hi",
                false
            ),
            None
        );
    }
}
