# Environments 页面组件细节

对照基准：本机 t3code 源码（`apps/web/src/routes/_chat.settings.connections.tsx`、
`apps/web/src/components/settings/ConnectionsSettings.tsx`、
`EnvironmentsMap.tsx`、`EnvironmentsMapDetails.tsx`、`SavedEnvironmentRows.tsx`、
`EnvironmentRow.tsx`、`EnvironmentIconPicker.tsx`、`LocalEnvironmentSetting.tsx`、
`AddEnvironmentDialog.tsx`、`RenameEnvironmentDialog.tsx`、`EnvironmentRoutesList.tsx`、
`LinkedEnvironmentsSettings.tsx`、`LoadBalancingSettings.tsx`、
`PullRequestRoutingSettings.tsx`、`ServerUpdateAction.tsx`、
`apps/web/src/components/clerk/RemoveT3ConnectEnvironmentDialog.tsx`，以及
`packages/client-runtime/src/{environmentIdentity,environmentLinks,environmentsMap,cloudEnvironmentPresentation,linkForm,state/peerLinks,connection/presentation,connection/routes}.ts`）。
以下全部为源码事实；「当前实现」指本仓库 `crates/t3_ui/src/settings/environments/` 与
`crates/t3_ui/src/settings/load_balancing.rs`。

## 0. 页面入口与总体布局

- 路由 `/settings/connections` → `ConnectionsSettings view="environments"`
  （`_chat.settings.connections.tsx`）。`/settings/access` 复用同组件的 `view="access"`，
  两页共享 `ConnectionsSettings` 外壳与 `settingsLayout.tsx`。
- environments 视图的区块顺序（`ConnectionsSettings.tsx:1623-1810`）：
  1. **`This app`**（`desktopBridge` 存在时）：`LocalEnvironmentSetting`
     （search id `local-environment`）。
  2. **`Environments`**（search id `remote-environments`）：
     - `titleAction`：视口 `useMediaQuery("md")` 为真（`roomForMap`）时显示
       `ToggleGroup`（`Show environments as`：`Map` / `List`）；默认 `map`，
       否则 `list`，用户选择保存在 `pickedEnvironmentsView` 本地状态。
     - `headerAction`：`ServerUpdatesAction`（仅 `savedServerUpdateTargets` 非空）+ `AddEnvironmentDialog`。
     - 内容按 `environmentsView` 二选一：`EnvironmentsMap` 或列表
       （Pinned / Other environments 分组 + `CloudRemoteEnvironmentRows`）。
  3. `RemoveT3ConnectEnvironmentDialog`（仅 `hasCloudPublicConfig()`）。
  4. **List 视图专有**：每个 `usePeerLinkHosts()` 宿主机一份
     `LinkedEnvironmentsSettings`（多宿主机时带环境 label，第一个为搜索目标）。
  5. `LoadBalancingSettings`（仅 2 个及以上可负载均衡环境时）。
  6. `PullRequestRoutingSettings`（仅 2 个及以上环境时）。
- **List 与 Map 的环境集合不同**：
  - List 的 `listedEnvironments` 排除 `PrimaryConnectionTarget` 与桌面本机连接
    （`ConnectionsSettings.tsx:300-320`）；Pinned 始终排在非 pinned 前面，
    `hasPinnedListedEnvironments` 时才显示 `Pinned` / `Other environments` 标题。
  - Map 的 `useFleetGraph` 使用 `useEnvironments()` 的全部环境（含 primary）构建
    `FleetNode`，每列标题 `This app` / `Environments` / `Linked machines`。
- 错误行 `savedBackendError` 显示在 `Environments` 区块顶部，重试/操作由行内动作触发。
- 当前实现：`crates/t3_ui/src/settings/environments/mod.rs` 组装页面，
  `this_app.rs`、`environments/{mod,map,add_environment_dialog,rename_environment_dialog}.rs`
  分担各组件；List/Map 切换与分组已实现，但 List 仍包含当前环境行（与上游
  `listedEnvironments` 不一致），且尚无 Linked / Cloud / ServerUpdates 组件。

## 1. `This app`：`LocalEnvironmentSetting`

`LocalEnvironmentSetting.tsx` 全文：

- 仅当 `window.desktopBridge?.setLocalEnvironmentEnabled` 存在时渲染，否则返回 `null`。
- 初始状态来自 `!isLocalEnvironmentDisabled()`（启动时状态，当前会话不因操作立即翻转）。
- 单行：标题 `Local environment`（列表页搜索项 `local-environment`），描述按状态：
  - 开启：`Run agents on this computer. Turn off to use T3 Code only with remote environments.`
  - 关闭：`Turned off. Agents only run in remote environments.`
- Switch `aria-label="Local environment"`，`disabled={isUpdating}`；切换先打开
  `AlertDialog`，不直接写入。
