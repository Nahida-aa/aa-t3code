# 1. 整体架构与所有权边界

源码位置：`/home/aa/repos/ade_ls/learn_ls/t3code`（下文路径相对该根目录）。

## 1.1 仓库分层

| 目录 | 职责 |
| --- | --- |
| `apps/server` | Node + Effect 服务。拥有 provider 进程、终端、Git、checkpoint、持久化状态、项目文件 |
| `apps/web` | React 客户端（Tailwind + shadcn/ui） |
| `apps/desktop` | Electron 包装 `apps/web` 并扩展，附带本地 server |
| `apps/mobile` / `apps/mobile-nitro` | React Native / Nitro 客户端 |
| `packages/contracts` | 客户端与服务端独立版本化之间的 typed wire boundary（effect/Schema） |
| `packages/client-runtime` | 跨 web/desktop/mobile 的共享连接管理与领域状态，**无 React** |
| `packages/provider-*` | 各 provider 的协议适配器（ACP、Codex、Copilot、Cursor、Opencode 等） |
| `packages/shared` | 通用工具（`socketFrameParts.ts` 等） |

架构原则见 [01_architecture.md](/home/aa/repos/ade_ls/learn_ls/t3code/docs/internals/01_architecture.md)：
远程客户端**绝不能**用自己的文件系统、provider 凭据或机器状态替代环境（environment）的。
桌面版虽然自带 server，renderer 仍走同一条边界。

设置归属同理：客户端偏好在客户端；环境默认值与项目覆盖在各自 server 上；不可用的设置目标
不得回退到别的环境。`all environments` 是对当前已连接 server 的显式批量编辑，不是持久全局默认。

## 1.2 关键术语（`docs/internals/00_glossary.md`）

- **Environment**：一个运行中的 server 及其拥有的机器、凭据、工作区访问权与状态；跨重启与端点变化保持同一 ID。
- **Project**：environment 本地的 workspace 记录，根于一个目录；**Worktree** 是线程可使用的独立 Git checkout。
- **Thread**：一个项目的持久对话与工作历史，provider 进程退出后仍存在。
- **Turn**：一次 user→agent 循环（run）。provider turn 结束与 checkpoint/diff/PR 同步完成是**两个不同里程碑**。
- **Command / Event / Projection / Command receipt / Outbox effect**：见下一节。
- **Checkpoint**：保存在隐藏 Git ref 中的工作区快照，不给用户分支加提交。
- **Provider / Driver / Provider instance / Adapter / Session**：provider 是 agent runtime（Claude Code、Codex…）；
  driver 是类别；instance 是一个配置好的 provider；adapter 翻译原生协议；session 是附着在 thread 上的 provider 运行时。

## 1.3 Server 内部：事件溯源 + 投影

核心文件在 `apps/server/src/orchestration-v2/`：

1. `Orchestrator.ts`：串行化 command，从当前状态决定要产生的 event，**不做 I/O**。
2. `EventSink.ts`：在**一个数据库事务**里提交 event、持久化 projection、command receipt 与 outbox effect，
   然后通知订阅者。
3. `EffectWorker.ts`：在提交之后执行 outbox effect（例如启动 provider turn、捕获 checkpoint），
   把结果作为 command 回喂。

要点（对客户端语义影响很大）：

- **command 的 ack 只表示「意图已提交」**，不表示 provider / checkpoint / 后续工作已完成。
  `dispatchCommand` 返回 `{ sequence: number }`（[orchestrationV2.ts:4702](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/orchestrationV2.ts:4702)）。
- event log 只保留有界回放窗口，**不能从 event log 重建全部 projection**；
  因此断线重连时若游标不可用，server 会直接下发 snapshot。
- retained event 必须跨升级可解码；schema 变更影响启动时存量历史。
- `StepRetention.ts` 会在后台删除旧的 tool call / output（Labs 设置 `deleteOldToolCalls` 开启时），
  且**不发 event**。功能不能依赖旧 step，读取缺失 step 也不能当成错误。
- run 的 `completed` 指 provider turn 结束；turn-end checkpoint 作为 outbox effect 排在该线程更早的 effect 之后。
  checkpoint 捕获提交前，读方把缺失 checkpoint 视为 pending，command 决策仍把 run 当作 `waiting`。
