//! 客户端图标集：直接从上游 SVG 导入，不手写近似路径。
//!
//! - lucide-react v0.564.0（t3code `apps/web` 同款）：`assets/icons/*.svg` 由
//!   `node_modules/.pnpm/lucide-react@0.564.0.../dist/esm/icons/*.js` 的 `__iconNode` 导出。
//! - aacode `aa-stack/assets/icons`：左右侧栏双态与窗口按钮 SVG，颜色替换为 `currentColor`。

use rune::Icon;

macro_rules! lucide_icon {
    ($name:ident, $file:literal) => {
        pub static $name: Icon = Icon {
            name: concat!("lucide-", $file),
            view: 24.0,
            body: include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/icons/",
                $file,
                ".svg"
            )),
        };
    };
}

macro_rules! aacode_icon {
    ($name:ident, $file:literal) => {
        pub static $name: Icon = Icon {
            name: concat!("aa-", $file),
            view: 16.0,
            body: include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/icons/",
                $file,
                ".svg"
            )),
        };
    };
}

aacode_icon!(SIDEBAR_LEFT_OPEN, "threads_sidebar_left_open");
aacode_icon!(SIDEBAR_LEFT_CLOSED, "threads_sidebar_left_closed");
aacode_icon!(SIDEBAR_RIGHT_OPEN, "threads_sidebar_right_open");
aacode_icon!(SIDEBAR_RIGHT_CLOSED, "threads_sidebar_right_closed");
aacode_icon!(WINDOW_MINIMIZE, "generic_minimize");
aacode_icon!(WINDOW_MAXIMIZE, "generic_maximize");
aacode_icon!(WINDOW_CLOSE, "generic_close");

lucide_icon!(SETTINGS, "settings");
lucide_icon!(SETTINGS_2, "settings-2");
lucide_icon!(PALETTE, "palette");
lucide_icon!(SERVER, "server");
lucide_icon!(SHIELD_CHECK, "shield-check");
lucide_icon!(WRENCH, "wrench");
lucide_icon!(INFO, "info");
lucide_icon!(SEARCH, "search");
lucide_icon!(X, "x");
lucide_icon!(LIST_FILTER, "list-filter");
lucide_icon!(SQUARE_PEN, "square-pen");
lucide_icon!(FLASK_CONICAL, "flask-conical");
lucide_icon!(LOG_IN, "log-in");
lucide_icon!(CHECK, "check");
lucide_icon!(FOLDER, "folder");
lucide_icon!(FOLDER_PLUS, "folder-plus");
lucide_icon!(PLUS, "plus");
lucide_icon!(MINUS, "minus");
lucide_icon!(MAXIMIZE, "maximize");
lucide_icon!(PIN, "pin");
lucide_icon!(PIN_OFF, "pin-off");
lucide_icon!(APP_WINDOW, "app-window");
lucide_icon!(LAPTOP, "laptop");
lucide_icon!(MONITOR, "monitor");
lucide_icon!(CLOUD, "cloud");
lucide_icon!(CHEVRON_DOWN, "chevron-down");
lucide_icon!(CHEVRON_RIGHT, "chevron-right");
lucide_icon!(ELLIPSIS, "ellipsis");
lucide_icon!(CIRCLE_HELP, "circle-help");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_toggle_icons_reflect_open_and_closed_state() {
        assert_eq!(SIDEBAR_LEFT_OPEN.name, "aa-threads_sidebar_left_open");
        assert_eq!(SIDEBAR_LEFT_CLOSED.name, "aa-threads_sidebar_left_closed");
        assert_eq!(SIDEBAR_LEFT_OPEN.view, 16.0);
        assert_eq!(SIDEBAR_LEFT_CLOSED.view, 16.0);
        assert_ne!(SIDEBAR_LEFT_OPEN.body, SIDEBAR_LEFT_CLOSED.body);
        assert!(SIDEBAR_LEFT_OPEN.body.contains("opacity=\"0.8\""));
        assert!(SIDEBAR_LEFT_CLOSED.body.contains("opacity=\"0.1\""));
        assert_eq!(SIDEBAR_RIGHT_OPEN.name, "aa-threads_sidebar_right_open");
        assert_eq!(SIDEBAR_RIGHT_CLOSED.name, "aa-threads_sidebar_right_closed");
        assert!(SIDEBAR_RIGHT_OPEN.body.contains("opacity=\"0.8\""));
        assert!(SIDEBAR_RIGHT_CLOSED.body.contains("opacity=\"0.1\""));
    }

    #[test]
    fn list_filter_matches_t3code_lucide_v0_564_0() {
        // t3code `ListFilterIcon` = lucide-react v0.564.0 `list-filter`
        assert_eq!(LIST_FILTER.view, 24.0);
        assert!(LIST_FILTER.body.contains("M2 5h20"));
        assert!(LIST_FILTER.body.contains("M6 12h12"));
        assert!(LIST_FILTER.body.contains("M9 19h6"));
        // Rune `Icon::body` 是裸 SVG 片段，根元素的 stroke 属性不会生效，
        // 因此每个 lucide 片段都须自带 <g fill="none" stroke="currentColor" ...>。
        assert!(
            FOLDER
                .body
                .contains("M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9")
        );
        for body in [
            SEARCH.body,
            SQUARE_PEN.body,
            LIST_FILTER.body,
            SETTINGS.body,
            SETTINGS_2.body,
            SHIELD_CHECK.body,
            FOLDER_PLUS.body,
            FOLDER.body,
            PLUS.body,
            PIN.body,
            PIN_OFF.body,
            APP_WINDOW.body,
            LAPTOP.body,
            MONITOR.body,
            CLOUD.body,
            CIRCLE_HELP.body,
            CHEVRON_DOWN.body,
            CHEVRON_RIGHT.body,
            ELLIPSIS.body,
        ] {
            assert!(
                body.contains("fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\""),
                "lucide 图标片段缺少描边属性: {body}",
            );
        }
    }
}