- 确认弹窗（`AlertDialogPopup`）：
  - 标题：关闭时 `Turn off local environment?`，开启时 `Turn on local environment?`
  - 描述：关闭 `T3 Code will restart without running a server on this computer. Any agents and terminals running here will stop, and other devices will no longer be able to connect to this computer. Your projects, history, and remote environments are unaffected.`；
    开启 `T3 Code will restart and start running a server on this computer again.`
  - 失败时在 footer 上方显示 `cause.message ?? "Couldn't change this setting."`（`text-destructive`）。
  - Footer：`Cancel`（outline，`disabled={isUpdating}`）+ 确认按钮
    （开启时 `variant="destructive"`）；提交中显示 `<Spinner size="sm" /> Restarting…`；
    文案为 `Restart and turn off` / `Restart and turn on`。
  - `onOpenChange` 在 `isUpdating` 时忽略关闭；关闭时清空 error。

当前实现 `this_app.rs` 已对齐文案与确认弹窗结构；差异是原生客户端目前没有 Electron
`desktopBridge` 的真实重启流程，确认后只更新本地偏好（无重启/取消进行中状态）。

## 2. `Environments` 区块标题栏

- 标题 `Environments`，无额外描述。
- `ToggleGroup`（`aria-label="Show environments as"`）：仅 `roomForMap` 存在；
  `value={[environmentsView]}`，选项 `Map` / `List`。窄视口只渲染 List，不渲染开关。
- `headerAction`：
  - `ServerUpdatesAction`：当 `savedServerUpdateTargets.length > 0`
    （`savedServerUpdateStates` 从已注册目标筛出有更新状态的环境），
    `variant="ghost-muted"`；展示/触发各环境 server 更新（`useServerUpdate`/`useUpdateEverything`
    共享逻辑，包含 `serverSelfUpdate` 能力、自更新进度、重启续跑等）。
  - `AddEnvironmentDialog`：`key={addPrefill?.environmentId ?? "any"}`，
    `open={addBackendDialogOpen || addPrefill !== null}`，传 `prefill`、`routeTarget`、
    `error={savedBackendError}`、`savedEnvironments`、`onOpenChange`、`onErrorChange`。
- 当前实现：Map/List 切换、`AddEnvironmentDialog` 已对齐；`ServerUpdatesAction`
  尚未实现，`AddEnvironmentDialog` 目前只支持 Remote link（见 §6）。

## 3. List 视图

### 3.1 分组标题

- 仅 `hasPinnedListedEnvironments` 为真时出现：
  - 首个 pinned 行前：`Pinned`。
  - pinned 段结束位置：`Other environments`。
- 标题样式：`bg-muted/20 px-3 py-1.5 text-xs font-medium text-muted-foreground sm:px-4`
  （当前 `env_group_heading` 使用 `p.hover` / 10pt）。

### 3.2 `SavedBackendListRow`

`SavedEnvironmentRows.tsx:241-700`，一行环境由这些部分组成：

- 容器：`EnvironmentRow` 卡片壳（`kind`、`label`、`dimmed={!enabled}`、`subtitle`、
  `below`、`detail` 与右侧 children；`EnvironmentRow.tsx`）。
- **图标**：`EnvironmentMachineIcon`（`resolveEnvironmentMachineKind` 解析机器种类）。
- **标题**：环境 label（`environment.label`）。
- **副标题**（`SavedEnvironmentRows.tsx:256-361`）是一段复合行：
  `transport · status · [版本] · <Routes 按钮> · <Permissions 按钮>`：
  - transport 来自 `environmentTransportLabel`：
    - `PrimaryConnectionTarget` → `This machine`；
    - 多 route：当前使用中为 `via {routeLabel}`，未连接取首个 route 的 label；
    - `relayManaged` → `T3 Connect`；桌面本机 WSL target → `WSL`；
    - `SshConnectionTarget` → `SSH user@host[:port]`；
    - 其余 → `displayUrl ?? "Remote link"`。
  - status 来自 `savedBackendStatus`：关闭 → `Off`；`connected` → `Connected`；
    `connecting` → `Connecting`；`reconnecting` → `Reconnecting`（带错误时
    `Reconnecting: {error}`，或 `Waiting for approval`）；`unsupported` → `Client not supported`；
    `error` → `Connection failed[: error]`；`offline` → `Offline`；`available` → `Not connected`。
    `tone="error"` 且启用、非更新重启、无诊断时用 `text-destructive`；有 `diagnosis` 时
    副标题只显示 transport（完整失败原因在诊断摘要里）；更新中显示 `Restarting`；
    `versionMismatch` 时追加 `serverVersion`（未连接时 `Last known host version x`）。
  - Tooltip（`statusTooltip`）含完整状态、`Switched off`、版本更新提示。
  - **Routes 按钮**：`Routes`（恰好 1 条）或 `N route(s)` + `ChevronRightIcon`，
    `aria-expanded={routesOpen}`，点击切换下方 `EnvironmentRoutesList` 展开（不是独立折叠行）。
  - **Permissions 按钮**：`Permissions` + `ChevronRightIcon`，点击展开
    `SessionPermissions`（`routeContext`，`id=remote-permissions-{environmentId}`）。
