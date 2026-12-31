# Environments 数据模型

对照基准：本机 t3code 源码（`packages/contracts/src/{environment,server,settings,auth,ipc,peerLink}.ts`、
`packages/client-runtime/src/platform/storageDocument.ts`、
`packages/client-runtime/src/connection/{model,catalog,routes,presentation,pullRequestRoutingPermissions}.ts`、
`packages/client-runtime/src/{environmentsMap,environmentIdentity,cloudLink,cloudEnvironmentPresentation,linkForm,pullRequestRoutingOptions}.ts`、
`packages/client-runtime/src/state/peerLinks.ts`）。
「当前 Rust」指本仓库 `crates/t3_client/src/platform/storage_document.rs`、
`crates/t3_client/src/onboarding.rs`、`crates/t3_contracts/src/settings.rs`、
`crates/t3_ui/src/settings/{mod.rs,environments/,load_balancing.rs}`。

## 1. 服务端契约（ServerConfig / EnvironmentDescriptor）

`packages/contracts/src/environment.ts`：

```ts
ExecutionEnvironmentDescriptor = {
  environmentId: EnvironmentId,
  label: string,
  platform: { os, arch, machine?: EnvironmentMachineKind },
  serverVersion: string,
  capabilities: ExecutionEnvironmentCapabilities,
  ... // 路径、cwd 等基础字段
}

ServerConfig = {
  environment: ExecutionEnvironmentDescriptor,
  cwd: string,
  settings: ServerSettings | null,
  providers: ...,
  ...
}
```

- `ServerSettings` 中 Environments 页面会读/写的字段：
  - `environmentName: string | null`（由 `server.updateSettings({ environmentName })` 写入；
    descriptor `label` 跟随该值，空字符串回到机器名）；
  - `environmentIcon: EnvironmentMachineKind | null`（`null` 表示跟随
    `platform.machine`）；
  - `pullRequests` 等其它 server 设置由对应页面处理。
- `ExecutionEnvironmentCapabilities`：见 [capabilities.md](capabilities.md) §2，
  是旧 server 兼容性判断的唯一来源。
- 机器图标解析（`environmentIdentity.ts`）：
  1. `environment.settings?.environmentIcon`；
  2. `environment.platform.machine`；
  3. 默认 `"desktop"`。

## 2. 连接目标、配置档案与凭据

`packages/client-runtime/src/connection/model.ts` / `catalog.ts`：

- `ConnectionTarget`（union，均带 `environmentId`、`label`）：
  | tag | 字段 | 说明 |
  | --- | --- | --- |
  | `PrimaryConnectionTarget` | `httpBaseUrl`, `wsBaseUrl` | 同源 cookie 的当前/主环境；不持久化为 saved target。 |
  | `BearerConnectionTarget` | `connectionId` | 远程配对/本机 loopback bearer；HTTP/WS base 在 profile 中。 |
  | `RelayConnectionTarget` | （仅基础字段） | T3 Connect relay 托管环境；HTTP/WS 由 relay 动态下发。 |
  | `SshConnectionTarget` | `connectionId` | 桌面端 SSH 隧道环境。 |
- `PersistedConnectionTarget = Bearer | Relay | Ssh`（写入 `targets`）。
- `ConnectionProfile`（均带 `connectionId`、`environmentId`、`label`）：
  - `BearerConnectionProfile`: `httpBaseUrl`, `wsBaseUrl`, `learned?: true`,
    `authorization?: "t3-connect"`, `network?: "tailscale"`,
    `pairedOver?: "t3-connect"`；
    `learned` 表示 server 举报的 LAN/路由（不用于 PR routing 信任绑定）；
  - `SshConnectionProfile`: `target: DesktopSshEnvironmentTarget { alias, hostname,
    username, port }`（`packages/contracts/src/ipc.ts:378`）。
- `ConnectionCredential`：
  - `BearerConnectionCredential { token }`；
  - `DpopConnectionCredential { accessToken, expiresAtEpochMs }`（绑定设备 DPoP key，
    由 host 续期）。
- `ConnectionRegistration`（一次注册的结果，用于写入 catalog）：
  - `RelayConnectionRegistration { target, profile, credential }`；
  - `BearerConnectionRegistration { target, profile, credential }`；
  - `SshConnectionRegistration { target, profile, credential }`；
  - `PrimaryConnectionRegistration` 不入 catalog。
