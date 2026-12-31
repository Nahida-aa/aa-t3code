# t3code 终端实现（Terminal）

上游事实源（均为本机源码，不靠截图推算）：

- 契约：[terminal.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/terminal.ts)、
  [rpc.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/rpc.ts:624)、
  [terminal.test.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/terminal.test.ts)。
- 客户端运行时：[state/terminal.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/state/terminal.ts)、
  [state/terminalSession.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/state/terminalSession.ts)、
  [state/terminalOutput.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/state/terminalOutput.ts)、
  [mobileTerminalInput.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/mobileTerminalInput.ts)。
- 终端仿真：[terminal-ghostty/src/README.md](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/README.md)、
  [runtime.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/runtime.ts)、
  [core.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/core.ts)、
  [renderer.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/renderer.ts)、
  [surface.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/surface.ts)、
  [keyCodes.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/keyCodes.ts)、
  [links.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/links.ts)、
  [host.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/host.ts)。
- UI：[ThreadTerminalDrawer.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/ThreadTerminalDrawer.tsx)、
  [PersistentThreadTerminals.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/PersistentThreadTerminals.tsx)、
  [ChatTerminalDrawers.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/ChatTerminalDrawers.tsx)、
  [ShellCommandBlock.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/ShellCommandBlock.tsx)、
  [terminal/useThreadTerminalActions.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/terminal/useThreadTerminalActions.ts)、
  [terminal/terminalInputWriter.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/terminal/terminalInputWriter.ts)、
  [terminal/closingTerminals.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/terminal/closingTerminals.ts)、
  [settings/ProviderAuthTerminal.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/ProviderAuthTerminal.tsx)。

本客户端现状：`crates/t3_contracts`、`crates/t3_client`、`crates/t3_ui` 均**尚无 terminal RPC 契约与运行时**；
`grep terminal` 仅命中 `provider_setup.rs` 的 provider auth 终端、`supervisor.rs` 的
`is_terminal()` 状态判定，以及 `connection/session_permissions.rs:48-55` 的
`terminal:read` / `terminal:operate` 权限文案。

## 1. 分层总览

| 层 | 职责 |
| --- | --- |
| `packages/contracts/src/terminal.ts` | RPC 输入/输出 schema、快照截断续传、写分块纯逻辑 |
| `packages/client-runtime/src/state/terminal*.ts` | 订阅、缓冲缓存、重连、增量游标、命令调度、输入写队列 |
| `packages/terminal-ghostty/` | Ghostty WASM VT 解析 + Canvas 渲染 + 键盘/链接/选择 |
| `apps/web/src/components/*Terminal*` | 抽屉/分屏/右面板持久化终端、命令输出壳、项目脚本终端 |

## 2. 契约与协议

`WS_METHODS`（`rpc.ts:624-630, 821`）：

- `terminal.open` → `TerminalSessionSnapshot`（一次性 RPC）
- `terminal.attach` → `TerminalAttachStreamEvent`（stream，可创建/重启会话）
- `terminal.observe` → `TerminalAttachStreamEvent`（stream，只读观察）
- `terminal.write` / `terminal.resize` / `terminal.clear` / `terminal.close`（无 success payload）
- `subscribeTerminalMetadata` → `TerminalMetadataStreamEvent`（stream）

通用约定：

- **终端 ID 由客户端分配**，服务端不分配；`DEFAULT_TERMINAL_ID = "term-1"`。
- `DEFAULT_MAX_TERMINAL_BUFFER_BYTES = 512 * 1024`（服务端只回传该上限内的历史）。
- 所有写/订阅错误为 `TerminalError` 联合 `EnvironmentAuthorizationError`。

### 2.1 输入 schema

| Schema | 关键字段 |
| --- | --- |
| `TerminalOpenInput` | `threadId`、`terminalId`、`cwd`、`worktreePath?`、`cols?`/`rows?`、`env?`、`providerInstanceId?`、`stopOnSettle?` |
| `TerminalObserveInput` | `threadId`、`terminalId`、`supportsSnapshotSequenceState?`、`maxHistoryBytes?`、`afterSequence?`、`sessionGeneration?` |
| `TerminalAttachInput` | 上述 observe 字段 + `cwd?`、`worktreePath?`、`cols?`/`rows?`、`env?`、`providerInstanceId?`、`stopOnSettle?`、`restartIfNotRunning?`、`resume?` |
| `TerminalWriteInput` | `threadId`、`terminalId`、`data`（≤ `TERMINAL_WRITE_MAX_LENGTH = 65536` UTF-16 code units）、`bracketedPaste?`、`plainWrite?`、`binary?`、`reply?`、`expectedPid?` |
| `TerminalResizeInput` | `threadId`、`terminalId`、`cols`、`rows` |
| `TerminalClearInput` | 同 `TerminalSessionInput`（`threadId` + `terminalId`） |
| `TerminalCloseInput` | `threadId`、`terminalId?`、`deleteHistory?` |

