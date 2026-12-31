# Environments 页面对齐清单

对照基准：本机 t3code 源码；组件细节见 [components.md](components.md)、能力依赖见
[capabilities.md](capabilities.md)、数据结构见 [data-model.md](data-model.md)。

当前实现：`crates/t3_ui/src/settings/environments/{mod,this_app}.rs`、
`crates/t3_ui/src/settings/environments/environments/{mod,map,add_environment_dialog,rename_environment_dialog}.rs`、
`crates/t3_ui/src/settings/load_balancing.rs`；数据层
`crates/t3_client/src/platform/storage_document.rs`、`crates/t3_client/src/onboarding.rs`、
`crates/t3_contracts/src/settings.rs`、`crates/t3_ui/src/settings/mod.rs`（`ServerInfo`）。

> 结论：**当前仍处于「单连接 + 本地目录」阶段**；页面外壳、`This app`、Map/List 切换、
> List 行基础动作、Add/Rename 模态、Map 细节、Load balancing 已对齐；Routes /
> Permissions / 多环境连接 / peer links / T3 Connect / Server updates 缺少数据模型与运行时，
> 不能靠 UI 补丁对齐，需要先按下面顺序补模型。

## 1. 数据模型与运行时（先做）

### 1.1 连接目录模型（`t3_client`）

当前 `ConnectionCatalogDocument` 只有
`schema_version/targets/disabled_environment_ids/removed_environment_ids/pinned_environment_ids/github_routing_permissions`，
`StoredTarget { environment_id, label, http_base_url }`。

- [ ] 按上游 `ConnectionTarget` 重建 target 模型（无需保留 `StoredTarget` 兼容别名）：
      `PrimaryConnectionTarget` / `BearerConnectionTarget { connection_id }` /
      `RelayConnectionTarget` / `SshConnectionTarget { connection_id }`，
      公共字段 `environment_id`、`label`（`Primary` 含 `http_base_url`/`ws_base_url`）。
- [ ] `ConnectionProfile`（`Bearer { connection_id, environment_id, label, http_base_url,
      ws_base_url, learned?, authorization?, network?, paired_over? }` /
      `Ssh { connection_id, environment_id, label, target }`）与
      `ConnectionCredential`（`Bearer { token }` / `Dpop { access_token, expires_at }`）。
- [ ] `ConnectionCatalogDocument` 补齐：`profiles`、`credentials`、`remote_dpop_tokens`、
      `unlisted_environment_ids`、`last_connected_routes`；保持
      `github_routing_permissions`（上游历史字段名）；字段语义与 JSON wire 是否要与
      上游同名需确认（见 §6）。
- [ ] `ConnectionCatalogEntry` 派生（target/profile/alternate_routes/enabled/pinned/
      unsupported_reason/server_update_required）与多 route 增删/重排/切换 helper
      （`connection_routes`、`entry_with_routes`、`route_entry`、`set_routes_in_catalog`、
      `routes_after_removing`、`remove_route_metadata`）。
- [ ] 路线模型（`routes.rs`）：`ConnectionRouteKind`（relay/loopback/lan/tailnet/vpn/
      public/ssh）、`connection_route_id`、host 分类（loopback/LAN/Tailscale/VPN/public）、
      `ROUTE_KIND_RANK` 插入/去重/同地址判定、`connection_route_label`、`route_http_base_url`。
- [x] PR routing 权限 `connectionKeyForTarget` / `pull_request_routing_connection_key`
      实现（单 route URL、多 route 排序数组、relay/ssh/primary key、跳过 learned route、
      拒绝 userinfo/非 http(s) URL），替换当前用 `environment_id` 充当 `connection_key`。

### 1.2 环境呈现与多连接监管

当前 `AppState` 只有 `rx: Option<Receiver<ClientEvent>>` + 单个 `ServerInfo`，只能表达
「当前环境已连接/未连接」。

- [x] `SupervisorConnectionState` / `EnvironmentConnectionPresentation` 映射：
      `available/offline/connecting/reconnecting/connected/error/unsupported`，
      `error`/`trace_id`/`awaiting_approval`/`sign_in_missing`/`refused_route_ids`；
      `connection_status_text/title` 文案；`SupervisorConnectionState` 的
      `ConnectionTransientReason` / `ConnectionBlockedReason`；
      `connection_projection_phase` 映射（`model.rs`）。