- `DesktopSshEnvironmentBootstrap`（桌面 IPC 返回值）：
  `target`, `httpBaseUrl`, `wsBaseUrl`, `pairingToken: string | null`,
  `tunnelClaim?`, `remotePort?`, `remoteServerKind?: "external" | "managed"`。
- 桌面本地持久化兼容记录 `PersistedSavedEnvironmentRecord`
  （`packages/contracts/src/ipc.ts:474`）：`environmentId`, `label`, `wsBaseUrl`,
  `httpBaseUrl`, `createdAt`, `lastConnectedAt`, `desktopSsh?`, `relayManaged?`，
  用于桌面侧迁移/桥接。

## 3. 本地连接目录（`ConnectionCatalogDocument`）

`packages/client-runtime/src/platform/storageDocument.ts`（`schemaVersion: 1`）：

```ts
ConnectionCatalogDocument = {
  schemaVersion: 1,
  targets: PersistedConnectionTarget[],
  profiles: ConnectionProfile[],
  credentials: StoredConnectionCredential[],        // { connectionId, credential }
  remoteDpopTokens: RemoteDpopAccessToken[],
  githubRoutingPermissions?: StoredPullRequestRoutingPermission[], // 历史字段名，勿改
  disabledEnvironmentIds: EnvironmentId[],          // 默认 []
  removedEnvironmentIds?: EnvironmentId[],          // T3 Connect 不自动加回
  unlistedEnvironmentIds?: EnvironmentId[],         // 账号不再列出但保留数据（登出清空）
  pinnedEnvironmentIds: EnvironmentId[],            // 默认 []
  lastConnectedRoutes?: StoredLastConnectedRoute[],  // { environmentId, routeId }
}
```

派生视图 `ConnectionCatalogEntry`：

```ts
ConnectionCatalogEntry = {
  target: ConnectionTarget,
  profile: Option<ConnectionProfile>,
  alternateRoutes?: ConnectionRoute[],   // [{ target, profile }] 首条 target/profile 为当前
  enabled: boolean,
  pinned?: boolean,
  unsupportedReason?: string,
  serverUpdateRequired?: boolean,
}
```

- 同一环境的多条 target 构成 `connectionRoutes(entry)`；`entryWithRoutes` /
  `routeEntry` / `setRoutesInCatalog` / `routesAfterRemoving` 负责重排/切换/删除；
  删到空 route 时需用 `removeConnectionFromCatalog` 才真正移除环境及关联记录
  （`removeRouteMetadata` 清理 profile/credential/dpop token）。
- `catalogRoutes(document, environmentId)` 返回该环境所有 persisted target。
- Rust 当前（`crates/t3_client/src/platform/storage_document.rs`）：
  - `ConnectionCatalogDocument { schema_version: 1, targets: Vec<StoredTarget>,
    disabled_environment_ids, removed_environment_ids, pinned_environment_ids,
    github_routing_permissions: Vec<StoredRoutingPermission> }`；
  - `StoredTarget { environment_id, label, http_base_url }`（单 route、无
    ws_base_url/profile/credential/alternate routes/target tag）；
  - `StoredRoutingPermission { environment_id, connection_key, permission }`；
  - 缺少：`profiles`、`credentials`、`remote_dpop_tokens`、`unlisted_environment_ids`、
    `last_connected_routes`、多 route 与持久化 credential 引用，以及
    `connectionId`/SSH/Relay target 类型。
- 持久化边界：以上 catalog 字段（pinned/disabled/removed/unlisted/routing permissions/
  lastConnectedRoutes）都是**当前设备本地状态**，不随 server settings 同步。

## 4. 环境呈现与运行时模型

`packages/client-runtime/src/connection/presentation.ts`：

```ts
EnvironmentConnectionPhase =
  | "available"     // 已配置但未连接
  | "offline"       // 网络离线
  | "connecting"
  | "reconnecting"  // 含 awaitingApproval（等待 host 批准）与 error/traceId
  | "connected"
  | "error"         // blocked；signInMissing 等在 error 上标记
  | "unsupported";  // Client not supported

EnvironmentConnectionPresentation = {
  phase,
  error: string | null,
  i18nError?: MarkedText,
  traceId: string | null,
  awaitingApproval?: true,
  signInMissing?: true,
}

EnvironmentPresentation = {
  entry: ConnectionCatalogEntry,
  connection: EnvironmentConnectionPresentation,
  serverConfig: Omit<ServerConfig, "providers"> | null,
  refusedRouteIds: ReadonlyArray<string>, // 被 server 拒绝的 route id
}
```

