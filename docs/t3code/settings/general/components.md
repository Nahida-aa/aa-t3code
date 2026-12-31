# Settings → General 页面组件细节

对照基准：本机 t3code 源码
[SettingsPanels.tsx:887](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:887)
的 `GeneralSettingsPanel`，以及 `SidebarNavigationSettings.tsx`、`BoringSidebarSettings.tsx`、
`TelemetrySettings.tsx`、`NotificationSettings.tsx`。以下均为源码事实。

## 0. 模块划分

实现在 `crates/t3_ui/src/settings/general/`，`mod.rs::view` 装配目前有数据接线的段：

| 模块 | 上游段（行号） | 当前状态 |
| --- | --- | --- |
| `sidebar.rs` | `Sidebar`（`:957`） | 已接线：宽度、布局快捷按钮、折叠状态 |
| `display.rs` | `Display`（`:1220`） | 已接线：用量条方向、Language、Time format |
| `notifications.rs` | `Notifications`（`:903`） | 预留，见 `todo.md` |
| `confirmations.rs` | `Confirmations`（`:1072`） | 预留，见 `todo.md` |
| `privacy_telemetry.rs` | `Privacy & telemetry`（`:1338`） | 预留，见 `todo.md` |

`display_select_menu` 由 `display.rs` 定义并在 `settings/mod.rs:628` 挂到窗口根 layer；
`general/mod.rs` 只 re-export，不重复构造下拉。

## 1. Sidebar（`sidebar.rs`）

上游 [SettingsPanels.tsx:957](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:957)
包含 `SidebarNavigationSettings`、项目分组/排序/工作区折叠、Working section、`BoringSidebarRow` 等。
本客户端当前渲染两段（对应 `general-section`），均为本地状态展示；上游没有独立的侧边栏宽度/布局设置行（宽度靠拖动右缘、双击复位）：

- `Sidebar width`：拖动/双击右缘，显示 `resolve_sidebar_minimum_width` 约束后的当前宽度。
  其中 `brandWidth` 固化为常量 `171`，未接入上游 `SidebarBrandWidthProbe` 动态探针，
  因此最小/最大宽度可能比 t3code 窄（有意不对齐，见 `docs/t3code/sidebar/todo.md`）。
- `Sidebar visibility`：本机持久化的展开/折叠状态。

## 2. Display（`display.rs`）

上游 [SettingsPanels.tsx:1220](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:1220)：

- `usage-limits-show-used` → `display-usage-consumed` 开关。
- `language` → `display-language`：`SUPPORTED_LOCALES` 原生名称（12 项，含 `system`）。
- `time-format` → `display-time-format`：`locale` / `12-hour` / `24-hour`；切换时调用 `app::refresh_shell_rows` 更新时间显示。

两个下拉共用 `rune_kit::Select` + `SelectState`（`s.language_select` / `s.time_format_select`），
触发器在 `display::section`，listbox 由 `display_select_menu` 挂到根 layer。
三项均已接入标题右侧 `SettingResetButton`（偏离默认时显示，点击写回 `UiPrefs::default()`），机制见 [reset-button.md](../reset-button.md)。