- checkpoint 回滚必须与 provider 对话协调：若 provider 不能回滚对话，在碰文件系统前就拒绝 revert。
- **线程结算（settlement）归 server 所有**：客户端渲染持久化的结算状态，不用本地时钟或 PR 缓存推导。

## 1.4 Client runtime 的分层

`packages/client-runtime` 无 React，四个关键子系统：

- `connection/`：连接监管（sole retry owner）、路由解析、凭据存储、catalog、兼容性检查。
- `rpc/`：WS 会话、JSON 序列化、`RpcClient`、HTTP 传输。
- `state/`：领域状态与 reducer（shell、threadDetail、terminal、checkpointDiff 等）。
- `authorization/`：HTTP 凭据与 WebSocket ticket / DPoP 刷新。

客户端一致性要求见 [18_client-parity.md](/home/aa/repos/ade_ls/learn_ls/t3code/docs/internals/18_client-parity.md)：
非渲染逻辑（推导、排序、过滤、解析、格式化、草稿等）都放 `client-runtime`，app 只负责渲染与平台适配。
这对我们是好消息——新客户端可以直接照抄其状态机规则，而不必从 React 视图里反推。

## 1.5 认证与权限模型（`docs/internals/04_environment-auth.md`）

- environment 自己签发 scoped session；cloud identity / relay 凭据属于另一信任边界，relay token 永远不是 environment 登录。
- 权限只能**收窄**：配对委派一组 scopes，交换 bootstrap 凭据可收窄但不可放宽。
- `access:write` 能拿到凭据也能吊销凭据；所有返回凭据给调用方的路由都要求 `access:write`。
- `terminal:operate` 与 `orchestration:operate` 已等价于 OS 用户执行能力，因此默认授权包含管理 scopes。
- 凭据形式：浏览器 cookie、bearer token、DPoP token 共用 scoped session 模型；
  DPoP 绑定客户端证明公钥，证明失败必须失败而不能回退 bearer。
- **WebSocket 握手只认证一次；每个 RPC 仍按 method 声明的 scope 单独鉴权**
  （`apps/server/src/auth/RpcAuthorization.ts`，middleware `RpcScopeAuthorization` 包住整个 `WsRpcGroup`）。
- Bearer/DPoP 客户端先通过已认证的 HTTP 铸造短期 `wsTicket`，避免长期 token 出现在 socket URL；
  DPoP 的 RPC ticket 在 upgrade 时仍绑定证明公钥（`dpop` query 参数）。
- Guest link 不是 session：HMAC token 绑定到 thread projection 的一个 share，不能用于任何 RPC / WS / MCP 路由。
- MCP 客户端（`mcp-client`）是独立 audience，走 `/mcp` 的 PKCE OAuth；其余 HTTP/WS 路由拒绝该 audience。

对我们的意义：第一版直连本地 server 时可用本地 bootstrap 凭据或配对后的 bearer ticket，
但**架构上必须预留 scope 降级与 ticket 刷新**，不能假设一个 token 永久有效。

## 1.6 远程与路由（`docs/internals/05_remote.md`）

- 客户端经 HTTP + WebSocket 连接一个 environment；直接连接、Tailscale、SSH、T3 Connect 只改变**如何到达**，
  不改变执行模型。
- **路由是不可信提示**：只有客户端能证明可达性。绝不因 shareable endpoint 不可用就回退 loopback
  （loopback 指向客户端自己的机器）；发凭据前要验证目标回答的是预期的 environment；
  经 HTTPS 配对得到的 token 不能降级到明文 HTTP。
- `alwaysOn`（[environment.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/environment.ts)）
  是 server 自报的在线稳定性；`false` 表示经常离线的机器（如笔记本）。客户端从缓存的 server config 读取，
  因为最需要这个答案的时候恰恰是机器不回答的时候。
- hosted web app 把连接 catalog 存在浏览器，直接连各 environment，**不代理流量**；
  hosted pairing URL 把后端目标放 query、配对密钥放 URL fragment，密钥不到 hosted origin。
