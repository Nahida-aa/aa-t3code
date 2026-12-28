//! 主题系统：对齐 t3code v0.1.18 `AppearanceSettingsPanel` / `ThemeSettings` /
//! `TypographySettings` 的 Color scheme、Interface、Typography 设置与调色板。
//!
//! 默认主题 `T3 Code` 对应 `index.css` 的深色变量（canvas `#000000`、
//! sidebar `#000000`、foreground `#f5f5f5`、border `rgb(255 255 255 / 8%)`）；
//! 内置主题 `T3 Chat` / `Grove` / `Ocean` / `Ember` / `Iris` 的颜色由
//! `packages/shared/src/themePalettes.ts` 的 OKLCH 值预先转成 sRGB。

use rune::{Color, tok};
use rune_kit::{Kit, Radius, StateColors};

pub use t3_shared::theme::{
    Appearance, AppearanceMode, DEFAULT_APPEARANCE_CONTRAST, DEFAULT_GLASS_OPACITY,
    MAX_APPEARANCE_CONTRAST, MAX_GLASS_OPACITY, MIN_APPEARANCE_CONTRAST, MIN_GLASS_OPACITY,
    ThemeId, ThemePalette,
};

/// 解析硬编码 hex 颜色；t3code 调色板是静态常量，格式错误应在测试/启动时立刻暴露。
pub fn color(hex_value: &str) -> Color {
    rune::hex(hex_value).expect("hard-coded hex color")
}

/// 实际用于渲染的一组颜色（对应 t3code `--app-theme-*` 与语义 token）。
#[derive(Clone, Copy, Debug)]
pub struct ThemeColors {
    pub canvas: Color,
    pub sidebar: Color,
    pub surface: Color,
    pub surface_raised: Color,
    pub surface_overlay: Color,
    pub fg: Color,
    pub muted: Color,
    pub icon_muted: Color,
    pub border: Color,
    pub input: Color,
    pub control_border: Color,
    pub switch_off: Color,
    pub accent: Color,
    pub accent_surface: Color,
    pub accent_fg: Color,
    pub action: Color,
    pub action_fg: Color,
    pub hover: Color,
    pub selected: Color,
    pub success: Color,
    pub destructive: Color,
    pub sidebar_border: Color,
    pub sidebar_control_surface: Color,
    pub sidebar_fg: Color,
    pub sidebar_muted: Color,
}

/// 设置页使用的调色板（从 `ThemeColors` 派生，避免第二套配色）。
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color,
    pub nav: Color,
    pub divider: Color,
    pub fg: Color,
    pub muted: Color,
    pub icon_muted: Color,
    pub hover: Color,
    pub selected: Color,
    pub card: Color,
    pub accent: Color,
    pub accent_surface: Color,
    pub surface_raised: Color,
    pub surface_overlay: Color,
    pub border: Color,
    pub input: Color,
    pub control_border: Color,
    pub switch_off: Color,
    pub action: Color,
    pub action_fg: Color,
    pub accent_fg: Color,
    pub success: Color,
    pub destructive: Color,
}

impl Palette {
    pub fn from_colors(c: ThemeColors) -> Self {
        Self {
            bg: c.canvas,
            nav: c.sidebar,
            divider: c.sidebar_border,
            fg: c.fg,
            muted: c.muted,
            icon_muted: c.icon_muted,
            hover: c.hover,
            selected: c.selected,
            card: c.surface,
            accent: c.accent,
            accent_surface: c.accent_surface,
            surface_raised: c.surface_raised,
            surface_overlay: c.surface_overlay,
            border: c.border,
            input: c.input,
            control_border: c.control_border,
            switch_off: c.switch_off,
            action: c.action,
            action_fg: c.action_fg,
            accent_fg: c.accent_fg,
            success: c.success,
            destructive: c.destructive,
        }
    }
}

/// 侧边栏样式（`index.css` `[data-app-sidebar]` 与 `--sidebar-*`）。
#[derive(Clone, Copy)]
pub struct SidebarStyle {
    pub bg: Color,
    pub fg: Color,
    pub muted: Color,
    pub border: Color,
    pub hover: Color,
    pub active: Color,
    pub selected: Color,
}

impl SidebarStyle {
    pub fn from_colors(c: ThemeColors) -> Self {
        Self {
            bg: c.sidebar,
            fg: c.sidebar_fg,
            muted: c.sidebar_muted,
            border: c.sidebar_border,
            hover: c.sidebar_control_surface,
            active: c.sidebar_control_surface,
            selected: c.sidebar_control_surface,
        }
    }
}

