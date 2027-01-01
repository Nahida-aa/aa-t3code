# 终端契约与数据模型

上游事实源：[terminal.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/terminal.ts)、
[rpc.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/rpc.ts:624)、
[terminal.test.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/terminal.test.ts)。
本文件是 `crates/t3_contracts` 的直接规格，不含 UI 与运行时调度（见
[capabilities.md](./capabilities.md) 与 [components.md](./components.md)）。

## 1. 常量与通用约定

| 常量 | 值 | 含义 |
| --- | --- | --- |
| `DEFAULT_TERMINAL_ID` | `"term-1"` | 默认终端 id |
| `DEFAULT_MAX_TERMINAL_BUFFER_BYTES` | `512 * 1024` | 服务端历史上限；客户端请求快照的默认 `maxHistoryBytes` |
| `TERMINAL_WRITE_MAX_LENGTH` | `65536` | 单次 `terminal.write` 的 `data` 上限（UTF-16 code units） |
| `TERMINAL_BRACKETED_PASTE_START` | `"\x1b[200~"` | 括号粘贴开始 |
| `TERMINAL_BRACKETED_PASTE_END` | `"\x1b[201~"` | 括号粘贴结束 |
| `TERMINAL_SEQUENCE_GROUND` | `0` | libghostty-vt 解析器 ground 状态 |

- **终端 ID 由客户端分配**，服务端不分配。
- 所有终端 RPC 的错误为 `TerminalError` 联合 `EnvironmentAuthorizationError`。

## 2. RPC 方法

`WS_METHODS`（`rpc.ts:624-630, 821`）：

| 方法 | 方法名 | payload | 返回 |
| --- | --- | --- | --- |
| `terminalOpen` | `terminal.open` | `TerminalOpenInput` | `TerminalSessionSnapshot` |
| `terminalAttach` | `terminal.attach` | `TerminalAttachInput` | stream `TerminalAttachStreamEvent` |
| `terminalObserve` | `terminal.observe` | `TerminalObserveInput` | stream `TerminalAttachStreamEvent` |
| `terminalWrite` | `terminal.write` | `TerminalWriteInput` | 无 |
| `terminalResize` | `terminal.resize` | `TerminalResizeInput` | 无 |
| `terminalClear` | `terminal.clear` | `TerminalClearInput` | 无 |
| `terminalClose` | `terminal.close` | `TerminalCloseInput` | 无 |
| `subscribeTerminalMetadata` | `subscribeTerminalMetadata` | `{}` | stream `TerminalMetadataStreamEvent` |

`attach` 与 `observe` 的关键区别：`attach` 能创建/重启会话（带 `cwd`、`env`、
`restartIfNotRunning`、`resume`），`observe` 只读查看已有会话。二者共享增量游标字段。

## 3. 输入 schema

### 3.1 会话标识

- `TerminalThreadInput`：`{ threadId: TrimmedNonEmptyString }`
- `TerminalSessionInput`：`{ threadId, terminalId }`（`TerminalIdSchema`）

### 3.2 `TerminalOpenInput`

`TerminalSessionInput` + `cwd: NonBlankString` + 可选
`worktreePath: string | null`、`cols`、`rows`、`env: Record<string, string>`、
`providerInstanceId`、`stopOnSettle: boolean`。

### 3.3 `TerminalObserveInput`

`TerminalSessionInput` + 可选：

| 字段 | 含义 |
| --- | --- |
| `supportsSnapshotSequenceState?: boolean` | 客户端能否消费 `historySequenceState` 跳过被丢弃前缀 |
| `maxHistoryBytes?: int >= 0` | 客户端保留的历史上限，老服务端忽略 |
| `afterSequence?: int >= 0` | 增量 attach 游标，老服务端返回全量快照 |
| `sessionGeneration?: string`（≤128） | 游标所属会话代次，不匹配时回退全量快照 |

### 3.4 `TerminalAttachInput`

`TerminalObserveInput` + 可选 `cwd`、`worktreePath`、`cols`、`rows`、`env`、
`providerInstanceId`、`stopOnSettle`、`restartIfNotRunning`、`resume`。

`resume` 保留已停止终端；未知 ID 在服务端重启后恢复。

### 3.5 `TerminalWriteInput`

`TerminalSessionInput` + `data: string`（≤ 65536）+ 可选：

| 字段 | 含义 |
| --- | --- |
| `bracketedPaste?: "start" \| "continue" \| "end" \| "abort"` | 括号粘贴阶段 |
| `plainWrite?: "start" \| "continue" \| "end" \| "abort"` | 普通粘贴阶段 |
| `binary?: boolean` | `data` 每 UTF-16 code unit 对应一字节；老服务端按 UTF-8 文本写 |
| `reply?: boolean` | 渲染器对 DA / DSR / DECRQM 终端查询的应答，服务端转发其中一个 viewer 的回复 |
| `expectedPid?: int > 0` | 若拥有粘贴的进程已变更则拒绝写入 |

schema filter 约束：`(plainWrite === "abort") === (data.length === 0)`。

### 3.6 `TerminalResizeInput` / `TerminalClearInput` / `TerminalCloseInput`

- `TerminalResizeInput`：`TerminalSessionInput` + `cols` + `rows`
- `TerminalClearInput`：`TerminalSessionInput`
- `TerminalCloseInput`：`TerminalThreadInput` + 可选 `terminalId?: TerminalId`、
  `deleteHistory?: boolean`

## 4. 快照与流事件

