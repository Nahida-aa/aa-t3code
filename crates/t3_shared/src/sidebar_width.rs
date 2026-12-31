//! 侧边栏宽度约束与折叠判断（t3code `threadSidebarWidth.ts`）。
//!
//! 纯计算，供所有客户端 UI 共享；不依赖 Rune 或平台窗口 API。

/// 默认宽度 16rem。
pub const DEFAULT_SIDEBAR_WIDTH: f32 = 16.0 * 16.0;
const SIDEBAR_MIN_WIDTH_REM: f32 = 13.0;
const SIDEBAR_MIN_W: f32 = SIDEBAR_MIN_WIDTH_REM * 16.0;
const MAIN_CONTENT_MIN_W: f32 = 40.0 * 16.0;
/// `SidebarBrandWidthProbe` 实测的品牌区宽度（`index.css` + `SidebarChrome.tsx`）：
/// `workspace-titlebar-content-left`(50) + T3Wordmark(≈17) + gap(4) + "Code"(≈32)
/// + Electron 双按钮占位(2×28) + 探针 pr-3(12) ≈ 171pt。
const SIDEBAR_BRAND_W: f32 = 171.0;
/// t3code `SIDEBAR_COLLAPSE_DRAG_RATIO` = 0.75：拖到低于最小宽度的 25% 时折叠。
const SIDEBAR_COLLAPSE_DRAG_RATIO: f32 = 0.75;

/// t3code `resolveThreadSidebarMinimumWidth`：
/// `max(13rem, 13 * fontSizeInterface, ceil(brandWidth))`。
/// `brandWidth` 在上游由 DOM 探针实测，这里固化为 `SIDEBAR_BRAND_W`；
/// 因而最小宽度（及窄窗口下由 min 托底的最大宽度）可能比 t3code 窄，
/// 属于有意不对齐，见 `docs/t3code/sidebar/todo.md`。
pub fn resolve_sidebar_minimum_width(interface_font_size: u8) -> f32 {
    SIDEBAR_MIN_W
        .max(SIDEBAR_MIN_WIDTH_REM * f32::from(interface_font_size))
        .max(SIDEBAR_BRAND_W.ceil())
}

/// t3code `clampThreadSidebarWidth` + `resolveThreadSidebarMaximumWidth`。
pub fn clamp_sidebar_width(width: f32, viewport_w: f32, interface_font_size: u8) -> f32 {
    let min = resolve_sidebar_minimum_width(interface_font_size);
    let max = (viewport_w - MAIN_CONTENT_MIN_W).max(min);
    width.clamp(min, max)
}

/// 拖过最小宽度的 25% 时折叠侧边栏。
pub fn should_collapse_on_drag(raw_width: f32, interface_font_size: u8) -> bool {
    raw_width
        < resolve_sidebar_minimum_width(interface_font_size) * (1.0 - SIDEBAR_COLLAPSE_DRAG_RATIO)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_width_respects_t3code_bounds() {
        let font = 16;
        assert_eq!(resolve_sidebar_minimum_width(font), 208.0);
        assert_eq!(DEFAULT_SIDEBAR_WIDTH, 256.0);
        assert_eq!(resolve_sidebar_minimum_width(20), 260.0);
        assert_eq!(clamp_sidebar_width(100.0, 1200.0, font), SIDEBAR_MIN_W);
        assert_eq!(clamp_sidebar_width(100.0, 1200.0, 20), 260.0);
        assert_eq!(clamp_sidebar_width(320.0, 1200.0, font), 320.0);
        // 1200 - 640 = 560 是最大宽度，保证主内容区至少 40rem。
        assert_eq!(clamp_sidebar_width(900.0, 1200.0, font), 560.0);
        assert_eq!(clamp_sidebar_width(900.0, 1000.0, font), 360.0);
        assert!(should_collapse_on_drag(50.0, font));
        assert!(!should_collapse_on_drag(52.0, font));
    }
}