- **below**：`ConnectionDiagnosisSummary`（有诊断时，含退避 `retryAt`、`attempt`、
  展开/收起）与 `ServerUpdateProgress`（更新状态非 idle 时）。
- **detail**：展开后的诊断面板 `ConnectionDiagnosisPanel`（含 `Try again`、登录过期时
  `reloadsToRetry`、仅 relay route 时 `Add route`）、`EnvironmentRoutesList`、
  `SessionPermissions`。
- **右侧 children**（`SavedEnvironmentRows.tsx:412-547`，从左到右）：
  1. 更新动作：`unsupported && serverUpdateRequired` 且未运行时显示
     `OutdatedServerUpdateAction`（`Update` / `Retry update`）；`enabled && isConnected &&
     versionMismatch` 且更新状态 idle/failed 时显示图标版 `ServerUpdateAction`。
  2. Pin 图标按钮（`PinIcon`/`PinOffIcon`，常用 `Pin`/`Unpin`，`aria-pressed`）。
  3. Switch：`checked={enabled}`，`disabled={isRemoving || blocked}`，label
     `Switch off` / `Switch on` / `Client not supported`。
  4. More 菜单（`EllipsisIcon`）：`Pin`/`Unpin`、`EnvironmentIconMenu` 子菜单、
     `Rename…`、`Routes`/`Hide routes`、`Copy MCP URL`（有 `mcpUrl` 时）、
     `Copy trace ID`（有 `errorTraceId` 时）、分隔线、`destructive` 项
     `Remove from this device…`（移除中 `Removing…`）。
  5. 内嵌 `RenameEnvironmentDialog`（连接时传 `serverConfig`，否则 `null`）。
- **移除确认（`ConnectionsSettings.tsx:695-706`）**：
  - `relayManaged && hasCloudPublicConfig()` → 打开 `RemoveT3ConnectEnvironmentDialog`；
  - 其他环境 → `requestConfirmDialog`（destructive）：标题
    `Remove {label} from this device?`，正文
    `This forgets its pairing, credentials, and cached threads here. Switch it off instead to keep it saved.`；
    确认后 `removeSavedBackend`。
- **当前实现**：List 行仅有图标/标题简单副标题（`This machine/Remote link ·
  Connected/Not connected/Off`）、Pin、Switch、Rename、Remove（无确认）、More 菜单
  （无 Routes/Permissions/Icon/MCP/trace），缺少复合副标题与 Routes/Permissions 展开、
  诊断、版本更新、`removingEnvironmentId`、`OutdatedServerUpdateAction`。

### 3.3 `CloudRemoteEnvironmentRows`

`SavedEnvironmentRows.tsx:700-1069` 与 `CloudEnvironmentConnectList`（状态层）。

- 仅在 `hasCloudPublicConfig()`（T3 Connect 公共配置可用）时发现并渲染云机器；从
  `useRelayEnvironmentDiscovery` 拉取一次账号机器（`useConnectMachines`），区分
  `checking` / `online` / `offline` / `error` 与失败重试（`You appear to be offline.`）。
- `CloudLinkRow` / `ConfiguredCloudLinkRow`：
  - 未保存的云机器（`FleetConnectMachineInput`，来自 `availableCloudEnvironmentPresentation`）：
    显示机器图标、label、可用性摘要（`Available · Relay online` / `Not on this device` /
    `Offline` / `Status unknown` / `Client not supported`）、状态点与添加动作
    （`CloudLinkSwitch`）；点击后进入配对/注册流程；
  - 已保存/已配置的云环境行：展示该环境通过 `cloudLink` 读到的
    `EnvironmentCloudLinkStateResult`（是否已连接 relay、managed tunnel、
    publish/webhooks 偏好）与 `T3ConnectTunnelUsage`（账号 tunnel 使用量/上限）、
    云端连接开关及断开动作；变更通过 `reconcileCloudLink`（`link`/`unlink`/
    `updatePreferences`，受 `AuthRelayReadScope`/`AuthRelayWriteScope` 与 tunnel 上限限制）。
- `EmptyRemoteEnvironments`：无已保存远端环境时的空态提示（`No remote environments yet.` 等）。
- `RemoveT3ConnectEnvironmentDialog`（`components/clerk/`）：
  - 标题 `Remove {label} from this device?`，第一段
    `This forgets its pairing, credentials, and cached threads here.`；
  - 第二段按账号注册状态：
    - `registered`：`It stays on your T3 Connect account and keeps its host space. Deregister it in T3 Connect settings to free it.`
    - `unregistered`：`It's no longer on your T3 Connect account.`
    - 其他：`This doesn't change your T3 Connect account. To deregister it there, use T3 Connect settings.`
    （`T3 Connect settings` 为可点击 InlineButton，打开账号设置页）
  - Footer：`Cancel`（outline）+ `Remove from this device`（destructive）；确认后
    `removeSavedBackend`（写入 `removedEnvironmentIds`，发现流程不会自动加回，直到重新添加
    或退出登录清空）。