/// 当前主题会话（由 `UiPrefs` 构造，供 `view` 与 `settings` 共用）。
#[derive(Clone, Copy)]
pub struct Theme {
    pub colors: ThemeColors,
    pub palette: Palette,
    pub sidebar: SidebarStyle,
}

impl Theme {
    pub fn from_prefs(theme: ThemeId, mode: AppearanceMode, contrast: u8) -> Self {
        let colors = resolved_colors(theme, mode.resolve());
        let colors = apply_contrast(colors, contrast);
        Self {
            palette: Palette::from_colors(colors),
            sidebar: SidebarStyle::from_colors(colors),
            colors,
        }
    }

    pub fn tok(&self) -> tok::Theme {
        let mut t = tok::theme(is_dark(self.colors.canvas));
        t.bg = self.colors.canvas;
        t.card = self.colors.surface;
        t.card_border = self.colors.border;
        t.text = self.colors.fg;
        t.text_secondary = self.colors.muted;
        t.separator = self.colors.border;
        t.hover = self.colors.hover;
        t.press = self.colors.surface_raised;
        t
    }
}

/// 主题预览圆点颜色（画布 / 侧边栏 / 强调色 / 主操作色）。
pub fn preview_colors(theme: ThemeId, appearance: Appearance) -> [Color; 4] {
    let c = resolved_colors(theme, appearance);
    [c.canvas, c.sidebar, c.accent, c.action]
}

fn clamp_contrast(contrast: u8) -> u8 {
    contrast.clamp(MIN_APPEARANCE_CONTRAST, MAX_APPEARANCE_CONTRAST)
}

/// 对比度调节只影响边框与分隔线强度，对齐 `settings.appearanceContrast`
/// （`Adjust the contrast of colors and borders across the interface.`）。
fn apply_contrast(c: ThemeColors, contrast: u8) -> ThemeColors {
    let ratio = clamp_contrast(contrast) as f32 / DEFAULT_APPEARANCE_CONTRAST as f32;
    let boost = |base: Color| -> Color {
        let mix = (ratio - 1.0).clamp(-0.5, 1.0);
        if mix >= 0.0 {
            let target = if is_dark(c.canvas) {
                Color::WHITE
            } else {
                Color::BLACK
            };
            base.mix(target, mix)
        } else {
            base.mix(c.canvas, -mix)
        }
    };
    ThemeColors {
        border: boost(c.border),
        sidebar_border: boost(c.sidebar_border),
        input: boost(c.input),
        ..c
    }
}

fn is_dark(c: Color) -> bool {
    c.luminance() < 0.18
}

fn resolved_colors(theme: ThemeId, appearance: Appearance) -> ThemeColors {
    colors_from_palette(theme.palette(appearance))
}

