//! 主题系统：对齐 t3code v0.1.18 `AppearanceSettingsPanel` / `ThemeSettings` /
//! `TypographySettings` 的 Color scheme、Interface、Typography 设置与调色板。
//!
//! 默认主题 `T3 Code` 对应 `index.css` 的标准深色变量（canvas `#000000`、
//! sidebar `#000000`、foreground `#f5f5f5`、border `rgb(255 255 255 / 8%)`；
//! `[data-app-sidebar]/@variant dark` 的 `--sidebar: var(--card)` = `#000000`，
//! 与根级 `--background` 同色；视觉层次来自 `surface-grain` 噪点与侧边栏行/边框）；
//! 内置主题 `T3 Chat` / `Grove` / `Ocean` / `Ember` / `Iris` 的颜色由
//! `packages/shared/src/themePalettes.ts` 的 OKLCH 值预先转成 sRGB。

use rune::{Color, ColorScheme, tok};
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

/// 把 `AppearanceMode` 映射到原生窗口 `ColorScheme`（同步标题栏/原生 chrome 明暗）。
pub fn color_scheme(mode: AppearanceMode) -> ColorScheme {
    match mode {
        AppearanceMode::System => ColorScheme::System,
        AppearanceMode::Light => ColorScheme::Light,
        AppearanceMode::Dark => ColorScheme::Dark,
    }
}

/// 设置页使用的调色板（直接由 `ThemePalette` 构造，避免第二套配色）。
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
    pub action: Color,
    pub action_fg: Color,
    pub accent_fg: Color,
    pub success: Color,
    pub success_foreground: Color,
    pub destructive: Color,
    pub error_foreground: Color,
    pub warning_foreground: Color,
    pub info_foreground: Color,
    pub guest_foreground: Color,
    pub indigo_foreground: Color,
    /// 上游 `--app-theme-secondary-label`，行元数据专用色。
    pub secondary_label: Color,
}