- `presentConnectionState(SupervisorConnectionState)` 映射：
  `connecting/backoff + lastFailure.reason === "approval-pending"` →
  `reconnecting + awaitingApproval`；`blocked + reason === "unsupported"` →
  `unsupported`；其余 `blocked` → `error`。
- `connectionStatusText` / `connectionStatusTitle` 输出 UI 文案；
  `connectionListStatus`、`environmentPage` 等视图辅助函数基于它派生列表/页面状态。
- 相关 supervisor 失败模型（`connection/model.ts`）：
  - `ConnectionTransientReason`: `network`, `timeout`, `transport`,
    `endpoint-unavailable`, `relay-unavailable`, `remote-unavailable`,
    `session-pending`, `approval-pending`；
  - `ConnectionBlockedReason`: `authentication`, `configuration`, `permission`,
    `unsupported`；
  - `SupervisorConnectionState.refusedRouteIds` 对应 `EnvironmentPresentation.refusedRouteIds`。
- Rust 当前：没有完整的 phase/approval/refusedRouteIds/route 级呈现模型；
  `AppState.rx.is_some()` + `server_info` 只表达单连接已连接/未连接，
  `environment_subtitle` 仅派生出 `Connected` / `Not connected` / `Off`。

## 5. 路线模型（routes）

`packages/client-runtime/src/connection/routes.ts`：

- `ConnectionRouteKind`：
  `relay | loopback | lan | tailnet | vpn | public | ssh`。
- 路线标识：
  - `connectionRouteId`: `Primary` → `"primary"`，`Relay` → `"relay"`，
    `Bearer`/`Ssh` → `connectionId`；
  - `connectionRouteKind(route)` 根据 target/profile 推导（relay 直接 `relay`；
    SSH 为 `ssh`；Bearer profile URL host 分类为 `loopback`/`lan`/`tailnet`/`vpn`/`public`，
    `network === "tailscale"` 或 tailnet 地址判定为 tailnet）。
- 地址展示 `addressLabelText`：
  `loopback` → `This device`；`lan` → `LAN`；
  `tailnet` → `Tailscale HTTPS`（https）或 `Tailscale`；
  `vpn` → `VPN`；`public` → hostname 或 `Remote link`。
- `connectionRouteLabelText`：`relay` → `T3 Connect`；`ssh` →
  `SSH user@hostname`（无 profile 为 `SSH`）；其余同上。
- 排序/插入规则 `ROUTE_KIND_RANK`：
  `loopback(0) < lan(1) < tailnet/vpn(2) < public(3) < ssh(4) < relay(5)`；
  `insertRoute` / `upsertRoute`（同 id 替换；同地址新配对优先同 kind 前面）/
  `findRouteToSameAddress`（Bearer 以 `httpBaseUrl` 去尾斜杠比较，SSH 以 target key 比较）。
- `routeHttpBaseUrl` 仅 Primary/Bearer 有 HTTP base；Relay/Ssh 为 null。
- Rust 当前：无 `ConnectionRouteKind`/route 列表/排序；`StoredTarget` 只有
  `http_base_url`，Map 里每条环境按单路线渲染（当前已连接用 in-use，其余虚线 offline）。

## 6. PR routing 权限模型

`packages/client-runtime/src/connection/pullRequestRoutingPermissions.ts`：

```ts
PullRequestRoutingPermission = "off" | "read" | "read-write"

StoredPullRequestRoutingPermission = {
  environmentId: EnvironmentId,
  connectionKey: string,               // 由 connectionKeyForTarget 生成
  permission: PullRequestRoutingPermission,
}
```

- `connectionKeyForTarget` 对单 route 生成稳定 key：
  - `PrimaryConnectionTarget`：`primary:{environmentId}`；
  - `BearerConnectionTarget` + Bearer profile：无 userinfo 的规范化 http URL；
  - `RelayConnectionTarget`：`relay:{environmentId}`；
  - `SshConnectionTarget` + SSH profile：基于 alias/hostname/username/port。
