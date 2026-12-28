//! 主题系统：对齐 t3code v0.1.18 `AppearanceSettingsPanel` / `ThemeSettings` /
//! `TypographySettings` 的 Color scheme、Interface、Typography 设置与调色板。
//!
//! 默认主题 `T3 Code` 对应 `index.css` 的深色变量（canvas `#000000`、
//! sidebar `#000000`、foreground `#f5f5f5`、border `rgb(255 255 255 / 8%)`）；
//! 内置主题 `T3 Chat` / `Grove` / `Ocean` / `Ember` / `Iris` 的颜色由
//! `packages/shared/src/themePalettes.ts` 的 OKLCH 值预先转成 sRGB。

use rune::{Color, tok};
use rune_kit::{Kit, Radius, StateColors};

/// 解析硬编码 hex 颜色；t3code 调色板是静态常量，格式错误应在测试/启动时立刻暴露。
pub fn color(hex_value: &str) -> Color {
    rune::hex(hex_value).expect("hard-coded hex color")
}

/// t3code 内置主题 ID（`packages/shared/src/themePalettes.ts`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeId {
    /// `data-theme-id` 未设置时的默认 T3 Code 配色。
    #[default]
    T3Code,
    T3Chat,
    Grove,
    Ocean,
    Ember,
    Iris,
}

impl ThemeId {
    pub const ALL: &'static [ThemeId] = &[
        ThemeId::T3Code,
        ThemeId::T3Chat,
        ThemeId::Grove,
        ThemeId::Ocean,
        ThemeId::Ember,
        ThemeId::Iris,
    ];

    pub fn from_pref(value: &str) -> Self {
        match value {
            "t3-chat" => Self::T3Chat,
            "grove" => Self::Grove,
            "ocean" => Self::Ocean,
            "ember" => Self::Ember,
            "iris" => Self::Iris,
            _ => Self::T3Code,
        }
    }

    pub fn as_pref(self) -> &'static str {
        match self {
            Self::T3Code => "t3-code",
            Self::T3Chat => "t3-chat",
            Self::Grove => "grove",
            Self::Ocean => "ocean",
            Self::Ember => "ember",
            Self::Iris => "iris",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::T3Code => "T3 Code",
            Self::T3Chat => "T3 Chat",
            Self::Grove => "Grove",
            Self::Ocean => "Ocean",
            Self::Ember => "Ember",
            Self::Iris => "Iris",
        }
    }

    /// 主题预览圆点颜色（画布 / 侧边栏 / 强调色 / 主操作色）。
    pub fn preview_colors(self, appearance: Appearance) -> [Color; 4] {
        let c = resolved_colors(self, appearance);
        [c.canvas, c.sidebar, c.accent, c.action]
    }
}

/// t3code `AppearanceMode`：`System` / `Light` / `Dark`（默认跟随系统，headless 按深色）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppearanceMode {
    System,
    Light,
    #[default]
    Dark,
}

