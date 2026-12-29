//! 底部消息输入框与发送按钮。

use crate::theme;
use rune::tok::type_;
use rune::{El, TextStyle, Tx, row, text, text_input};

use crate::app::AppState;

pub(crate) fn composer(s: &AppState, theme: &theme::Theme) -> El {
    let t = theme.tok();
    let input = text_input(
        &s.composer,
        theme::ui_font_slot(
            TextStyle::new(s.font_size_prompt as f32, 400.0),
            theme::FontSlot::Prompt,
        ),
    )
    .key("composer")
    .single_line()
    .grow(1.0)
    .padding(8.0)
    .radius(6.0)
    .fill(t.card)
    .color(t.text)
    .placeholder("输入消息并发送…", t.text_secondary)
    .label("Message")
    .on_edit(|s: &mut AppState| &mut s.composer);
    let send = row()
        .key("send")
        .px(14.0)
        .py(8.0)
        .radius(6.0)
        .fill(t.indicator)
        .role("button")
        .label("Send")
        .on_press(|s: &mut AppState, _: &mut Tx| {
            let text = s.composer.text.trim().to_owned();
            let (Some(handle), Some(thread_id)) = (&s.handle, s.selected_thread.clone()) else {
                return;
            };
            if text.is_empty() {
                return;
            }
            s.composer.text.clear();
            s.composer.set_caret(0);
            let command_id = t3_client::commands::new_command_id();
            let message_id = t3_client::commands::new_command_id();
            handle.dispatch_command(t3_client::commands::send_user_message(
                &command_id,
                &thread_id,
                &message_id,
                &text,
            ));
            s.status = format!("已发送命令 {command_id}");
        })
        .child(
            text("Send")
                .font(theme::ui_font(type_::LABEL, false))
                .color(t.bg),
        );
    row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(input)
        .child(send)
}
