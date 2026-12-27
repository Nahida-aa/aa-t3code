# 5. 对 Rust/Rune 客户端的落地笔记

结合本仓库目标（Rune 原生 GUI 直连 t3code server）与上文源码事实。

## 5.1 最小可用协议闭环

按启动顺序：

1. 解析连接目标（本地 server 的 HTTP/WS 地址或从配对获得 bearer ticket），
   拼出 `ws://.../ws?orchestrationProtocol=2&clientCapabilities=...&frameParts=1&ackWindow=4`。
2. 建立 `effect/rpc` JSON 会话，先订阅 `server.subscribeConfig`，等初始 `snapshot` 就绪；
   解析 `environment.descriptor`（`environmentId`、`capabilities`、`alwaysOn`、`orchestrationProtocolVersion`）、
   `auth`、`cwd`、`providers`、`settings`。
3. 订阅 `orchestration.subscribeShell`（从 `eventLogId` 开始，无 `afterSequence` → 拿全量 snapshot），
   渲染项目与线程列表。
4. 用户打开线程时订阅 `orchestration.subscribeThread`（开 `acceptTextDeltas`），
   消费 `snapshot` 建立本地 projection，再按 `sequence` 应用 `event` 与 `text-delta`。
5. 需要 diff 时调用 `orchestration.getTurnDiff` / `getFullThreadDiff`，
   用 unified patch 喂给 `rune_kit::diff::parse` + `DiffView`。
6. 需要终端时 `terminal.attach`（stream）+ `terminal.write` / `resize`；VTE 解析沿用现有
   `aa_terminal_core`（alacritty_terminal）或参考 opencode 的 Ghostty-VT。
7. 用户操作时 `orchestration.dispatchCommand`，带上新生成的 `commandId`（UUID），
   不等待副作用完成，以流中的投影更新为准。

## 5.2 必须内建的机制

| 机制 | 来源 | 说明 |
| --- | --- | --- |
| 唯一重连 owner | `connection/supervisor.ts` | 一个 environment 一个 supervisor；退避 jitter 1s→300s；优先探针而非直接重连 |
| `(sequence, eventLogId)` 游标 | `09_connection-runtime.md` | 成对持久化；server 不认识就回 snapshot |
| 状态与游标原子提交 | 同上 | 取消不得推进游标；旧 scope 不覆盖新 scope |
| 部分 shell 快照 | 同上 | 缺行不等于删除；仅 `thread.removed` 且 `deleted` 才证明删除 |
| HTTP 与 socket 授权分离 | 同上 | HTTP 刷新失败不拆健康 socket；socket 就地续期 |
| Command receipt 幂等 | `01_architecture.md` | `commandId` 由客户端生成；重连不自动重放 mutation |
| 帧分块与心跳 | `socketFrameParts.ts`、`rpc/session.ts` | `\u001e` 前缀 48KiB 分段，5s ping / 15s 超时，byte-windowed Ack |
| 认证 scope 模型 | `04_environment-auth.md` | 短期 `wsTicket`，每个 RPC 按 scope 鉴权；DPoP 不能回退 bearer |

## 5.3 建议的 Rust 分层（对齐 aa-audio-edit 的独立 workspace 范式）

```
<repo>/
  apps/t3code/             # Rune AppSpec + 按功能模块拆的视图与交互
  crates/t3_protocol/      # WS 帧、effect/rpc JSON 消息、分块、Ping/Pong、重连监管
  crates/t3_contracts/     # 手写/代码生成的 serde 类型：ServerConfig、ShellStreamItem、
                           # ThreadStreamItem、ThreadProjection、Command、TerminalEvent...
  crates/t3_client/        # 连接管理、订阅状态机、projection reducer、缓存与游标
  crates/t3_core/          # 纯逻辑（无 GUI / 无网络），可单测
```

- `t3_protocol` 与 `t3_contracts` 不依赖 Rune，可独立测试。
- `effect/rpc` 的线格式必须从 effect 4.2.2 源码或实际抓包确认后再定 `t3_protocol` 的枚举；
  目前本仓库只确认了 JSON 序列化与 `Ping`/`Pong` 帧、以及 `\u001e` 分块规则。
- 与 Rune 的关系：Rune 端只消费 `t3_client` 的 projection 和 channel 消息，
  不把网络与状态机写进 view 代码。

## 5.4 与已研究的 Rune / opencode 组件的对接

- **Diff**：`rune_kit::diff::parse` 直接吃 `getTurnDiff` 返回的 patch；`DiffView` 提供统一/分屏、
  词级高亮、语法色、折叠、行选区与批注。因此 aa-stack 的 `aa_buffer_diff_core`、
  `aa_streaming_diff_core`、`aa_editor_iced` 在 Rune 路线下不是必需路径。
- **语法高亮**：`rune-highlights`（190 语言，Zed capture name）优于我们只内置 2 门语言的 `aa_syntax_core`。
- **Terminal**：`terminal.attach` 的 `history` 是带 ANSI 的文本；
  `aa_terminal_core` 的 alacritty_terminal/VTE 解析可直接用于建 grid，
  `terminal.ts` 里的 `terminalSequenceStateAfter` 可作为 `historySequenceState` 的参考实现。
- **App shell**：`rune_kit::shell`（SplitView / Sidebar / Toolbar / Page）对应 t3code 的
  thread sidebar + chat + right panel 布局；`rune_kit::markdown` 可渲染 assistant 消息。
- **Agent 自查**：Rune headless 渲染 PNG + dump element tree + 脚本化输入，
  可以直接对 t3code 界面做端到端验证（对 iced 路线这是一个显著优势）。

## 5.5 风险与待核实清单

1. **effect/rpc 帧细节**：需拿 effect 4.2.2 的 `RpcSerialization.layerJson` / `RpcServer.makeProtocolWithHttpEffectWebsocket`
   源码或实际抓包，确认 request、response、stream chunk、interrupt、error 的 JSON 形状与字段。
   这是 Rust 客户端落地的第一号阻塞点。
2. **本地 server 的认证入口**：需确认本地 `t3` server 启动后的 bootstrap 凭据位置以及
   `/ws` 与 HTTP 的路径/端口；配对流程与 `wsTicket` 铸造接口也要对照 `apps/server/src/auth/` 核实。
3. **订阅 opt-in 组合**：先用最小集合（不启用 compact/bounded/pruned/deferred），
   等 projection reducer 稳定后再逐步开启以省带宽。
4. **httpSnapshotFallback**：`subscribeShell` 无法回放时返回 `snapshot-required`，
   必须实现对应 HTTP 快照端点再重新订阅，否则断线时间稍长就卡住。
5. **server 版本演进**：`ORCHESTRATION_PROTOCOL_VERSION = 2`；
   协议版本与 `ServerConfig.capabilities` 的 opt-in 标记是兼容性的主要抓手。
6. **Rune rev 统一**：opencode desktop pin `591bc516d500b169855c176a50eab40f38c11dec`，
   aa-audio-edit 与本地 rune 克隆 HEAD 均为 `fe9b5cfd5409a32d66958d3ecad4645197ae2c75`；
   Rune 要求所有 rune 系列 crate 使用同一 URL + 同一 rev，新项目建议统一后者并独立 workspace。
