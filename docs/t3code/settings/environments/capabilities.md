# Environments 页面能力（capability / scope / 平台桥接）

对照基准：`packages/contracts/src/environment.ts`（`ExecutionEnvironmentCapabilities`、
`ServerSelfUpdateCapability`、`ServerInstallation`）、`packages/contracts/src/auth.ts`、
`packages/contracts/src/clientRpcPermissions.ts`、`packages/contracts/src/peerLink.ts`、
`packages/client-runtime/src/{environmentIdentity,environmentLinks,environmentsMap,cloudLink}.ts`、
`apps/web/src/components/settings/{ConnectionsSettings,LocalEnvironmentSetting,AddEnvironmentDialog,RenameEnvironmentDialog,SavedEnvironmentRows,LinkedEnvironmentsSettings,ServerUpdateAction}.tsx`，
以及 `apps/web/src/localEnvironment.ts`、`apps/web/src/state/environments.ts`。

> 本文只列 Environments 页面会读取/依赖的能力；完整 capability 表见上游
> `ExecutionEnvironmentCapabilities`。

## 1. 客户端/宿主环境能力

| 能力 | 判断来源 | 影响的 UI / 行为 |
| --- | --- | --- |
| 桌面桥接 `desktopBridge` | `window.desktopBridge` | `This app` 区块（`LocalEnvironmentSetting`）仅在 `desktopBridge.setLocalEnvironmentEnabled` 存在时渲染；`AddEnvironmentDialog` 的 `SSH` 模式仅在 `desktopBridge` 存在时显示；SSH 提交走桌面桥接（SSH config 发现、SSH 环境注册/隧道）。 |
| 桌面本机环境开关 | `isLocalEnvironmentDisabled()`（启动状态）+ `desktopBridge.setLocalEnvironmentEnabled` | 开关只反映启动时状态，切换需确认并重启进程；成功返回前禁用交互并显示 `Restarting…`；失败显示内联错误。 |
| 本机/主环境连接目标 | `PrimaryConnectionTarget` / 本地 catalog entry | List 视图的 `listedEnvironments` 排除 primary 与桌面本机 target；Map 视图仍展示 primary 环境节点。`environmentTransportLabel` 对 primary 返回 `This machine`，桌面本机 WSL 返回 `WSL`。 |
| 媒体查询 `md` | `useMediaQuery("md")`（`roomForMap`） | 仅在 >=md 时渲染 `Map`/`List` ToggleGroup；窄视口强制 `list`（不显 ToggleGroup）。 |
| T3 Connect 公共配置 | `hasCloudPublicConfig()` | 决定是否拉取云机器、渲染 `CloudRemoteEnvironmentRows`、显示 `RemoveT3ConnectEnvironmentDialog`、以及 `T3 Connect` 相关 router/relay 提示。 |
| 登录/云账号 | `useT3ConnectAccountPage()`、`useRelayEnvironmentDiscovery()` | 云机器发现（`checking` / `online` / `offline` / `error`），失败显示 `You appear to be offline.` 并提供 `Try again`；T3 Connect 移除弹窗里 `T3 Connect settings` 可点击跳转账号页。 |
| 原生/浏览器 | `isElectron`（`clientLabel`） | 客户端节点标题 `This device`（Electron）或 `This browser`；`LocalEnvironmentSetting`/SSH 等桥接能力同理。 |

## 2. 服务端 `ExecutionEnvironmentCapabilities`（Environments 页面相关）

以下字段为 `Schema.optionalKey(Boolean)` 或带默认值；客户端以**缺失/非 true 视为不支持**，
按能力隐藏/禁用对应交互（不要向旧 server 发送其不认识的设置补丁）。