fn colors_from_palette(p: ThemePalette) -> ThemeColors {
    ThemeColors {
        canvas: color(p.canvas),
        sidebar: color(p.sidebar),
        surface: color(p.surface),
        surface_raised: color(p.surface_raised),
        surface_overlay: color(p.surface_overlay),
        fg: color(p.fg),
        muted: color(p.muted),
        icon_muted: color(p.icon_muted),
        border: color(p.border),
        input: color(p.input),
        control_border: color(p.control_border),
        switch_off: color(p.switch_off),
        accent: color(p.accent),
        accent_surface: color(p.accent_surface),
        accent_fg: color(p.accent_fg),
        action: color(p.action),
        action_fg: color(p.action_fg),
        hover: color(p.hover),
        selected: color(p.selected),
        success: color(p.success),
        destructive: color(p.destructive),
        sidebar_border: color(p.sidebar_border),
        sidebar_control_surface: color(p.sidebar_control_surface),
        sidebar_fg: color(p.sidebar_fg),
        sidebar_muted: color(p.sidebar_muted),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_theme_matches_t3_code_dark_tokens() {
        let t = Theme::from_prefs(ThemeId::T3Code, AppearanceMode::Dark, 100);
        assert_eq!(t.colors.canvas, color("#000000"));
        assert_eq!(t.colors.sidebar, color("#000000"));
        assert_eq!(t.colors.fg, color("#f5f5f5"));
        assert_eq!(t.palette.border, color("#141414"));
        assert_eq!(t.colors.success, color("#10b981"));
    }

    #[test]
    fn built_in_themes_round_trip_prefs() {
        for id in ThemeId::ALL {
            assert_eq!(ThemeId::from_pref(id.as_pref()), *id);
            let dark = Theme::from_prefs(*id, AppearanceMode::Dark, 100);
            let light = Theme::from_prefs(*id, AppearanceMode::Light, 100);
            assert_ne!(dark.colors.canvas, light.colors.canvas);
        }
    }

    #[test]
    fn tinted_dark_themes_have_lighter_sidebar_than_canvas() {
        for id in [
            ThemeId::Grove,
            ThemeId::Ocean,
            ThemeId::Ember,
            ThemeId::Iris,
        ] {
            let t = Theme::from_prefs(id, AppearanceMode::Dark, 100);
            assert!(
                t.colors.sidebar.luminance() > t.colors.canvas.luminance(),
                "{id:?} 深色侧边栏应比主画布浅"
            );
        }
    }

    #[test]
    fn contrast_scales_border_without_changing_canvas() {
        let low = Theme::from_prefs(ThemeId::T3Code, AppearanceMode::Dark, 50);
        let high = Theme::from_prefs(ThemeId::T3Code, AppearanceMode::Dark, 200);
        assert_eq!(low.colors.canvas, high.colors.canvas);
        assert_ne!(low.palette.border, high.palette.border);
    }

    #[test]
    fn tok_theme_polarity_follows_canvas_luminance() {
        for id in ThemeId::ALL {
            for (mode, dark) in [(AppearanceMode::Light, false), (AppearanceMode::Dark, true)] {
                let theme = Theme::from_prefs(*id, mode, 100);
                let tok = theme.tok();
                assert_eq!(
                    tok.text.luminance() > tok.bg.luminance(),
                    dark,
                    "{id:?} {mode:?} 的 tok 主题明暗应跟随画布亮度"
                );
            }
        }
    }
}

/// 渲染期的字体族偏好：在每次 `view` 开头由 `AppState` 同步，
/// 供所有 `text()` 构建器统一取用（Rune `El::font` 不向子级继承）。
static ACTIVE_FONTS: std::sync::OnceLock<std::sync::RwLock<FontPreferences>> =
    std::sync::OnceLock::new();

#[derive(Clone, Copy, Default)]
pub struct FontPreferences {
    pub sans: rune::tok::Family,
    pub prompt: rune::tok::Family,
    pub code: rune::tok::Family,
    pub terminal: rune::tok::Family,
}

/// t3code `TypographySection` 的四类字体槽位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontSlot {
    Sans,
    Prompt,
    Code,
    Terminal,
}

/// `separate_fonts` 关闭时 prompt/code/terminal 均跟随统一等宽字体；
/// 开启时各自可独立设置（空值回退到默认栈）。
pub fn set_active_fonts(sans: &str, prompt: &str, code: &str, terminal: &str, separate: bool) {
    let family = |name: &str| rune::tok::Family::intern(name);
    let prefs = FontPreferences {
        sans: family(sans),
        prompt: if separate && !prompt.trim().is_empty() {
            family(prompt)
        } else {
            family(code)
        },
        code: family(code),
        terminal: if separate && !terminal.trim().is_empty() {
            family(terminal)
        } else {
            family(code)
        },
    };
    *ACTIVE_FONTS
        .get_or_init(|| std::sync::RwLock::new(FontPreferences::default()))
        .write()
        .unwrap_or_else(|e| e.into_inner()) = prefs;
}

/// 将当前字体族应用到 `TextStyle`，保留调用点的字号与字重。
pub fn ui_font(style: rune::TextStyle, monospace: bool) -> rune::TextStyle {
    ui_font_slot(
        style,
        if monospace {
            FontSlot::Code
        } else {
            FontSlot::Sans
        },
    )
}

pub fn ui_font_slot(style: rune::TextStyle, slot: FontSlot) -> rune::TextStyle {
    let prefs = ACTIVE_FONTS
        .get()
        .map(|lock| *lock.read().unwrap_or_else(|e| e.into_inner()))
        .unwrap_or_default();
    let family = match slot {
        FontSlot::Sans => prefs.sans,
        FontSlot::Prompt => prefs.prompt,
        FontSlot::Code => prefs.code,
        FontSlot::Terminal => prefs.terminal,
    };
    match family {
        rune::tok::Family::Sans => style,
        other => style.family(other),
    }
}

