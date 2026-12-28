# 仓库地图与事实源

## 分层

```
apps/t3code/        Rune AppSpec + 视图/交互/本地偏好（只消费 t3_client 事件）
crates/t3_client/   纯 Rust：auth、连接监管、订阅状态机、shell/timeline 投影、命令
crates/t3_contracts/ serde 类型：ServerConfig / ShellStreamItem / ThreadStreamItem / projection
crates/t3_protocol/ WS 帧、effect/rpc JSON 消息、分块与心跳
scripts/            proof 交互脚本与 check_tree.py 结构断言
docs/               上游源码研究、官方开发流程、UI 对齐评审清单
```

约束：**非渲染逻辑一律在 `crates/t3_client`**；`apps/t3code` 的 `view` 只读 `AppState`，网络/状态机在后台线程通过 `Receiver<ClientEvent>` 回传，`poll` 更新状态与视图。

## apps/t3code 文件职责

| 文件 | 职责 | 注意 |
| --- | --- | --- |
| `main.rs` | AppSpec、`AppState`、`poll`、侧边栏/时间线/标题栏/右面板/Projects 菜单、状态派生 | 纯状态派生函数（`project_rows`、`thread_row`、`thread_visible`、`clamp_sidebar_width`）可直接单测；`view` 不写状态 |
| `settings.rs` | 设置模态：导航、General / Appearance / Environments / Sharing & access / Maintenance / Labs / About、select 菜单、dialog | 所有设置行尽量走 `settings_row` / `setting_row` / `settings_section` / `styled_action_button` / `font_family_row`；不要按 key 字符串在回调里分发字段 |
| `theme.rs` | 主题调色板、`Theme::tok()`、`AppearanceMode`、字体槽 `FontSlot` / `ui_font` / `set_active_fonts` | `tok()` 明暗由画布亮度判断；新增字体槽要确认渲染端真的消费 |
| `prefs.rs` | `UiPrefs` 持久化（`$AA_T3CODE_STATE/ui.json` 或 XDG） | `AA_T3CODE_STATE` 按目录解释；有 UI 暂无消费者的字段必须写显式占位注释 |
| `environments.rs` | `ConnectionCatalogDocument` / `ClientSettings` 持久化、配对流程、`state_dir()` | 与 `prefs.rs` 共用 `state_dir/state_path` |
| `icons.rs` | 从上游 lucide SVG 导出的图标常量 | 不手写近似 SVG；片段需自带 `<g fill="none" stroke="currentColor" ...>` |
| `window_buttons.rs` | 窗口按钮布局读取与自绘按钮 | 由 `caption_buttons` 统一入口调用 |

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
- 本地参考实现：`/home/aa/repos/lib_ls/aa-stack/packages/ui/aa_ui_rune`、`/home/aa/repos/ide_ls/aacode/`

## 文档地图

| 文档 | 内容 |
| --- | --- |
| `docs/01`–`06` | t3code 协议、订阅、命令、认证、落地方案研究笔记 |
| `docs/07` | 官方开发流程对照 + 本仓库决策/对齐变更日志（每次改动追加） |
| `docs/08` | UI 对齐评审清单：唯一入口表、上游图标、Rune/React 差异、验证门槛 |
