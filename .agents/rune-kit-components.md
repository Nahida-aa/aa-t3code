# rune-kit 组件清单与使用规则

写任何交互控件前先看这里，再对照 rune 克隆里的真实导出
（`/home/aa/repos/ui_ls/learn_ls/rune/crates/rune-kit-core/src/lib.rs`）。
`rune-kit` 通过 `pub use rune_kit_core::*;` 重导出全部组件。

## 规则

1. **先用 rune-kit，不手写重复控件**：列表选择用 `Select`，自动完成用 `Combobox`，
   弹出操作菜单用 `PopupList` / `Menu`，模态用 `Dialog`，表单控件用 `Switch` /
   `Checkbox` / `RadioGroup` / `SegmentedControl` / `NumberField` / `TextInput` / `Field`。
   发现手写触发器 + PopupList / 手写键盘导航等，视为 bug 迁移，而不是抽到 `t3_ui`。
2. **`Kit` 必须来自 t3code 主题**：应用内统一用 `t3_ui::theme::kit(&palette)`，不要写
   `Kit::neutral(...)`（浅色主题会错色，也绕开了 t3code token）。
3. **分层**：
   - `rune-kit`：通用控件与 ARIA/键盘/定位语义；
   - `t3_ui`：t3code 调色板到 `Kit` 的适配（`theme::kit`）、确需自绘的组合布局；
   - `aa_ui_rune`：rune-kit 没有的跨项目原语或资产（如 `window_buttons`、图标）；
   - `t3_ui`：Rune GUI 共享状态/视图/页面组合（`app` / `sidebar` / `chat` / `settings`）；各端薄 app 只做平台入口与存储适配。
4. **不要为了「以后可能复用」抄一份到公共 crate**。先查 rune-kit 导出，再决定是否新建。
5. 若确实 rune-kit 没有、且同时满足「跨项目」或「t3code 多视图复用」，才在对应 crate 新增，
   并在 `docs/08` 的唯一入口表登记；若只有当前页面使用，就留在该功能模块里。

## 常用组件速查（rune-kit-core）

| 场景 | 组件 | 关键用法 |
| --- | --- | --- |
| 下拉单选 | `Select` / `SelectOption` / `SelectState` | `Select::options(key, options)` + `.current(...)` + `.open_state(&s.state, access)` + `.on_choose(...)`；支持分组、`option_leading`、Field/Inline、`ControlSize` |
| 拆分挂载 overlay | `Select::build_trigger` + `build_overlay` | 触发器在弹层/裁剪子树内、listbox 需挂到窗口根 layer 时使用，两者必须用同一个 key |
| 弹出操作菜单 | `PopupList` / `PopupItem`、`Menu` / `MenuItem` / `MenuEntry` | `PopupList` 用 `anchored(anchor, Side::Bottom, Align::... , gap)`、保持 `{key}-content` 语义；`Menu`（需 `rune-kit` 的 `menu` feature）自带 trigger、ARIA 与 `MenuItem::submenu` 二级子菜单，锚点无法跨 overlay 解析时优先用它 |
| 自动完成/多选 | `Combobox` / `ComboboxOption` / `ComboboxState` | 与 Select 相同的 `open_state` 模式 |
| 模态/浮层 | `Dialog`、`Popover`、`Tooltip`、`HoverCard` | 设置模态已有自定义 scrim 时见 `docs/08` §3 |
| 开关/复选/单选 | `Switch`、`Checkbox`、`RadioGroup` | 遵循 `Kit` 的 checked/aria 语义 |
| 分段/滑块/数字 | `SegmentedControl`、`Slider`、`NumberField` | 设置页优先使用 |
| 文本输入 | `TextInput`、`TextField`、`TextArea` | 与 `Kit` 字体/边框一致 |
| 结构/导航 | `Accordion`、`Tabs`、`Sidebar`、`Tree`、`SplitView` 等（部分需 feature） | 先查 `rune-kit-core` 导出与 `Cargo.toml` feature |

## Select 元素 key 约定

- `Select::options("display-language", ...)`：
  - 触发器：`display-language-trigger`
  - listbox：`display-language-content`
  - 选项：`display-language-option-{id}`
- 打开状态由 `SelectState` 持有；不要重新加 `*_open: Option<&'static str>` 这类手写状态。

## 当前已知待迁移（参考清单）

- `crates/t3_ui/src/settings/environments/mod.rs` 的 `env-more-menu`、
  `crates/t3_ui/src/sidebar/header/projects_menu.rs` 的 `projects-menu` 仍用 `PopupList`（菜单场景可保留；若要统一行为/ARIA 可迁到 `Menu`/`Select`）。
- `t3_ui::settings` 中的 `action_button`、`switch_el` 等是 t3code 像素对齐的自绘原语，
  迁移前先确认 rune-kit 的 `Button`/`Switch` 能否通过 `Kit` 达到同样视觉与 proof 断言。
