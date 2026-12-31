//! Composer 底部控件行（对齐上游 `ChatComposer.tsx` 的 `data-chat-composer-footer`）：
//! 左侧 attach 按钮（paperclip），右侧模型选择器、语音输入与主操作按钮。
//!
//! 语音采集由 `rune::media::AudioInputStream` 提供，转写走 server `/api/voice/transcribe`；
//! 上游浏览器端同样只负责 PCM 采集（`getUserMedia` + `AudioWorkletNode`），ASR 在 server/cloud。
//! `ComposerStashBadge` 位于 composer 上方且仅在 `stashQueue.length > 0` 时出现
//! （`ComposerStashBadge.tsx:11`），待 stash 队列投影接入后再补。

use aa_ui_rune::icons;
use rune::{Cursor, El, Tx, icon, row};

use crate::app::AppState;
use crate::theme;

use super::{primary_action, voice::voice_button};
use crate::chat::provider_model_picker::model_button;

const CONTROL_H: f32 = 28.0;
const ATTACH_ICON: f32 = 16.0;

/// 上游 `ComposerAttachButton`：`variant="ghost" size="icon-sm"` + `Attach files`。
fn attach_button(p: theme::Palette) -> El {
    row()
        .key("composer-attach")
        .size(CONTROL_H, CONTROL_H)
        .shrink()
        .center()
        .radius(8.0)
        .role("button")
        .label("Attach files")
        .selection_enabled(false)
        .cursor(Cursor::Pointer)
        .hover_fill(p.hover)
        .child(icon(&icons::PAPERCLIP, ATTACH_ICON).color(p.muted))
        .on_press(|_s: &mut AppState, tx: &mut Tx| {
            tx.open_files(
                rune::file_dialog::FileDialogOptions::default(),
                |s: &mut AppState, result, _tx| {
                    let Ok(Some(files)) = result else { return };
                    let mut refs = Vec::new();
                    for path in files {
                        refs.push(format!("@{}", path.display()));
                    }
                    if refs.is_empty() {
                        return;
                    }
                    if !s.composer.text.is_empty() && !s.composer.text.ends_with(' ') {
                        s.composer.text.push(' ');
                    }
                    s.composer.text.push_str(&refs.join(" "));
                    let len = s.composer.text.len();
                    s.composer.set_caret(len);
                },
            );
        })
}

/// 上游 `data-chat-composer-footer="true"`：`px-2 pb-2`，attach 与右侧操作组 `gap-2`。
pub(super) fn composer_footer(s: &AppState, theme: &theme::Theme) -> El {
    let p = theme.palette;
    row()
        .key("composer-footer")
        .w_full()
        .items_center()
        .gap(8.0)
        .px(8.0)
        .pb(8.0)
        .child(attach_button(p))
        .child(
            row()
                .key("composer-footer-actions")
                .grow(1.0)
                .min_w(0.0)
                .items_center()
                .justify_end()
                .gap(8.0)
                .child(model_button(s, p))
                .child(voice_button(s, p))
                .child(primary_action(s, theme)),
        )
}
