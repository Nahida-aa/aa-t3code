//! Settings → Appearance → Colors & themes：内置主题预览圆点卡片与段落装配。

use aa_ui_rune::icons;
use rune::{El, TextStyle, Tx, col, el, icon, row, text};

use crate::app::{AppState, persist_ui};
use crate::settings::{SettingsSection, custom_row, selection_color, settings_row};
use crate::theme::{self, Palette};

use super::color_scheme;

/// 上游 `ThemeLibrary` 的内置主题卡片（选中项带 `CHECK` 图标）。
fn theme_cards(theme_id: theme::ThemeId, resolved_appearance: theme::Appearance, p: Palette) -> El {
    row()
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
        }))
}

pub(crate) fn section(s: &AppState, p: Palette, resolved_appearance: theme::Appearance) -> El {
    let mut rows = color_scheme::rows(s, p);
    rows.extend([
        settings_row(
            "appearance-theme-row",
            "Theme",
            "Built-in themes from t3code ThemeLibrary.",
            Some(s.theme_id.label()),
            None,
            p,
        ),
        custom_row(
            "appearance-theme-picker",
            theme_cards(s.theme_id, resolved_appearance, p),
        ),
    ]);
    SettingsSection::new("appearance-colors-section", "Colors & themes")
        .rows(rows)
        .build(&crate::theme::kit(&p))
}
