//! Settings → Appearance → Colors & themes：`Appearance mode` 三格（System / Light / Dark）。

use rune::{El, TextStyle, Tx, col, el, row, text};

use crate::app::{AppState, persist_ui};
use crate::settings::{custom_row, selection_color, settings_row};
use crate::theme::{self, Palette};

/// 上游 `ThemeLibrary` 的 Appearance mode 三格：卡片预览配色 + 当前模式高亮。
pub(crate) fn mode_tiles(
    appearance_mode: theme::AppearanceMode,
    theme_id: theme::ThemeId,
    p: Palette,
) -> El {
    row()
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
        )
}

pub(crate) fn rows(s: &AppState, p: Palette) -> Vec<El> {
    vec![
        settings_row(
            "appearance-mode-row",
            "Appearance mode",
            "Choose System, Light, or Dark appearance.",
            Some(s.appearance_mode.label()),
            None,
            p,
        ),
        custom_row(
            "appearance-mode-picker",
            mode_tiles(s.appearance_mode, s.theme_id, p),
        ),
    ]
}
