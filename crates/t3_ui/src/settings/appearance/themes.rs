//! Settings → Appearance → Themes：上游 `<h3>` 标题与内置主题预览圆点卡片。

use aa_ui_rune::icons;
use rune::{El, TextStyle, Tx, col, el, icon, row, text};

use crate::app::{AppState, persist_ui};
use crate::settings::{SECTION_TITLE, custom_row, kit_selection_color, selection_color};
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

/// 上游 `AppearanceSettingsPanel.tsx:161` 的 `hideTitle` section：
/// 只有一个 `ThemeLibrary`，内含 `Color scheme` 与 `Themes` 两个 `<h3>` 子标题。
pub(crate) fn section(s: &AppState, p: Palette, resolved_appearance: theme::Appearance) -> El {
    let sel = kit_selection_color(&crate::theme::kit(&p));
    let mut rows = color_scheme::section(s, p);
    rows.push(
        row()
            .key("appearance-themes-heading")
            .w_full()
            .min_h(32.0)
            .px(16.0)
            .pt(20.0)
            .items_center()
            .child(
                text("Themes")
                    .font(theme::ui_font(SECTION_TITLE, false))
                    .color(p.fg)
                    .selectable(true)
                    .selection_color(sel),
            ),
    );
    rows.push(custom_row(
        "appearance-theme-picker",
        theme_cards(s.theme_id, resolved_appearance, p),
    ));
    col()
        .key("appearance-colors-section")
        .w_full()
        .gap(12.0)
        .children(rows)
}
