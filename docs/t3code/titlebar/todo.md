# 标题栏（Titlebar / Chrome）对齐清单

对照基准：本机 t3code 源码，组件细节见 [components.md](components.md)。
当前实现：`crates/t3_ui/src/chrome/{titlebar,mod,right_panel,panel_resize}.rs`、
`crates/t3_ui/src/sidebar/header/mod.rs` 与 `crates/t3_ui/src/app.rs::view`。

## 结构/布局

- [x] **高度统一**：`TITLEBAR_H = 34`（`app.rs:33`），`cx.titlebar_height`、`titlebar`、
      `sidebar-topbar`、`right-panel-header`、`sidebar-control` 同高。
- [x] **`data-sidebar-control` overlay**：`sidebar-control` 挂 root 顶层、侧边栏树之外，
      承载左侧窗口按钮与常驻 `sidebar-toggle`；折叠只切换图标/文案，不卸载按钮。
- [x] **左内边距避让**：`titlebar` 在侧边栏折叠时按 `sidebar_control_width + 8` 留白，
      展开时 `8`；右内边距按 `window_buttons::side_width(layout, true) + 4` / 右面板展开时 `4`。
- [x] **右槽接管**：右面板展开时 `right_panel_toggle` + 右侧窗口按钮移入
      `right-panel-header`，主标题栏不重复绘制。
- [x] **窗口按钮统一入口**：`caption_buttons` 共用 `aa_ui_rune::window_buttons`，
      按 KWin → GNOME → Linux 兜底读 `button-layout`，默认无背景、hover/press 显示色块。
- [x] **唯一图标按钮构造器**：`sidebar_icon_button` 统一 `sidebar-toggle` /
      `right-panel-toggle` / `sidebar-settings` 的尺寸、圆角与配色。
- [x] **拖拽 rail**：`panel_resize::vertical_resize_handle` 供侧边栏与右面板共用，
      中心对齐 1px 分割线；侧边栏双击复位/拖过阈值折叠，右面板 `clamp(180, 480)`、双击复位 240pt。

## 明确不实现（已决策跳过）

以下两项是**明确不做**的产品决策，不是待办；仅记录上游差异，避免后续重复评估
（同样见 [../sidebar/todo.md](../sidebar/todo.md)）：

- **T3 Code 字标**：上游 [SidebarChrome.tsx:182](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/sidebar/SidebarChrome.tsx:182)
  的 `SidebarBrand`（`T3Wordmark` + 灰色 `Code`）；用户已判定为非必要，不实现。
- **前进/后退导航**：上游 [SidebarChrome.tsx:92](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/sidebar/SidebarChrome.tsx:92)
  的 `HistoryNavigationButton`（`ArrowLeftIcon` / `ArrowRightIcon`，带快捷键 tooltip 与 disabled 态）；
  依赖 `navigationHistory`，属于非必要 Navigation 功能，不实现。

## 标题栏内容差异（待对齐）

- [x] **真实面包屑**：对齐上游 [ChatHeader.tsx:305](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/ChatHeader.tsx:305)
      与 [WorkspaceBreadcrumb.tsx:11](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/WorkspaceBreadcrumb.tsx:11)：
      去掉应用名前缀与 `projects[0]` 猜测，按当前线程自身 `projectId` 渲染
      `ProjectFavicon`（14pt）+ 项目名（muted，truncate）`/` 当前线程标题（foreground，14pt/500，truncate）；
      间距 12pt（`sm:gap-3`）、图标与项目名间距 6pt（`gap-1.5`），分隔符用 `icon_muted`。
      依赖 `AppState` 尚未接入的交互/附加段（`From <env>` 链接来源徽标、父线程 `originTitle`、
      线程标题双击重命名与 action 菜单、GuestShareIndicator）仍待对应能力落地。
- [ ] **右面板真实内容**：当前 `right-panel-body` 只有占位文本 `Right panel`；
      上游 `RightPanelTabs.tsx` 是完整 tabs（thread details / preview 等）。
- [ ] **最大化/窗口布局控制**：上游 `WorkspaceTitlebarControls` 在右面板展开时提供
      `maximize` 切换与快捷键提示；当前只有右面板开关与窗口按钮。
- [ ] **快捷键 tooltip**：上游 `SidebarTrigger` / panel toggle 带快捷键标签
      （`shortcutLabelForCommand`），当前 `sidebar-toggle` / `right-panel-toggle` 只有中文 help。

## 参考

- 上游源码根：`/home/aa/repos/ade_ls/learn_ls/t3code`
- 组件逐一拆解：[components.md](components.md)
- 侧边栏对齐清单：[../sidebar/todo.md](../sidebar/todo.md)
