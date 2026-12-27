//! 自绘窗口按钮：对齐 aacode `aa_ui_iced::shell::title_bar` 的 `caption_button`。
//!
//! Rune `own_frame` 自带的 Linux 圆形按钮默认带 `ROUND_ALPHA = 0.1` 静止底色，
//! 而 aacode 的窗口按钮默认无背景，仅在 hover / press 时显示 20×20 圆形色块。
//! 这里关闭 Rune 自带的 caption controls，按系统 `button-layout` 自行绘制。

use rune::{Color, El, Tx, icon, row};

use crate::icons;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowControl {
    Minimize,
    Maximize,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowButtonLayout {
    pub left: [Option<WindowControl>; 3],
    pub right: [Option<WindowControl>; 3],
}

impl WindowButtonLayout {
    /// Zed / aacode 的 Linux 兜底布局：全部在右，顺序 Minimize、Maximize、Close。
    pub fn linux_default() -> Self {
        Self {
            left: [None; 3],
            right: [
                Some(WindowControl::Minimize),
                Some(WindowControl::Maximize),
                Some(WindowControl::Close),
            ],
        }
    }

    /// GNOME 语法：`"close,minimize:maximize"`，冒号左为左侧，右为右侧。
    pub fn parse(layout_string: &str) -> Option<Self> {
        fn parse_side(side: &str, seen: &mut [bool; 3]) -> [Option<WindowControl>; 3] {
            let mut result = [None; 3];
            let mut slot = 0;
            for name in side.split(',') {
                let button = match name.trim() {
                    "minimize" => WindowControl::Minimize,
                    "maximize" => WindowControl::Maximize,
                    "close" => WindowControl::Close,
                    _ => continue,
                };
                if seen[button as usize] {
                    continue;
                }
                if let Some(cell) = result.get_mut(slot) {
                    *cell = Some(button);
                    seen[button as usize] = true;
                    slot += 1;
                }
            }
            result
        }
        let (left, right) = layout_string.split_once(':').unwrap_or(("", layout_string));
        let mut seen = [false; 3];
        let layout = Self {
            left: parse_side(left, &mut seen),
            right: parse_side(right, &mut seen),
        };
        (layout
            .left
            .iter()
            .chain(layout.right.iter())
            .any(Option::is_some))
        .then_some(layout)
    }

    /// 与 aacode `WindowButtonLayout::read_from_system` 同顺序：KWin → GNOME → 默认。
    pub fn read_from_system() -> Self {
        if let Some(layout) = Self::read_kwin_layout() {
            return layout;
        }
        if let Some(layout) = Self::read_gnome_layout() {
            return layout;
        }
        Self::linux_default()
    }

    fn read_kwin_layout() -> Option<Self> {
        let home = std::env::var("HOME").ok()?;
        let content = std::fs::read_to_string(format!("{home}/.config/kwinrc")).ok()?;
        let mut section = String::new();
        let mut left = None;
        let mut right = None;
        for line in content.lines() {
            let line = line.trim();
            if line.starts_with('[') && line.ends_with(']') {
                section = line[1..line.len() - 1].to_owned();
            } else if section == "org.kde.kdecoration2" {
                if let Some(value) = line.strip_prefix("ButtonsOnLeft=") {
                    left = Some(parse_kde_buttons(value));
                }
                if let Some(value) = line.strip_prefix("ButtonsOnRight=") {
                    right = Some(parse_kde_buttons(value));
                }
            }
        }
        Some(Self {
            left: left?,
            right: right?,
        })
    }

    fn read_gnome_layout() -> Option<Self> {
        let output = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.wm.preferences", "button-layout"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let layout = String::from_utf8(output.stdout).ok()?;
        Self::parse(layout.trim().trim_matches('\'').trim_matches('"'))
    }
}

fn parse_kde_buttons(value: &str) -> [Option<WindowControl>; 3] {
    let mut result = [None; 3];
    let mut slot = 0;
    for letter in value.trim().trim_matches('"').chars() {
        let button = match letter {
            'I' => WindowControl::Minimize,
            'A' => WindowControl::Maximize,
            'X' => WindowControl::Close,
            _ => continue,
        };
        if let Some(cell) = result.get_mut(slot) {
            *cell = Some(button);
            slot += 1;
        }
    }
    result
}

impl WindowControl {
    fn icon(self) -> &'static rune::Icon {
        match self {
            Self::Minimize => &icons::WINDOW_MINIMIZE,
            Self::Maximize => &icons::WINDOW_MAXIMIZE,
            Self::Close => &icons::WINDOW_CLOSE,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Minimize => "最小化窗口",
            Self::Maximize => "最大化窗口",
            Self::Close => "关闭窗口",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Minimize => "window-control-minimize",
            Self::Maximize => "window-control-maximize",
            Self::Close => "window-control-close",
        }
    }

    fn apply(self, tx: &mut Tx) {
        match self {
            Self::Minimize => tx.minimize(),
            Self::Maximize => tx.toggle_maximized(),
            Self::Close => tx.request_user_close(),
        }
    }
}

/// aacode `caption_button`：圆形 hover 块，默认透明无背景；
/// 图标按 22pt 渲染（16×16 viewBox 内 7 单位笔画 → 约 10pt，与之前 Rune 原生符号同观感）。
fn caption_button(control: WindowControl, ink: Color, hover: Color, active: Color) -> El {
    row()
        .key(control.key())
        .size(24.0, 24.0)
        .radius(12.0)
        .center()
        .hover(hover)
        .press(active)
        .role("button")
        .label(control.label())
        .help(control.label())
        .on_press(move |_: &mut crate::AppState, tx: &mut Tx| control.apply(tx))
        .child(icon(control.icon(), 22.0).color(ink))
}

/// 返回某一侧（左/右）的窗口按钮元素，按系统布局顺序排列。
pub fn caption_buttons(
    layout: WindowButtonLayout,
    side: bool,
    ink: Color,
    hover: Color,
    active: Color,
) -> Vec<El> {
    let items = if side { layout.right } else { layout.left };
    items
        .into_iter()
        .flatten()
        .map(|control| caption_button(control, ink, hover, active))
        .collect()
}

/// 一侧按钮占据的宽度（24px 按钮 + 3px 间距 + 8px 两侧内边距）。
pub fn side_width(layout: WindowButtonLayout, side: bool) -> f32 {
    let count = (if side { layout.right } else { layout.left })
        .iter()
        .filter(|b| b.is_some())
        .count();
    if count == 0 {
        0.0
    } else {
        8.0 + count as f32 * 24.0 + (count - 1) as f32 * 3.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gnome_and_kde_layouts() {
        assert_eq!(
            WindowButtonLayout::parse("close:minimize,maximize"),
            Some(WindowButtonLayout {
                left: [Some(WindowControl::Close), None, None],
                right: [
                    Some(WindowControl::Minimize),
                    Some(WindowControl::Maximize),
                    None
                ],
            })
        );
        assert_eq!(
            WindowButtonLayout::parse("appmenu:close"),
            Some(WindowButtonLayout {
                left: [None; 3],
                right: [Some(WindowControl::Close), None, None],
            })
        );
        assert_eq!(
            parse_kde_buttons("IHAX"),
            [
                Some(WindowControl::Minimize),
                Some(WindowControl::Maximize),
                Some(WindowControl::Close),
            ]
        );
    }
}