- 当前实现：完全没有云机器发现、CloudLink 行、空态和 `RemoveT3ConnectEnvironmentDialog`。

## 4. Map 视图

### 4.1 `EnvironmentsMap` / `FleetCanvas`

`EnvironmentsMap.tsx`：

- 输入 `FleetGraph`（见 `data-model.md` §4）由 `buildFleetGraph` 生成，节点：
  - `client` 节点：`This device`（Electron，图标 `AppWindowIcon`）或 `This browser`；
    胶囊节点。
  - 环境节点卡片：`EnvironmentMachineIcon` 状态圆点、label（两行截断）、
    `connectionPhaseTitle` 副标题、被选中 `ring-2 ring-primary ring-inset`、禁用态
    虚线边框/降透明、未匹配搜索 `opacity-40`。
  - `connect` 节点（T3 Connect 云机器）：`CloudEnvironmentConnectList` 发现的账号机器，
    显示机器图标、label、`availability`（`checking/online/offline/error`）以及未添加
    （`offered` 路线）/已保存状态。
  - `target` 节点（linked 对端机，位于 `Linked machines` 列）：`LinkIcon` 或机器图标、
    link 标题、`address`（无地址时显示 dashed 占位）、健康状态；
    仅在有 peer link 数据时出现。
- 背景：`backgroundImage: radial-gradient(circle, color-mix(...muted-foreground 28%, transparent) 1px, transparent 1px)`，
  `backgroundSize: 24 * scale` 点阵，`backgroundPosition` 随平移。
- 路线：SVG S 曲线从 client 到每个环境/链接目标；`ROUTE_STYLES`
  （`wire` 颜色 / `width` / `dash`，仅当前位置 `in-use` 用 success）：
  - `in-use`: `text-success`，1.75 实线，标签 `In use`
  - `standby`: `text-muted-foreground/60`，1 实线，标签 `Standby`
  - `trying`: `text-warning`，1，dash `1 4`，标签 `Connecting`
  - `down`: `text-muted-foreground/60`，1，dash `4 4`，标签 `Not connected`（图例显示 `Offline`）
  - `idle`: `text-muted-foreground/40`，1，dash `4 4`，标签 `Not in use`
  - `refused`: `text-destructive/80`，1，dash `4 4`，标签 `Sign-in refused`
  - `offered`: `text-muted-foreground/50`，1，dash `1 4`，标签 `Not added`
    （T3 Connect 尚未添加的云机器，无保存路线）
  每条路线还有路线类型 pill（`routeKindLabel`），选中/当前 route 的 wire 加粗。
- 画布交互（`usePanZoom`）：
  - 拖拽平移、滚轮（含 Ctrl/Cmd 缩放）、双指缩放、点击空白清除选择；
  - 节点点击选中（再次点击或点击空白取消）；Shift-click / Shift-drag 多选（`Link several…`）；
  - 键盘：方向键在节点间移动焦点/选择，Enter/Space 触发，Esc 清除；
  - `selectedIds` 多选状态，工具栏显示 `N selected` + `Clear selection`；
  - `Fit` 按钮：`held === null` 表示自动 fit，此时 Fit disabled；缩放步进/范围见上游 `usePanZoom`。
- 工具栏：
  - 搜索框 `Find a machine`（`SearchIcon`），右侧状态 `N match(es)` /
    `No machine by that name`（`role="status"`）；Enter 选中/定位首个匹配，Esc 清空；
  - 搜索匹配基于 label/环境信息；未匹配节点 opacity 40；
  - `Link several…`：仅当 `sources = nodes.filter(linking === "ready")` 非空时显示；
  - 问号按钮 `How to use the map`：Popover 列出操作说明（项目符号）：
    - `Select a machine to manage it.`
    - 有 linking 能力时追加 `Drag from a machine's + to link another.` 与
      `Shift-click or Shift-drag to select several machines at once.`
    - `A link reaches one machine and stops there.`
- 图例（画布下方 `FleetLegend`）：`In use` / `Standby` / `Offline` / `Link`（有
  linking 时含对应颜色/线型样本，样本线宽 = `ROUTE_STYLES.width + 0.25`）；
  右侧缩放控件 `Zoom out` / `Zoom in` / `Fit the map to view`。

当前实现 `map.rs`：已补齐点阵、状态圆点、卡片描边/禁用/截断、路线分状态线型、
搜索状态与 Enter 首匹配、缩放 `Option<f32>`/Fit disabled、图例、客户端/环境详情；
仍缺 peer link 节点/列/连线/多选拖动/平移、云机器节点与 `offered` 状态、键盘导航、
`warn/refused/trying` 等连接阶段、字面虚线卡片边框和视口感知自动 fit。

