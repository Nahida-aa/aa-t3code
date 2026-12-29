//! 视图共享 chrome：窗口按钮、侧边栏图标按钮与项目图标，以及标题栏/右面板。

pub(crate) mod panel_resize;
pub(crate) mod right_panel;
pub(crate) mod titlebar;

use crate::project_tile::project_tile_named;
use crate::theme;
use aa_ui_rune::window_buttons;
use rune::{El, Tx};

use crate::app::{AppState, ProjectRow};

/// 侧边栏底部的图标按钮（与 t3code SidebarUtilityItem 同构）；
/// 基础交互复用 `aa_ui_rune::icon_button_with_palette`，只传入 t3code 侧边栏色板。
pub(crate) fn sidebar_icon_button(
    key: &'static str,
    glyph: &'static rune::Icon,
    label: &'static str,
    help: &'static str,
    st: theme::SidebarStyle,
    handler: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let palette = aa_ui_rune::IconButtonPalette {
        ink: st.muted,
        ink_disabled: st.muted.alpha(0.4),
        hover: st.hover,
        press: st.active,
    };
    aa_ui_rune::icon_button_with_palette(
        &aa_ui_rune::DEFAULT_ICON_BUTTON_STYLE,
        &palette,
        key,
        glyph,
        label,
        help,
        true,
        handler,
    )
}

/// 窗口按钮统一入口：sidebar header、titlebar、右面板 header 共用同一套配色与布局。
pub(crate) fn caption_buttons(s: &AppState, theme: &theme::Theme, side: bool) -> Vec<El> {
    let st = theme.sidebar;
    window_buttons::caption_buttons::<AppState>(
        s.window_control_layout,
        side,
        theme.palette.muted,
        st.hover,
        st.active,
    )
}

/// 按项目 id 查项目行，取不到时用线程携带的项目名兜底，保证图标与项目列表一致。
pub(crate) fn project_tile_for(
    s: &AppState,
    project_id: &str,
    fallback_name: &str,
    size: f32,
) -> El {
    let name = s
        .projects
        .iter()
        .find(|p| p.id == project_id)
        .map(|p| p.title.as_str())
        .unwrap_or(fallback_name);
    project_tile_named(name, size)
}

pub(crate) fn project_tile(project: &ProjectRow, size: f32) -> El {
    project_tile_named(&project.title, size)
}
