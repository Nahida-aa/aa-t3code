# 终端运行时与渲染后端能力

上游事实源：

- [client-runtime/src/state/terminal.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/state/terminal.ts)、
  [terminalSession.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/state/terminalSession.ts)、
  [terminalOutput.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/state/terminalOutput.ts)、
  [rpc/client.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/rpc/client.ts:95)、
  [mobileTerminalInput.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/mobileTerminalInput.ts)。
- [terminal-ghostty/src/README.md](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/README.md)、
  [runtime.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/runtime.ts)、
  [core.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/core.ts)、
  [renderer.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/renderer.ts)、
  [surface.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/surface.ts)、
  [keyCodes.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/keyCodes.ts)、
  [links.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/links.ts)、
  [host.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/host.ts)。

契约字段见 [data-model.md](./data-model.md)。

## 1. client-runtime 原子与调度

`createTerminalEnvironmentAtoms(runtime)` 为每个环境返回：
`observe`、`attach`、`metadata` / `metadataFeed`、`open`、`write`、`resize`、
`clear`、`close`、`createSession`。

| 能力 | 实现 |
| --- | --- |
| 生命周期串行 | `lifecycleScheduler` + `concurrency: { mode: "serial", key: terminalThreadKey }`，key 为 `JSON.stringify([environmentId, threadId])`；作用于 `open` / `clear` / `close` |
| resize 合并 | `resizeScheduler` + `{ mode: "latest", key: terminalSessionKey }` |
| `write` | 无 scheduler，直接 RPC |
| 会话缓存 | `MAX_CACHED_TERMINAL_BUFFERS = 64` LRU，key 为 `[environmentId, threadId, terminalId]`；`version === 0` 或 `status === "closed"` 不缓存；读缓存时用 `withoutTerminalQueries` 过滤查询串 |
| 即时 detach | `observe` 与 `attach` 的 `idleTtlMs: 0`——服务端按每个 attached viewer 调整 PTY 尺寸，视图关闭必须立刻断开 |

### 1.1 订阅缓冲

`subscribeTerminalBuffer(cacheKey, resumable, buildInput, subscribeAttempts, options)`：

- `latest` 从 `resumable` 或 `nextTerminalAttachSeedState()` 开始；
  `activeAttempt` 过滤被替换订阅的残留事件（重连不会把旧 attempt 事件应用到新 `latest`）。
- 每个事件经 `applyTerminalAttachStreamEvent(latest, event)` 折叠并写回缓存。
- `resumable === undefined` 时先发一次当前 `latest` 再接更新；有 resumable 时不把缓存的
  detach 前 buffer 当权威快照先发，等服务端响应。
- 增量游标 `incrementalCursor(buffer)`：`sessionGeneration !== null && lastSequence !== null`
  时提供 `sessionGeneration` + `afterSequence`。

### 1.2 open / attach 竞态与 resume

- `pendingOpens: Map<key, Set<Deferred<void>>>`：attach 在 open 返回前到达时，
  先用 `awaitPendingOpens(cacheKey)` 等待，避免附加到即将被 open 替换的旧会话
  （旧会话的 `exited` 会被误读为 shell 刚退出）。
- `attachLaunchSignature(input)`：规范化 `cwd`、`worktreePath`、`env`（键排序）、
  `providerInstanceId`、`stopOnSettle`、`restartIfNotRunning`。
  - 首次未应答的 attach 原样重试，保留 `restartIfNotRunning` / `stopOnSettle` 以创建或配置 shell；
  - 仅当已有 resumable、签名一致、且不是「`restartIfNotRunning` 而会话已停」时才带 `resume: true`；
  - `onReply` 在首帧响应时把 `replied` 置真。
- `observe` / `attach` 均带 `maxHistoryBytes: DEFAULT_MAX_TERMINAL_BUFFER_BYTES`
  和 `supportsSnapshotSequenceState: true`。

### 1.3 元数据

`metadataFeed` 订阅 `subscribeTerminalMetadata`，`Stream.scan` 累积
`{ terminals, snapshotId }`，`Stream.drop(1)` 丢弃非权威空种子；
`snapshotId` 在 `event.type === "snapshot"` 时取 `managerId ?? Symbol()`。
`metadata` 通过 `Atom.mapResult` 暴露 `TerminalSummary[]`。

### 1.4 缓冲与输出纯逻辑

| 文件 | 导出 |
| --- | --- |
| `terminalSession.ts` | `TerminalGrid`、`TerminalSessionState`、`TerminalBufferState`、`KnownTerminalSession`、`selectRunningSubprocessTerminalIds`、`EMPTY_TERMINAL_BUFFER_STATE`、`EMPTY_TERMINAL_SESSION_STATE`、`nextTerminalAttachSeedState`、`combineTerminalSessionState`、`applyTerminalAttachStreamEvent`、`applyTerminalMetadataStreamEvent` |
| `terminalOutput.ts` | `TerminalOutputChunk` / `State` / `Cursor`、`INITIAL_TERMINAL_OUTPUT_CURSOR`、`EMPTY_TERMINAL_OUTPUT_STATE`、`withoutTerminalQueries`、`terminalOutputReplay`、`terminalOutputText`、`readTerminalOutputUpdate` |

