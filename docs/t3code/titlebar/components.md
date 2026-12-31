# 标题栏（Titlebar / Chrome）组件细节

对照基准：本机 t3code 源码与 aacode 桌面壳，全部为源码事实，不靠截图推算。

- 上游：[AppSidebarLayout.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/AppSidebarLayout.tsx:407)、
  [SidebarChrome.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/sidebar/SidebarChrome.tsx:80)、
  [ChatView.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/ChatView.tsx:4235)、
  [PanelLayoutControls.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/PanelLayoutControls.tsx:227)、
  [RightPanelTabs.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/RightPanelTabs.tsx:1767)。
- 本客户端：[chrome/titlebar.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/chrome/titlebar.rs)、
  [chrome/mod.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/chrome/mod.rs)、
  [chrome/right_panel.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/chrome/right_panel.rs)、
  [chrome/panel_resize.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/chrome/panel_resize.rs)、
  [sidebar/header/mod.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/sidebar/header/mod.rs)、
  [app.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/app.rs:814)。
- 窗口按钮资产：[aa_ui_rune/src/window_buttons.rs](/home/aa/repos/lib_ls/aa-stack/packages/ui/aa_ui_rune/src/window_buttons.rs)。

## 0. 视图树位置与高度

主视图 `app::view` 的装配顺序（`app.rs:814-882`）：

```
root
├── sidebar（s.sidebar_open 时；含 sidebar-topbar 拖拽区 + header/content/footer）
├── main
│   ├── titlebar               ← 主标题栏
│   └── chat::chat_view
├── right_panel（s.right_panel_open 时；自带 right-panel-header）
├── sidebar-control            ← root 顶层 overlay，左上角窗口按钮 + SidebarTrigger
├── sidebar-resize / right-panel-resize（拖拽 rail）
└── layer（projects-menu、settings 模态等）
```

- `TITLEBAR_H = 34.0`（`app.rs:37`），对齐 aacode/zed 的 `1.75 × 16px`；
  `cx.titlebar_height(TITLEBAR_H)`（`app.rs:824`）与 `titlebar`、`sidebar-topbar`、
  `right-panel-header`、`sidebar-control` 四处高度一致。
- 标题栏**不是**侧边栏子树的一部分：侧边栏顶部的 `sidebar-topbar`
  （`sidebar/header/mod.rs:17`）只是同高度的 `window_drag()` 拖拽区；
  可见的左上角按钮在 root 顶层 `sidebar-control` overlay 中。

## 1. 主标题栏 `chrome::titlebar::titlebar`

对应上游 `ChatView.tsx:4235` 的 `<header data-chat-header>` 与
`PanelLayoutControls.tsx:227` 的 `WorkspaceTitlebarControls`（aacode `TitleBar` 右槽）。

- `key = "titlebar"`，`w_full().h(TITLEBAR_H).fill(t.bg).window_drag()`；
  位于 `main` 列顶部，因此折叠侧边栏后占满 1200pt，展开时从侧边栏右缘开始。
- 左内边距 `pl`：侧边栏展开时 `8.0`，折叠时 `sidebar_control_width(s) + 8.0`
  （避让左上角 `sidebar-control` overlay）；右内边距 `pr`：右面板展开时 `4.0`，
  否则 `window_buttons::side_width(layout, true) + 4.0`（避让右侧窗口按钮）。
- 真实面包屑对齐上游 [ChatHeader.tsx:305](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/ChatHeader.tsx:305)
  与 [WorkspaceBreadcrumb.tsx:11](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/WorkspaceBreadcrumb.tsx:11)
  （`text-sm font-medium` = 14pt / 500，`gap-2 sm:gap-3` = 12pt）：
  1. `titlebar-breadcrumb`（`min_w(0).grow(1)`）：有选中线程时先渲染
     `titlebar-breadcrumb-project`：唯一入口 `project_tile_for` 的 14pt 项目图标
     （`gap-1.5` = 6pt）+ 项目名（`t.text_secondary`，truncate，
     来自选中线程自身的 `projectId`，不猜 `projects[0]`），后接
     `titlebar-breadcrumb-separator`（`/`，`t.icon_muted`）；
  2. 最后 `titlebar-breadcrumb-current`：当前线程 `ThreadRow.title`（`t.text`，truncate，
     `grow(1)`），无选中时为 `New Thread`。
  - 标题栏与设置导航无关：设置页有独立的 `settings-header` / `SettingsBreadcrumb`
    （[settings/mod.rs:425](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/settings/mod.rs:425)），
    打开设置不替换主标题栏面包屑（与上游一致）。
  - 上游 `ChatHeader` 还有 `From <env>` 链接来源徽标、父线程 `originTitle`、双击重命名与
    线程 action 菜单、`GuestShareIndicator`；这些依赖本客户端尚未接入的数据/能力，见 `todo.md`。
  - 不显示应用名前缀、连接或同步状态文案（proof 明确断言）。
