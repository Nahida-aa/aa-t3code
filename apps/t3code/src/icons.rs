//! 客户端自绘 SVG 图标（lucide 风格 + aacode 侧边栏切换双态图标）。

use rune::Icon;

/// aacode `ThreadsSidebarLeftOpen`：左侧栏已展开（左侧 5/16 色块高不透明）。
pub static SIDEBAR_LEFT_OPEN: Icon = Icon {
    name: "aa-sidebar-left-open",
    view: 16.0,
    body: r#"<rect x="2" y="2" width="5" height="12" rx="2" fill="currentColor" fill-opacity="0.8"/><path d="M7 2V14" stroke="currentColor" stroke-width="1.2"/><rect x="2" y="2" width="12" height="12" rx="1.5" stroke="currentColor" stroke-width="1.2"/>"#,
};

/// aacode `ThreadsSidebarLeftClosed`：左侧栏已折叠（左侧 5/16 色块淡色）。
pub static SIDEBAR_LEFT_CLOSED: Icon = Icon {
    name: "aa-sidebar-left-closed",
    view: 16.0,
    body: r#"<rect x="2" y="2" width="5" height="12" rx="2" fill="currentColor" fill-opacity="0.1"/><path d="M7 2V14" stroke="currentColor" stroke-width="1.2"/><rect x="2" y="2" width="12" height="12" rx="1.5" stroke="currentColor" stroke-width="1.2"/>"#,
};

pub static SETTINGS: Icon = Icon {
    name: "aa-settings",
    view: 24.0,
    body: r#"<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/><circle cx="12" cy="12" r="3" stroke="currentColor" stroke-width="1.7"/>"#,
};

pub static PALETTE: Icon = Icon {
    name: "aa-palette",
    view: 24.0,
    body: r#"<path d="M12 22a1 1 0 0 1 0-20 10 9 0 0 1 10 9 5 5 0 0 1-5 5h-2.25a1.75 1.75 0 0 0-1.4 2.8l.3.4a1.75 1.75 0 0 1-1.4 2.8z" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/><circle cx="13.5" cy="6.5" r=".6" fill="currentColor"/><circle cx="17.5" cy="10.5" r=".6" fill="currentColor"/><circle cx="6.5" cy="12.5" r=".6" fill="currentColor"/><circle cx="8.5" cy="7.5" r=".6" fill="currentColor"/>"#,
};

pub static SERVER: Icon = Icon {
    name: "aa-server",
    view: 24.0,
    body: r#"<rect width="20" height="8" x="2" y="2" rx="2" ry="2" stroke="currentColor" stroke-width="1.7"/><rect width="20" height="8" x="2" y="14" rx="2" ry="2" stroke="currentColor" stroke-width="1.7"/><line x1="6" x2="6.01" y1="6" y2="6" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/><line x1="6" x2="6.01" y1="18" y2="18" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/>"#,
};

pub static WRENCH: Icon = Icon {
    name: "aa-wrench",
    view: 24.0,
    body: r#"<path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static INFO: Icon = Icon {
    name: "aa-info",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="1.7"/><path d="M12 16v-4" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/><path d="M12 8h.01" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/>"#,
};

pub static SEARCH: Icon = Icon {
    name: "aa-search",
    view: 24.0,
    body: r#"<circle cx="11" cy="11" r="8" stroke="currentColor" stroke-width="1.7"/><path d="m21 21-4.3-4.3" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/>"#,
};

pub static X: Icon = Icon {
    name: "aa-x",
    view: 24.0,
    body: r#"<path d="M18 6 6 18" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/><path d="m6 6 12 12" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/>"#,
};

/// lucide `list-filter`：t3code Projects 按钮无筛选时的默认图标。
pub static LIST_FILTER: Icon = Icon {
    name: "aa-list-filter",
    view: 24.0,
    body: r#"<path d="M3 6h.01" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><path d="M3 12h.01" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><path d="M3 18h.01" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><path d="M8 6h13" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/><path d="M8 12h13" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/><path d="M8 18h13" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/>"#,
};

/// lucide `square-pen`：t3code New thread 按钮图标。
pub static SQUARE_PEN: Icon = Icon {
    name: "aa-square-pen",
    view: 24.0,
    body: r#"<path d="M12 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/><path d="M18.375 2.625a2.121 2.121 0 1 1 3 3L12 15l-4 1 1-4z" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static PLAY: Icon = Icon {
    name: "aa-play",
    view: 24.0,
    body: r#"<polygon points="6 3 20 12 6 21 6 3" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round"/>"#,
};

/// lucide `flask-conical`：t3code `/settings/labs` 导航图标。
pub static FLASK_CONICAL: Icon = Icon {
    name: "aa-flask-conical",
    view: 24.0,
    body: r#"<path d="M10 2v7.527a2 2 0 0 1-.211.896L4.72 20.55a1 1 0 0 0 .9 1.45h12.76a1 1 0 0 0 .9-1.45l-5.069-10.127A2 2 0 0 1 14 9.527V2" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/><path d="M8.5 2h7" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/><path d="M7 16h10" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/>"#,
};