`terminal.attach` / `terminal.observe` 的增量游标三件套：`afterSequence` +
`sessionGeneration` + `maxHistoryBytes` + `supportsSnapshotSequenceState`。
快照在重启或 clear 时旋转 `sessionGeneration`，旧游标自动回退全量快照。

### 2.2 快照与事件

`TerminalSessionSnapshot`：`threadId`、`terminalId`、`cwd`、`worktreePath`、
`status`（`starting` / `running` / `exited` / `error`）、`pid`、`history`、
`historySequenceState`（被截断的未完成转义序列的解析器状态）、`exitCode` / `exitSignal`、
`label`、`updatedAt`、`sequence?`、`sessionGeneration?`、`incremental?`、`cols?` / `rows?`、`error?`。

`TerminalAttachStreamEvent`：首帧 `snapshot`，之后 `TerminalEvent` 8 种：

`started` / `output` / `exited` / `closed` / `error` / `cleared`（带 `pendingControlSequence?`）/
`restarted` / `activity`（`hasRunningSubprocess`、`label`，并承载共享 PTY 网格的 `cols?` / `rows?`，
因为老客户端会拒绝未知事件类型）。

`TerminalMetadataStreamEvent`：`snapshot`（`terminals: TerminalSummary[]` + `managerId?`）/
`upsert` / `remove`。`TerminalSummary` 包含 `status`、`pid`、`exitCode` / `exitSignal`、
`hasRunningSubprocess`、`label`、`updatedAt`。

### 2.3 写分块与安全快照截断

- `chunkTerminalWrite`：按 65536 UTF-16 code units 切块，避免切开代理对；
  `terminalWritePhase` 生成 `start` / `continue` / `end`。
- 括号粘贴标记 `TERMINAL_BRACKETED_PASTE_START = "\x1b[200~"` / `END = "\x1b[201~"`；
  `plainWrite` 阶段与 `data.length === 0` 的一致性由 schema filter 校验。
- `binary: true` 时 `data` 每 UTF-16 code unit 对应一字节；`reply: true` 表示这是渲染器对
  DA / DSR / DECRQM 终端查询的应答；`expectedPid` 防止进程已切换后误写粘贴。
- `terminalSequenceStateAfter` / `terminalSequenceEnd` / `skipTerminalSnapshotContinuation` /
  `retainTerminalSnapshotHistory` / `retainedTerminalHistory` 复刻 libghostty-vt 解析器状态机
  （ground / escape / escape-intermediate / CSI / DCS / SOS-PM-APC / OSC、C1 控制、UTF-16 代理），
  确保 512KB 边界截断不会把 ANSI 序列劈开导致后续输出错位。

## 3. client-runtime 状态机

`createTerminalEnvironmentAtoms`：每个环境一套 `observe` / `attach` / `metadata` /
`open` / `write` / `resize` / `clear` / `close` / `createSession`。

- 调度：`lifecycleScheduler` 按 `JSON.stringify([environmentId, threadId])` **串行**；
  `resizeScheduler` 用 `mode: "latest"` 合并；`write` 无 scheduler。
- 缓存：`MAX_CACHED_TERMINAL_BUFFERS = 64` LRU；读缓存时以
  `withoutTerminalQueries` 去掉终端查询串。
- `idleTtlMs: 0`：服务端按每个 attached viewer 调整 PTY 尺寸，视图关闭必须立即 detach。
- `pendingOpens` + `Deferred`：attach 先于 open 的结果到达时等待 pending open，
  避免附加到被替换的旧会话（旧会话的结束会读作 shell 刚退出）。
- `attachLaunchSignature`：规范化 `cwd` / `worktreePath` / `env`（键排序）/ `providerInstanceId` /
  `stopOnSettle` / `restartIfNotRunning`；重订阅相同签名才带 `resume: true`，
  新启动保留 `restartIfNotRunning` 与 `stopOnSettle`。
- `subscribeTerminalBuffer`：`activeAttempt` 过滤旧订阅残留事件；缓存 buffer 不作为权威
  快照先发，等服务端响应；事件经 `applyTerminalAttachStreamEvent` 折叠后写回缓存。
- 增量游标：`sessionGeneration !== null && lastSequence !== null` 时带
  `sessionGeneration` + `afterSequence`。
- `metadataFeed`：`subscribeTerminalMetadata` 用 `Stream.scan` + `Stream.drop(1)`
  丢弃非权威空初始化种子；`snapshotId` 取 `managerId` 或 `Symbol()`。
