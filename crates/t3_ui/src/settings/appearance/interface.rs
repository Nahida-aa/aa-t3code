//! Settings → Appearance → Interface：对比度、玻璃透明度、面板宽度与聊天宽度。

use aa_ui_rune::icons;
use rune::tok::type_;
use rune::{El, Tx, icon, row, text};

use crate::app::{AppState, persist_ui};
use crate::settings::{
    SettingsSection, action_button, appearance_slider, setting_row, settings_row,
    settings_row_with_reset, settings_row_with_reset_action,
};
use crate::theme::{self, Palette};
use rune_kit::{ControlSize, Switch};

pub(crate) fn section(s: &AppState, p: Palette) -> El {
    let contrast = settings_row_with_reset_action(
        "appearance-contrast-row",
        "Contrast",
        "Adjust the contrast of colors and borders across the interface.",
        s.appearance_contrast == theme::DEFAULT_APPEARANCE_CONTRAST,
        "Reset contrast to default",
        p,
        |s: &mut AppState, _: &mut Tx| {
            s.appearance_contrast = theme::DEFAULT_APPEARANCE_CONTRAST;
            persist_ui(s);
        },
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
    );
    let glass = settings_row_with_reset_action(
        "appearance-glass-row",
        "Glass opacity",
        "Higher values make menus, dialogs, and the composer more solid.",
        s.glass_opacity == theme::DEFAULT_GLASS_OPACITY,
        "Reset glass opacity to default",
        p,
        |s: &mut AppState, _: &mut Tx| {
            s.glass_opacity = theme::DEFAULT_GLASS_OPACITY;
            persist_ui(s);
        },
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
    );
    let shared_panel = settings_row_with_reset_action(
        "appearance-shared-panel-row",
        "Shared panel width",
        "Use one right panel width in every thread. When off, each thread keeps its own width.",
        !s.shared_panel_width,
        "Reset shared panel width to default",
        p,
        |s: &mut AppState, _: &mut Tx| {
            s.shared_panel_width = false;
            persist_ui(s);
        },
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
    let chat_width = settings_row_with_reset_action(
        "appearance-chat-width-row",
        "Chat width",
        "Set how wide messages and the composer can grow on large screens.",
        s.chat_width == "comfortable",
        "Reset chat width to default",
        p,
        |s: &mut AppState, _: &mut Tx| {
            s.chat_width = "comfortable".to_owned();
            persist_ui(s);
        },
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
    );
    // 上游 `ThreadDetailsItemsRow`：Button variant="outline" size="sm" w-full sm:w-40
    // + `{enabled} of {total} on` + ChevronDownIcon，点击展开与详情卡共用的 16 项菜单。
    let enabled = t3_shared::thread_details::THREAD_DETAILS_ITEMS
        .iter()
        .filter(|(id, _, _)| {
            t3_shared::thread_details::is_visible(&s.thread_details_prefs.items, id)
        })
        .count();
    let total = t3_shared::thread_details::THREAD_DETAILS_ITEMS.len();
    let label = format!("{enabled} of {total} on");
    let thread_details_items = settings_row_with_reset(
        "appearance-thread-details-items-row",
        "Thread details",
        "Choose what the thread details card shows. On the card, right-click for this list or drag an item to move it.",
        row()
            .key("appearance-thread-details-items-trigger")
            .w(160.0)
            .h(32.0)
            .px(12.0)
            .gap(8.0)
            .radius(6.0)
            .border(1.0, p.input)
            .hover(p.hover)
            .justify_between()
            .role("button")
            .label(format!("Thread details: {label}"))
            .on_press(|s: &mut AppState, _: &mut Tx| {
                s.settings_thread_details_menu_open = true;
            })
            .child(
                text(label)
                    .font(theme::ui_font(type_::BODY, false))
                    .color(p.fg),
            )
            .child(icon(&icons::CHEVRON_DOWN_1, 14.0).color(p.icon_muted)),
        t3_shared::thread_details::is_default_visibility(&s.thread_details_prefs.items)
            && t3_shared::thread_details::is_default_order(&s.thread_details_prefs.order),
        "Reset thread details to default",
        p,
        |s: &mut AppState, _: &mut Tx| {
            s.thread_details_prefs.items.clear();
            s.thread_details_prefs.order.clear();
            persist_ui(s);
        },
    );
    SettingsSection::new("appearance-interface-section", "Interface")
        .rows(vec![
            contrast,
            glass,
            shared_panel,
            right_panel_width,
            chat_width,
            thread_details_items,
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