- 多 route/变更地址会导致 key 变化，从而撤销旧信任（仅重排保持）。
- `pullRequestRoutingConnectionKey(entry)` 用于 UI 下拉启用判断（见 capabilities.md §3.2）。
- 选项来源 `pullRequestRoutingOptions.ts`（`Off` / `Read PRs` / `Read and act`），
  请求选项由 `pullRequestRoutingPermissions` 根据当前会话的认证能力计算。
- Rust 当前：`StoredRoutingPermission { environment_id, connection_key, permission }`
  存于 catalog `github_routing_permissions`；当前 `connection_key` 实际使用环境 id
  （未按上游端点/route 规则派生），没有 learned route 过滤/unavailable 状态与 capability 校验。

## 7. Fleet Map 图模型

`packages/client-runtime/src/environmentsMap.ts`：

- 输入：
  - `FleetEnvironmentInput { environmentId, label, machine, phase, enabled,
    routes: FleetRouteInput[], activeRouteId, refusedRouteIds,
    outgoing: FleetOutgoingLinks, offersLinks, canWriteAccess, hasLinkAddress }`；
    `FleetRouteInput { id, kind, httpBaseUrl?, label? }`；
  - `FleetConnectMachineInput { environmentId, label, machine,
    availability: "checking" | "online" | "offline" | "error" }`；
  - 已加载 peer links / linked target 输入、client label（`This device` / `This browser`）。
- 输出 `FleetGraph { nodes, edges }`：
  - `FleetNode` kinds：`client`、`environment`（含 `routeCount`, `outgoing`,
    `linking: FleetLinking`, `mintable`, `canWriteAccess`, `hasLinkAddress`）、
    `connect`（云机器，`availability`）、`target`（linked 对端，`address`）。
  - `FleetEdge` kinds：`route`（`from/to/routeId/routeKind/routeLabel/state`）、
    `link`（`from/to/sourceEnvironmentId/link/health`）。
- `FleetRouteState`：`in-use | standby | trying | down | refused | idle | offered`
  （分别决定 Map 路线样式与图例）。
- `FleetLinking`：`ready | disconnected | off | forbidden`；
  `ready` 需 `environment.offersLinks && environment.canWriteAccess`。
- `fleetSummary(graph)`：统计机器数/连接数/links 等，详情栏与测试复用；`fleetSearch`
  按 query 匹配节点（空 query 返回空）。
- Rust 当前：无独立 map graph 模块；`settings/environments/environments/map.rs`
  直接从 `env_catalog.targets` + `server_info` 构造 `MapNode`，只有 `client` 与
  `environment` 两类节点，`MapRouteState {InUse, Standby, Offline}` 由
  `map_route_state(is_current, enabled, connected)` 简化推导；还没有
  `connect`/`target` 节点、link edges、route 列表与 `FleetLinking`/`mintable`/
  `hasLinkAddress` 字段。

## 8. Peer link 与 T3 Connect 模型

### 8.1 Peer links

- 契约：`packages/contracts/src/peerLink.ts`（方向：**本环境 → 对端环境的 `/mcp`**，
  即本环境作为外部 agent 登录对端）：
  - `PeerLink`：`environmentId`, `label`, `urls: string[]`（按顺序尝试）,
    `access: AuthMcpClientAccess`, `linkedAt`, `expiresAt`, `lastReachedAt`,
    `lastError`；
  - `PeerLinkStatus = "reachable" | "unreachable" | "expired"`；
  - `PeerLinkSummary = PeerLink & { status }`（`peerLinkEnvironment.list` 返回项）；
  - `PeerLinkName { environmentId, label }`（只能读线程、不能管理权限的客户端看到的名字）；
  - `PeerLinkCreateInput { url, alternateUrls?, pairingCode, access,
    expectedEnvironmentId?, expectedLabel? }`（`url` 需 https/Tailscale/LAN/loopback；
    地址若回答为另一个环境则跳过/拒绝）；
  - `PeerLinkRemoveInput { environmentId }` / `PeerLinkRemoveResult { removed,
    endedThere? }`；
  - `PeerLinkError.reason`: `unreachable | not_a_t3_environment | incompatible | self |
    pairing_rejected | expired | unknown_link | storage | disabled`，
    可带 `answeredAs`（地址回答成另一个环境）；
  - `PeerLinkFailureKind = "unreachable" | "code_refused" | "wrong_environment" | "other"`
    由 `peerLinkFailureKind` 派生。
  - 服务端能力：`peerLinks`, `mcpModeLimitHeader`, `linkFence`, `linkThreadStream`,
    `linkClientPairing`, `linkPairingForLink`, `peerLinkPairingCodes`；
  - RPC：`peerLinks.list`, `peerLinks.link`, `peerLinks.unlink`,
    `peerLinks.pairClient`, `peerLinks.pairLink`，客户端侧通过
    `peerLinkEnvironment.*` 按 `environmentId` 作用域封装（受
    `AuthAccessWriteScope` 与 `clientRpcPermissions.ts` 约束）。
