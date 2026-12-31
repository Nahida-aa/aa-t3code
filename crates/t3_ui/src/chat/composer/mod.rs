//! 底部消息输入框与主操作按钮（对齐上游 `ComposerSurface` / `ComposerPrimaryActions` /
//! `ChatComposer.tsx` 的 `data-chat-composer-footer`）。

mod footer;
mod prompt_editor;
pub(crate) mod voice;

use aa_ui_rune::icons;
use rune::{Cursor, El, Mods, Tx, col, icon, row};
use t3_shared::chat_settings::submit_button_label;

use crate::app::AppState;
use crate::theme;

use self::footer::composer_footer;
use self::prompt_editor::{composer_is_running, prompt_editor};
use crate::chat::provider_model_picker::model_picker_popup;

const SEND_BUTTON_SIZE: f32 = 32.0;
const ARROW_ICON_SIZE: f32 = 14.0;

pub(crate) fn composer(s: &AppState, theme: &theme::Theme, layer: &mut Vec<El>) -> El {
    model_picker_popup(s, theme, layer);
    let p = theme.palette;

    let surface = col()
        .key("composer-surface")
        .w_full()
        .radius(16.0)
        .border(1.0, p.border)
        // 上游 `--chat-composer-glass-surface`：深色 `surface-raised`，浅色 `card`。
        .fill(if theme::is_dark(p.bg) {
            p.surface_raised
        } else {
            p.card
        })
        .child(prompt_editor(s, theme))
        .child(composer_footer(s, theme));

    let mut dock = col().key("composer-dock").w_full().pb(6.0);
    if let Some(notice) = voice::voice_notice(s, p) {
        dock = dock.child(notice);
    }
    dock.child(surface)
}

/// 上游 `ComposerPrimaryActions` 的发送按钮：`h-8 w-8 rounded-full`、
/// `bg-message-action text-message-action-foreground`、14pt 向上箭头；
/// `hover:bg-message-action-hover`（`--primary 90% + --background 10%`）与 `hover:scale-105`；
/// 禁用态 `bg-foreground/12 text-muted-foreground`。
pub(super) fn primary_action(s: &AppState, theme: &theme::Theme) -> El {
    let p = theme.palette;
    let can_send = !s.composer.text.trim().is_empty() && s.selected_thread.is_some();
    let running = composer_is_running(s);

    let send_fill = if can_send { p.action } else { p.fg.alpha(0.12) };
    let send_fg = if can_send { p.action_fg } else { p.muted };
    let mut send = row()
        .key("send")
        .size(SEND_BUTTON_SIZE, SEND_BUTTON_SIZE)
        .shrink()
        .center()
        .radius(999.0)
        .role("button")
        .label(submit_button_label(
            running,
            &s.chat_prefs.follow_up_behavior,
        ))
        .fill(send_fill)
        .child(icon(&icons::ARROW_UP, ARROW_ICON_SIZE).color(send_fg));
    if can_send {
        let alternate_mods = if cfg!(target_os = "macos") {
            Mods::CMD
        } else {
            Mods::CTRL
        };
        send = send
            .cursor(Cursor::Pointer)
            .selection_enabled(false)
            .hover_fill(p.action.mix(p.bg, 0.10))
            .hover_scale(1.05)
            .on_press(|s: &mut AppState, tx: &mut Tx| prompt_editor::submit_message(s, tx, false))
            .on_press_with(alternate_mods, |s: &mut AppState, tx: &mut Tx| {
                prompt_editor::submit_message(s, tx, true)
            });
    }
    send
}
