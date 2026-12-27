# 6. 本地 server 发现与认证入口

全部对照 `/home/aa/repos/ade_ls/learn_ls/t3code` 源码核实。

## 6.1 发现 server 地址

- 默认端口 `T3CODE_PORT`，常见本地实例为 `3773`（自动端口选择见 [automaticPort.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/server/src/cli/automaticPort.ts)）。
- 运行中的 server 会把运行时信息写到 `<T3 home>/userdata/server-runtime.json`（见 [config.ts:178](/home/aa/repos/ade_ls/learn_ls/t3code/apps/server/src/config.ts:178)）：
  `version` / `pid` / `host` / `port` / `origin` / `startedAt` / `serverVersion` / `ownerId`。
  本机即 `~/.t3/userdata/server-runtime.json`，`origin = http://127.0.0.1:3773`。
- 客户端可先读该文件拿 `origin`，再允许 `--server=` 覆盖；不要硬编码端口。

## 6.2 认证链（换票 → WS upgrade）

源码：[environmentHttp.ts:550](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/environmentHttp.ts:550)、
[auth.ts:253](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/auth.ts:253)、
[remote.ts:211](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/authorization/remote.ts:211)。

1. `GET /api/auth/session` — 检查当前 cookie / bearer 是否已认证（`AuthSessionState`）。
2. `POST /api/auth/browser-session`，body `{"credential": "<bootstrap>"}` — 用一次性 bootstrap 凭据换
   `browser-session-cookie`；响应携带 `Set-Cookie`，返回 `{"authenticated": true, "permissions": [...], "expiresAt": "..."}`。
   凭据来源见 §6.3。
3. `POST /api/auth/websocket-ticket/rpc`（旧 server 无 `/:use`，404 时回退 `POST /api/auth/websocket-ticket`）
   — 带 cookie 或 `Authorization: Bearer <token>`，返回 `{"ticket": "...", "expiresAt": "..."}`。
   ticket 是短时票据，长时凭据不出现在 WS URL 里。
4. `GET /ws?orchestrationProtocol=2&wsTicket=<ticket>[&frameParts=1][&ackWindow=4]`
   — upgrade 时校验票据与 `orchestrationProtocol=2`（[ws.ts:5205](/home/aa/repos/ade_ls/learn_ls/t3code/apps/server/src/ws.ts:5205)）。
   DPoP 会话还需带 `dpop` 证明，且不得回退 bearer auth（[04_environment-auth.md](./04_environment-auth.md)）。

`AuthWebSocketTicketResult`（[auth.ts:253](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/auth.ts:253)）：
`{ ticket: string, expiresAt: DateTimeUtc }`。

## 6.3 凭据来源

| 模式 | 凭据 | 说明 |
| --- | --- | --- |
| 开发 server (`mode=web` + `devUrl`) | `T3CODE_DEV_AUTH_TOKEN`（≥32 字符） | 可跨 worktree/端口复用，直接作为 `credential` 发给 `browser-session`；[ReusableDevAuth.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/server/src/auth/ReusableDevAuth.ts) |
| 桌面 server (`mode=desktop`) | `desktopBootstrapToken` | 由 launcher 通过 `--bootstrap-fd` / `T3CODE_BOOTSTRAP_FD` 注入 [config.ts:253](/home/aa/repos/ade_ls/learn_ls/t3code/apps/server/src/cli/config.ts:253)；一次性消费 |
| 配对 | one-time pairing credential | `browser-session` 交换；见 `PairingGrantStore.ts` |

每个 RPC 在 upgrade 之后仍按 method scope 单独鉴权（[RpcAuthorization.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/server/src/auth/RpcAuthorization.ts)）；
HTTP 授权刷新不得拆掉健康 socket。客户端应支持直接传入已获得的 `wsTicket`（`--ws-ticket`）
或 bootstrap `credential`（`--token`），由用户从可信来源提供，不从数据库里挖凭据。

## 6.4 最小验证路径

1. 起一个开发 server：`T3CODE_DEV_AUTH_TOKEN=<32+ 字符> vp run dev`（[00_development.md](/home/aa/repos/ade_ls/learn_ls/t3code/docs/operations/00_development.md)）。
2. 读 `[dev-runner]` 输出的 HTTP 地址与 token，客户端用 `--server <origin> --token <dev-token>` 启动。
3. 期望看到 `server.subscribeConfig` 的 `snapshot` 与 `orchestration.subscribeShell` 的项目/线程列表。