- 右槽 `trailing`（仅 `!s.right_panel_open` 时）：
  `right_panel_toggle` + `caption_buttons(s, theme, true)`（右侧窗口按钮）；
  右面板展开时右槽整体移入 `right-panel-header`，主标题栏不重复绘制。

## 2. 左上角 `data-sidebar-control` overlay `chrome::sidebar_control_overlay`

对应上游 [AppSidebarLayout.tsx:407](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/AppSidebarLayout.tsx:407)
的 `data-sidebar-control=""`（`fixed left-[--workspace-controls-left] top-[--workspace-controls-top] z-50`）。

- `key = "sidebar-control"`，`.pin(Some(0.0), Some(0.0), None, None)`，
  `w(sidebar_control_width(s)).h(TITLEBAR_H).pl(8.0).gap(6.0).items_center()`，
  挂在 root 顶层、侧边栏树之外；折叠/展开只切换图标与文案，不卸载窗口按钮。
- 左侧窗口按钮 `caption_buttons(s, theme, false)`，非空时后接 2pt spacer；
  随后 `sidebar-toggle`（`rune_kit::IconButton`，见 §5）。
- `sidebar_control_width_for(layout)`（带单测）：
  - 无左侧按钮：`8 + 28 = 36pt`；
  - 有 `N` 个左侧按钮：`8 + (24N + 6(N-1)) + 6 + 2 + 6 + 28`
    （`pl(8)` + 24pt 按钮 × N + 6pt 间距 + 6 + 2pt spacer + 6 + 28pt 触发按钮）。
- 上游在侧边栏内还有 `SidebarBrand`（`T3Wordmark` + `Code`）与
  `HistoryNavigationButton`（back/forward，`SidebarChrome.tsx:90-99, 182-220`）；
  本客户端顶部未放置字标与前进/后退，见 `todo.md`。

## 3. 右侧窗口按钮 `caption_buttons` 与 `aa_ui_rune::window_buttons`

- `caption_buttons(s, theme, side)` 统一入口（`chrome/mod.rs:47`），
  传入 `s.window_control_layout`、左右 `side`、颜色
  `theme.palette.muted` / `st.hover` / `st.active`；
  `sidebar-control`（`side=false`）、`titlebar`（`side=true`）、
  `right-panel-header`（`side=true`）共用同一套配色与布局。
- `WindowButtonLayout` 读系统 `button-layout`：KWin → GNOME → Linux 兜底
  `Minimize, Maximize, Close` 全在右侧（`window_buttons.rs:22-80`）；
  `app.rs:399` 初始化，`app.rs:1230` 在某些场景下恢复 `linux_default()`。
- 自绘原因（`window_buttons.rs:1-9`）：Rune `own_frame` 的 Linux 圆形按钮默认带
  `ROUND_ALPHA = 0.1` 静止底色，而 aacode 的窗口按钮默认无背景，仅 hover/press
  显示圆形色块，故关闭 Rune 自带 caption controls、按系统布局自绘。
- 按钮 key：`window-control-minimize` / `window-control-maximize` / `window-control-close`
  （proof 断言默认 `fill == #00000000`，且左侧按钮位于 `root/sidebar-control/` 下）。

## 4. 右面板 header 与 `right_panel_toggle`

对应上游 `RightPanelTabs.tsx:1767-1850` 的 `ownsDesktopTitleBar`（Electron inline 模式接管标题栏右槽）。