impl AppearanceMode {
    pub const ALL: &'static [AppearanceMode] = &[
        AppearanceMode::System,
        AppearanceMode::Light,
        AppearanceMode::Dark,
    ];

    pub fn from_pref(value: &str) -> Self {
        match value {
            "system" => Self::System,
            "light" => Self::Light,
            _ => Self::Dark,
        }
    }

    pub fn as_pref(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    /// 当前原生客户端没有系统外观变化订阅，System 按深色解析。
    pub fn resolve(self) -> Appearance {
        match self {
            Self::Light => Appearance::Light,
            Self::System | Self::Dark => Appearance::Dark,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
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

/// t3code `DEFAULT_APPEARANCE_CONTRAST` = 100，范围 50..=200，步进 5。
pub const DEFAULT_APPEARANCE_CONTRAST: u8 = 100;
pub const MIN_APPEARANCE_CONTRAST: u8 = 50;
pub const MAX_APPEARANCE_CONTRAST: u8 = 200;
/// t3code `DEFAULT_GLASS_OPACITY` = 80，范围 50..=100，步进 5。
pub const DEFAULT_GLASS_OPACITY: u8 = 80;
pub const MIN_GLASS_OPACITY: u8 = 50;
pub const MAX_GLASS_OPACITY: u8 = 100;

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
    match (theme, appearance) {
        (ThemeId::T3Code, Appearance::Dark) => t3_code_dark(),
        (ThemeId::T3Code, Appearance::Light) => t3_code_light(),
        (ThemeId::T3Chat, Appearance::Dark) => t3_chat_dark(),
        (ThemeId::T3Chat, Appearance::Light) => t3_chat_light(),
        (ThemeId::Grove, Appearance::Dark) => grove_dark(),
        (ThemeId::Grove, Appearance::Light) => grove_light(),
        (ThemeId::Ocean, Appearance::Dark) => ocean_dark(),
        (ThemeId::Ocean, Appearance::Light) => ocean_light(),
        (ThemeId::Ember, Appearance::Dark) => ember_dark(),
        (ThemeId::Ember, Appearance::Light) => ember_light(),
        (ThemeId::Iris, Appearance::Dark) => iris_dark(),
        (ThemeId::Iris, Appearance::Light) => iris_light(),
    }
}

/// `:root` + `@variant dark` (`index.css:1470-1491`) + 模态边框 `--border`。
/// `:root` + `@variant dark` (`index.css:1398-1442`) 与
/// `[data-app-sidebar]` `@variant dark` (`index.css:1470-1491`)：
/// 主画布和侧边栏都是纯黑 `#000`（注释明确 "The canvas is true black, matching the sidebar"），
/// 8% 白边框 `#141414`，卡片 `#111111`，侧边栏控件底色 `#0a0a0a`。
fn t3_code_dark() -> ThemeColors {
    let canvas = color("#000000");
    let sidebar = color("#000000");
    let border = color("#141414");
    ThemeColors {
        canvas,
        sidebar,
        surface: color("#111111"),
        surface_raised: color("#111111"),
        surface_overlay: color("#111111"),
        fg: color("#f5f5f5"),
        muted: color("#a3a3a3"),
        icon_muted: color("#8a8a8a"),
        border,
        input: color("#2e2e2e"),
        control_border: color("#2a2a2a"),
        switch_off: color("#2b2b2b"),
        accent: color("#346bf1"),
        accent_surface: color("#191a1d"),
        accent_fg: color("#f7f9ff"),
        action: color("#8b9cff"),
        action_fg: color("#000000"),
        hover: color("#141414"),
        selected: color("#111111"),
        success: color("#10b981"),
        destructive: color("#ef4444"),
        sidebar_border: border,
        sidebar_control_surface: color("#0a0a0a"),
        sidebar_fg: color("#f1f3f7"),
        sidebar_muted: color("#a3a3a3"),
    }
}

fn t3_code_light() -> ThemeColors {
    let canvas = color("#fcfcfc");
    let sidebar = color("#fafafa");
    let border = color("#e4e4e7");
    ThemeColors {
        canvas,
        sidebar,
        surface: color("#ffffff"),
        surface_raised: color("#f4f4f5"),
        surface_overlay: color("#ffffff"),
        fg: color("#18181b"),
        muted: color("#71717a"),
        icon_muted: color("#71717a"),
        border,
        input: color("#d4d4d8"),
        control_border: color("#d4d4d8"),
        switch_off: color("#d4d4d8"),
        accent: color("#4f46e5"),
        accent_surface: color("#f4f4f5"),
        accent_fg: color("#ffffff"),
        action: color("#4f46e5"),
        action_fg: color("#ffffff"),
        hover: color("#f4f4f5"),
        selected: color("#f4f4f5"),
        success: color("#10b981"),
        destructive: color("#dc2626"),
        sidebar_border: color("#e4e4e7"),
        sidebar_control_surface: color("#f4f4f5"),
        sidebar_fg: color("#18181b"),
        sidebar_muted: color("#71717a"),
    }
}

/// 由 `ThemeColors` 的公共字段构造内置主题，减少重复样板。
#[allow(clippy::too_many_arguments)]
fn tinted(
    canvas: &str,
    sidebar: &str,
    surface_raised: &str,
    surface_overlay: &str,
    fg: &str,
    muted: &str,
    icon_muted: &str,
    border: &str,
    input: &str,
    accent: &str,
    accent_surface: &str,
    accent_fg: &str,
    action: &str,
    sidebar_border: &str,
    sidebar_control: &str,
    dark: bool,
) -> ThemeColors {
    let canvas = color(canvas);
    let surface = canvas;
    let fg = color(fg);
    let muted = color(muted);
    let icon_muted = color(icon_muted);
    let sidebar_border = color(sidebar_border);
    let control = color(sidebar_control);
    ThemeColors {
        canvas,
        sidebar: color(sidebar),
        surface,
        surface_raised: color(surface_raised),
        surface_overlay: color(surface_overlay),
        fg,
        muted,
        icon_muted,
        border: color(border),
        input: color(input),
        control_border: color(input),
        switch_off: color(input),
        accent: color(accent),
        accent_surface: color(accent_surface),
        accent_fg: color(accent_fg),
        action: color(action),
        action_fg: if dark {
            color("#241523")
        } else {
            color("#fffaff")
        },
        hover: control,
        selected: control,
        success: color("#10b981"),
        destructive: color("#ef4444"),
        sidebar_border,
        sidebar_control_surface: control,
        sidebar_fg: fg,
        sidebar_muted: icon_muted,
    }
}

fn t3_chat_dark() -> ThemeColors {
    tinted(
        "#1f1a24", "#171018", "#29232d", "#100a0e", "#f9f8fb", "#e7d0dd", "#d4c7e1", "#27242c",
        "#302029", "#a3004c", "#463753", "#fbd0e8", "#a3004c", "#322028", "#261922", true,
    )
}

fn t3_chat_light() -> ThemeColors {
    tinted(
        "#fdf7fd", "#f2e1f4", "#faf3fb", "#ffffff", "#501854", "#ac1668", "#ac1668", "#eee1ed",
        "#e7c1dc", "#db2777", "#f3e6f5", "#fffaff", "#db2777", "#eceae9", "#f8f8f7", false,
    )
}

fn grove_dark() -> ThemeColors {
    tinted(
        "#1b2821", "#21362b", "#36413c", "#325c46", "#fffaff", "#9da5a2", "#919595", "#415f4f",
        "#4f725f", "#69d69a", "#325c46", "#241523", "#e3b34e", "#6f7a75", "#45554d", true,
    )
}

fn grove_light() -> ThemeColors {
    tinted(
        "#f3f7f4", "#e2ede7", "#ecefed", "#d5e6dd", "#241523", "#6e696f", "#746c73", "#cbd5d1",
        "#becbc5", "#1b7d50", "#d5e6dd", "#fffaff", "#8f6410", "#cbd3d0", "#d3dcd8", false,
    )
}

fn ocean_dark() -> ThemeColors {
    tinted(
        "#17212b", "#1e2d3b", "#333b45", "#324e66", "#fffaff", "#969ca6", "#8d8f97", "#405567",
        "#4f677b", "#70b9ee", "#324e66", "#241523", "#5bd0d6", "#6d757f", "#424e5a", true,
    )
}

fn ocean_light() -> ThemeColors {
    tinted(
        "#f5f7f8", "#e4ecf2", "#edeff1", "#d8e4ee", "#241523", "#6f6873", "#746c75", "#cdd4dc",
        "#c0c9d4", "#2672af", "#d8e4ee", "#fffaff", "#0a6f75", "#cdd2d9", "#d5dbe2", false,
    )
}

fn ember_dark() -> ThemeColors {
    tinted(
        "#291e1a", "#39281f", "#433835", "#644330", "#fffaff", "#a59996", "#968e8f", "#664c3f",
        "#7a5d4d", "#f09a64", "#644330", "#241523", "#f78a7a", "#7e716e", "#584943", true,
    )
}

fn ember_light() -> ThemeColors {
    tinted(
        "#f9f7f5", "#f3eae5", "#f1efee", "#eee0d9", "#241523", "#74686f", "#766c74", "#ddd2ce",
        "#d4c6c1", "#ae552a", "#eee0d9", "#fffaff", "#b23535", "#dad0ce", "#e2d9d6", false,
    )
}

fn iris_dark() -> ThemeColors {
    tinted(
        "#1d1929", "#272139", "#383443", "#433765", "#fffaff", "#9690a1", "#8e8a95", "#4d4366",
        "#5d527b", "#9d7df2", "#433765", "#241523", "#f099d8", "#736d7e", "#494459", true,
    )
}

fn iris_light() -> ThemeColors {
    tinted(
        "#f8f7f9", "#edeaf4", "#f0eff2", "#e5e0f0", "#241523", "#726874", "#766c76", "#d6d1de",
        "#ccc5d6", "#7253b9", "#e5e0f0", "#fffaff", "#a82c87", "#d5d0db", "#ddd9e3", false,
    )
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