| capability | 读取点 | 行为 |
| --- | --- | --- |
| `environmentName` | `RenameEnvironmentDialog` 阻塞检查；`ServerConfig` label 跟随 | 存在才允许重命名；否则提示 `Update T3 Code on this environment to rename it.`。设置补丁 `{ environmentName }`（空字符串表示机器名）且 descriptor label 实时更新。 |
| `environmentIcon` | `EnvironmentIconMenu` / `EnvironmentIconPicker` | 存在才允许写入 `{ environmentIcon }`（null 清空跟随 `platform.machine`）；设置页图标解析：`settings.environmentIcon` > `environment.platform.machine` > `desktop`（`resolveEnvironmentMachineKind`）。 |
| `serverSelfUpdate` | `ServerUpdateAction` / `ServerUpdatesAction` / `SavedBackendListRow` | 值域 `boot-service` \| `respawn` \| `desktop-managed`；决定更新方式与文案/能力，缺失时只能显示手动命令安装（结合 `serverInstallation`）。 |
| `serverInstallation` | 更新动作 | 值域 `{kind:"npx"\|"pnpm-dlx"\|"bunx"}`、`{kind:"npm-global", prefix}`、`{kind:"t3-launcher", launcher, baseDir}`；用于生成/展示手动更新命令（ForwardCompatibleOptional）。 |
| `npmReleaseLookup` | 更新动作 | server 能回答 `server.getNpmRelease`；缺失时不能查询目标版本。 |
| `serverSelfUpdateProgress` | 更新进度 | 支持进度事件/展示。 |
| `serverUpdateStaging` | 更新流程 | 支持暂存更新（旧 server 无）。 |
| `serverUpdateThreadContinuation` | 更新流程 | 更新后线程续跑能力。 |
| `desktopAppUpdate` / `desktopAppChannelSwitch` | 桌面端更新 | `desktopAppUpdate` 允许桌面 App 更新提示；`desktopAppChannelSwitch` 允许 server 更新请求切换更新通道。 |
| `pullRequests` / `pullRequestChecks` | PR 相关功能（header/行内 PR 能力） | PR 路由与 connected 会话的 PR 显示/操作依赖；无 `pullRequests` 时相关能力不可用。 |
| `peerLinks` | `offersLinkedEnvironments` / `LinkedEnvironmentsSettings` / `FleetGraph` | 缺失（旧 server）时**不得提供 linking**：`offersLinks=false`，`FleetLinking` 视为 `off`/`forbidden`，不显示 `Link several…`/帮助里的拖拽/多选说明、不显示 linked 区块创建动作。 |
| `mcpModeLimitHeader` | 决定能否作为 link 目标 | 只有设置该 capability 的环境才能被其他环境链接（其 `/mcp` 会按 `T3-Mode-Limit` 收窄模式）。 |
| `linkFence` | 决定能否作为 link 目标 | 只有设置该 capability 的环境才能被链接（`linkOrigin` 隔离，避免改动用户自己的线程）。 |
| `linkThreadStream` | linked thread 读取 | 支持 `PEER_LINK_THREAD_STREAM_ROUTE`：link 会话读取 thread stream/history/detail；缺失时不可订阅 linked 环境线程。 |
| `linkClientPairing` | link 的 client 配对 | 支持为 link 的客户端签发一次性 pairing credential。 |
| `linkPairingForLink` | link 配对码 | 同一路由为另一环境的 link 签发 pairing code。 |
| `peerLinkPairingCodes` | `PeerLinkSummary` / `LinkEnvironmentDialog` | 支持 `peerLinks.pairClient` / `pairLink` 等配对码流程。 |
| `mcpApprovalCodes` / `mcpHostedApproval` | MCP 访问（与 Sharing & access 共享） | 影响 MCP 设备审批/配对码（Environments 侧主要体现为 MCP URL / link 权限相关说明）。 |
| `connectionProbe` | Routes 列表/探测 | 缺失时不能主动探测 route 延迟/可达性，`EnvironmentRoutesList` 不显示探测结果。 |
| `localServerStop` | 本机 server 生命周期 | Windows/旧 server 不支持停止被发现的本地 server（影响 `This app`/本机相关动作，见上游注释）。 |
| `serverBrowser` 等 | 其它页面 | 不直接驱动 Environments 页面。 |

> 注意：`offersLinks = offersLinkedEnvironments(serverConfig)` 需要 server 的
> `peerLinks` 与相关基础 capability 同时满足；`FleetGraph` 的 `offersLinks`、
> `canWriteAccess`、`hasLinkAddress` 都来自 `FleetEnvironmentInput`（`EnvironmentsMap.tsx:272-330`）。

## 3. 认证 scope / 权限

### 3.1 环境级写权限（设置修改）

- `AuthAccessWriteScope`：被 `useEnvironmentsWithScope(environments, AuthAccessWriteScope)`
  用于判断本客户端在某环境是否能创建/修改资源（linking 的 `canWriteAccess`）。
- 重命名 / 图标修改 / 其他 `server.updateSettings` 写入要求该环境会话具备写权限
  （`environmentIdentity.ts` 的 `canWriteSettings`）：
  - `environmentRenameLock`：
    - 无 `environment`（未连接/无 `serverConfig`）：`Connect to this environment to rename it.`
    - 无 `capabilities.environmentName`：`Update T3 Code on this environment to rename it.`
    - 无写权限：`NO_PERMISSION`（无法写入设置时的权限提示）。
  - `environmentIconLock`：
    - 无 `environment`：`Connect to this environment to change its icon.`
    - 无写权限：`NO_PERMISSION`。
- `AuthAccessWriteScope` 也在 `clientRpcPermissions.ts` 中用于
  `peerLinks.link` / `peerLinks.unlink` / `peerLinks.answerRequest` /
  `peerLinks.pairClient` / `peerLinks.pairLink` 的 RPC 鉴权；`peerLinks.pairLink`
  另有额外校验（`clientRpcPermissions.ts:146`）。
- `AuthRelayReadScope` / `AuthRelayWriteScope` 等 relay/cloud 相关 scope 控制
  T3 Connect 隧道/云链接的读取与写入（具体见 Sharing & access 与 `auth.ts`）。

### 3.2 环境能力矩阵（Pull request routing）

