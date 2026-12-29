//! Settings → Appearance：主题、外观对比度与 Typography。

use super::SETTINGS_PAGE_W;
use rune::tok::type_;
use rune::{El, TextStyle, Tx, col, el, icon, row, text, text_input};

use crate::settings::{
    action_button, custom_row, number_stepper, selection_color, setting_row,
    settings_page_container, settings_row, settings_section, switch_el_default,
};
use crate::theme::{self, Palette};
use aa_ui_rune::icons;

use crate::app::{AppState, persist_ui, set_interface_font_size};

#[derive(Clone, Copy)]
pub(crate) enum FontFamilySlot {
    Interface,
    Monospace,
    Prompt,
    Terminal,
}

impl FontFamilySlot {
    fn meta(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::Interface => (
                "typography-interface-family",
                "Interface font family",
                "Leave blank for the system default sans-serif stack.",
                "System default",
            ),
            Self::Monospace => (
                "typography-code-family",
                "Monospace font family",
                "Font for code blocks, diffs, and file previews.",
                "System monospace",
            ),
            Self::Prompt => (
                "typography-prompt-family",
                "Prompt font family",
                "Only applied when Separate fonts is on; blank keeps the monospace font.",
                "Same as monospace",
            ),
            Self::Terminal => (
                "typography-terminal-family",
                "Terminal font family",
                "Only applied when Separate fonts is on; blank keeps the monospace font.",
                "Same as monospace",
            ),
        }
    }
}

/// Typography 的四个字体族输入行共用同一构造，避免样式与持久化逻辑各自漂移。
pub(crate) fn font_family_row(s: &AppState, slot: FontFamilySlot, p: Palette) -> El {
    let (key, label, description, placeholder) = slot.meta();
    let edit = match slot {
        FontFamilySlot::Interface => &s.font_family_sans_edit,
        FontFamilySlot::Monospace => &s.font_family_code_edit,
        FontFamilySlot::Prompt => &s.font_family_prompt_edit,
        FontFamilySlot::Terminal => &s.font_family_terminal_edit,
    };
    let style = match slot {
        FontFamilySlot::Prompt => theme::ui_font_slot(type_::LABEL, theme::FontSlot::Prompt),
        FontFamilySlot::Terminal => theme::ui_font_slot(type_::LABEL, theme::FontSlot::Terminal),
        FontFamilySlot::Interface | FontFamilySlot::Monospace => {
            theme::ui_font(type_::LABEL, false)
        }
    };
    settings_row(
        key,
        label,
        description,
        None,
        Some(
            text_input(edit, style)
                .key(format!("{key}-input"))
                .single_line()
                .w(208.0)
                .h(28.0)
                .px(8.0)
                .radius(6.0)
                .border(1.0, p.input)
                .color(p.fg)
                .placeholder(placeholder, p.icon_muted)
                .label(label)
                .on_edit(move |s: &mut AppState| {
                    match slot {
                        FontFamilySlot::Interface => {
                            s.font_family_sans = s.font_family_sans_edit.text.clone();
                        }
                        FontFamilySlot::Monospace => {
                            s.font_family_code = s.font_family_code_edit.text.clone();
                        }
                        FontFamilySlot::Prompt => {
                            s.font_family_prompt = s.font_family_prompt_edit.text.clone();
                        }
                        FontFamilySlot::Terminal => {
                            s.font_family_terminal = s.font_family_terminal_edit.text.clone();
                        }
                    }
                    persist_ui(s);
                    match slot {
                        FontFamilySlot::Interface => &mut s.font_family_sans_edit,
                        FontFamilySlot::Monospace => &mut s.font_family_code_edit,
                        FontFamilySlot::Prompt => &mut s.font_family_prompt_edit,
                        FontFamilySlot::Terminal => &mut s.font_family_terminal_edit,
                    }
                }),
        ),
        p,
    )
}

