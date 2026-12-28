//! 主题偏好与调色板数据（t3code `themePalettes.ts` / `AppearanceSettingsPanel`）。
//!
//! 纯数据与偏好解析，不依赖 Rune；Rune 端把 hex 字符串转成 `rune::Color`。

/// t3code 内置主题 ID。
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

    pub fn palette(self, appearance: Appearance) -> ThemePalette {
        match (self, appearance) {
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

/// t3code `DEFAULT_APPEARANCE_CONTRAST` = 100，范围 50..=200，步进 5。
pub const DEFAULT_APPEARANCE_CONTRAST: u8 = 100;
pub const MIN_APPEARANCE_CONTRAST: u8 = 50;
pub const MAX_APPEARANCE_CONTRAST: u8 = 200;
/// t3code `DEFAULT_GLASS_OPACITY` = 80，范围 50..=100，步进 5。
pub const DEFAULT_GLASS_OPACITY: u8 = 80;
pub const MIN_GLASS_OPACITY: u8 = 50;
pub const MAX_GLASS_OPACITY: u8 = 100;

/// 一组主题色（hex 字符串，对应 t3code `--app-theme-*` 与语义 token）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemePalette {
    pub canvas: &'static str,
    pub sidebar: &'static str,
    pub surface: &'static str,
    pub surface_raised: &'static str,
    pub surface_overlay: &'static str,
    pub fg: &'static str,
    pub muted: &'static str,
    pub icon_muted: &'static str,
    pub border: &'static str,
    pub input: &'static str,
    pub control_border: &'static str,
    pub switch_off: &'static str,
    pub accent: &'static str,
    pub accent_surface: &'static str,
    pub accent_fg: &'static str,
    pub action: &'static str,
    pub action_fg: &'static str,
    pub hover: &'static str,
    pub selected: &'static str,
    pub success: &'static str,
    pub destructive: &'static str,
    pub sidebar_border: &'static str,
    pub sidebar_control_surface: &'static str,
    pub sidebar_fg: &'static str,
    pub sidebar_muted: &'static str,
}

/// `:root` + `@variant dark` (`index.css:1470-1491`) + 模态边框 `--border`。
/// `:root` + `@variant dark` (`index.css:1398-1442`) 与
/// `[data-app-sidebar]` `@variant dark` (`index.css:1470-1491`)：
/// 主画布和侧边栏都是纯黑 `#000`（注释明确 "The canvas is true black, matching the sidebar"），
/// 8% 白边框 `#141414`，卡片 `#111111`，侧边栏控件底色 `#0a0a0a`。
fn t3_code_dark() -> ThemePalette {
    ThemePalette {
        canvas: "#000000",
        sidebar: "#000000",
        surface: "#111111",
        surface_raised: "#111111",
        surface_overlay: "#111111",
        fg: "#f5f5f5",
        muted: "#a3a3a3",
        icon_muted: "#8a8a8a",
        border: "#141414",
        input: "#2e2e2e",
        control_border: "#2a2a2a",
        switch_off: "#2b2b2b",
        accent: "#346bf1",
        accent_surface: "#191a1d",
        accent_fg: "#f7f9ff",
        action: "#8b9cff",
        action_fg: "#000000",
        hover: "#141414",
        selected: "#111111",
        success: "#10b981",
        destructive: "#ef4444",
        sidebar_border: "#141414",
        sidebar_control_surface: "#0a0a0a",
        sidebar_fg: "#f1f3f7",
        sidebar_muted: "#a3a3a3",
    }
}

fn t3_code_light() -> ThemePalette {
    ThemePalette {
        canvas: "#fcfcfc",
        sidebar: "#fafafa",
        surface: "#ffffff",
        surface_raised: "#f4f4f5",
        surface_overlay: "#ffffff",
        fg: "#18181b",
        muted: "#71717a",
        icon_muted: "#71717a",
        border: "#e4e4e7",
        input: "#d4d4d8",
        control_border: "#d4d4d8",
        switch_off: "#d4d4d8",
        accent: "#4f46e5",
        accent_surface: "#f4f4f5",
        accent_fg: "#ffffff",
        action: "#4f46e5",
        action_fg: "#ffffff",
        hover: "#f4f4f5",
        selected: "#f4f4f5",
        success: "#10b981",
        destructive: "#dc2626",
        sidebar_border: "#e4e4e7",
        sidebar_control_surface: "#f4f4f5",
        sidebar_fg: "#18181b",
        sidebar_muted: "#71717a",
    }
}

/// 由公共字段构造内置主题，减少重复样板。
#[allow(clippy::too_many_arguments)]
fn tinted(
    canvas: &'static str,
    sidebar: &'static str,
    surface_raised: &'static str,
    surface_overlay: &'static str,
    fg: &'static str,
    muted: &'static str,
    icon_muted: &'static str,
    border: &'static str,
    input: &'static str,
    accent: &'static str,
    accent_surface: &'static str,
    accent_fg: &'static str,
    action: &'static str,
    sidebar_border: &'static str,
    sidebar_control: &'static str,
    dark: bool,
) -> ThemePalette {
    ThemePalette {
        canvas,
        sidebar,
        surface: canvas,
        surface_raised,
        surface_overlay,
        fg,
        muted,
        icon_muted,
        border,
        input,
        control_border: input,
        switch_off: input,
        accent,
        accent_surface,
        accent_fg,
        action,
        action_fg: if dark { "#241523" } else { "#fffaff" },
        hover: sidebar_control,
        selected: sidebar_control,
        success: "#10b981",
        destructive: "#ef4444",
        sidebar_border,
        sidebar_control_surface: sidebar_control,
        sidebar_fg: fg,
        sidebar_muted: icon_muted,
    }
}

fn t3_chat_dark() -> ThemePalette {
    tinted(
        "#1f1a24", "#171018", "#29232d", "#100a0e", "#f9f8fb", "#e7d0dd", "#d4c7e1", "#27242c",
        "#302029", "#a3004c", "#463753", "#fbd0e8", "#a3004c", "#322028", "#261922", true,
    )
}

fn t3_chat_light() -> ThemePalette {
    tinted(
        "#fdf7fd", "#f2e1f4", "#faf3fb", "#ffffff", "#501854", "#ac1668", "#ac1668", "#eee1ed",
        "#e7c1dc", "#db2777", "#f3e6f5", "#fffaff", "#db2777", "#eceae9", "#f8f8f7", false,
    )
}

fn grove_dark() -> ThemePalette {
    tinted(
        "#1b2821", "#21362b", "#36413c", "#325c46", "#fffaff", "#9da5a2", "#919595", "#415f4f",
        "#4f725f", "#69d69a", "#325c46", "#241523", "#e3b34e", "#6f7a75", "#45554d", true,
    )
}

fn grove_light() -> ThemePalette {
    tinted(
        "#f3f7f4", "#e2ede7", "#ecefed", "#d5e6dd", "#241523", "#6e696f", "#746c73", "#cbd5d1",
        "#becbc5", "#1b7d50", "#d5e6dd", "#fffaff", "#8f6410", "#cbd3d0", "#d3dcd8", false,
    )
}

fn ocean_dark() -> ThemePalette {
    tinted(
        "#17212b", "#1e2d3b", "#333b45", "#324e66", "#fffaff", "#969ca6", "#8d8f97", "#405567",
        "#4f677b", "#70b9ee", "#324e66", "#241523", "#5bd0d6", "#6d757f", "#424e5a", true,
    )
}

fn ocean_light() -> ThemePalette {
    tinted(
        "#f5f7f8", "#e4ecf2", "#edeff1", "#d8e4ee", "#241523", "#6f6873", "#746c75", "#cdd4dc",
        "#c0c9d4", "#2672af", "#d8e4ee", "#fffaff", "#0a6f75", "#cdd2d9", "#d5dbe2", false,
    )
}

fn ember_dark() -> ThemePalette {
    tinted(
        "#291e1a", "#39281f", "#433835", "#644330", "#fffaff", "#a59996", "#968e8f", "#664c3f",
        "#7a5d4d", "#f09a64", "#644330", "#241523", "#f78a7a", "#7e716e", "#584943", true,
    )
}

fn ember_light() -> ThemePalette {
    tinted(
        "#f9f7f5", "#f3eae5", "#f1efee", "#eee0d9", "#241523", "#74686f", "#766c74", "#ddd2ce",
        "#d4c6c1", "#ae552a", "#eee0d9", "#fffaff", "#b23535", "#dad0ce", "#e2d9d6", false,
    )
}

fn iris_dark() -> ThemePalette {
    tinted(
        "#1d1929", "#272139", "#383443", "#433765", "#fffaff", "#9690a1", "#8e8a95", "#4d4366",
        "#5d527b", "#9d7df2", "#433765", "#241523", "#f099d8", "#736d7e", "#494459", true,
    )
}

fn iris_light() -> ThemePalette {
    tinted(
        "#f8f7f9", "#edeaf4", "#f0eff2", "#e5e0f0", "#241523", "#726874", "#766c76", "#d6d1de",
        "#ccc5d6", "#7253b9", "#e5e0f0", "#fffaff", "#a82c87", "#d5d0db", "#ddd9e3", false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_themes_round_trip_prefs() {
        for id in ThemeId::ALL {
            assert_eq!(ThemeId::from_pref(id.as_pref()), *id);
            assert_ne!(
                id.palette(Appearance::Dark).canvas,
                id.palette(Appearance::Light).canvas
            );
        }
        for mode in AppearanceMode::ALL {
            assert_eq!(AppearanceMode::from_pref(mode.as_pref()), *mode);
        }
    }

    #[test]
    fn default_palette_matches_t3_code_dark_tokens() {
        let p = ThemeId::T3Code.palette(Appearance::Dark);
        assert_eq!(p.canvas, "#000000");
        assert_eq!(p.sidebar, "#000000");
        assert_eq!(p.fg, "#f5f5f5");
        assert_eq!(p.border, "#141414");
        assert_eq!(p.success, "#10b981");
    }
}