- `right_panel(s, theme)`（`chrome/right_panel.rs:32`）：
  1px `right-panel-divider` + `right-panel-body`（宽 `panel_width(s)`，默认 240pt）；
  顶部 `right-panel-header` 高 `TITLEBAR_H`、`fill(theme.sidebar.bg).window_drag()`，
  内容 `el().grow(1.0)` + `right_panel_toggle` + `caption_buttons(s, theme, true)` +
  2pt spacer。
- `right_panel_toggle`（`right_panel.rs:13`）与 `sidebar-toggle` 共用
  `sidebar_icon_button`，图标为 `THREADS_SIDEBAR_RIGHT_OPEN` /
  `THREADS_SIDEBAR_RIGHT_CLOSED`；主标题栏的右槽在右面板展开时由它接管。
- `panel_width(s)`：`shared_panel_width` 时用 `right_panel_width`，
  否则按 `selected_thread` 查 `per_thread_panel_widths`（缺省回退 `right_panel_width`）。
- 左缘拖拽 rail `right-panel-resize`（`right_panel.rs:89`）以分割线中心
  `viewport_w - panel_width(s) - 0.5` 对齐，宽度 `clamp(180, 480)`，双击复位 240pt。

## 5. 图标按钮构造器 `sidebar_icon_button`（唯一入口）

`chrome/mod.rs:16`：`rune_kit::IconButton` + `ControlSize::Large`（28×28、16pt glyph），
`ButtonVariant::Ghost`，`skin` 使用侧边栏色板（`hover = st.hover`、`pressed = st.active`、
`ink = skin.icon = st.muted`、`fill = TRANSPARENT`、`disabled_opacity = 0.4`），
`k.radius.md = 6.0` 对齐侧边栏按钮圆角，最后 `.key(key)`。

使用者：
- `sidebar-toggle`（`THREADS_SIDEBAR_LEFT_OPEN` / `_CLOSED`，切换 `s.sidebar_open` 并 `persist_ui`）；
- `right-panel-toggle`（右开/右闭图标，切换 `s.right_panel_open`）；
- `sidebar-settings`（`sidebar/footer/mod.rs`，打开设置）。

## 6. 侧边栏顶栏拖拽区 `sidebar::header::topbar`

`sidebar/header/mod.rs:17`：`key = "sidebar-topbar"`，`w_full().h(TITLEBAR_H).window_drag()`。
与 `titlebar` 同高，仅提供拖动窗口的命中区，不绘制按钮与文案；可见控件来自
`sidebar-control` overlay 与 `sidebar` 自身搜索行。

## 7. 拖拽 rail 公共原语 `chrome::panel_resize`

`chrome/panel_resize.rs` 的 `vertical_resize_handle` 供 `sidebar::resize_handle` 与
`right_panel::resize_handle` 共用：命中区跨分割线两侧，悬停时绘制 3pt 高亮条
（`*-resize-bar`），中心与 1px 分割线严格对齐。

## 8. proof 断言覆盖（`scripts/check_tree.py`）

- 全局：`titlebar` 高度 34；无 `aa-t3code` 应用名前缀；断言
  `titlebar-breadcrumb` / `titlebar-breadcrumb-current`（有选中线程时再断言
  `titlebar-breadcrumb-project` 与 `titlebar-breadcrumb-separator`）及 `New thread` 文案；
  不含「已连接/未连接/已同步」；`right-panel-toggle` 存在；窗口按钮默认无背景色。
- `sidebar-control`：`path` 以 `root/` 开头且不含 `/sidebar/`；
  `sidebar-toggle` 与左侧窗口按钮均在 `root/sidebar-control/` 下；
  折叠后 `sidebar-toggle` 文案改为「展开侧边栏」且 `sidebar` / `sidebar-divider` /
  `sidebar-settings` / `sidebar-resize` 卸载；`titlebar` 与 `main` 占满 1200pt。
- `--right-panel`：`right-panel`、`right-panel-divider`、`right-panel-header`、
  `right-panel-toggle` 移入 header、总宽 241pt（1px 分割线 + 240pt）、
  `right-panel-resize` 与 3pt 高亮条都对齐分割线中心。
