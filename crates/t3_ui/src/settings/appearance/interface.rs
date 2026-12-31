//! Settings → Appearance → Interface：对比度、玻璃透明度、面板宽度与聊天宽度。

use rune::{El, Tx, row};

use crate::app::{AppState, persist_ui};
use crate::settings::{
    SettingsSection, action_button, appearance_slider, setting_row, settings_row,
};
use crate::theme::{self, Palette};
use rune_kit::{ControlSize, Switch};

pub(crate) fn section(s: &AppState, p: Palette) -> El {
    let contrast = settings_row(
        "appearance-contrast-row",
        "Contrast",
        "Adjust the contrast of colors and borders across the interface.",
        None,
        Some(appearance_slider(
            "appearance-contrast",
            s.appearance_contrast,
            theme::MIN_APPEARANCE_CONTRAST,
            theme::MAX_APPEARANCE_CONTRAST,
            5,
            "%",
            p,
            |s: &mut AppState, value| {
                s.appearance_contrast = value;
                persist_ui(s);
            },
        )),
        p,
    );
    let glass = settings_row(
        "appearance-glass-row",
        "Glass opacity",
        "Higher values make menus, dialogs, and the composer more solid.",
        None,
        Some(appearance_slider(
            "appearance-glass",
            s.glass_opacity,
            theme::MIN_GLASS_OPACITY,
            theme::MAX_GLASS_OPACITY,
            5,
            "%",
            p,
            |s: &mut AppState, value| {
                s.glass_opacity = value;
                persist_ui(s);
            },
        )),
        p,
    );
    let shared_panel = settings_row(
        "appearance-shared-panel-row",
        "Shared panel width",
        "Use one right panel width in every thread. When off, each thread keeps its own width.",
        None,
        Some(
            Switch::new(s.shared_panel_width)
                .key("appearance-shared-panel-switch")
                .label("Use the same right panel width in every thread")
                .hide_label()
                .control_size(ControlSize::Small)
                .track_on_color(p.action)
                .on_toggle_tx(|s: &mut AppState, _: &mut Tx| {
                    s.shared_panel_width = !s.shared_panel_width;
                    persist_ui(s);
                })
                .build(&theme::kit(&p)),
        ),
        p,
    );
    let right_panel_width = settings_row(
        "appearance-right-panel-width",
        "Right panel width",
        "Drag the right panel edge to resize. Double-click resets to 240pt.",
        None,
        Some(
            row()
                .gap(8.0)
                .child(action_button(
                    "appearance-right-panel-narrow",
                    "− 16pt",
                    p,
                    |s: &mut AppState, _: &mut Tx| {
                        s.right_panel_width = (s.right_panel_width - 16.0).clamp(180.0, 480.0);
                        persist_ui(s);
                    },
                ))
                .child(action_button(
                    "appearance-right-panel-wide",
                    "+ 16pt",
                    p,
                    |s: &mut AppState, _: &mut Tx| {
                        s.right_panel_width = (s.right_panel_width + 16.0).clamp(180.0, 480.0);
                        persist_ui(s);
                    },
                )),
        ),
        p,
    );
    let chat_width = settings_row(
        "appearance-chat-width-row",
        "Chat width",
        "Set how wide messages and the composer can grow on large screens.",
        None,
        Some(action_button(
            "appearance-chat-width-cycle",
            match s.chat_width.as_str() {
                "wide" => "Wide",
                "full" => "Full",
                _ => "Comfortable",
            },
            p,
            |s: &mut AppState, _: &mut Tx| {
                s.chat_width = match s.chat_width.as_str() {
                    "comfortable" => "wide".to_owned(),
                    "wide" => "full".to_owned(),
                    _ => "comfortable".to_owned(),
                };
                persist_ui(s);
            },
        )),
        p,
    );
    SettingsSection::new("appearance-interface-section", "Interface")
        .rows(vec![
            contrast,
            glass,
            shared_panel,
            right_panel_width,
            chat_width,
            setting_row(
                "Minimum sidebar width",
                "t3code resolveThreadSidebarMinimumWidth = max(13rem, 13×fontSizeInterface, ceil(brandWidth))。",
                &format!(
                    "{:.0} pt",
                    t3_shared::sidebar_width::resolve_sidebar_minimum_width(s.interface_font_size)
                ),
                p,
            ),
            setting_row(
                "Sidebar divider",
                "1px 全高分割线，与侧边栏和主画布区隔。",
                &p.divider.hex(),
                p,
            ),
        ])
        .build(&crate::theme::kit(&p))
}
