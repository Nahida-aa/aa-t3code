//! 视图共享 chrome：窗口按钮、侧边栏图标按钮与项目图标，以及标题栏/右面板。

pub(crate) mod panel_resize;
pub(crate) mod right_panel;
pub(crate) mod titlebar;

use crate::shared::project_monogram::project_tile_named;
use crate::theme;
use aa_ui_rune::{icons, window_buttons};
use rune::{El, Tx, el, row};

use crate::app::{AppState, ProjectRow, TITLEBAR_H, persist_ui};

/// 面板切换与侧边栏 utility 图标按钮的唯一构造器描述，统一用 `rune_kit::IconButton` 绘制：
/// `ControlSize::Large` 为 28×28、16pt glyph，圆角对齐侧边栏 6pt，配色走侧边栏色板。
pub(crate) struct SidebarIconButton {
    pub(crate) key: &'static str,
    pub(crate) glyph: &'static rune::Icon,
    pub(crate) label: &'static str,
    pub(crate) help: &'static str,
    pub(crate) size_px: Option<f32>,
}

impl SidebarIconButton {
    /// 覆盖默认按钮边长（上游 header 为 `size-7` = 28pt，footer 为 `size-8` = 32pt）。
    pub(crate) fn size(mut self, px: f32) -> Self {
        self.size_px = Some(px);
        self
    }

    pub(crate) fn build(
        self,
        st: theme::SidebarStyle,
        palette: &theme::Palette,
        active: bool,
        handler: impl Fn(&mut AppState, &mut Tx) + 'static,
    ) -> El {
        let mut k = theme::kit(palette);
        // 对齐 t3code 侧边栏按钮的 6pt 圆角；Large 档本身是 28×28 / 16pt glyph。
        k.radius.md = 6.0;
        let mut skin = rune_kit::ButtonSkin::for_variant(&k, rune_kit::ButtonVariant::Ghost);
        skin.fill = rune::Color::TRANSPARENT;
        skin.hover = st.hover;
        // 上游 `index.css:1730`：Toggle 的 `data-pressed` 与 hover 共用 `--toolbar-control-hover`。
        skin.pressed = st.hover;
        skin.ink = st.muted;
        skin.icon = st.muted;
        skin.disabled_opacity = 0.4;
        let mut button = rune_kit::IconButton::new(self.glyph)
            .variant(rune_kit::IconButtonVariant::Ghost)
            .control_size(rune_kit::ControlSize::Large)
            .label(self.label)
            .help(self.help)
            .skin(skin)
            .pressed(active)
            .on_press(handler);
        if let Some(px) = self.size_px {
            button = button.size_px(px, px);
        }
        button.build(&k).key(self.key)
    }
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

/// 侧边栏开关 + 左侧窗口按钮这一排的纯宽度计算（不含额外右侧间距）。
fn sidebar_control_width_for(layout: window_buttons::WindowButtonLayout) -> f32 {
    let left_count = layout.left.iter().filter(|button| button.is_some()).count();
    if left_count == 0 {
        // pl(8) + 28pt 触发按钮
        8.0 + 28.0
    } else {
        let controls = left_count as f32 * 24.0 + (left_count as f32 - 1.0) * 6.0;
        // pl(8) + 左侧窗口按钮 + 6 + 2pt spacer + 6 + 28pt 触发按钮
        8.0 + controls + 6.0 + 2.0 + 6.0 + 28.0
    }
}

/// 侧边栏开关 + 左侧窗口按钮固定在窗口 root 顶层的宽度（不含额外右侧间距）。
pub(crate) fn sidebar_control_width(s: &AppState) -> f32 {
    sidebar_control_width_for(s.window_control_layout)
}

/// 对齐 t3code `AppSidebarLayout.tsx` 的 `[data-sidebar-control]` overlay：
/// 固定在窗口左上角、位于侧边栏树之外，窗口左侧按钮与 SidebarTrigger 始终挂载，
/// 折叠/展开只切换图标与行为，不移动或卸载窗口按钮。
pub(crate) fn sidebar_control_overlay(s: &AppState, theme: &theme::Theme) -> El {
    let st = theme.sidebar;
    let mut bar = row()
        .key("sidebar-control")
        .pin(Some(0.0), Some(0.0), None, None)
        .w(sidebar_control_width(s))
        .h(TITLEBAR_H)
        .pl(8.0)
        .gap(6.0)
        .items_center();
    let left_controls = caption_buttons(s, theme, false);
    if !left_controls.is_empty() {
        bar = bar.children(left_controls).child(el().w(2.0));
    }
    let open = s.sidebar_open;
    bar.child(
        SidebarIconButton {
            key: "sidebar-toggle",
            glyph: if open {
                &icons::THREADS_SIDEBAR_LEFT_OPEN
            } else {
                &icons::THREADS_SIDEBAR_LEFT_CLOSED
            },
            label: if open {
                "折叠侧边栏"
            } else {
                "展开侧边栏"
            },
            help: if open {
                "折叠侧边栏"
            } else {
                "展开侧边栏"
            },
            size_px: None,
        }
        .build(st, &theme.palette, false, |s, _| {
            s.sidebar_open = !s.sidebar_open;
            persist_ui(s);
        }),
    )
}

/// 按项目 id 查项目行，取不到时用线程携带的项目名兜底，保证图标与项目列表一致。
pub(crate) fn project_tile_for(
    s: &AppState,
    project_id: &str,
    fallback_name: &str,
    size: f32,
) -> El {
    project_tile_for_dimmed(s, project_id, fallback_name, size, false)
}

pub(crate) fn project_tile_for_dimmed(
    s: &AppState,
    project_id: &str,
    fallback_name: &str,
    size: f32,
    dimmed: bool,
) -> El {
    let name = s
        .projects
        .iter()
        .find(|p| p.id == project_id)
        .map(|p| p.title.as_str())
        .unwrap_or(fallback_name);
    crate::shared::project_monogram::project_tile_named_dimmed(name, size, dimmed)
}

pub(crate) fn project_tile(project: &ProjectRow, size: f32) -> El {
    project_tile_named(&project.title, size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_control_width_accounts_for_left_controls() {
        let no_left = window_buttons::WindowButtonLayout::linux_default();
        assert_eq!(sidebar_control_width_for(no_left), 36.0);

        let one_left =
            window_buttons::WindowButtonLayout::parse("close:minimize,maximize").unwrap();
        assert_eq!(
            sidebar_control_width_for(one_left),
            8.0 + 24.0 + 6.0 + 2.0 + 6.0 + 28.0
        );

        let three_left =
            window_buttons::WindowButtonLayout::parse("close,minimize,maximize:").unwrap();
        // pl(8) + 3*24 + 2*6 + 6 + 2 + 6 + 28
        assert_eq!(sidebar_control_width_for(three_left), 134.0);
    }
}
