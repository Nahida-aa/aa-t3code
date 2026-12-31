//! Settings → Appearance → Typography：四个字体族输入与尺寸/换行开关。

use rune::tok::type_;
use rune::{El, Tx, text_input};

use crate::app::{AppState, persist_ui, set_interface_font_size};
use crate::settings::{SettingsSection, number_stepper, settings_row};
use crate::theme::{self, Palette};
use rune_kit::{ControlSize, Switch};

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

pub(crate) fn section(s: &AppState, p: Palette) -> El {
    SettingsSection::new("appearance-typography-section", "Typography")
        .rows(vec![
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
                Some(
                    Switch::new(s.word_wrap)
                        .key("typography-word-wrap-switch")
                        .label("Wrap code, diffs, and file previews by default")
                        .hide_label()
                        .control_size(ControlSize::Small)
                        .track_on_color(p.action)
                        .on_toggle_tx(|s: &mut AppState, _: &mut Tx| {
                            s.word_wrap = !s.word_wrap;
                            persist_ui(s);
                        })
                        .build(&theme::kit(&p)),
                ),
                p,
            ),
            settings_row(
                "typography-separate-fonts",
                "Separate fonts",
                "Set the prompt, code, and terminal fonts separately instead of one monospace font.",
                None,
                Some(
                    Switch::new(s.separate_fonts)
                        .key("typography-separate-fonts-switch")
                        .label("Separate fonts")
                        .hide_label()
                        .control_size(ControlSize::Small)
                        .track_on_color(p.action)
                        .on_toggle_tx(|s: &mut AppState, _: &mut Tx| {
                            s.separate_fonts = !s.separate_fonts;
                            persist_ui(s);
                        })
                        .build(&theme::kit(&p)),
                ),
                p,
            ),
        ])
        .build(&crate::theme::kit(&p))
}
