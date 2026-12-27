# 3. 核心订阅与缓存语义

权威说明见 [09_connection-runtime.md](/home/aa/repos/ade_ls/learn_ls/t3code/docs/internals/09_connection-runtime.md)，
以下全部对照契约源码核实。

## 3.1 唯一连接监管者

`packages/client-runtime/src/connection/supervisor.ts` 是**唯一的传输重试 owner**。
端点解析与建立 RPC 会话只尝试一次；瞬时失败走带抖动的指数退避（上限 300s），
只有连接稳定保持后重置；offline 与 auth 失败等待显式唤醒。

关键行为：

- **更好的路由在存活会话旁边建立**，新会话就绪后才结束旧会话；因此重连可以先试上次可用的路由，
  而不会被已离开的 LAN 地址拖慢。
- 前台、网络变化、显式重试、offline 报告、以及 socket 未回答的请求，都先**探针**现有会话，
  而不是盲目重连（OS offline 报告常错，尤其 loopback）。只有探针失败才替换 socket。
- 移动端 resume / desktop wake 时挂起期间死掉的 socket 可能没有 close 事件：
  慢探针与新连接竞速，150ms 内探针未答就并行建替换连接，谁先就绪用谁。
- Android 后台停 JS timer，必须在 AppState 事件里发送要送达主机的消息，不能放在 timer 后。

## 3.2 HTTP 授权与 socket 寿命分离

RPC socket 在 upgrade 时认证；HTTP 请求每次从 `authorization/service.ts` 取当前凭据。
**HTTP 刷新失败绝不能拆掉健康的 socket**；access token 临近过期的存活 socket 就地续期，不打断对话。
这与很多自研客户端「401 就重连全部」的做法相反。

## 3.3 传输健康 ≠ 数据新鲜

- socket 打开不代表 environment 可用：RPC 会话要等初始 server config，shell/thread 订阅各自维护同步状态。
  订阅失败时不要标成「reconnecting」。
- 缓存 projection 可离线可读，但不能暗示在线，也不能在重连时用旧数据覆盖更新的实时数据。

## 3.4 游标与快照

**游标是 `(sequence, eventLogId)` 二元组，不能只用 sequence**
（[09_connection-runtime.md](/home/aa/repos/ade_ls/learn_ls/t3code/docs/internals/09_connection-runtime.md)）：
从备份恢复的数据库会重新发出相同的序号，单靠序号会指向 server 已不存在的历史。
server 对不认识的二元组直接回 snapshot。

缓存状态与 replay cursor 必须在一次更新完成后**一起提交**；取消不得把 cursor 推过已应用的数据；
旧 scope 不能覆盖新 scope 的缓存。

### `subscribeServerConfig`

契约：`WsSubscribeServerConfigRpc`（[rpc.ts:2572](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/rpc.ts:2572)）。
- 首个事件是 snapshot（或 compact snapshot / unchanged），随后是 keybindings、provider statuses、
  settings patched、environment themes、usage limit sources、host pressure、discovery 等事件
  （[server.ts:1652](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/server.ts:1652)）。
- `ServerConfig` 包含 `environment`（descriptor，含 `orchestrationProtocolVersion`、`capabilities`、`alwaysOn`）、
  `auth`、`cwd`、`providers`、`settings`、`keybindings`、`directEndpoints` 等
  （[server.ts:1214](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/server.ts:1214)）。
- 客户端可用 `omitKeybindings`、`sparseSettings`、`providerStatusDeltas`、`workspaceSnapshotsOnDemand` 等 opt-in
  减少带宽；不 opt-in 则得到完整旧格式。

### `subscribeShell`

输入 `OrchestrationV2SubscribeShellInput`（[orchestrationV2.ts:4738](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/orchestrationV2.ts:4738)）：
`eventLogId` 必填，可带 `afterSequence`、`httpSnapshotFallback`、`compactShell`、`compactIds`、
`acceptShellDeltas`、`omitIdleSubagents`、`omitOlderSettled` 等。

流项 `OrchestrationV2ShellStreamItemBase`（[orchestrationV2.ts:3138](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/orchestrationV2.ts:3138)）：
`synchronized`（回放追平，带 `eventLogId` 与可选 `throughSequence`）、`snapshot-required`（无法回放，
需走 gzip HTTP 拉快照再重新订阅）、`cursor`、`snapshot`、`project.updated`、`project.removed`、
`thread.updated`、`thread.removed`、`thread.patched` 等，每个 delta 携带 `sequence`。

**Shell 快照刻意是不完整的**：server 可省略空闲 subagent 子线程和较老的已结算线程；
缺省行由 `getThreadFamily`、`getOlderSettledThreads`、search 补齐。
因此「shell 里没有某行」不等于该线程被删除——只有 `thread.removed` 且标记 `deleted` 才证明删除
（归档也会发 `thread.removed`）。
客户端每收到一个 delta 就提交 cursor；当流无法证明客户端持有完整祖先链时，server 用权威快照替代子行。
resumed stream 只信任 root。

### `subscribeThread`

输入 `OrchestrationV2SubscribeThreadInput`（[orchestrationV2.ts:4888](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/orchestrationV2.ts:4888)）：
`threadId` + `eventLogId`，可选 `afterSequence`，以及大量 opt-in：`acceptTextDeltas`、
`acceptBoundedSnapshot`、`acceptCompactIds`、`acceptDedupedBodies`、`acceptCompactItemBodies`、
`acceptPrunedOffWindowMessages`、`acceptHistoryGap`、`acceptDeferredWork`、`acceptDeferredTurns`。