### 4.2 `FleetDetails` / `EnvironmentsMapDetails`

- 详情栏固定在画布下方，`min-h-20 border-t border-border/60`；未选中显示
  `FleetSummary`（`N machines, no links`；有 link 关注时显示 link 摘要/问题）。
- 选中客户端节点：`ClientDetails`：
  - 标题 `This device` / `This browser`（14pt/500）+ `{connected} of {total} connected`；
  - 说明 `Each line from here is a saved route to an environment.`；
  - 有 link 时追加 linked machines 摘要。
- 选中环境节点：`NodeDetails`：
  - 复用 `renderSavedEnvironment(environment)`（Map 行默认 `initialRoutesOpen`），
    无已保存配置时退回 `EnvironmentRow` 展示 label/transport/status；
  - 未连接且已保存且启用时显示 `Reconnect` 行（`retryNow`）；
  - 有 peer links 时显示 `Linked environments` 区块（出/入 link 摘要、状态、权限、
    创建 link 的动作）；
  - 云机器详情（`ConnectMachineDetails`）：可用性、`Add to this client` 动作。
- 选中 link 节点：`LinkDetails`：
  - 对端环境 label、link 方向、状态（`peerLinkStatusText`：`Connected` /
    `Connecting` / `Stale` / `Permission needed` / `Unavailable` 等）、创建/删除/重试、
    访问级别（`read` / `write` / `read & act` 等）与撤销。
- 当前实现：已实现 `FleetSummary`、环境 `EnvironmentRow` 复用（带 Pin/Switch/More）、
  当前环境未连接时的 `Reconnect` 行、`ClientDetails`；缺 link/cloud 节点详情、
  有 link 时的摘要与 `EnvironmentRow` 的 Routes/Permissions 内容。

## 5. `RenameEnvironmentDialog`

`RenameEnvironmentDialog.tsx`：

- `DialogPopup`（`max-w-md`，`showCloseButton` 默认 true），标题 `Rename environment`。
- `Name` 输入框：placeholder `Machine name`，`maxLength={ENVIRONMENT_NAME_MAX_LENGTH}`（64），
  初始为目标环境当前名称；提交 trim 后写 `server.updateSettings({ environmentName })`；
  空字符串由 server 解释为机器名。
- 阻塞文案（与上游 `renameBlockedReason` 一致）：
  - 无 `serverConfig` 或环境未连接：`Connect to this environment to rename it.`
  - server 无 capability `environmentName`：`Update T3 Code on this environment to rename it.`
  - scope 不允许写：`You don't have permission to rename this environment.`（或同等写权限提示）
- 保存禁用条件：名称 trim 后等于当前名称、超过 64 字符、有阻塞原因、或正在保存。
- Footer：`Cancel` / `Save`（保存中 spinner）；失败保留弹窗并显示 `onError`；成功关闭并
  等待 server config 更新 label。
- 当前实现 `rename_environment_dialog.rs`：已对齐模态/文案/64 字符/连接与 capability
  阻塞；区别是保存采用本地乐观更新 + `updateSettings` 取值（未等待 RPC 结果/错误保留，
  无写 scope 分支）。

## 6. `AddEnvironmentDialog`

`AddEnvironmentDialog.tsx` + `ConnectionsSettings.logic.ts` + `environmentForm.ts`：

- Modal（`max-w-3xl`），标题 `Add Environment`，说明
  `Pair another environment to this client.`；右上角关闭按钮；受控 `open`。
- 模式选择（`grid sm:grid-cols-2`）：
  - **Remote link**（`ChevronsLeftRightEllipsisIcon`）：
    说明 `Enter a backend host and pairing code.`。
  - **SSH**（`TerminalIcon`，仅 `desktopBridge` 存在时显示）：
    说明 `Use local SSH config, agent, and tunnels for the backend.`；字段
    `SSH host or alias`（支持从本地 SSH config 发现主机选择/自动填充）、`Username`、`Port`。
- **Remote link 字段**：
  - `Host`（placeholder `backend.example.com`）、`Pairing code`（placeholder `PAIRCODE`）；
  - Host 输入完整配对 URL 时自动拆分填充（`parsePairingUrlFields`：query/hash `token`、
    hosted `?host=...&token=...`）；Host + code 解析由 `parseRemotePairingFields` 校验：
    `Enter a backend host.` / `Enter a pairing code.`
  - 提示 `Paste a full pairing URL here to fill both fields automatically.`
  - `prefill`（从路由/其他页面带入 host + code 或 environment 信息）与
    `routeTarget`（选择给已有环境添加 route 时：预填 host、隐藏/跳过普通添加模式，
    按钮变为 `Add route`）会影响提交字段；
  - `savedEnvironments` 用于提示已保存环境重名/已存在（避免重复添加）。
  - 错误行显示 `error` prop 或本地提交错误（`text-destructive`）。
  - 提交按钮：全宽 outline `PlusIcon` + `Add environment`（routeTarget 模式 `Add route`）；
    进行中 `Adding…` + spinner；所有输入与关闭按钮在 `isAddingSavedBackend` 时禁用。