- [x] 多环境连接管理：允许已保存且启用的环境各自维持 supervisor 连接（上游由
      client-runtime 为每个 catalog environment 管理 connection；`Environments` 页面
      依赖 `useEnvironments()` 读取每个环境的 `phase/serverConfig/refusedRouteIds`）。
      `t3_client::connection::{registry,environment_pool}` 已落 per-environment
      presentation 与 Bearer 环境后台 supervisor 池，List/Map 行副标题统一走
      `connection_list_status`；Relay/SSH 待各自传输接入后复用同一状态机。它是以下能力的共同前置：
      - [ ] 远端已保存环境的 `Connected` / 错误 / `serverConfig` 在 Rename、Icon、Routes、更新中的消费；
      - [ ] Map 路线 `in-use/standby/trying/down/refused/idle` 与多 route 连线；
      - [ ] Peer links `peerLinkEnvironment.list` 需要连接到宿主机环境；
      - [ ] `ServerUpdatesAction` 需要每个环境的 `serverConfig.capabilities`。
- [ ] 路线探测与 `refused_route_ids` 状态（`connectionProbe` 能力）：
      当前使用中 route、延迟/最后连接、失败原因。

### 1.3 服务端能力解析

当前只解析 `environment.capabilities.environmentName`（`ServerInfo.environment_name_capability`）

- [ ] 扩展 `ServerInfo` / `ServerCapabilities` 结构按 [capabilities.md](capabilities.md) §2：
      `environmentName`、`environmentIcon`、`serverSelfUpdate`、`serverInstallation`、
      `npmReleaseLookup`、`serverSelfUpdateProgress`、`serverUpdateStaging`、
      `serverUpdateThreadContinuation`、`desktopAppUpdate`、`desktopAppChannelSwitch`、
      `pullRequests`、`pullRequestChecks`、`peerLinks`、`mcpModeLimitHeader`、`linkFence`、
      `linkThreadStream`、`linkClientPairing`、`linkPairingForLink`、
      `peerLinkPairingCodes`、`mcpApprovalCodes`、`mcpHostedApproval`、`connectionProbe`、
      `localServerStop`。
- [ ] 设置解析：`ServerSettings.environment_name`、`environment_icon`，以及
      `ClientSettings.load_balancing_enabled/weights` 已有；`environmentIcon` 优先级与
      写入 `server.updateSettings({ environmentIcon: null | kind })`。
- [ ] 写权限/锁定：`AuthAccessWriteScope` 判定与 `environmentRenameLock` /
      `environmentIconLock`（含无写权限提示）；Rename 保存需等待 `updateSettings`
      成功/失败而不是本地乐观更新。
- [ ] `ServerUpdateTarget` / 更新状态机（`server.getNpmRelease`、staging、progress、
      desktop 更新）的客户端模型。

### 1.4 Peer links / T3 Connect / 其他

- [ ] Peer link 契约模型（`PeerLink`/`PeerLinkSummary`/`PeerLinkStatus`/
      `PeerLinkCreateInput`/`PeerLinkRemoveResult`/`PeerLinkError`/`PeerLinkHealth`）、
      `peerLinkEnvironment.*` RPC 封装、按环境分桶的状态与 focus/show 重拉。
- [ ] Link form 纯逻辑（`link_form_target`、`link_pairing`、`stale_link_choices`、
      `peer_link_health`、`peer_link_status_text`、`linkable_machine_status`、
      `peer_link_failure_kind`、`linkRequestFailureMessage`、`linkBatchFailureLabel`）与
      `LinkableMachine` 聚合（已保存环境 + links + T3 Connect 云机器）。
- [ ] T3 Connect 账号/云发现状态（`has_cloud_public_config`、`CloudLink`、
      `CloudRemoteEnvironmentRows` 输入、`connect`/`target` 节点数据、`removed/unlisted`
      语义与登出清理）。
- [ ] Fleet graph 模块（从 `map.rs` 抽到 client/shared 纯逻辑）：`FleetEnvironmentInput`、
      `FleetConnectMachineInput`、`FleetNode`（client/environment/connect/target）、
      `FleetEdge`（route/link）、`FleetRouteState`、`FleetLinking`、`fleet_summary`、
      `fleet_search`。
- [ ] 桌面桥接：`desktopBridge` 能力抽象（本地环境开关+重启、SSH host 发现、SSH 环境
      注册/隧道、`DesktopSshEnvironmentBootstrap`）；当前无桥接层。

## 2. 页面/组件对齐（依赖 §1）

### 2.1 页面结构与区块

- [x] `This app` 区块文案与确认弹窗（`this_app.rs`）；
      - [ ] 桌面桥接真实 `setLocalEnvironmentEnabled`、重启中 `Restarting…` 禁用、
        取消/失败内联错误、启动态 `isLocalEnvironmentEnabled`。
- [x] `Environments` 区块标题、Map/List `ToggleGroup`（持久化 `env_view`）、
      Pinned/Other environments 分组、List/Map 切换。
