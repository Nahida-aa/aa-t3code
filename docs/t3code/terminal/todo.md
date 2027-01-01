# 终端对齐清单

上游基准见 [components.md](./components.md)（UI）、
[data-model.md](./data-model.md)（契约与数据模型）、
[capabilities.md](./capabilities.md)（运行时与渲染后端），全部为源码事实。
本地参考：[opencode-terminal-reference.md](./opencode-terminal-reference.md)（**已决定采纳**的 VT 后端方案）、
[elyterminal-reference.md](./elyterminal-reference.md)（纯 Rust GPUI 终端栈，仅作结构对照，非 t3code 事实源）。
按 `契约 → client-runtime 状态机 → 渲染后端 → UI → 验证` 推进，不做额外设计决策。

## 分层约定

新增独立 crate `crates/t3_terminal`（不带 `_ghostty` 后缀，对齐上游 `@t3tools/terminal-ghostty`
的边界但不绑定具体后端），承载终端网格/VT 状态、键盘编码、链接提取与渲染后端，
使 `t3_ui`、`settings` 认证终端、欢迎页等入口共用唯一视口实现；
`t3_ui/src/terminal/` 为 Rune 共享视口，`t3_ui/src/chat/terminal/` 为 chat 内编排与行组件。

**VT 后端已定**：采用 opencode 方案 —— 原生 `libghostty-vt` v1.4.0 静态 C 库 + 受控 FFI，
Rune `canvas()` 逐 cell 渲染；与 t3code server 的 `terminalSequenceStateAfter`
解析器状态天然一致。unsafe 严格隔离在 `crates/t3_terminal`（`t3_ui` 保持 `#![forbid(unsafe_code)]`）。
工程细节见 [opencode-terminal-reference.md](./opencode-terminal-reference.md) §4。

## 已完成

- [x] 上游终端实现梳理与文档分层记录（UI、契约、运行时、Ghostty WASM）。

## 待对齐

### 1. 契约（`crates/t3_contracts`）

- [ ] `terminal.rs`：7 个 RPC 的输入/输出类型与 `subscribeTerminalMetadata` 事件类型
      （对齐 `packages/contracts/src/terminal.ts` 与 `rpc.ts:2212-2247`）：
      `TerminalOpenInput` / `TerminalObserveInput` / `TerminalAttachInput` /
      `TerminalWriteInput` / `TerminalResizeInput` / `TerminalClearInput` / `TerminalCloseInput`，
      `TerminalSessionSnapshot` / `TerminalSummary` / `TerminalAttachStreamEvent` /
      `TerminalMetadataStreamEvent` / `TerminalError`。
- [ ] 常量与纯逻辑：`DEFAULT_TERMINAL_ID`、`DEFAULT_MAX_TERMINAL_BUFFER_BYTES`、
      `TERMINAL_WRITE_MAX_LENGTH = 65536`、括号粘贴标记、
      `chunk_terminal_write`（不切代理对）、`terminal_write_phase`、
      `terminal_sequence_state_after` / `terminal_sequence_end` /
      `skip_terminal_snapshot_continuation` / `retained_terminal_history`、
      `retain_terminal_snapshot_history`。
- [ ] 单测：对齐 `packages/contracts/src/terminal.test.ts` 的转义序列截断与写分块用例。

### 2. 运行时（`crates/t3_client`）

- [ ] 终端 RPC 发送与订阅流：`terminal.open` / `attach` / `observe` / `write` /
      `resize` / `clear` / `close` / `subscribeTerminalMetadata`。
- [ ] `TerminalBufferState` / `TerminalOutputState` 纯折叠逻辑与增量游标
      （`afterSequence` + `sessionGeneration` + `after_sequence` 回退全量快照）。
- [ ] 生命周期调度：按 `(environmentId, threadId)` 串行 open/clear/close、
      resize latest 合并、64 项 LRU 缓存、pending-open 竞态处理、
      attachLaunchSignature 与 `resume` 判定。
- [ ] 权限门控：`terminal:read` / `terminal:operate`（`AuthTerminalOperateScope`）。
- [ ] 输入写队列与粘贴分块、括号粘贴与 `expectedPid` 条件写。

### 3. 渲染后端（`crates/t3_terminal`，方案已定：opencode / `libghostty-vt`）

- [x] `build.rs`：命中 `libghostty-vt` v1.4.0（`83fb95624b`）机器缓存或 `GHOSTTY_VT_LIB` 离线覆盖，
      记录冷构建所需的官方 tarball URL/SHA256 与 Zig 0.17.0（完整冷构建链见
      [opencode-terminal-reference.md](./opencode-terminal-reference.md) §4）。
- [x] `VtCore` 安全封装：RAII handle、`!Send`/`!Sync`、`feed` / `resize` / `reset` / `title` / `pwd` /
      `cursor`；unsafe 仅留在 `ffi_fns` / `ghostty` 模块，`t3_terminal` 以外禁止 unsafe，含单测。
- [ ] cell/row 渲染快照提取、键盘/鼠标编码、选择与链接命中、查找高亮、主题色同步。
- [ ] 每个终端独立实例并在关闭时释放（WASM 内存不可收缩）。

### 4. UI（`crates/t3_ui`）

- [ ] 终端抽屉（水平/垂直分屏、新终端、切换、关闭确认、焦点管理）
      与右面板持久化终端；`TerminalViewport` 在多个入口复用唯一构造器。
- [ ] 时间线命令输出壳 `ShellCommandBlock`、终端上下文 chip 与 composer 导入。
- [ ] Provider 认证终端与设置页字体预览。

### 5. 验证门槛

- [ ] 契约/折叠纯逻辑单测 + 真实 dev server 的 `just e2e` 终端用例。
- [ ] UI 改动补 `--script` proof 断言，`just check` + `just prove` 全绿。
- [ ] 同步 `docs/07-official-client-development.md` 与 `docs/08-ui-parity-review-checklist.md`。
