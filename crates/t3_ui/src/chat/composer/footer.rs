//! Composer 底部控件行（对齐上游 `ChatComposer.tsx` 的 `data-chat-composer-footer`）：
//! 左侧 attach 按钮（paperclip），右侧语音输入、模型选择器与主操作按钮。
//!
//! 语音采集由 `rune::media::AudioInputStream` 提供，转写走 server `/api/voice/transcribe`；
//! 上游浏览器端同样只负责 PCM 采集（`getUserMedia` + `AudioWorkletNode`），ASR 在 server/cloud。
//! `ComposerStashBadge` 位于 composer 上方且仅在 `stashQueue.length > 0` 时出现
//! （`ComposerStashBadge.tsx:11`），待 stash 队列投影接入后再补。

use aa_ui_rune::icons;
use rune::{Align, Cursor, El, Side, TextStyle, Tx, icon, row, text};
use rune_kit::{PopupItem, PopupList};
use t3_contracts::model::ModelSelection;
use t3_contracts::server_settings::ServerSettingsPatch;
use t3_shared::chat_settings::{composer_model_label, composer_model_options};

use crate::app::AppState;
use crate::settings::send_settings_update;
use crate::theme;

use super::{primary_action, voice::voice_button};

const CONTROL_H: f32 = 28.0;
const ATTACH_ICON: f32 = 16.0;
const CHEVRON_ICON: f32 = 12.0;
const MODEL_FONT_SIZE: f32 = 13.0;
const MODEL_MENU_KEY: &str = "composer-model-picker-menu";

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

/// 上游 `ComposerModelPicker` 触发器：`ComposerControl size="sm"`（h-7、px-2、模型名 + 下拉箭头）。
fn model_button(s: &AppState, p: theme::Palette) -> El {
    let settings = s
        .env_server_configs
        .values()
        .find_map(|config| config.settings.as_ref());
    let label = s
        .composer_model_override
        .clone()
        .unwrap_or_else(|| composer_model_label(settings));
    let label_color = if s.composer_model_picker_open {
        p.fg
    } else {
        p.fg.alpha(0.80)
    };
    row()
        .key("composer-model-picker")
        .h(CONTROL_H)
        .shrink()
        .items_center()
        .gap(6.0)
        .px(8.0)
        .radius(8.0)
        .role("button")
        .label(label.clone())
        .selection_enabled(false)
        .cursor(Cursor::Pointer)
        .hover_fill(p.hover)
        .child(
            text(label.clone())
                .font(TextStyle::new(MODEL_FONT_SIZE, 500.0))
                .color(label_color),
        )
        .child(icon(&icons::CHEVRON_DOWN, CHEVRON_ICON).color(p.muted))
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.composer_model_picker_open = !s.composer_model_picker_open;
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
                .child(voice_button(s, p))
                .child(model_button(s, p))
                .child(primary_action(s, theme)),
        )
}

/// 模型选择器弹层：列出 `ProviderSnapshot` 中支持文本生成的模型，选择即发
/// `server.updateSettings` 的 `textGenerationModelSelection` patch。
pub(super) fn model_picker_popup(s: &AppState, theme: &crate::theme::Theme, layer: &mut Vec<El>) {
    if !s.composer_model_picker_open {
        return;
    }
    let kit = theme::kit(&theme.palette);
    let mut items = Vec::new();
    for (idx, option) in composer_model_options(&s.provider_snapshot)
        .into_iter()
        .enumerate()
    {
        items.push(
            PopupItem::new(idx.to_string(), option.label.clone())
                .label_with(text(option.label).key(format!("composer-model-option-{idx}")))
                .selected(false),
        );
    }
    if items.is_empty() {
        items.push(
            PopupItem::new("none", "No models available")
                .label_with(text("No models available").key("composer-model-option-empty")),
        );
    }
    PopupList::<AppState>::new(MODEL_MENU_KEY, "composer-model-picker")
        .anchored("composer-model-picker", Side::Top, Align::End, 6.0)
        .width(260.0)
        .max_height(320.0)
        .padding(4.0)
        .open(true)
        .label("Choose model")
        .items(items)
        .on_choose(|s: &mut AppState, id: &str, _: &mut Tx| {
            s.composer_model_picker_open = false;
            let Ok(index) = id.parse::<usize>() else {
                return;
            };
            let options = composer_model_options(&s.provider_snapshot);
            let Some(option) = options.get(index) else {
                return;
            };
            let patch = ServerSettingsPatch {
                text_generation_model_selection: Some(ModelSelection {
                    instance_id: option.instance_id.clone(),
                    model: option.model.clone(),
                    options: Vec::new(),
                }),
                ..Default::default()
            };
            s.composer_model_override = Some(option.label.clone());
            let payload = t3_client::commands::update_settings_payload(&patch, None);
            send_settings_update(s, payload, format!("已选择模型 {}", option.label));
        })
        .on_close(|s: &mut AppState| {
            s.composer_model_picker_open = false;
        })
        .build(&kit, layer);
}