- [ ] Map/List 响应式 `roomForMap`（窄视口隐藏 ToggleGroup 且强制 List）。
- [ ] List 的 `listedEnvironments` 排除 primary 与桌面本机连接（当前 Rust List 包含本机环境行）。
- [ ] 分组标题样式对齐 `bg-muted/20 px-3 py-1.5 text-xs font-medium`。
- [ ] 顶部错误行 `savedBackendError` 与操作失败反馈。
- [x] `AddEnvironmentDialog` 模态 + Remote link 模式 + 字段/提示/错误/提交 +
      `parse_pairing_url_fields` / `parse_remote_pairing_fields`。
      - [ ] `SSH` 模式（桌面桥接、SSH config 发现、字段 `SSH host or alias`/`Username`/`Port`）。
      - [ ] `prefill`、`routeTarget`（`Add route` 模式）、`savedEnvironments` 重复提示、
        `isAddingSavedBackend` 禁用/`Adding…`。
- [x] `RenameEnvironmentDialog` 模态 + Name 字段 + 取消/保存 + 连接/capability 阻塞。
      - [ ] 写权限阻塞/保存中状态/等待 RPC 成功关闭、失败保留并显示错误。
- [x] Map 细节（点阵、状态圆点、选中描边、禁用降透明、路线分状态线型、搜索状态/
      Enter 首匹配、缩放 `Option<f32>`/Fit disabled、图例、详情栏 ClientDetails /
      EnvironmentRow 复用 / Reconnect）。
      - [ ] peer link/cloud 节点与列、拖动/平移/框选/键盘、`warn/refused/trying/offered`
        路线、字面虚线卡片边框、视口感知 fit。
- [x] `LoadBalancingSettings`：Switch + prefer 选项/摘要/桶归一/持久化。
      - [x] 传给组件的环境列表按上游 `loadBalancingEnvironments` 过滤/排序（排除
        disabled 与 unsupported，pinned 在前；LB 与 PR routing 共用）。
- [x] `PullRequestRoutingSettings` 折叠/标题/说明/摘要文本。
      - [x] 摘要按上游 `summarizePullRequestRouting` 分组：read-write 组先于
        read 组，组内 `", "` 拼接、组间 `" · "` 拼接。
      - [x] 行改成 `Select`（Off/Read PRs/Read and act），禁用条件 `connection_key_none`；
        connectionKey 规则与 learned route 过滤。
      - [ ] `!catalog_ready || saving` 禁用与保存失败 toast（依赖 catalog 异步写入）。

### 2.2 List 行（`SavedBackendListRow` 当前为简化版）

- [x] 图标、label、简单副标题、Pin、Switch、More（Rename/Remove）、当前环境行布局。
- [x] 复合副标题：transport（primary/relay/T3 Connect/displayUrl/via route label）+\
      status（`savedBackendStatus`：Off/Connected/Connecting/Reconnecting/Unsupported/Error/Offline/Not connected）+\
      `Routes` 按钮（多条路线显示 `N routes`）。
      - [x] `Permissions` 按钮（版本不匹配提示与 tooltip 待后续）。
- [x] Routes 展开：`EnvironmentRoutesList`（route 行、`In use` / `Sign-in refused`、
      地址与自动发现/Connect 配对注解、上移/下移/删除、`Add route`）。
      - [ ] 延迟/最后连接、直连配对与拖拽交互。
- [x] Permissions 展开：`SessionPermissions`（routeContext；`remote-permissions-*` DOM id 为 web 专属）。
- [ ] 诊断：`ConnectionDiagnosisSummary`、`ConnectionDiagnosisPanel`（`Try again`、
      登录过期重新加载、`Add route`）。
- [ ] 更新动作：行内 `ServerUpdateAction` / `OutdatedServerUpdateAction`、
      `ServerUpdateProgress`。
- [ ] More 菜单补齐：Routes/Hide routes、`EnvironmentIconMenu`、`Copy MCP URL`
      （`LocalEnvironmentMcpUrlRow` + 复制）、`Copy trace ID`；普通环境与 T3 Connect 的
      移除确认差异（`RemoveT3ConnectEnvironmentDialog` vs generic confirm）。
- [ ] `removingEnvironmentId` 移除中状态与禁用。
- [ ] `CloudRemoteEnvironmentRows` + 空态 + `T3ConnectTunnelUsage`。
- [ ] `ServerUpdatesAction`（Environments 标题栏批量更新动作）。
- [ ] `LinkedEnvironmentsSettings`（每宿主机区块、行/状态/Forget、`LinkEnvironmentDialog`、
      `LinkSeveralEnvironmentsDialog`、分页 >100）。

### 2.3 其余共享细节