- **SSH 字段**（同模式）：
  - `SSH host or alias` / `Username` / `Port`；支持本地 SSH config 发现与选择；
  - 仅 SSH 模式下提交走 `window.desktopBridge` 的 SSH 环境注册/隧道流程；
  - 错误行与按钮同样全宽 `Add environment`（或 `Add route`）。
- 关闭/遮罩/Esc：`handleOpenChange(false)` 清空错误、prefill 与本地状态（有进行中请求时禁用）。
- 当前实现：模态、Remote link 卡片/字段/提示/错误/提交与 URL 解析已对齐；
  尚无 SSH 模式（无桌面桥接）、`prefill`/`routeTarget`/已保存重复提示/进行中状态。

## 7. `EnvironmentRoutesList`

`EnvironmentRoutesList.tsx`：

- 渲染某环境的已保存 route 列表（`ConnectionRoutePresentation[]`）：
  - 每行显示 route 类型标签（`Local` / `LAN` / `Tailnet` / `Public` / `Relay` / `SSH` 等，
    来自 `connectionRouteKind` + 可选 `label`）、地址（`displayUrl` / host）、
    当前使用标记（`In use`）、延迟/最后连接状态；
  - 可切换/设为当前（`setActiveRoute`）、删除（`removeRoute`）、重排（拖拽排序
    `SortableRouteRow`，写 `setRoutesInCatalog`）；
  - 禁用/错误 route 显示 `Refused` / `Unavailable` 等文案与重试；
  - 行尾操作：复制地址、重试探测、移除。
- 底部 `Add route` 按钮：打开 `Add route` 表单/对话框（地址、类型、标签、可选认证），
  新增写回 catalog 并探测；`onAddRoute` 也可从 Map/List 行传入预填目标。
- 受 capability 限制：server 不支持 `connectionProbe`/多路线时只展示单一路线或只读；
  写权限不足时隐藏/禁用编辑动作。
- 当前实现：无 Routes 数据模型与 `EnvironmentRoutesList`；List/Map 行只有 no-op `Routes` 菜单。

## 8. `LinkedEnvironmentsSettings`

`LinkedEnvironmentsSettings.tsx`、`LinkSeveralEnvironments.tsx`、`LinkEnvironmentDialog`
（同文件内）、`LinkAccessPicker.tsx`、`LinkMachineSelect.tsx`、
`packages/client-runtime/src/{linkForm,linkRequest,link-batch,state/peerLinks}.ts`：

- 每个宿主机环境渲染一个 `SettingsSection`（由 `ConnectionsSettings` 遍历
  `usePeerLinkHosts()`；标题 `Linked environments`（search id `linked-environments`），
  多宿主机时追加 `· {environmentLabel}`，仅第一个带 section id）。仅 List 视图显示。
- 数据来自 `peerLinkEnvironment.list({ environmentId })`（`PeerLinkSummary[]`），
  窗口 focus/show 时重新拉取（`useLiveRefresh(..., intervalMs: null, refreshOnShow: true)`）；
  加载中 `Loading linked environments…`（`role="status"`）；错误
  `Could not load linked environments` + 错误原因；空态
  `No linked environments` / `Link another machine running T3 Code, such as a VPS, so agents here can launch and drive threads there.`。
- 每页最多显示 100 条（`LINKS_PER_PAGE`），超出显示
  `Show more (N left)` 并把焦点移到新增首行（`LinkSeveralEnvironments` 场景避免上千行）。
- 行内容（`LinkedEnvironmentRow`）：
  - `ConnectionStatusDot` + 对端 `link.label`；
  - 副标题 `{accessConfig[link.access].label} · {peerLinkStatusText(health)}`：
    - status 点颜色：`reachable` 且无过期 → success；`reachable` 且
      `expiresInDays !== null`（5 天内过期警告）→ warning；`expired` / `failing` →
      destructive；`unreachable` → muted；
    - `peerLinkStatusText`：`Expired. Link it again with a new pairing code.` /
      `Not answering right now.`（或 `lastError` 详情）/ failing detail /
      `Reachable` 或 `Expires in N days. Link it again to renew.`；
  - 地址行 `link.urls.join(", ")`；
  - 有 `peerLinkEnvironment.unlink` 权限（`AuthAccessWriteScope`）时显示
    `Forget` / `Forgetting…`（`useForgetPeerLink`：先 `requestConfirmDialog` 确认，
    再 `peerLinks.unlink({ environmentId })`；失败 `Could not forget the link` toast，
    成功 toast 显示 `endedThere` 时提示对端也已结束）。
- 区块 headerAction（需要 `peerLinkEnvironment.link` 权限）：
  - 其他已保存环境数 `> 1` 时显示 `Link several…`（`outline xs`，打开
    `LinkSeveralEnvironmentsDialog`）；
  - `Link` 按钮（`PlusIcon`，`default xs`，打开单环境 `LinkEnvironmentDialog`，
    按钮文案来自“link an environment”动词）。