- `terminalSession.ts`：`TerminalBufferState`、`combineTerminalSessionState`、
  `applyTerminalAttachStreamEvent`、`applyTerminalMetadataStreamEvent`、
  `selectRunningSubprocessTerminalIds`；`terminalOutput.ts` 负责查询串过滤与 replay 文本。
- 权限：`AuthTerminalOperateScope`（`terminal:read` / `terminal:operate`）。

## 4. Ghostty 终端仿真（`packages/terminal-ghostty/`）

README 的核心约束：**共享编译后的 WebAssembly 模块，但每个终端独立实例**；
WASM 内存不可收缩，终端关闭时必须释放实例以回收内存；React 状态不进入渲染循环，
传输留在 client-runtime。web 与 mobile 共享同一上游 revision 与 license
（`native/libghostty-vt/`），构建脚本 `apps/web/scripts/build-libghostty-wasm.sh`。

| 文件 | 内容 |
| --- | --- |
| `vendor/ghostty-vt.wasm` | VT 解析/网格只读资产 |
| `vendor/ghostty-write-pty.wasm` | 键盘输入转 PTY 字节只读资产 |
| `runtime.ts` | `GhosttyRuntime` 解析 WASM 类型布局、`supportsRawRowCells` 批量读 cell 检测、`ptyWriters` |
| `core.ts` | `GhosttyTerminalCore`、`GhosttySnapshot` / `GhosttyCell` / `GhosttyRow` / `GhosttyTheme` / `GhosttyScrollbar` |
| `renderer.ts` | Canvas 2D：`measureGhosttyCell`、`terminalGridSize`、`renderGhosttySnapshot`、`cssColor` |
| `surface.ts` | `GhosttyTerminalSurface`、字体加载与 Nerd Font 符号回退、滚动条、光标闪烁 500ms、链接悬停 250ms、同步输出 500ms 超时兜底、复制/选择/滚轮/触摸、查找高亮、快捷键 |
| `keyCodes.ts` | `ghosttyKeyForEvent` / `ghosttyConsumedMods` / `ghosttyUnshiftedCodepoint` |
| `links.ts` | `extractTerminalLinks`（url / path）、折行拼接 `collectWrappedTerminalLinkLine`、`resolveTerminalLinkTarget` |
| `host.ts` | `GhosttyHost` 抽象 |

字体与常量：`DEFAULT_TERMINAL_FONT_SIZE = 12`（6–32）、`CONTENT_PADDING = 4`、
`MIN_SCROLLBAR_THUMB_HEIGHT = 18`、`CURSOR_BLINK_INTERVAL_MS = 500`、
`TERMINAL_LINK_HOVER_DELAY_MS = 250`、`SYNCHRONIZED_OUTPUT_RENDER_TIMEOUT_MS = 500`；
随包附带 MIT 许可的 symbols-only Nerd Font 用于 prompt 字形。

## 5. UI 形态与交互

- `ThreadTerminalDrawer.tsx`（2335 行）：聊天区下方终端抽屉，支持水平/垂直分屏、
  新终端、切换、关闭确认；导出 `TerminalViewport`，被 `WelcomePage.tsx:1636` 复用。
- `PersistentThreadTerminals.tsx` / `PersistentThreadTerminalPanel`：
  右面板中的持久化终端，按 thread + 环境隔离；`projectScriptTerminal.ts` 负责复用项目脚本终端。
- `ChatTerminalDrawers.tsx`、`ShellCommandBlock.tsx`、`TerminalContextInlineChip.tsx`、
  `ComposerPendingTerminalContexts.tsx`：时间线命令输出、终端上下文 chip 与 composer 导入。
- 纯逻辑辅助：`cycleThreadTerminal.ts`、`terminalCloseConfirm.ts`、`terminalCloseShortcut.ts`、
  `revealThreadTerminal.ts`、`terminalFocus.ts`、`closingTerminals.ts`、`terminalInputWriter.ts`、
  `useThreadTerminalActions.ts`。
- `settings/ProviderAuthTerminal.tsx`、`SettingsFontPreviews.tsx` 复用 `GhosttyTerminalSurface`。

## 6. 与当前 Rust 客户端的关系

`docs/README.md` 与 [04-commands-and-diffs.md](/home/aa/repos/ade_ls/aa-t3code/docs/04-commands-and-diffs.md)
已把 terminal RPC 列为按需 RPC 之一，但实现尚未开始。
Rune 端没有 xterm/Ghostty Canvas 渲染器，因此终端对齐需要同时解决
契约/状态机（可放 `t3_contracts` / `t3_client`）与渲染后端（Rune 原生或内嵌 WASM），
具体方案见 [todo.md](./todo.md)。