- 客户端运行时（`packages/client-runtime/src/state/peerLinks.ts`）：
  - `peerLinkHealth(link, now)`：
    `expired`（status expired 或 `expiresAt <= now`）/
    `unreachable { detail: lastError }`（status unreachable）/
    `failing { detail }`（最近一次调用失败，`lastError` 非空；下次成功后清除）/
    `reachable { expiresInDays }`（`expiresInDays` 距过期 ≤5 天时为 warning；
    null 表示永不过期）；
  - `useLinkableMachines(environmentId, open)` 聚合可链接机器（当前/保存的环境、
    已有 peer link、T3 Connect 云机器），带 `linked`/`connected`/`connectOnly`；
  - `useLinkThroughRoutes` / `useLinkBackOffers` 支持经其他环境 mint 配对码与回链；
  - `useForgetPeerLink` 做确认 + `peerLinks.unlink` + toast。
- 呈现：`state/peerLinks.ts` 同时导出 `FleetOutgoingLinks` 输入
  （`loaded{links} | loading | error{message} | off | unknown`）；
  `linkForm.ts` 的 `peerLinkStatusText` / `linkableMachineStatus` 提供文案；
  `link-batch.ts` 的 `linkWithMintedCode` / `linkBatchFailureLabel` 支持批量链接。
- Rust 当前：完全未实现（无模型/状态/RPC/UI）。

### 8.2 T3 Connect / cloud link

- 环境云链接（`packages/client-runtime/src/cloudLink.ts`）：
  - 每个已连接环境通过 `GET linkState` 读取 `EnvironmentCloudLinkStateResult`
    （`readCloudLinkState`：该环境是否已绑定 relay/managed tunnel、发布偏好等；
    失败为 `CloudEnvironmentLinkError`，可带 HTTP 错误与 traceId）；
  - 期望状态 `CloudLinkDesiredState { managedTunnel: boolean, publish: boolean,
    holdWebhooksWhileOffline?: boolean }`；
  - `reconcileCloudLink` 将环境协调到期望状态：`link` / `unlink` / `updatePreferences`，
    先 `prepareTunnel`（确保环境可跑 Cloudflare tunnel）再向 relay 申请；
    结果区分 `saved` / `interrupted` / `tunnel-limit { maxTunnels }` / `failed`；
    需要 `AuthRelayReadScope`（读状态）与 `AuthRelayWriteScope`（写）及账号 relay 配置；
    `cloudLinkChangeFailure` 把失败映射成可翻译文案。
- 云机器发现呈现（`cloudEnvironmentPresentation.ts`）：
  - `availableCloudEnvironmentPresentation` 把 relay 状态响应转为
    `AvailableCloudEnvironmentPresentation { connectionError, connectionErrorTraceId,
    connectionState, statusText, summary }`：
    relay 在线 → `connectionState: available`, `Available · Relay online`,
    `Not on this device`；relay 离线 → `error`, `Offline`；协议不兼容 →
    `unsupported`, `Client not supported`；状态未知 → `Available · Relay status unknown`；
  - `hasCloudPublicConfig()` 决定是否发现/渲染云机器与移除弹窗。
- `FleetConnectMachineInput` 驱动 `connect` 节点/Cloud 行：`availability` 为
  `checking | online | offline | error`（与 `cloudEnvironmentPresentation` 的
  connectionState 语义互补）。
- Rust 当前：未实现；`StoredTarget.http_base_url` 无法表达 relay/cloud link
  （无 `relay_managed`/relay 状态/账号归属），也无云发现状态。

## 9. 设置与开关模型（Load balancing / PR routing UI 状态）