/// lucide `log-in`：t3code `T3ConnectSidebarSignIn` 的登录图标。
pub static LOG_IN: Icon = Icon {
    name: "aa-log-in",
    view: 24.0,
    body: r#"<path d="M15 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-4" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/><polyline points="10 17 15 12 10 7" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/><line x1="15" x2="3" y1="12" y2="12" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/>"#,
};

/// lucide `check`：Projects 菜单中标记当前筛选项目。
pub static CHECK: Icon = Icon {
    name: "aa-check",
    view: 24.0,
    body: r#"<path d="M20 6 9 17l-5-5" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// lucide `folder-plus`：t3code Projects 菜单首项 Add project。
pub static FOLDER_PLUS: Icon = Icon {
    name: "aa-folder-plus",
    view: 24.0,
    body: r#"<path d="M12 10H2" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/><path d="M12 2H4a2 2 0 0 0-2 2v3" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/><path d="m20 13-1.9 1.9a2 2 0 0 0 0 2.8l1.9 1.9" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/><path d="M16 19h6" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/><path d="M22 13v6" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/><path d="M2 7h20v4.5" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// aacode `ThreadsSidebarRightOpen`：右侧栏已展开（右侧 5/16 色块高不透明）。
pub static SIDEBAR_RIGHT_OPEN: Icon = Icon {
    name: "aa-sidebar-right-open",
    view: 16.0,
    body: r#"<rect x="9" y="2" width="5" height="12" rx="2" fill="currentColor" fill-opacity="0.8"/><path d="M9 2V14" stroke="currentColor" stroke-width="1.2"/><rect x="2" y="2" width="12" height="12" rx="1.5" stroke="currentColor" stroke-width="1.2"/>"#,
};

/// aacode `ThreadsSidebarRightClosed`：右侧栏已折叠（右侧 5/16 色块淡色）。
pub static SIDEBAR_RIGHT_CLOSED: Icon = Icon {
    name: "aa-sidebar-right-closed",
    view: 16.0,
    body: r#"<rect x="9" y="2" width="5" height="12" rx="2" fill="currentColor" fill-opacity="0.1"/><path d="M9 2V14" stroke="currentColor" stroke-width="1.2"/><rect x="2" y="2" width="12" height="12" rx="1.5" stroke="currentColor" stroke-width="1.2"/>"#,
};

/// aacode `GenericMinimize` / `GenericMaximize` / `GenericClose`：20×20 圆形窗口按钮的 16px 图标。
pub static WINDOW_MINIMIZE: Icon = Icon {
    name: "aa-window-minimize",
    view: 16.0,
    body: r#"<path d="M4 8H12" stroke="currentColor" stroke-width="1.2"/>"#,
};

pub static WINDOW_MAXIMIZE: Icon = Icon {
    name: "aa-window-maximize",
    view: 16.0,
    body: r#"<path d="M11.5 4.5H4.5V11.5H11.5V4.5Z" stroke="currentColor" stroke-width="1.2"/>"#,
};

pub static WINDOW_CLOSE: Icon = Icon {
    name: "aa-window-close",
    view: 16.0,
    body: r#"<path d="M11.5 4.5L4.5 11.5" stroke="currentColor" stroke-width="1.2" stroke-linecap="square" stroke-linejoin="round"/><path d="M4.5 4.5L11.5 11.5" stroke="currentColor" stroke-width="1.2" stroke-linecap="square" stroke-linejoin="round"/>"#,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_toggle_icons_reflect_open_and_closed_state() {
        assert_eq!(SIDEBAR_LEFT_OPEN.name, "aa-sidebar-left-open");
        assert_eq!(SIDEBAR_LEFT_CLOSED.name, "aa-sidebar-left-closed");
        assert_eq!(SIDEBAR_LEFT_OPEN.view, 16.0);
        assert_eq!(SIDEBAR_LEFT_CLOSED.view, 16.0);
        assert_ne!(SIDEBAR_LEFT_OPEN.body, SIDEBAR_LEFT_CLOSED.body);
        assert!(SIDEBAR_LEFT_OPEN.body.contains("fill-opacity=\"0.8\""));
        assert!(SIDEBAR_LEFT_CLOSED.body.contains("fill-opacity=\"0.1\""));
        assert_eq!(SIDEBAR_RIGHT_OPEN.name, "aa-sidebar-right-open");
        assert_eq!(SIDEBAR_RIGHT_CLOSED.name, "aa-sidebar-right-closed");
        assert!(SIDEBAR_RIGHT_OPEN.body.contains("fill-opacity=\"0.8\""));
        assert!(SIDEBAR_RIGHT_CLOSED.body.contains("fill-opacity=\"0.1\""));
    }
}
