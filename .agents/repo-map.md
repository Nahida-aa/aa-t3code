# 仓库地图与事实源

## 分层

```
apps/t3code/        Rune AppSpec + 视图/交互/本地偏好（只消费 t3_client 事件）
crates/t3_client/   纯 Rust：auth、连接监管、订阅状态机、shell/timeline 投影、命令
crates/t3_contracts/ serde 类型：ServerConfig / ShellStreamItem / ThreadStreamItem / projection
crates/t3_protocol/ WS 帧、effect/rpc JSON 消息、分块与心跳
crates/t3_ui/       t3code 专属可复用 UI：theme、settings 原语、project_tile
aa_ui_rune/         跨项目 Rune 原语（aa-stack/packages/ui/aa_ui_rune）：icons、window_buttons、icon_button
scripts/            proof 交互脚本与 check_tree.py 结构断言
docs/               上游源码研究、官方开发流程、UI 对齐评审清单
```

约束：**非渲染逻辑一律在 `crates/t3_client`**；`apps/t3code` 的 `view` 只读 `AppState`，网络/状态机在后台线程通过 `Receiver<ClientEvent>` 回传，`poll` 更新状态与视图。
**UI 组件归属**：跨项目通用原语 → `aa_ui_rune`；t3code 视觉/语义绑定但跨视图复用 → `crates/t3_ui`；单页面/绑定 `AppState` 的业务视图 → `apps/t3code`。

## apps/t3code 文件职责

| 文件 | 职责 | 注意 |
| --- | --- | --- |
| `main.rs` | 极薄入口：声明模块并组装 `AppSpec`（窗口尺寸、`app::initial`、`app::poll`、`view::view`、titlebar） | 不在这里写状态或视图逻辑 |
| `app.rs` | `AppState`、连接启动/持久化、`poll`、shell 投影、侧边栏宽度/时间格式/线程过滤等纯派生 | 纯状态派生函数可直接单测；`view` 不写状态 |
| `view/mod.rs` | 根视图装配、模态层叠加 | 子模块：`chrome`、`sidebar`、`session`、`composer`、`projects_menu`、`titlebar`、`right_panel` |
| `view/sidebar.rs` | 左侧栏搜索、Projects 菜单入口、线程列表、拖拽宽度 rail | 过滤逻辑调用 `app::thread_visible` |
| `view/session.rs` / `view/composer.rs` | 会话统计行、timeline、消息输入与发送 | 只读状态 + 回调修改 |
| `view/titlebar.rs` / `view/right_panel.rs` | 标题栏面包屑/右面板切换/窗口按钮；右面板头与拖拽宽度 | 共用 `view/chrome` |
| `view/chrome.rs` | 共享 chrome：窗口按钮、侧边栏图标按钮、项目图标 | 跨视图复用的唯一入口 |
| `settings.rs` | 设置模态：导航、General / Appearance / Environments / Sharing & access / Maintenance / Labs / About、select 菜单、dialog | 通用行/按钮/开关走 `t3_ui::settings`，字体族行走 `font_family_row`；不要按 key 字符串在回调里分发字段 |
| `prefs.rs` | `UiPrefs` 持久化（`$AA_T3CODE_STATE/ui.json` 或 XDG） | `AA_T3CODE_STATE` 按目录解释；有 UI 暂无消费者的字段必须写显式占位注释 |
| `environments.rs` | `ConnectionCatalogDocument` / `ClientSettings` 持久化、配对流程、`state_dir()` | 与 `prefs.rs` 共用 `state_dir/state_path` |

## crates/t3_ui 文件职责（t3code 专属可复用 UI）

| 文件 | 职责 |
| --- | --- |
| `theme.rs` | 主题调色板、`Theme::tok()`、`AppearanceMode`、字体槽 `FontSlot` / `ui_font` / `set_active_fonts`、`color()` |
| `settings.rs` | Settings 视觉原语：`settings_group` / `settings_section*` / `settings_row` / `setting_row` / `action_button` / `switch_el*` / `folded_settings_section` / `number_stepper` / `settings_page_container` / `custom_row` |
| `project_tile.rs` | 项目图标配色与 monogram 算法、`project_tile_named` |

## aa_ui_rune（跨项目原语，位于 aa-stack）

| 模块 | 职责 |
| --- | --- |
| `icons.rs` + `assets/icons/*.svg` | 通用图标（lucide 24pt + aacode 16pt）；与 `aa-stack/assets/icons` 的 iced 图标同名不同 viewBox，不混用 |
| `window_buttons.rs` | 窗口控件布局读取与自绘按钮（泛型 `S`） |
| `lib.rs` | `icon_button` / `icon_button_with_style` / `icon_button_with_palette` |

## crates/t3_client 文件职责

| 文件 | 职责 |
| --- | --- |
| `auth.rs` | 本地 server 发现、dev/paired 凭据换 `ws_ticket`、HTTP shell 快照 |
| `connection.rs` | 同步 WebSocket `effect/rpc` 客户端：请求/分块/事件队列 |
| `state.rs` | 纯 `SupervisorState` 状态机：shell/线程游标、线程订阅切换、HTTP 回退；配套确定性 story 测试 |
| `supervisor.rs` | 后台线程驱动 `Connection` + `SupervisorState`，自动重连退避，消费 `Control` |
| `shell.rs` / `timeline.rs` | 领域投影：shell 项目/线程、线程时间线（含 text-delta UTF-16 偏移） |
| `commands.rs` | 命令 payload 构造（幂等 `commandId` / `messageId`） |

## 上游/参考位置（只读）

- t3code 官方：`/home/aa/repos/ade_ls/learn_ls/t3code/`
  - 连接/订阅文档：`docs/internals/09_connection-runtime.md`、`10_web-ui.md`
  - 客户端状态：`packages/client-runtime/src/**`
  - 设置/侧边栏 UI：`apps/web/src/components/settings/**`、`components/sidebar/**`、`index.css`
- Rune：`/home/aa/repos/ui_ls/learn_ls/rune/`（pin `9041fe22435887699c7633a6704f344622146b48`）
  - 迁移指南：`REACT.md`；元素/拖拽/文本 API：`crates/rune-el/src/**`
  - headless 验证：`crates/rune-headless`、`rune/src/tooling/headless`
- 本地参考实现：`/home/aa/repos/ide_ls/aacode/`（只读）
- 跨项目 Rune 库（可修改并单独提交）：`/home/aa/repos/lib_ls/aa-stack/packages/ui/aa_ui_rune`

## 文档地图

| 文档 | 内容 |
| --- | --- |
| `docs/01`–`06` | t3code 协议、订阅、命令、认证、落地方案研究笔记 |
| `docs/07` | 官方开发流程对照 + 本仓库决策/对齐变更日志（每次改动追加） |
| `docs/08` | UI 对齐评审清单：唯一入口表、上游图标、Rune/React 差异、验证门槛 |