impl Palette {
    pub fn from_palette(src: ThemePalette, appearance: Appearance) -> Self {
        let (info_foreground, success_foreground, guest_foreground, indigo_foreground) =
            match appearance {
                Appearance::Light => ("#1447e6", "#007a55", "#c800de", "#4f39f6"),
                Appearance::Dark => ("#51a2ff", "#00d492", "#f4a8ff", "#a3b3ff"),
            };
        Self {
            bg: color(src.canvas),
            nav: color(src.sidebar),
            divider: color(src.sidebar_border),
            fg: color(src.fg),
            muted: color(src.muted),
            icon_muted: color(src.icon_muted),
            hover: color(src.hover),
            selected: color(src.selected),
            card: color(src.surface),
            accent: color(src.accent),
            accent_surface: color(src.accent_surface),
            surface_raised: color(src.surface_raised),
            surface_overlay: color(src.surface_overlay),
            border: color(src.border),
            input: color(src.input),
            action: color(src.action),
            action_fg: color(src.action_fg),
            accent_fg: color(src.accent_fg),
            success: color(src.success),
            success_foreground: color(success_foreground),
            destructive: color(src.destructive),
            error_foreground: color(src.error_foreground),
            warning_foreground: color(src.warning_foreground),
            info_foreground: color(info_foreground),
            guest_foreground: color(guest_foreground),
            indigo_foreground: color(indigo_foreground),
            secondary_label: color(src.secondary_label),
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
    pub fn from_palette(src: ThemePalette) -> Self {
        Self {
            bg: color(src.sidebar),
            fg: color(src.sidebar_fg),
            muted: color(src.sidebar_muted),
            border: color(src.sidebar_border),
            hover: color(src.sidebar_row_hover),
            active: color(src.sidebar_row_active),
            selected: color(src.sidebar_row_selected),
        }
    }
}

/// 当前主题会话（由 `UiPrefs` 构造，供 `view` 与 `settings` 共用）。
#[derive(Clone, Copy)]
pub struct Theme {
    pub palette: Palette,
    pub sidebar: SidebarStyle,
    pub appearance: Appearance,
}

impl Theme {
    pub fn from_prefs(
        theme: ThemeId,
        mode: AppearanceMode,
        contrast: u8,
        system_dark: bool,
    ) -> Self {
        let appearance = mode.resolve(system_dark);
        let palette = Palette::from_palette(theme.palette(appearance), appearance);
        let sidebar = SidebarStyle::from_palette(theme.palette(appearance));
        let (palette, sidebar) = apply_contrast(palette, sidebar, contrast);
        // `--surface-grain` 是叠在侧边栏表面的 feTurbulence 噪点纹理，不改动底色；
        // 详见 `surface_grain::pixels()` 与 docs/t3code/browser-inspection.md。
        Self {
            palette,
            sidebar,
            appearance,
        }
    }

    pub fn tok(&self) -> tok::Theme {
        let mut t = tok::theme(is_dark(self.palette.bg));
        t.bg = self.palette.bg;
        t.card = self.palette.card;
        t.card_border = self.palette.border;
        t.text = self.palette.fg;
        t.text_secondary = self.palette.muted;
        t.separator = self.palette.border;
        t.hover = self.palette.hover;
        t.press = self.palette.surface_raised;
        t
    }
}

/// 主题预览圆点颜色（画布 / 侧边栏 / 强调色 / 主操作色）。
pub fn preview_colors(theme: ThemeId, appearance: Appearance) -> [Color; 4] {
    let p = theme.palette(appearance);
    [
        color(p.canvas),
        color(p.sidebar),
        color(p.accent),
        color(p.action),
    ]
}

fn clamp_contrast(contrast: u8) -> u8 {
    contrast.clamp(MIN_APPEARANCE_CONTRAST, MAX_APPEARANCE_CONTRAST)
}

/// 对比度调节对齐 `appearanceContrast.ts`：
/// `base = min(contrast, 100)%`、`border-boost = max(contrast - 100, 0) / 4 %`，
/// 作用于边框/输入框/分割线（目标在深色下为白、浅色下为黑）。
fn apply_contrast(
    palette: Palette,
    mut sidebar: SidebarStyle,
    contrast: u8,
) -> (Palette, SidebarStyle) {
    let c = clamp_contrast(contrast) as f32;
    let base = c.min(100.0) / 100.0;
    let border_boost = (c - 100.0).max(0.0) / 400.0;
    let target = if is_dark(palette.bg) {
        Color::WHITE
    } else {
        Color::BLACK
    };
    let boost = |base_color: Color| -> Color {
        let faded = if base < 1.0 {
            base_color.mix(palette.bg, 1.0 - base)
        } else {
            base_color
        };
        if border_boost > 0.0 {
            faded.mix(target, border_boost)
        } else {
            faded
        }
    };
    let palette = Palette {
        border: boost(palette.border),
        divider: boost(palette.divider),
        input: boost(palette.input),
        ..palette
    };
    sidebar.border = boost(sidebar.border);
    (palette, sidebar)
}

pub(crate) fn is_dark(c: Color) -> bool {
    c.luminance() < 0.18
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_theme_matches_t3_code_dark_tokens() {
        let t = Theme::from_prefs(ThemeId::T3Code, AppearanceMode::Dark, 100, true);
        assert_eq!(t.appearance, Appearance::Dark);
        assert_eq!(t.palette.bg, color("#000000"));
        assert_eq!(t.palette.nav, color("#000000"));
        assert_eq!(t.sidebar.bg, color("#000000"));
        assert_eq!(t.palette.fg, color("#f5f5f5"));
        assert_eq!(t.palette.border, color("#191919"));
        assert_eq!(t.palette.input, color("#1e1e1e"));
        assert_eq!(t.palette.accent, color("#346bf1"));
        assert_eq!(t.palette.action, color("#346bf1"));
        assert_eq!(t.palette.accent_fg, color("#ffffff"));
        assert_eq!(t.palette.action_fg, color("#ffffff"));
        assert_eq!(t.palette.destructive, color("#fb414a"));
        assert_eq!(t.sidebar.border, color("#141414"));
        assert_eq!(t.sidebar.hover, color("#131313"));
        assert_eq!(t.sidebar.active, color("#1a1b1b"));
        assert_eq!(t.sidebar.selected, color("#111111"));
        assert_eq!(t.palette.success, color("#10b981"));
        assert_eq!(t.palette.success_foreground, color("#00d492"));
        assert_eq!(t.palette.error_foreground, color("#ff6467"));
        assert_eq!(t.palette.warning_foreground, color("#ffb900"));
        assert_eq!(t.palette.info_foreground, color("#51a2ff"));
        assert_eq!(t.palette.guest_foreground, color("#f4a8ff"));
        assert_eq!(t.palette.indigo_foreground, color("#a3b3ff"));
    }

    #[test]
    fn light_status_foregrounds_match_tailwind_palette() {
        let t = Theme::from_prefs(ThemeId::T3Code, AppearanceMode::Light, 100, false);
        assert_eq!(t.palette.success_foreground, color("#007a55"));
        assert_eq!(t.palette.error_foreground, color("#c10007"));
        assert_eq!(t.palette.warning_foreground, color("#bb4d00"));
        assert_eq!(t.palette.info_foreground, color("#1447e6"));
        assert_eq!(t.palette.guest_foreground, color("#c800de"));
        assert_eq!(t.palette.indigo_foreground, color("#4f39f6"));
    }

    #[test]
    fn system_mode_resolves_from_system_dark() {
        let dark = Theme::from_prefs(ThemeId::T3Code, AppearanceMode::System, 100, true);
        let light = Theme::from_prefs(ThemeId::T3Code, AppearanceMode::System, 100, false);
        assert_eq!(dark.appearance, Appearance::Dark);
        assert_eq!(light.appearance, Appearance::Light);
        assert_eq!(dark.palette.bg, color("#000000"));
        assert_eq!(light.palette.bg, color("#fcfcfc"));
        assert_eq!(color_scheme(AppearanceMode::System), ColorScheme::System);
        assert_eq!(color_scheme(AppearanceMode::Light), ColorScheme::Light);
        assert_eq!(color_scheme(AppearanceMode::Dark), ColorScheme::Dark);
    }

    #[test]
    fn built_in_themes_round_trip_prefs() {
        for id in ThemeId::ALL {
            assert_eq!(ThemeId::from_pref(id.as_pref()), *id);
            let dark = Theme::from_prefs(*id, AppearanceMode::Dark, 100, true);
            let light = Theme::from_prefs(*id, AppearanceMode::Light, 100, false);
            assert_ne!(dark.palette.bg, light.palette.bg);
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
            let t = Theme::from_prefs(id, AppearanceMode::Dark, 100, true);
            assert!(
                t.sidebar.bg.luminance() > t.palette.bg.luminance(),
                "{id:?} 深色侧边栏应比主画布浅"
            );
        }
    }

    #[test]
    fn canvas_and_sidebar_match_upstream_theme_palettes() {
        // 事实源：packages/shared/src/themePalettes.ts、themeColors.ts 与 index.css
        // （标准深色 canvas 覆盖为 #000000；--surface-grain 为叠加的噪点纹理，不改底色）。
        let expected: &[(ThemeId, Appearance, &str, &str)] = &[
            (ThemeId::T3Code, Appearance::Dark, "#000000", "#000000"),
            (ThemeId::T3Code, Appearance::Light, "#fcfcfc", "#fafafa"),
            (ThemeId::T3Chat, Appearance::Dark, "#1f1a24", "#171018"),
            (ThemeId::T3Chat, Appearance::Light, "#fdf7fd", "#f2e1f4"),
            (ThemeId::Grove, Appearance::Dark, "#1b2821", "#21362b"),
            (ThemeId::Grove, Appearance::Light, "#f3f7f4", "#e2ede7"),
            (ThemeId::Ocean, Appearance::Dark, "#17212b", "#1e2d3b"),
            (ThemeId::Ocean, Appearance::Light, "#f5f7f8", "#e4ecf2"),
            (ThemeId::Ember, Appearance::Dark, "#291e1a", "#39281f"),
            (ThemeId::Ember, Appearance::Light, "#f9f7f5", "#f3eae5"),
            (ThemeId::Iris, Appearance::Dark, "#1d1929", "#272139"),
            (ThemeId::Iris, Appearance::Light, "#f8f7f9", "#edeaf4"),
        ];
        for &(id, appearance, canvas, sidebar) in expected {
            let mode = match appearance {
                Appearance::Dark => AppearanceMode::Dark,
                Appearance::Light => AppearanceMode::Light,
            };
            let t = Theme::from_prefs(id, mode, 100, appearance == Appearance::Dark);
            assert_eq!(t.palette.bg, color(canvas), "{id:?} {appearance:?} canvas");
            assert_eq!(
                t.sidebar.bg,
                color(sidebar),
                "{id:?} {appearance:?} sidebar"
            );
        }
    }

    #[test]
    fn contrast_scales_border_without_changing_canvas() {
        let low = Theme::from_prefs(ThemeId::T3Code, AppearanceMode::Dark, 50, true);
        let high = Theme::from_prefs(ThemeId::T3Code, AppearanceMode::Dark, 200, true);
        assert_eq!(low.palette.bg, high.palette.bg);
        assert_ne!(low.palette.border, high.palette.border);
        assert_ne!(low.sidebar.border, high.sidebar.border);
    }

    #[test]
    fn tok_theme_polarity_follows_canvas_luminance() {
        for id in ThemeId::ALL {
            for (mode, dark) in [(AppearanceMode::Light, false), (AppearanceMode::Dark, true)] {
                let theme = Theme::from_prefs(*id, mode, 100, dark);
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

/// 应用 Typography 的 `font_size_code` 与 `FontSlot::Code` 字体族，保留调用点字重。
/// 供 Markdown 代码块、内联代码与字体预览统一使用。
pub fn code_font_style(mut style: rune::TextStyle, size: u8) -> rune::TextStyle {
    style.size = size as f32;
    ui_font_slot(style, FontSlot::Code)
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
    // rune-kit Switch 的 unchecked 轨道读取 layer_04；t3code 对应 input token。
    k.c.layer_04 = p.input;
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
    k.c.border_strong = p.input;
    k.c.border_focus = p.accent;
    k.c.hover = p.hover;
    k.c.pressed = p.surface_raised;
    k.c.scrim = Color::BLACK.alpha(0.3);
    // t3code `Switch` 滑块：亮色 `bg-background`，暗色 unchecked `dark:data-unchecked:bg-muted-foreground`。
    // checked 用 `primary-foreground`（`p.action_fg`）。
    k.c.knob = if k.dark { p.muted } else { p.bg };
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
    k.c.border_hover = p.input;
    k.c.border_active = p.accent;
    k.c.border_disabled = p.border;
    k.c.text_strong = p.fg;
    k.c.text_weak = p.muted;
    k.c.text_invert_strong = p.bg;
    k.c.icon_weaker = p.icon_muted;
    k.c.std_border = p.input;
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
    // rune-kit 的 mono 槽位与 Markdown 代码块/inline code 均读取 k.ty.mono；
    // 让 Typography 的 Code 字体族设置真正作用于全局等宽文本。
    k.ty.mono = ui_font_slot(k.ty.mono, FontSlot::Code);
    // t3code `Switch`：`size="sm"` 为 30×18 + 14×14（环境行/模型行），
    // 默认（桌面 sm 断点）为 38×22 + 18×18；纯色轨道无渐变/阴影。
    let base_switch = k
        .metrics
        .switch
        .unwrap_or(rune_kit::SwitchMetrics::NS_SWITCH);
    k.metrics.switch = Some(rune_kit::BySize {
        mini: rune_kit::SwitchMetrics {
            track_width: 30.0,
            track_height: 18.0,
            knob_width: 14.0,
            knob_height: 14.0,
            inset: 2.0,
        },
        small: rune_kit::SwitchMetrics {
            track_width: 38.0,
            track_height: 22.0,
            knob_width: 18.0,
            knob_height: 18.0,
            inset: 2.0,
        },
        ..base_switch
    });
    k.metrics.switch_look = Some(rune_kit::SwitchLook::flat(&k));
    k
}

#[cfg(test)]
mod kit_tests {
    use super::*;

    #[test]
    fn kit_follows_t3code_palette_and_appearance() {
        let dark = Theme::from_prefs(ThemeId::T3Code, AppearanceMode::Dark, 100, true);
        let light = Theme::from_prefs(ThemeId::T3Code, AppearanceMode::Light, 100, false);
        let dark_kit = kit(&dark.palette);
        let light_kit = kit(&light.palette);
        assert!(dark_kit.dark);
        assert!(!light_kit.dark);
        assert_eq!(dark_kit.c.text_base, dark.palette.fg);
        assert_eq!(light_kit.c.text_base, light.palette.fg);
        assert_eq!(dark_kit.c.layer_01, dark.palette.card);
        assert_eq!(light_kit.c.hover, light.palette.hover);
        assert_eq!(dark_kit.c.text_muted, dark.palette.muted);
        assert_eq!(dark_kit.c.icon_muted, dark.palette.icon_muted);
        assert_eq!(dark_kit.c.border_strong, dark.palette.input);
        assert_eq!(dark_kit.c.border_muted, dark.palette.border);
        assert_eq!(dark_kit.c.bg_accent, dark.palette.accent);
        assert_eq!(dark_kit.radius.md, 8.0);
        assert_eq!(dark_kit.c.knob, dark.palette.muted);
        assert_eq!(light_kit.c.knob, light.palette.bg);
        assert_eq!(dark_kit.c.knob_on, dark.palette.action_fg);
        let metrics = dark_kit.metrics.switch.expect("switch metrics");
        assert_eq!(metrics.mini.track_width, 30.0);
        assert_eq!(metrics.mini.track_height, 18.0);
        assert_eq!(metrics.mini.knob_width, 14.0);
        assert_eq!(metrics.small.track_width, 38.0);
        assert_eq!(metrics.small.track_height, 22.0);
        assert_eq!(metrics.small.knob_width, 18.0);
        assert_eq!(
            dark_kit.metrics.switch_look,
            Some(rune_kit::SwitchLook::flat(&dark_kit))
        );
    }
}