`OrchestrationV2ThreadProjection`（[orchestrationV2.ts:2760](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/orchestrationV2.ts:2760)）
是一个规范化（非嵌套）的实体集合：

```
thread, runs, attempts, nodes, subagents,
providerSessions, providerThreads, providerTurns, runtimeRequests,
messages, plans, turnItems,
checkpointScopes, checkpoints, contextHandoffs, contextTransfers,
visibleTurnItems, updatedAt
```

流项 `OrchestrationV2ThreadStreamItem`（[orchestrationV2.ts:5061](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/orchestrationV2.ts:5061)）：
`synchronized`、`snapshot`（带 `projection`、`snapshotSequence`、`historyCursor`、`hasMoreHistory`、
`historyGapCursor`、`idTable`）、`event`（带 `sequence` + domain event）、
`text-delta`（`target: "message" | "turn-item" | "plan"`，带 `offset`、`chunk`、`done`）、
unknown event。

**第一版建议只开 `acceptTextDeltas` 和 `acceptCompactIds`**，其余 compact/bounded/pruned/deferred
opt-in 等客户端能正确处理对应恢复路径再开。

## 3.5 订阅生命周期与缓存生命周期分离

[09_connection-runtime.md](/home/aa/repos/ade_ls/learn_ls/t3code/docs/internals/09_connection-runtime.md)：

- Thread detail：挂载的消费者共享**一条 live stream**（最后一个卸载时停止），同时短期缓存保留状态与 replay cursor
  以便快速返回。
- **不要为没人看的线程订阅**：server 把每个 thread subscriber 计为一个 viewer 并保持该线程的 provider session 加载；
  后台预加载应走有界 HTTP 快照（`saveLatestPage`），且只写缓存、不安装进内存、跳过已有 reader 或 resume snapshot 的线程。
- 存储替换只在写入时检查：仅覆盖缺失、更旧、或 `eventLogId` 不同的副本（另一个 tab 可能同时写）。
- 附件字节走独立 HTTP 请求，上传必须能熬过 socket 断开；只有启动需要连接。

## 3.6 实测 wire 样本（0.1.18 dev server）

通过 `just dev-server` + 真实 `wsTicket` 抓帧核实（对应 `t3_client` 的 `#[ignore]` 集成测试）：

- `subscribeServerConfig` 的 tag **没有 `server.` 前缀**，且 payload 必须是对象（如 `{"omitKeybindings":true}`）；
  传 `null` 会回 `Exit/Failure: Expected object`。首个 chunk：
  `{"version":1,"type":"snapshot","config":{"environment":{"environmentId":...,"label":"garuda",
  "platform":{"os":"linux","arch":"x64","machine":"laptop"},"serverVersion":"0.1.18",...},"cwd":...}}`。
  注意 `platform` 是对象而非字符串。
- `orchestration.subscribeShell` 首个 chunk：`{"kind":"snapshot","snapshot":{"schemaVersion":2,
  "snapshotSequence":6,"threads":[...],"archivedThreads":[...],"eventLogId":"...","projects":[...]}}`。
  `eventLogId` / `afterSequence` 为 `None` 时**不要序列化成 `null`**，否则可能触发 schema 校验失败。
  客户端消费 `project.updated` / `project.removed` / `thread.updated` / `thread.patched` /
  `thread.removed` / `cursor` 推进 shell 游标；`thread.patched` 目标缺失时不推进游标（等待快照补齐）。
  **shell 游标不能直接当线程订阅游标**：首次选择线程必须省略 `afterSequence` 取完整快照，
  只有该线程已拿到快照后才用独立线程游标恢复，切换线程时重置（见 `state::SupervisorState`）。
- `orchestration.subscribeThread` 带 `{"threadId":...,"acceptTextDeltas":true}` 时首个 chunk：
  `{"kind":"snapshot","snapshotSequence":3,"projection":{"thread":{...},"visibleTurnItems":[...]}}`；
  每条 `visibleTurnItems` 是 `{position, visibility, sourceThreadId, sourceItemId, item}`，
  `item.type` 包括 `user_message` / `assistant_message` / `reasoning` / `proposed_plan` / `todo_list` /
  `file_change` / `command_execution` / `notification`，字段为 camelCase（如 `file_name` 实际为 `fileName`）。
- 文本增量是 `text-delta`：真实字段为
  `{"kind":"text-delta","sequence":...,"target":"message"|"turn-item"|"plan","id":"...",
  "mirrorItemId":"...","offset":12,"chunk":"...","done":true}`。`offset` 是 JS 字符串长度
  （UTF-16 code units）；`target=message`/`plan` 通过 `mirrorItemId` 映射到镜像 turn item，
  只有 `offset` 与当前长度一致时追加，`done: true` 结束 streaming（`t3_client::timeline`）。

## 3.7 机器经常离线

`alwaysOn: false` 的机器正在连接/重试时，只要还有别的机器已连或可连，等待所有环境或汇报连接失败的
代码都要跳过它；缺失值按 always-on 处理。但**自动更新下载相反**：缺失值不下载（避免消耗出差设备的流量）。