- `LinkEnvironmentDialog`（`max-w-md`，标题按来源变化）：
  - 标题：`Link an environment`（无 source）；`Link {source} to {through}`（经其他环境
    取码）；`Link {source} to another machine`（手填地址）；
    `Link {source} to {target}`（选中机器）；
  - 说明：`Agents here can then launch, message and wait on threads there. It appears under Clients in that environment's Sharing & access, where it can be revoked.`
  - 字段：
    - `LinkMachineSelect` 选择机器（来自已连接环境、已有 link、T3 Connect 云机器；
      显示 `Linked` / `T3 Connect` / `Not connected` 状态，或 `ANOTHER_ADDRESS` 手填）；
    - 未选/未连接时显示 `Address`（placeholder `https://box.example.ts.net`）+
      `LinkAddressWarning` 地址风险提示（例如明文 http/公网地址）；
    - 无法 mint pairing code 时显示 `Pairing code` 输入（placeholder
      `From Sharing & access there, or t3 pair` / `Paste the code`）与说明
      `Create a link on {label}: Settings → Sharing & access → Clients → Create link, then paste its code here.`；
      可以 mint 时展示 `LinkPairingWait` 等待状态（或 `Use code` 改为手填）；
    - `LinkAccessPicker` 选择 `AuthMcpClientAccess`（默认 `approval-required`）；
    - 若对端支持回链：`Also link {target} back to {source}` checkbox（说明
      `Agents on {target} can then work on {source} too.`），或显示 `linkBackBlockLabel`
      阻塞原因；
  - Footer：`Cancel` + 提交按钮 `Link`（进行中 `Linking…`；`disabled={busy || !ready}`）；
    `ready` 要求目标明确、地址非空且可 mint 或已填 code。
  - 提交：优先通过已保存的 through 环境 `peerLinks.pairLink` 取配对码，否则
    `peerLinks.link({ url, alternateUrls?, expectedEnvironmentId?, expectedLabel?, pairingCode, access })`
    （同一地址已存在则 renew）；勾选回链时再 `linkWithMintedCode`；
    失败 `Could not link the environment` toast（`PeerLinkError` 时展开完整建议文案），
    成功 toast `Linked {label}` / `Linked {source} and {target} both ways`。
- `LinkSeveralEnvironmentsAction` / `LinkSeveralEnvironmentsDialog`：
  - `Link several…` 打开 `max-w-2xl` 对话框，标题 `Link several environments` /
    `Link several machines from {source}`；说明：一次给多台本客户端已保存的机器创建 link，
    不显示/不保存配对码；
  - 机器列表带 checkbox（`Select all` / `Select none`），每行显示 linked 状态、
    检查已存在 links 的加载/错误（`Could not check which machines are already linked…` + `Retry`）、
    逐台结果（成功/失败原因，失败的保持选中可重试）；
  - 可勾选 `Also link each machine back to {source}`；底部 `Done`（已尝试过）或
    `Cancel`，提交按钮 `Link N machine(s)`（进行中 `Linking…`）；
  - 每台机器在自身环境 mint pairing code 并直接传给 source 的 `peerLinks.link`。
- 空态/能力：server 缺 `peerLinks` 或未 enable linking 时不在
  `usePeerLinkHosts()` 中/`FleetLinking` 为 `off`；无写权限时 `canLink/canUnlink` 为
  false，header/行不显示对应动作，`FleetLinking` 为 `forbidden`。
- 当前实现：无 peer link 数据模型/运行时/RPC，组件未实现；Map 帮助与 `Link several…`
  因缺能力已按上游条件隐藏。

## 9. `LoadBalancingSettings`

`LoadBalancingSettings.tsx`：

- 仅可负载均衡环境数 `>= 2` 时渲染（`ConnectionsSettings` 传入
  `loadBalancingEnvironments`：primary + 已启用 saved，排除 unsupported，pinned 在前）。
- 折叠区块 `FoldedSettingsSection`（search id `load-balancing`，标题 `Load balancing`）：
  - `control`：`Switch`（`aria-label="Automatically balance load"`，绑定
    `ClientSettings.loadBalancingEnabled`，本地 settings 未 hydrate 时 disabled）；
  - `summary`：关闭时 `Off`；开启时 `summarizeLoadPreferences` 列出非 `Normal` 环境
    （`{label} prefer` / `{label} less often` / `{label} manual only`，`" · "` 拼接），
    全为 Normal 时为空。
- 展开内容：
  - 说明：`New threads in shared projects start on the machine with the most free CPU and memory, weighted by each machine's preference.`
  - 每个环境一行 `EnvironmentRow`（机器图标 + label + `EnvironmentTransportLabel` 副标题）
    + `Select`（xs，`aria-label="{label} load preference"`），选项：
    `Prefer(100)` / `Normal(50)` / `Less often(25)` / `Manual only(0)`；
    `disabled={!settingsHydrated || !loadBalancingEnabled}`；
    修改写 `ClientSettings.loadBalancingWeights[environmentId]`。
