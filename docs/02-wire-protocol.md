# 2. Wire 协议：WebSocket、effect/rpc、分块与心跳

## 2.1 端点与握手

- WS 路由：`GET /ws`，注册于 [apps/server/src/ws.ts:5186](/home/aa/repos/ade_ls/learn_ls/t3code/apps/server/src/ws.ts:5186)。
  客户端 `rpcSocketUrl` 在 base URL 的 pathname 为 `/` 或空时补 `/ws`
  （[authorization/remote.ts:303](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/authorization/remote.ts:303)）。
- **强制协商参数**：`orchestrationProtocol=2`
  （[environment.ts:14](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/environment.ts:14)）。
  缺失或不匹配返回 HTTP 426 `orchestration_protocol_incompatible`
  （[ws.ts:1452](/home/aa/repos/ade_ls/learn_ls/t3code/apps/server/src/ws.ts:1452)、[ws.ts:5192](/home/aa/repos/ade_ls/learn_ls/t3code/apps/server/src/ws.ts:5192)）。
  旧 server 没有 negotiation，descriptor 中 `orchestrationProtocolVersion ?? 1`，
  客户端据此阻断连接（[connection/compatibility.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/connection/compatibility.ts)）。
- 其他查询参数：
  - `clientCapabilities`：逗号分隔的 wire shape 开关；当前有 `settingsSecretReferences`、`httpUsageLimitSources`
    （[ws.ts:1458](/home/aa/repos/ade_ls/learn_ls/t3code/apps/server/src/ws.ts:1458)）。
  - `frameParts`：启用大帧分块（server 端 `splitLargeSocketFrames`）。
  - `ackWindow`：1..4，默认 1/4（server 解析见 `parseSocketAckWindow`，client 见 `resolveAckWindow`）。
  - `wsTicket`、`dpop`：远程认证票据与证明。
  - analytics 参数：surface / version / os 等（`readClientAnalyticsProps`）。

认证流程在 [ws.ts:5205](/home/aa/repos/ade_ls/learn_ls/t3code/apps/server/src/ws.ts:5205)：
`serverAuth.authenticateWebSocketUpgrade(request, "rpc")` → 构造 `RpcAuthorization.layer(session.scopes, ...)` →
`RpcServer.makeProtocolWithHttpEffectWebsocket` + `RpcSerialization.layerJson`。
session 失效时 `sessions.awaitInvalidation` 会直接结束该 socket。

## 2.2 RPC 帧格式

协议栈是 `effect@4.2.2` 的 `effect/rpc` + `RpcSerialization.layerJson`
（[pnpm-workspace.yaml:85](/home/aa/repos/ade_ls/learn_ls/t3code/pnpm-workspace.yaml:85)，
[client-runtime/src/rpc/protocol.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/rpc/protocol.ts)）。
WS 上传输的是 JSON 字符串帧，帧级心跳使用 `{"_tag":"Ping"}` / `{"_tag":"Pong"}`
（[rpc/session.ts:74](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/rpc/session.ts:74)、
[shared/socketFrameParts.ts:39](/home/aa/repos/ade_ls/learn_ls/t3code/packages/shared/socketFrameParts.ts:39)）。

### `effect/rpc` 精确线格式

源码在 t3code 的 vendored effect 克隆 `/home/aa/repos/ade_ls/learn_ls/t3code/.repos/effect`
（`fb3857f198b`），核心是 [RpcMessage.ts](/home/aa/repos/ade_ls/learn_ls/t3code/.repos/effect/packages/effect/src/rpc/RpcMessage.ts)
与 [RpcSerialization.ts](/home/aa/repos/ade_ls/learn_ls/t3code/.repos/effect/packages/effect/src/rpc/RpcSerialization.ts)。
server 与 client 均使用 `RpcSerialization.layerJson`（[ws.ts:5277](/home/aa/repos/ade_ls/learn_ls/t3code/apps/server/src/ws.ts:5277)、
[session.ts:703](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/rpc/session.ts:703)）：
WS 帧是单个 JSON 对象或 JSON 数组（batch），`contentType: "application/json"`，
payload / values / exit / defect 这些「hole」用 `Schema.toCodecJson` 编成普通 JSON 值。