### 1.5 权限

`AuthTerminalOperateScope`：`terminal:read`（查看已有输出与状态）、
`terminal:operate`（创建终端并向运行中的 shell 发送输入），
对应 Rust `crates/t3_client/src/connection/session_permissions.rs:48-55`。

## 2. Ghostty WASM 终端仿真

`packages/terminal-ghostty` 的 README 三条核心约束：

1. **共享编译后的 WebAssembly 模块，每个终端独立实例**：两份只读资产
   `vendor/ghostty-vt.wasm` 与 `vendor/ghostty-write-pty.wasm`。
2. **WASM 内存不可收缩**：终端关闭时释放实例以回收内存。
3. **React 状态不进入渲染循环，传输留在 client-runtime**。

Web 与 mobile 共享同一上游 revision 与 license（`native/libghostty-vt/`），
由 `apps/web/scripts/build-libghostty-wasm.sh` 从仓库根重建；
`apps/web/src/terminal/ghostty/` 的测试校验嵌入式 revision 与 ABI。
随包附带 MIT 许可的 symbols-only Nerd Font 用于 prompt 字形。

| 文件 | 能力 |
| --- | --- |
| `runtime.ts` | `GhosttyRuntime` 解析 WASM 类型布局（struct/union/enum 字段偏移）；`supportsRawRowCells` 检测 `ghostty_render_state_row_cells_select` 与 `GhosttyCell` packed u64 布局以启用批量读 cell；`ptyWriters` 管理写回调；`TERMINAL_OPT_USERDATA = 1`、`TERMINAL_OPT_WRITE_PTY = 2` |
| `core.ts` | `GhosttyTerminalCore`、`GhosttyColor` / `GhosttyTheme` / `GhosttyCell` / `GhosttyRow` / `GhosttySnapshot` / `GhosttySelectionRange` / `GhosttyScrollbar` / `GhosttyMouseInput`、`ghosttyColorsEqual` |
| `renderer.ts` | Canvas 2D：`cssColor`、`measureGhosttyCell`、`terminalGridSize`、`renderGhosttySnapshot`（按 `GhosttyCellRange` 增量绘制） |
| `surface.ts` | `GhosttyTerminalSurface`、隐藏 textarea 输入、字体加载与 Nerd Font 符号回退、滚动条、选择/复制、光标闪烁、查找高亮、链接悬停、滚轮/触摸滚动 |
| `keyCodes.ts` | `ghosttyKeyForCode` / `ghosttyKeyForEvent` / `ghosttyConsumedMods` / `ghosttyUnshiftedCodepoint` |
| `links.ts` | `extractTerminalLinks`（`url` / `path`）、`isTerminalUrl`、`resolveTerminalLinkTarget`、`collectWrappedTerminalLinkLine`（折行拼接）、`isTerminalLinkActivation` |
| `host.ts` | `GhosttyHost` / `defaultGhosttyHost` / `resolveGhosttyHost` |

关键常量（`surface.ts:29-52`）：

| 常量 | 值 |
| --- | --- |
| `DEFAULT_TERMINAL_FONT_SIZE` | `12`（范围 6–32） |
| `CONTENT_PADDING` | `4` |
| `MIN_SCROLLBAR_THUMB_HEIGHT` | `18` |
| `CURSOR_BLINK_INTERVAL_MS` | `500` |
| `TERMINAL_LINK_HOVER_DELAY_MS` | `250` |
| `SYNCHRONIZED_OUTPUT_RENDER_TIMEOUT_MS` | `500`（未终止的 synchronized update 兜底，避免冻结最后一帧） |
| `TERMINAL_FONT_LOAD_TEXT` | `"iMW0@# ."`（4 种字重/斜体变体预加载） |

`surface.ts` 还有纯逻辑：`terminalContentOriginY`、`terminalLinkAtPositionWithRange`、
`isTerminalCopyShortcut`、`primeTerminalCopyInput`、`clearPrimedTerminalCopyInput`、
`applyTerminalCopyEvent`、`isTerminalCompositionKey`、`resolveTerminalMouseData`、
`terminalWheelDeltaRows`、`terminalSelectionAutoscrollRows`、
`advanceTerminalSelectionClickSequence`（单击/双击/三击选择）。

## 3. Rune 侧渲染路径（已定）

已确认采用 [opencode-terminal-reference.md](./opencode-terminal-reference.md) 的方案：
**原生 `libghostty-vt` v1.4.0 静态 C 库 + 受控 FFI**（`crates/t3_terminal`），
**Rune `canvas()` 逐 cell 渲染**（`t3_ui`），与 t3code server 的 `terminalSequenceStateAfter`
解析器状态天然一致。unsafe 严格限制在 `crates/t3_terminal` 内。

起步阶段仍需补齐：每终端实例隔离与关闭释放、字符网格测量、键盘编码、选择与链接命中，
才能覆盖 [components.md](./components.md) 的 UI 形态；实现清单见 [todo.md](./todo.md) §3–4。