- 当前实现：`crates/t3_ui/src/settings/load_balancing.rs` 已对齐选项顺序、权重桶归一
  （`loadPreferenceForWeight`）、`Select`、Switch、摘要与持久化回调；
  `crates/t3_contracts/src/settings.rs` 的 `ClientSettings { load_balancing_enabled,
  load_balancing_weights }` 与之对应（属于客户端本地 settings）。
  宿主目前用 catalog 中环境列表构造 `LoadBalancingEnvironment`，未排除 unsupported /
  未体现 pinned 排序（当前无多连接 unsupported 状态）。

## 10. `PullRequestRoutingSettings`

`PullRequestRoutingSettings.tsx` + `pullRequestRoutingPermissions.ts` +
`pullRequestRoutingOptions.ts`：

- 仅环境数 `>= 2` 时显示；折叠区块 search id `pull-request-routing`（标题 `Pull request sharing`）。
- 摘要 `summarizePullRequestRouting`：
  - 先列 `read-write` 环境：`{label1, label2} read and act`；
  - 再列 `read` 环境：`{label1, label2} read PRs`；
  - 两组用 `" · "` 拼接；全 `off` 时 `Off`。
- 展开说明：
  `Machines you trust here can read PR data through each other's source control access. Enable both machines. Read and act may use broader permissions than the machine that owns them. This applies only to this device.`
- 每个环境一行 `EnvironmentRow`（机器图标 + label + `EnvironmentTransportLabel` 副标题）
  + 权限 `Select`（xs，`aria-label="{label} pull request routing"`）：
  - 选项来自 `PULL_REQUEST_ROUTING_OPTIONS`：
    - `off`：`Off`，说明 `Keep source control requests on this environment.`
    - `read`：`Read PRs`，说明 `Share PR data with other enabled environments.`
    - `read-write`：`Read and act`，说明
      `Actions may use broader source control permissions than the original environment.`
  - `disabled` 条件：`!catalog.isReady || saving ||
    pullRequestRoutingConnectionKey(entry) === null`；
  - 修改走 `environmentCatalog.setPullRequestRoutingPermission`（本地 catalog 写入
    `githubRoutingPermissions`，带 `connectionKey` 校验，成功后 `.then` 关闭 saving，
    失败 toast `Could not save pull request routing permission`）。
- 当前实现：折叠/说明/摘要已有，但行操作是循环按钮（Off → Read PRs → Read and act），
  权限按 `environment_id` 存储于 `StoredRoutingPermission.connection_key` 字段且未按
  connectionKey 推导/capability 校验；需要按上游改为 Select + connectionKey/learned route
  过滤 + update 失败 toast。

## 11. `ServerUpdatesAction`（Environments header 动作）

`ServerUpdateAction.tsx`（与 sidebar 的 `useUpdateEverything` 共享）：

- 输入 `ServerUpdateTarget[]`（`environmentId`、`serverLabel`、`selfUpdate`、
  `targetVersion`、`installation` 等）。
- 仅在存在可更新/需更新目标时显示；`variant="ghost-muted"` 的图标按钮，菜单/弹窗
  展示每个环境当前版本、目标版本、更新方式（`serverSelfUpdate`: `boot-service` /
  `respawn` / `desktop-managed`；`serverInstallation`: `npx`/`pnpm-dlx`/`bunx`/
  `npm-global`/`t3-launcher`）、进度、失败原因与重试；
- 依据 `server.getNpmRelease`（`npmReleaseLookup`）、`serverSelfUpdateProgress`、
  `serverUpdateStaging`、`serverUpdateThreadContinuation`、`desktopAppUpdate`、
  `desktopAppChannelSwitch` 等 capability 决定动作可用性与提示；
- 当前实现：未实现该组件与客户端更新状态模型。

## 12. 其它共享细节

- `EnvironmentIconPicker` / `EnvironmentIconMenu`：机器种类 7 项
  （`ENVIRONMENT_MACHINE_KINDS`：desktop/laptop/server/...），写
  `server.updateSettings({ environmentIcon })`；`detected` 项表示跟随平台检测值
  （清空 setting）；当前 `EnvironmentIconMenu` 在 Sharing & access 页面已有对应说明，
  Environments 页面尚未接入。
- 机器图标解析 `resolveEnvironmentMachineKind`：`settings.environmentIcon` >
  `environment.platform.machine` > `desktop`；`EnvironmentKind` 当前 Rust 实现与此一致。
- 添加/重命名/图标/路由/链接/更新等所有列表/地图动作的 capability 与 scope 条件见
  [capabilities.md](capabilities.md)；数据字段与存储结构见 [data-model.md](data-model.md)；
  本仓库对齐进度见 [todo.md](todo.md)。