客户端 → server（`FromClientEncoded`）：

| `_tag` | 字段 | 说明 |
| --- | --- | --- |
| `Request` | `id: string \| number`, `tag: string`, `payload: JSON`, `headers: [[string, string]]`, `isNotification?: true`, `discard?: true`, `traceId?`, `spanId?`, `sampled?` | `tag` 即 `WS_METHODS` 里的字符串方法名，`payload` 是该方法的 input 对象 |
| `Ack` | `requestId: string \| number` | 流式 chunk 的逐条确认（byte-windowed 限速） |
| `Interrupt` | `requestId: string \| number` | 取消在途请求（`EncodedSchema` 里仅有 requestId；decoded 形式还带 `interruptors`） |
| `Ping` | — | 5s 心跳 |
| `Eof` | — | 结束当前输入 |

server → 客户端（`FromServerEncoded`）：

| `_tag` | 字段 | 说明 |
| --- | --- | --- |
| `Chunk` | `requestId: string \| number`, `values: JSON[]` | 非空 stream chunk 批次；订阅的快照 / event / text-delta 都在这里 |
| `Exit` | `requestId: string \| number`, `exit: ExitEncoded` | 请求终结 |
| `Defect` | `defect: JSON` | 协议级 defect |
| `Pong` | — | 心跳回应，以及分块传输时每段注入的存活帧 |
| `ClientProtocolError` | `error`, `requestIds?: (string \| number)[]` | 本地生成，非服务器下发 |

`ExitEncoded`（[RpcMessage.ts:294](/home/aa/repos/ade_ls/learn_ls/t3code/.repos/effect/packages/effect/src/rpc/RpcMessage.ts:294)）：

- `{"_tag":"Success","value": <JSON>}`
- `{"_tag":"Failure","cause": [ {"_tag":"Fail","error": <JSON>} | {"_tag":"Die","defect": <JSON>} | {"_tag":"Interrupt","fiberId": number|null} ]}`

`RpcMessage.EncodedSchema` 里 `payload` / `values` / `exit` / `defect` 的类型标为 `Uint8Array`，
但那只是「已编码的 hole」抽象类型；`RpcSerialization.json` 的 `codecFor` 为 `Schema.toCodecJson`，
实际线上就是上述 JSON 值。注意 `EncodedSchema` 不含 `ClientProtocolError`（客户端本地构造）。

### 大帧分块（`packages/shared/src/socketFrameParts.ts`）

- `frameParts` opt-in；server 把超过 `SOCKET_FRAME_PART_BYTES = 48 * 1024` 的字符串帧拆成连续 WS message。
- 除最后一段外，每段前缀是记录分隔符 `\u001e`（0x1E），JSON 不会以它开头。
- 按 **UTF-8 字节**切分且不切在 surrogate pair 中间；每收到一段客户端注入 `{"_tag":"Pong"}` 作为存活帧，
  避免 12s 的分段传输被 15s liveness 超时误判。
- `terminalAttach` / `terminalObserve` 是 byte-windowed stream，Ack 1-for-1 限速，避免 PTY 洪泛。

### 心跳与存活

- client ping 间隔 5s，无帧容忍 15s（`PING_TIMEOUT`），空闲时才 ping 并跨 socket 合并唤醒以减少无线电唤醒
  （[rpc/session.ts:66-76](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/rpc/session.ts:66)）。
- 建连超时 15s、同步超时 75s、连接探针 15s / 快速 3s / 长挂起恢复 1500ms、恢复替换竞速 150ms
  （[connection/supervisor.ts:49-81](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/connection/supervisor.ts:49)）。