### 4.1 `TerminalSessionSnapshot`

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `threadId` / `terminalId` | nonempty string | 会话标识 |
| `cwd` | nonempty string | 工作目录 |
| `worktreePath` | `string \| null` | worktree 路径 |
| `status` | `"starting" \| "running" \| "exited" \| "error"` | 会话状态 |
| `pid` | `int > 0 \| null` | 进程 pid |
| `supportsConditionalWrites?` | boolean | 是否支持 `expectedPid` 条件写 |
| `history` | string | 历史输出（≤ `maxHistoryBytes`） |
| `historySequenceState?` | int（1 .. `(0xdbff << 3) \| SEQUENCE_OSC`） | 被截断的未完成转义序列的解析器状态 |
| `exitCode` / `exitSignal` | `int \| null` | 退出信息 |
| `label` | string（≤128） | 会话标签 |
| `updatedAt` | string | 更新时间 |
| `sequence?` | `int >= 0` | 输出序号，用于增量游标 |
| `sessionGeneration?` | string（≤128） | 重启或 clear 时旋转，使旧游标回退全量快照 |
| `incremental?` | boolean | `history` 仅含 `afterSequence` 之后的输出 |
| `cols?` / `rows?` | int | 渲染器应绘制的共享 PTY 网格 |
| `error?` | nonempty string | shell 启动失败原因，后续 attach 可见 |

### 4.2 `TerminalAttachStreamEvent`

首帧为 `{ type: "snapshot", snapshot }`，其余为 `TerminalEvent` 8 种。
公共字段：`threadId`、`terminalId`、`sequence?`。

| `type` | 附加字段 | 说明 |
| --- | --- | --- |
| `started` | `snapshot` | 会话启动 |
| `output` | `data: string` | 增量输出 |
| `exited` | `exitCode`、`exitSignal` | 进程退出 |
| `closed` | — | 会话关闭 |
| `error` | `message: nonempty string` | 错误 |
| `cleared` | `pendingControlSequence?: string` | 清屏，保留未完成的转义序列 |
| `restarted` | `snapshot` | 会话重启 |
| `activity` | `hasRunningSubprocess`、`label`（≤128）、`cols?`、`rows?` | 活动状态；共享 PTY 网格变更搭车此事件，因老客户端拒绝未知事件类型 |

### 4.3 `TerminalMetadataStreamEvent` 与 `TerminalSummary`

`TerminalSummary`：`threadId`、`terminalId`、`cwd`、`worktreePath`、`status`、`pid`、
`exitCode`、`exitSignal`、`hasRunningSubprocess`、`label`（≤128）、`updatedAt`。

`TerminalMetadataStreamEvent`：`snapshot`（`terminals: TerminalSummary[]`、`managerId?`）、
`upsert`（`terminal: TerminalSummary`）、`remove`（`threadId`、`terminalId`）。

### 4.4 `TerminalError`

Tagged error 联合：`TerminalCwdNotFoundError`、`TerminalCwdNotDirectoryError`、
`TerminalCwdStatError`、`TerminalHistoryError`、`TerminalSessionLookupError`、
`TerminalProviderInstanceNotFoundError`、`TerminalProviderEnvironmentError`、
`TerminalNotRunningError`、`TerminalWriteError`、`TerminalResizeError`、
`TerminalProcessChangedError`。

## 5. 写分块与快照截断安全（纯逻辑）

### 5.1 写分块

`chunkTerminalWrite(data)`：按 `TERMINAL_WRITE_MAX_LENGTH` 切块，
若切点落在高位代理（0xD800–0xDBFF）前则回退一格，避免拆开代理对。
`terminalWritePhase(index, count)`：`count <= 1` 返回 `undefined`，
否则首块 `"start"`、末块 `"end"`、中间 `"continue"`。

### 5.2 转义序列解析器状态机

`nextTerminalSequenceState` 复刻 libghostty-vt 解析器状态：

- `TERMINAL_SEQUENCE_GROUND = 0`、`SEQUENCE_ESCAPE = 1`、
  `SEQUENCE_ESCAPE_INTERMEDIATE = 2`、`SEQUENCE_CSI = 3`、`SEQUENCE_DCS = 4`、
  `SEQUENCE_SOS_PM_APC = 5`、`SEQUENCE_OSC = 6`。
- 高位 3 位以上的 bit 保存等待配对的 UTF-16 高位代理。
- `0x1b` 从任意状态进入 `SEQUENCE_ESCAPE`；`0x18`/`0x1a` 回到 ground。
- ground 之外按 UTF-8 字节逐个解析；0x80–0x9F 的续字节被当作 C1 控制：
  `0x9d` → OSC，`0x90` → DCS，`0x9b` → CSI，`0x98` 或 `>= 0x9e` → SOS/PM/APC，
  其余回到 ground 并回调 `onC1ReturnToGround`。
- CSI 内 `0x00–0x0F` 到达即执行，因此丢弃 CSI 时需保留这些已执行字符。

对外纯函数：

| 函数 | 说明 |
| --- | --- |
| `terminalSequenceStateAfter(state, text, start?, end?)` | 文本切片后的解析器状态；因 ESC 可从任意状态进入，只从最后一个 ESC 起算 |
| `terminalSequenceEnd(state, text)` | 从 `state` 起首次回到 ground 的下标 |
| `skipTerminalSnapshotContinuation(state, data)` | 从被截断的续传数据中跳过不可重放的前缀，返回 `{ data, state, ... }` |
| `retainedTerminalHistory(text, maxBytes)` | 按字节上限保留合法历史尾巴 |
| `retainTerminalSnapshotHistory(text, maxBytes, state?)` | 返回 `{ history, state }`，含截断后的解析器状态 |

解码器使用 `TextDecoder("utf-8", { ignoreBOM: true })`：
保留块边界处的 BOM 是终端数据，不是编码标记。
`terminal.test.ts` 覆盖 CSI/OSC 截断、C1 回退、代理对、括号粘贴与写分块用例。