/// t3code `AppearanceSettingsPanel` 的三段设置：Colors & themes、Interface、Typography。
pub(crate) fn view(s: &AppState, p: Palette, resolved_appearance: theme::Appearance) -> El {
    let appearance_mode = s.appearance_mode;
    let theme_id = s.theme_id;

    // `ThemeLibrary` 的 Appearance mode 三格（System / Light / Dark）与主题预览圆点。
    let mode_tiles = row()
        .key("appearance-mode-tiles")
        .w_full()
        .gap(12.0)
        .children(
            theme::AppearanceMode::ALL
                .iter()
                .enumerate()
                .map(|(idx, mode)| {
                    let active = appearance_mode == *mode;
                    let preview = if *mode == theme::AppearanceMode::System {
                        let a = theme::preview_colors(theme_id, theme::Appearance::Light);
                        let b = theme::preview_colors(theme_id, theme::Appearance::Dark);
                        [a[0], a[1], b[0], b[1], a[2], b[2]]
                    } else {
                        // 显式 Light/Dark 卡片预览展示该模式自身配色，不随当前解析结果变化。
                        let c = theme::preview_colors(theme_id, mode.resolve(false));
                        [c[0], c[1], c[2], c[0], c[1], c[2]]
                    };
                    let mut swatches = row().gap(4.0).items_center();
                    for (i, swatch) in preview.iter().enumerate() {
                        swatches = swatches.child(
                            el().key(format!("appearance-mode-{idx}-swatch-{i}"))
                                .w(14.0)
                                .h(14.0)
                                .radius(7.0)
                                .fill(*swatch),
                        );
                    }
                    col()
                        .key(format!("appearance-mode-{idx}"))
                        .grow(1.0)
                        .gap(8.0)
                        .px(10.0)
                        .py(10.0)
                        .radius(10.0)
                        .border(1.0, if active { p.action } else { p.input })
                        .fill(if active { p.accent_surface } else { p.card })
                        .center()
                        .role("button")
                        .label(mode.label())
                        .on_press(move |s: &mut AppState, tx: &mut Tx| {
                            s.appearance_mode = *mode;
                            tx.set_color_scheme(theme::color_scheme(*mode));
                            persist_ui(s);
                        })
                        .child(swatches)
                        .child(
                            text(mode.label().to_owned())
                                .font(theme::ui_font(TextStyle::new(12.0, 500.0), false))
                                .color(if active { p.fg } else { p.muted })
                                .selectable(true)
                                .selection_color(selection_color(p)),
                        )
                }),
        );

    let theme_cards = row()
        .key("appearance-theme-cards")
        .w_full()
        .gap(10.0)
        .children(theme::ThemeId::ALL.iter().enumerate().map(|(idx, id)| {
            let active = theme_id == *id;
            let colors = theme::preview_colors(*id, resolved_appearance);
            let circles = row()
                .gap(4.0)
                .items_center()
                .children(colors.iter().enumerate().map(|(i, c)| {
                    el().key(format!("theme-card-{idx}-dot-{i}"))
                        .w(16.0)
                        .h(16.0)
                        .radius(8.0)
                        .fill(*c)
                        .border(1.0, p.border)
                }));
            let mut card = col()
                .key(format!("appearance-theme-card-{idx}"))
                .grow(1.0)
                .gap(8.0)
                .px(10.0)
                .py(10.0)
                .radius(10.0)
                .border(1.0, if active { p.action } else { p.input })
                .fill(if active { p.accent_surface } else { p.card })
                .role("button")
                .label(id.label())
                .on_press(move |s: &mut AppState, _: &mut Tx| {
                    s.theme_id = *id;
                    persist_ui(s);
                })
                .child(circles)
                .child(
                    text(id.label().to_owned())
                        .font(theme::ui_font(TextStyle::new(12.0, 500.0), false))
                        .color(if active { p.fg } else { p.muted })
                        .selectable(true)
                        .selection_color(selection_color(p)),
                );
            if active {
                card = card.child(icon(&icons::CHECK, 12.0).color(p.action));
            }
            card
        }));

    let colors_section = settings_section(
        "appearance-colors-section",
        "Colors & themes",
        None,
        vec![
            settings_row(
                "appearance-mode-row",
                "Appearance mode",
                "Choose System, Light, or Dark appearance.",
                Some(appearance_mode.label()),
                None,
                p,
            ),
            custom_row("appearance-mode-picker", mode_tiles),
            settings_row(
                "appearance-theme-row",
                "Theme",
                "Built-in themes from t3code ThemeLibrary.",
                Some(theme_id.label()),
                None,
                p,
            ),
            custom_row("appearance-theme-picker", theme_cards),
        ],
        p,
    );

    let contrast = settings_row(
        "appearance-contrast-row",
        "Contrast",
        "Adjust the contrast of colors and borders across the interface.",
        None,
        Some(number_stepper(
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
        Some(number_stepper(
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
        Some(switch_el_default(
            "appearance-shared-panel-switch".to_owned(),
            "Use the same right panel width in every thread",
            s.shared_panel_width,
            p,
            |s: &mut AppState, _: &mut Tx| {
                s.shared_panel_width = !s.shared_panel_width;
                persist_ui(s);
            },
        )),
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
    let interface_section = settings_section(
        "appearance-interface-section",
        "Interface",
        None,
        vec![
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
        ],
        p,
    );

    let typography_section = settings_section(
        "appearance-typography-section",
        "Typography",
        None,
        vec![
            font_family_row(s, FontFamilySlot::Interface, p),
            font_family_row(s, FontFamilySlot::Monospace, p),
            font_family_row(s, FontFamilySlot::Prompt, p),
            font_family_row(s, FontFamilySlot::Terminal, p),
            settings_row(
                "typography-interface-font",
                "Interface font",
                "Everything outside code blocks and the terminal.",
                None,
                Some(number_stepper(
                    "typography-interface-size",
                    s.interface_font_size,
                    crate::prefs::MIN_INTERFACE_FONT_SIZE,
                    crate::prefs::MAX_INTERFACE_FONT_SIZE,
                    1,
                    "px",
                    p,
                    |s: &mut AppState, value| set_interface_font_size(s, value),
                )),
                p,
            ),
            settings_row(
                "typography-prompt-font",
                "Prompt font",
                "Only the box you write prompts in. Mono works well here.",
                None,
                Some(number_stepper(
                    "typography-prompt-size",
                    s.font_size_prompt,
                    12,
                    20,
                    1,
                    "px",
                    p,
                    |s: &mut AppState, value| {
                        s.font_size_prompt = value;
                        persist_ui(s);
                    },
                )),
                p,
            ),
            settings_row(
                "typography-code-font",
                "Code font",
                "Code blocks, diffs, and file previews.",
                None,
                Some(number_stepper(
                    "typography-code-size",
                    s.font_size_code,
                    10,
                    18,
                    1,
                    "px",
                    p,
                    |s: &mut AppState, value| {
                        s.font_size_code = value;
                        persist_ui(s);
                    },
                )),
                p,
            ),
            settings_row(
                "typography-terminal-font",
                "Terminal font",
                "Terminal output, independent from code blocks and diffs.",
                None,
                Some(number_stepper(
                    "typography-terminal-size",
                    s.font_size_terminal,
                    8,
                    20,
                    1,
                    "px",
                    p,
                    |s: &mut AppState, value| {
                        s.font_size_terminal = value;
                        persist_ui(s);
                    },
                )),
                p,
            ),
            settings_row(
                "typography-word-wrap",
                "Word wrap",
                "Wrap long lines in code blocks, diffs, and file previews by default.",
                None,
                Some(switch_el_default(
                    "typography-word-wrap-switch".to_owned(),
                    "Wrap code, diffs, and file previews by default",
                    s.word_wrap,
                    p,
                    |s: &mut AppState, _: &mut Tx| {
                        s.word_wrap = !s.word_wrap;
                        persist_ui(s);
                    },
                )),
                p,
            ),
            settings_row(
                "typography-separate-fonts",
                "Separate fonts",
                "Set the prompt, code, and terminal fonts separately instead of one monospace font.",
                None,
                Some(switch_el_default(
                    "typography-separate-fonts-switch".to_owned(),
                    "Separate fonts",
                    s.separate_fonts,
                    p,
                    |s: &mut AppState, _: &mut Tx| {
                        s.separate_fonts = !s.separate_fonts;
                        persist_ui(s);
                    },
                )),
                p,
            ),
        ],
        p,
    );

    settings_page_container(
        "appearance-page",
        col()
            .key("appearance-page")
            .w(SETTINGS_PAGE_W)
            .gap(32.0)
            .child(colors_section)
            .child(interface_section)
            .child(typography_section),
    )
}