## 2.3 方法清单（按用途）

全部定义见 [packages/contracts/src/rpc.ts:546](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/rpc.ts:546) 的 `WS_METHODS`
与文件末尾 `WsRpcGroup`（261 个 `WS_METHODS`、约 284 个 Rpc 定义，均经 `RpcScopeAuthorization` middleware）。
`orchestrationV2.ts:4572` 另定义 22 个 orchestration 方法。

第一版客户端最常用的方法：

| 类别 | 方法 | 说明 |
| --- | --- | --- |
| 启动 | `server.subscribeConfig` | 必须首先就绪，拿到 environment/auth/capabilities/settings/providers |
| 生命周期 | `server.subscribeLifecycle`、`server.subscribeAuthAccess` | 更新重启、凭据变更 |
| Shell | `orchestration.subscribeShell` | 项目与线程列表的快照 + delta 流 |
| Thread | `orchestration.subscribeThread` | 单线程的 projection 快照 + event / text-delta 流 |
| 命令 | `orchestration.dispatchCommand` | 唯一写入口，返回 `{ sequence }` |
| 按需读 | `orchestration.getThreadProjection`、`getTurnItem`、`getThreadFamily`、`getOlderSettledThreads`、`searchThreads` | 历史分页 / 离线窗口 / 搜索 |
| Diff | `orchestration.getTurnDiff`、`orchestration.getFullThreadDiff` | 返回 unified git patch 字符串 |
| 终端 | `terminal.open`、`terminal.attach`、`terminal.observe`、`terminal.write`、`terminal.resize`、`terminal.clear`、`terminal.close`、`subscribeTerminalMetadata` | attach/observe 为流式 |
| 文件 | `projects.listEntries`、`projects.readFile`、`projects.searchContents`、`filesystem.browse`、`filesystem.getMetadata` | 文件树与预览 |
| VCS | `vcs.refreshStatus`、`vcs.listRefs`、`review.getDiffPreview`、`review.getDiffFileContents` | Git 状态与 PR review |
| 凭据 | `provider.auth.*`、`provider.install.*`、`mcpGateway.*` | provider 登录与安装 |

完整分组（来自 `WS_METHODS`）：

- `projects.*`（listEntries / listIgnoredFiles / readFile / searchContents / searchEntries / writeFile / mutate / ensureScratch / createNew / createFromThread）、`threads.moveWorkspace`
- `shell.openInEditor`、`filesystem.*`、`workspace.*`、`agentSessions.*`、`assets.*`、`attachments.*`
- `provider.*`（auth / install / mcpSignIn / chatgpt / uploadFeedback / consumeResetCredit）、`mcpGateway.*`、`mcpApps.*`
- `vcs.*`、`git.*`、`review.*`
- `terminal.*`、`preview.*`、`device.*`
- `scheduledTasks.*`、`workflows.*`、`homeWidgets.*`、`peerLinks.*`、`pullRequests.*`、`issues.*`、`notifications.*` 等
- `server.*`（subscribeConfig / subscribeLifecycle / subscribeAuthAccess / subscribeResourceTelemetry / update / storage 等）

## 2.4 请求/订阅的类型区分

[client-runtime/src/rpc/client.ts:57](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/rpc/client.ts:57) 把方法分为三类：

- `EnvironmentSubscriptionRpcTag`：长生命周期订阅流（约 30 个，包括 subscribeServerConfig / subscribeShell / subscribeThread / terminalAttach 等）。
- `EnvironmentStreamCommandRpcTag`：流式命令（chatGptHandoffSubscribe、cloudInstallRelayClient、serverUpdateServerWithProgress、gitRunStackedAction）。
- `EnvironmentUnaryRpcTag`：普通一元调用。

所有订阅遵循「durable subscriptions follow replacement sessions automatically」：
**重连不会自动重放 mutation**；重试与幂等由每次操作自己负责（靠 `commandId`）。