/// 把 t3code 调色板适配成 `rune-kit` 的语义 token。
///
/// rune-kit 的 `Select` / `Combobox` / `Dialog` 等组件统一读取 `Kit`；应用侧不直接
/// 使用 `Kit::neutral`，而是通过这里获得与当前 t3code 主题一致的组件配色。
pub fn kit(p: &Palette) -> Kit {
    let mut k = Kit::neutral(is_dark(p.bg));
    let state = |fg: Color, accent: Color| StateColors {
        bg: accent.alpha(0.16),
        fg,
        border: fg.alpha(0.35),
        icon: fg,
    };
    k.c.page = p.bg;
    k.c.bg_base = p.bg;
    k.c.bg_deep = p.bg;
    k.c.layer_01 = p.card;
    k.c.layer_02 = p.card;
    k.c.layer_03 = p.surface_raised;
    k.c.layer_04 = p.selected;
    k.c.bg_inverse = p.fg;
    k.c.bg_contrast = p.fg;
    k.c.bg_button_neutral = p.input;
    k.c.bg_accent = p.accent;
    k.c.bg_icon_button_contrast = p.fg;
    k.c.submit_fg = p.action_fg;
    k.c.submit_icon = p.action_fg;
    k.c.text_base = p.fg;
    k.c.text_muted = p.muted;
    k.c.text_faint = p.muted.alpha(0.8);
    k.c.text_inverse = p.bg;
    k.c.text_contrast = p.bg;
    k.c.text_accent = p.accent;
    k.c.icon_base = p.fg;
    k.c.icon_muted = p.icon_muted;
    k.c.icon_faint = p.icon_muted.alpha(0.7);
    k.c.icon_inverse = p.bg;
    k.c.icon_contrast = p.bg;
    k.c.icon_accent = p.accent;
    k.c.border_muted = p.border;
    k.c.border_base = p.border;
    k.c.border_strong = p.control_border;
    k.c.border_focus = p.accent;
    k.c.hover = p.hover;
    k.c.pressed = p.surface_raised;
    k.c.scrim = Color::BLACK.alpha(0.3);
    k.c.knob = p.switch_off;
    k.c.knob_on = p.action_fg;
    k.c.success = state(p.success, p.accent_surface);
    k.c.danger = state(p.destructive, p.destructive);
    k.c.info = state(p.accent, p.accent_surface);
    k.c.surface_base = p.card;
    k.c.surface_weak = p.card;
    k.c.surface_hover = p.hover;
    k.c.surface_raised = p.surface_raised;
    k.c.surface_raised_base = p.surface_raised;
    k.c.surface_raised_hover = p.hover;
    k.c.surface_float = p.surface_overlay;
    k.c.surface_disabled = p.card;
    k.c.border_weak = p.border;
    k.c.border_hover = p.control_border;
    k.c.border_active = p.accent;
    k.c.border_disabled = p.border;
    k.c.text_strong = p.fg;
    k.c.text_weak = p.muted;
    k.c.text_invert_strong = p.bg;
    k.c.icon_weaker = p.icon_muted;
    k.c.std_border = p.control_border;
    k.c.std_icon = p.icon_muted;
    k.c.std_icon_invert = p.bg;
    k.c.std_icon_strong = p.fg;
    k.c.std_text = p.fg;
    k.radius = Radius {
        xs: 2.0,
        sm: 6.0,
        md: 8.0,
        lg: 10.0,
        xl: 12.0,
    };
    k.ty.ui_compact = ui_font(rune::TextStyle::new(13.0, 400.0), false);
    k.ty.ui = ui_font(rune::TextStyle::new(13.0, 400.0), false);
    k.ty.ui_medium = ui_font(rune::TextStyle::new(13.0, 500.0), false);
    k
}

#[cfg(test)]
mod kit_tests {
    use super::*;

    #[test]
    fn kit_follows_t3code_palette_and_appearance() {
        let dark = Theme::from_prefs(ThemeId::T3Code, AppearanceMode::Dark, 100);
        let light = Theme::from_prefs(ThemeId::T3Code, AppearanceMode::Light, 100);
        let dark_kit = kit(&dark.palette);
        let light_kit = kit(&light.palette);
        assert!(dark_kit.dark);
        assert!(!light_kit.dark);
        assert_eq!(dark_kit.c.text_base, dark.palette.fg);
        assert_eq!(light_kit.c.text_base, light.palette.fg);
        assert_eq!(dark_kit.c.layer_01, dark.palette.card);
        assert_eq!(light_kit.c.hover, light.palette.hover);
        assert_eq!(dark_kit.radius.md, 8.0);
    }
}