- `PullRequestRoutingSettings` 的权限值域：`off` / `read` / `read-write`
  （`PullRequestRoutingPermission`）。
- `pullRequestRoutingConnectionKey(entry)`：信任绑定在**已保存的连接端点**上，而不是
  server 自报的环境 id：
  - 单 route 用该 route 的 key；多 route 用排序后的 key 数组；
  - 跳过 `BearerConnectionProfile.learned === true` 的 leaked/learned route；
  - `RelayConnectionTarget`：`["RelayConnectionTarget", environmentId]`；
  - `SshConnectionTarget`：需要 `SshConnectionProfile`，包含 alias/hostname/username/port；
  - 其他（`PrimaryConnectionTarget` 或 Bearer）需要有效 `http(s)/ws(s)` base URL 且不能含
    userinfo；否则返回 `null`（该环境下拉禁用，权限视为 `off`）。
  - 更换地址/新增 route 会使旧信任失效；仅重排 routes 保持信任。
- 权限存储：`StoredPullRequestRoutingPermission { environmentId, connectionKey, permission }`，
  位于 `ConnectionCatalogDocument.githubRoutingPermissions`（历史字段名，兼容旧客户端）。
- `PullRequestRoutingSettings` 下拉的 `disabled` 条件：
  `!catalog.isReady || saving || pullRequestRoutingConnectionKey(entry) === null`。
- 写权限/scope：`setPullRequestRoutingPermission` 是本地 catalog 写入；保存失败 toast
  `Could not save pull request routing permission`。

## 4. Peer link 能力与状态

- 由 `peerLinks.list` 返回 `PeerLinkSummary[]`，按宿主机环境分别查询/刷新；
  刷新时机：`useLiveRefresh` + focus/show 重新拉取（跨客户端变更不会推送给本地）。
- `PeerLinkHealth` 映射（`linkForm.ts` / `peerLinkStatusText`）：
  `Connected` / `Connecting` / `Stale` / `Permission needed` / `Unavailable` 等；`peerLinkFailureKind` 将错误分类为可翻译的失败原因
  （缺 capability、版本过旧、权限不足、网络等）。
- `FleetLinking` 状态（`environmentsMap.ts`）：
  `ready`（可从此机器创建 link）、`disconnected`（未连接）、`off`（该环境未开启/不支持
  linked environments）、`forbidden`（会话无写权限）；只有 `ready` 的环境进入
  `Link several…` 的 `sources`。
- `LinkableMachine`（`linkForm.ts`）：聚合已连接环境、已知 peer link 与 T3 Connect
  账号机器，带 `machine`（机器种类）、可达地址（`hasLinkAddress`）、可用性
  （`checking/online/offline/error`）等字段。
- Link 权限/访问（`AuthMcpClientAccess`）：值域为
  `read-only` / `approval-required` / `auto-accept-edits` / `auto` / `full-access`
  （`mcpClientScopes` 将其映射为 `AuthOrchestrationReadScope` 等 grant scopes），
  驱动 `LinkEnvironmentDialog` 的权限选择与 `LinkDetails` 展示；
  `peerLinks.pairClient`/`pairLink` 受 `AuthAccessWriteScope` 限制。

## 5. 存储/状态能力边界

- 本机 catalog 写入（`ConnectionCatalogDocument`）只属于当前客户端/当前设备：
  `disabledEnvironmentIds`、`pinnedEnvironmentIds`、`removedEnvironmentIds`、
  `githubRoutingPermissions`、`lastConnectedRoutes` 均为**本设备本地状态**，
  不会通过 server settings 同步到其他设备。
- 环境自身设置（`environmentName`、`environmentIcon`、`serverSettings` 等）通过
  `server.updateSettings` 写入 server，所有客户端可见；因此 Rename / Icon 需要
  `serverConfig` 已连接且具备对应 capability/写权限。
- `ServerConfig.environment.capabilities` 是能力判断的唯一来源（不要从
  `serverVersion` 推断）；`EnvironmentDescriptor` 只保证基础字段，旧 server 缺字段时
  按 `false`/`null` 处理。

## 6. 当前 Rust 实现的能力映射（缺口速览）

- 已解析：`environmentName`（`ServerInfo.environment_name_capability`）、`platform.machine`
  与 `settings.environmentIcon` 优先级（`EnvironmentKind` / `resolve_environment_machine_kind`）。
- 未解析/未接入：`environmentIcon`、`serverSelfUpdate` / `serverInstallation` /
  `npmReleaseLookup` / 更新相关全部 capability；`peerLinks` 及全部 link* 能力；
  `pullRequests` / `pullRequestChecks`；`connectionProbe`；桌面桥接（`desktopBridge`、
  SSH 发现/注册、`setLocalEnvironmentEnabled` 真实重启）；T3 Connect 云发现/登录态。
- 未区分：`AuthAccessWriteScope` / rename/icon lock、`FleetLinking` 的
  `ready/disconnected/off/forbidden`、PR routing 的 connectionKey/learned route 过滤。