- `ServerSettings` / `ClientSettings`（`packages/contracts/src/settings.ts`）：
  - `server.updateSettings` 可写字段包含 `environmentName`, `environmentIcon`,
    `loadBalancingEnabled`, `loadBalancingWeights`, `pullRequestRouting...` 等；
  - 客户端本地 UI 偏好（如 `environmentsView` Map/List）保存在 `localStorage` /
    `usePersistedState`，不属于 server settings。
- `LoadBalancingSettings`（`ClientSettings`，本地设备）：
  - 字段 `loadBalancingEnabled: boolean`、`loadBalancingWeights: Record<environmentId,
    number>`；偏好桶由 `loadPreferenceForWeight` 定义：
    `>=50`（默认/缺失 50）→ Normal(50)、`0` → Manual only(0)、`<50` → Less often(25)、
    `>50` → Prefer(100)（实际持久化值为 100/50/25/0）；
  - 仅 `loadBalancingEnvironments.length >= 2` 时显示；摘要 `Off`（禁用）或列非 Normal
    环境的 `{label} prefer/less often/manual only`（`" · "` 拼接，全 Normal 摘要为空）；
  - 修改写 `updateClientSettings`，不是 server settings。
- `PullRequestRoutingSettings`（本地 catalog）：
  - 每个环境一行 `PullRequestRoutingPermission` 选择（`off`/`read`/`read-write`）；
  - 摘要分组：read-write 组 `{labels} read and act`，read 组 `{labels} read PRs`，
    按 read-write → read 顺序 `" · "` 拼接，全 off 为 `Off`；
  - 写入 `ConnectionCatalogDocument.githubRoutingPermissions`（本地设备）。
- Rust 当前：
  - `crates/t3_contracts/src/settings.rs` 的 `ClientSettings { load_balancing_enabled,
    load_balancing_weights }` 与上游同层（client settings）；
  - `crates/t3_ui/src/settings/load_balancing.rs` 已实现 Switch + `Select`
    （Prefer/Normal/Less often/Manual only）与摘要、桶归一；
  - PR routing 在 `settings/environments/environments/mod.rs` 折叠区实现为循环按钮，
    权限写 catalog；未做 connectionKey、capability 禁用与 `Select` 控件。

## 10. 当前 Rust 对齐清单（模型层）

| 模型 | 当前实现 | 缺失/待补 |
| --- | --- | --- |
| `ConnectionCatalogDocument` | schema_version/targets/disabled/removed/pinned/github_routing_permissions | profiles/credentials/remote_dpop_tokens/unlisted/last_connected_routes |
| `ConnectionTarget` | `StoredTarget { environment_id, label, http_base_url }` | tag（local/bearer/relay/ssh）、connectionId、wsBaseUrl、多 alternate routes、profile/credential |
| `EnvironmentPresentation` | `AppState.rx/server_info` 派生的简化连接状态 + `connection::presentation` 的 phase/status/mcpUrl 纯逻辑与 `connection_projection_phase` | 多环境运行时按环境维护 supervisor 状态与 refusedRouteIds |
| 连接失败/诊断 | 无 | `SupervisorConnectionState` 的 transient/blocked reason、诊断摘要与 traceId |
| routes | 无 | kind 分类/排序/增删/探测/activeRouteId/refusedRouteIds |
| peer links | 无 | `PeerLinkSummary`/health/outgoing/FleetLinking + RPC 与状态刷新 |
| cloud link / T3 Connect | 无 | 账号发现/CloudLink/removed/unlisted/relay target 持久化 |
| Fleet graph | `map.rs` 内 `MapNode` 直构 | 独立 `FleetGraph`（node kinds connect/target, edges route/link, FleetRouteState, summary/search） |
| server update | 无 | `ServerUpdateTarget`/状态/进度/capability 驱动 |
| PR routing | connectionKey 推导 + `summarize_pull_request_routing` 分组摘要 + 循环按钮 | learned route 过滤、Select + capability/权限禁用 |
| 图标设置 | 仅解析 `environmentIcon` → `EnvironmentKind` | 写入 `EnvironmentIconMenu`、`environmentIcon` capability/lock |
| 自动环境 label | `ServerInfo.label` 来自 snapshot | `environmentName` 更新后 label 跟随与本地 target label 同步 |