- [ ] `EnvironmentIconMenu` 在 Environments 行/详情接入（Sharing & access 侧已实现，
      复用同一构造器，不重复实现）。
- [ ] `resolveEnvironmentMachineKind` 对 `environmentIcon` 的解析已有；确保 map 节点、
      list 行、详情、load balancing 行都用同一解析来源。

## 3. 测试 / proof / 文档门槛

- [ ] 数据模型纯逻辑单测：catalog 多 route 增删排序/同地址去重、route kind 分类与
      label、connectionKey 推导、presentation phase 映射、FleetGraph 构建与 summary/
      search、peerLinkHealth / link form 解析。
- [ ] 每个 UI 组件对齐补对应 proof 场景与 `check_tree.py` 断言（不放宽既有断言）：
      - [x] List 复合副标题与 Routes/Permissions 展开；
      - [ ] More 菜单新增项与移除确认（普通/T3 Connect）；
      - [ ] map 多路线状态/offline 虚线、peer link/cloud 节点（在模型可用后）；
      - [ ] Rename 写权限/失败保留、Add `Add route` 模式与 SSH；
      - [ ] ServerUpdatesAction / 更新进度；
      - [x] PR routing `Select` 与 connectionKey 禁用态；Load balancing 过滤。
- [ ] 同步 `docs/07-official-client-development.md` 决定日志、`.agents/repo-map.md`、
      `justfile` proof_cases、`scripts/proof/*.json`。
- [ ] 新增/替换图标走共享 `assets/icons`（如 `chevrons-left-right-ellipsis` 已加，
      后续 `route`、`cloud`、`terminal` 等按需），并同步 aa-stack。

## 4. 建议实施顺序

1. **补齐能力解析与目录/路线模型**（§1.1、§1.3 可无 UI 改动先落地 + 单测），
   把 `ServerInfo` 的 capability 解析扩到完整结构，`load_balancing` 过滤对齐。
2. **多连接监管决策落地**（§1.2）：若做，先做 per-environment supervisor 状态与
   presentation，再做 `SavedBackendListRow` 状态/诊断/Reconnect。
3. **Routes 模型 + `EnvironmentRoutesList`**：`routes` 纯逻辑与 catalog 多 route、
   List 复合副标题、Routes 展开、Map 详情路线、`Add route` 模式已落地；
   剩余多 route 的视觉效果（多连线/offline 虚线）与拖拽/延迟随后续细化。
4. [x] **PR Permissions / PR routing Select**：connectionKey + permissions 展开 + Select 禁用。
5. **移除确认 + 更新动作**：普通确认弹窗、`RemoveT3ConnectEnvironmentDialog`、
   `ServerUpdatesAction`/更新状态机（依赖 capability 解析）。
6. **Peer links**：模型/RPC/`LinkedEnvironmentsSettings`/Map link 节点/多选与
   `Link several…`（依赖多连接与写权限）。
7. **T3 Connect 云发现**：账号/发现状态、`CloudRemoteEnvironmentRows`、`connect` 节点、
   `RemoveT3ConnectEnvironmentDialog`。
8. **桌面桥接**：`This app` 真实重启、SSH 发现与 `AddEnvironmentDialog` SSH 模式。
9. **剩余 Map 交互**：拖拽平移、框选/Shift 多选、键盘导航、视口 fit 计算。

## 5. 验证注意

- 涉及真实 server 协议/连接状态时跑 `just e2e`（需 `just dev-server` 常开）。
- 地图/详情/模态改动用对应 proof 场景截图（`tmp/proof/*.png`）核对视觉。
- 工作区若有并发未提交改动（例如其他页面的 WIP），提交时只 stage 本次相关文件，
  不覆盖/不删除未提交变更。

## 6. 待与用户确认的设计点

1. ~~**多环境并发连接是否本轮实现**~~：已按上游实现 per-environment supervisor
   状态池与呈现（Bearer 传输可拨号；Relay/SSH 待传输层接入）。
2. **能力范围优先级**：SSH 桌面桥接、T3 Connect 云发现/账号、peer links、Server updates
   是否都纳入目标？还是一期先做 Remote link + Routes + Permissions + PR routing +
   更新/移除确认，后两项（peer links / cloud / SSH）单独排期？
3. **本地存储 JSON 是否要对齐上游字段名**：`ConnectionCatalogDocument` 的
   `schemaVersion`/字段名（`githubRoutingPermissions` 等）是否要与上游保持同构，
   方便未来共享/迁移同一份本地文件？还是仅语义对齐 Rust 类型？
4. **`StoredTarget` 迁移策略**：按仓库约定「不留兼容别名/过渡层」直接删改所有调用点，
   还是会存在已发布的旧本地 catalog 需要迁移函数（读旧 schema 转新 schema）？
