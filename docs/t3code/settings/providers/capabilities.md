# Providers 页面能力、权限与 RPC 契约

对照基准：本机 t3code 源码（`packages/contracts/src/{auth,clientRpcPermissions,environment,rpc,providerSetup,providerInstance,server,managedPolicy}.ts`、
`apps/server/src/ws.ts`、`packages/client-runtime/src/{providerInstanceSettings,providerModels,providerStatus,providerUpdate,providerSignIn,providerInstall,providerEnvironmentVariables,providerSettingsForm,codexCliSwitch,providerSignInRouting}.ts`）。
「当前实现」指本仓库 `crates/t3_client`、`crates/t3_contracts`、`crates/t3_shared`、`crates/t3_ui`。

## 1. 权限 scope 与访问判定

### 1.1 相关 scope

| scope | 用途 | 当前 Rust |
| --- | --- | --- |
| `orchestration:read` (`AuthOrchestrationReadScope`) | 读环境/订阅与 `server.refreshProviders` 的客户端守卫；只读会话也可持有 | `ExecutionEnvironmentCapabilities` 未建模 grant；桌面端以本地 token 直连 |
| `settings:write` (`AuthSettingsWriteScope`) | `server.updateSettings`（含 model preferences、`providerInstanceMutation`、project override、advanced 设置）、`server.checkSecretSource`、`server.listTextGeneratorModels` 等 | 未做 scope 检查 |
| `providers:manage` (`AuthProvidersManageScope`) | `provider.auth.removeMethod`、`server.checkSecretSource` 组合、`server.updateProvider`/`uninstallAcpRegistryManagedBinary` 等服务端守卫；`resolveRemoteOperateAccess` 用它判定 `editable`/`read-only` | 未做 scope 检查 |
| `orchestration:operate` (`AuthOrchestrationOperateScope`) | 从 `settings:write`/`providers:manage` 继承（`mcpClientScopes` 映射） | 未做 scope 检查 |

- `CLIENT_GUARDED_RPC_SCOPES` 只做增量客户端拦截（服务端始终再校验）：
  `providerAuthRemoveMethod -> providers:manage`；`serverRefreshProviders -> orchestration:read`；
  `serverCheckSecretSource -> [settings:write, providers:manage]`；`serverListTextGeneratorModels ->
  settings:write`。
- 视图侧：`useEnvironmentScope(AuthSettingsWriteScope)` 控制配置/模型偏好/高级设置可写；
  `useEnvironmentScope(AuthProvidersManageScope)` 控制刷新按钮、Add/Remove/Install/Auth 动作；
  `useEnvironmentScope(AuthOrchestrationReadScope)` 控制刷新按钮。

### 1.2 `classifyProviderEnvironmentAccess`

输入 `connectionPhase`、`hasServerConfig`、`resolveRemoteOperateAccess(session, isPending, hasError)`：

1. `connectionPhase === "error"` → `{ kind: "error" }`；
2. `connectionPhase !== "connected"` → `{ kind: "unavailable" }`；
3. `!hasServerConfig` → `{ kind: "loading", reason: "config" }`；
4. `operateAccess === "pending"` → `{ kind: "loading", reason: "permissions" }`；
5. `operateAccess === "denied"` → `{ kind: "read-only" }`；
6. 否则 `editable`。

`resolveRemoteOperateAccess`：`hasError -> denied`；`session === null` 时 `isPending -> pending`
否则 `denied`；否则 `sessionGrantsScope(session, AuthProvidersManageScope) ? granted : denied`。

文案（`providerEnvironmentUnavailableText`）：
- loading/config：title `Loading provider settings`，description
  `Waiting for {environment}'s configuration.`；
- loading/permissions：title `Loading provider settings`，description
  `Checking what this session is allowed to change.`；
- error：title `Could not connect to this device`，description=`connectionStatusTitle`，
  error=`connectionErrorText`；
- unavailable：title `Provider settings are unavailable`，description/error 同上。
- 不渲染 spinner（卡死的设备可能长期停留，避免持续重绘）。

### 1.3 能力标记（`serverConfig.environment.capabilities`）

Provider 页直接相关：
- `projectProviderInstanceOverrides`：为 true 才显示项目级 provider 开关继承 UI 并允许写
  `projectSettingsOverrides.<projectId>.providerInstances.<instanceId>.enabled`；旧 server 会静默
  丢弃该 patch。
- `providerWorkspaceSnapshotsOnDemand`：刷新时可用 `workspaceSnapshotsOnDemand` 只取所需 cwd 快照。
- `modelCatalogRefresh`：模型选择器可用 `modelCatalogOnly` 做轻量刷新（旧 server 会退化为全量探测）。
- `secretSourceCheck`：显示外部 secret source 检查/选择（`server.checkSecretSource`）。
- `usageLimitSources`：显示 `UsageProviderSettings` 与 usage limits 刷新。
- `textGeneratorUpdates`：`TextGeneratorsSettings` 的 `{ update }` patch 语义。
- `projectSettingsOverrides`：项目级设置覆盖能力总开关。

当前 Rust 仅解析 `ExecutionEnvironmentCapabilities` 的少量布尔（peer_links、server_self_update、
environment_name/icon 等），尚未把上述 provider 能力暴露给 UI；`provider_setup` 目前只解析
`canAuthenticate/canInstall/documentationUrl`，且 UI 仅用其字段做简单判断。

## 2. 管理策略（managed policy）

`packages/contracts/src/managedPolicy.ts`：

- `limits.providers.allowedDrivers: NonEmptyArray<ProviderDriverKind>`：只有列出的 driver 运行，
  其他 driver 实例显示为 unavailable；策略存在时 server 还移除 text generators，故页面隐藏
  `TextGeneratorsSettings`；为空数组（无效）配置不合法，UI 仅判断 `allowedDrivers.length !== 0`
  决定是否显示 Add provider。
- `limits.providers.instances[driver] = { locked, environment?, binaryPath?, launchArgs? }`：管理员
  为每类 driver 固定实例字段（`binaryPath`/`launchArgs` 落在 driver config，driver 不支持的字段
  会被拒绝；`locked:false` 只补齐用户留空的值）；读取时并入实例，摘要返回
  `lockedInstanceFields`（dot path：`config.binaryPath`、`config.launchArgs`、
  `environment.<NAME>`、裸 `environment` 表示全部变量）。
- UI 侧 `ManagedControl` / `ManagedNotice`：锁定的实例字段不可编辑/删除（环境变量被锁定时该行
  只读并显示 managed reason）；`Remove provider`/program actions/开关受 managed 锁定禁用；
  `isManagedDriverAllowed` 过滤 AddProvider 选项；`readCodexSetupMode` 检查 `config.setupMode`
  是否被锁。
- 当前 Rust 无 managed policy 解析/展示/写保护。

## 3. Server Provider 快照与刷新

### 3.1 `ServerProvider` 关键字段

（完整字段见 §data-model）页面使用：
- 标识/展示：`instanceId`、`driver`、`displayName`、`accentColor`、`iconUrl`、`badgeLabel`、
  `unavailableReason`；
- 能力：`setup { canAuthenticate, canInstall, documentationUrl }`、
  `supportsTextGeneration`、`investigatesCheckout`、`nativeSessions { canList, canLoad,
  canResume, canDelete }`、`configurableProviders`、`runtimePaths`、`supportedRuntimeModes`；
- 状态：`enabled`、`installed`、`version`、`installedVersion`、`status`（ready/warning/error/
  disabled）、`auth`（status/type/label/email/action/canLogout/subscriptionSharing/profileId/
  workspaceId/endpoint/endpointUnknown）、`checkedAt`、`message`、`availability`、`modelsRetained`、
  `modelsIncomplete`；
- 模型：`models[]`、`subProviders[]`、`updateRequiredModels[]`、`slashCommands[]`、`skills[]`、
  `usageLimits`；
- 版本/更新：`versionAdvisory`、`compatibilityAdvisory`、`updateState`。
- 快照增量：`ServerProviderDelta` / `ServerProviderCheckStamp` 用于只订阅变化的检查戳
  （`checkedAt`、`usageLimitsCheckedAt`），页面用 `providersIgnoringCheckedAtAtom` 避免刷新时整页
  重渲染；`providerLastCheckedAtAtom` 单独驱动 `Checked … ago` 文案。

### 3.2 刷新 RPC

`server.refreshProviders`（payload，见 `WsServerRefreshProvidersRpc`）：

| 字段 | 含义 |
| --- | --- |
| `instanceId?` | 只刷新指定实例（带 `cwd` 时返回该会话快照） |
| `cwd?` | 刷新指定项目目录的 workspace 快照 |
| `fresh?` | 绕过缓存；仅显式用户刷新传 true（用量读取类 provider 如 Antigravity 依此重新读） |
| `refreshModels?` | 绕过模型缓存做显式 rediscovery（可能打开会话；后台刷新不得传） |
| `modelCatalogOnly?` | 模型选择器打开时使用：仅当 manifest 几分钟过期且变化时探测；其他字段被忽略，结果走 config stream |
| `limitsOnly?` | 只刷新 usage limit sources 与 provider usage limits，不做完整健康检查/PATH/维护查询/模型发现；配合 `fresh` 用于用户手动刷新 |
| `reloadSecrets?` | 重新读取 secret reference（解锁 vault 可能在宿主弹窗，仅显式用户刷新请求） |
| `workspaceSnapshotsOnDemand?` | 回复不含快照或只含请求实例的 cwd 快照（需 capability） |
| `usageLimitsCommand?` | 回复快照附带 `/usage-limits` |
| `providerCatalogsOnDemand?` | cwd 扫描失败时回复机器目录的 pending 快照 |
| `omitProviders?` | 回复不带 providers，只等 config stream 更新（与 instanceId/cwd 互斥） |
| `machineCatalog?` | 配合 providerCatalogsOnDemand 附带机器 slash command/skill 与 catalogDigest |

成功响应 `{ providers: ServerProvider[] }`（`ServerProviderUpdatedPayload`）；错误为
`EnvironmentAuthorizationError | ProviderSetupError`。客户端封装 `refreshProvidersOn` 对多个
environment 并行调用并汇总错误摘要。

当前实现：`t3_client::commands::REFRESH_PROVIDERS` 仅发送
`{ refreshModels: true, reloadSecrets: true }`，`providers/mod.rs::parse_refreshed_providers`
解析 `{ providers }`；`refresh_provider_status` 用 `providers_refreshing` 防重入。缺
`cwd/instanceId/modelCatalogOnly/limitsOnly/workspaceSnapshotsOnDemand` 参数与多环境刷新。

## 4. 认证与安装 RPC 契约

### 4.1 `ProviderAuthState` / `ProviderAuthInteraction`

`ProviderAuthState`：`instanceId`、`phase`（idle/starting/waiting/verifying/succeeded/failed/
cancelled）、`flowId`、`authorizationUrl`（仅 http/https，最长 16384）、`expiresAt`、`message`、
`methods[]`（`id`、`name`、`description`、`type: agent|terminal|credentials`、`accountEmail?`、
`canRemove?`）、`interaction`（browser/deviceCode/terminal/credentials/plaintextStorage）、
`credentialOwner`（provider|t3）。

`ProviderAuthInteraction`：
- `browser { id, url, requiresConsent, acceptsCallback?, callbackKind?: "url" | "code" }`
- `deviceCode { id, url, userCode }`
- `terminal { id, output, outputOffset? }`
- `credentials { id, fields: [{ name, label, secret }] }`
- `plaintextStorage { id }`（宿主无系统 keychain 时询问是否明文保存）

### 4.2 RPC 列表

| RPC | payload | success | stream | 权限/说明 |
| --- | --- | --- | --- | --- |
| `provider.auth.subscribe` | `{ instanceId }` | `ProviderAuthState` | 是 | 订阅当前认证状态；切换选中实例时重建订阅 |
| `provider.auth.start` | `{ instanceId, methodId?, returnUrl?, callbackMode?: "server"\|"client" }` | `ProviderAuthState` | 否 | `callbackMode` 由 `providerSignInRouting` 决定（本地连接优先 client callback，远端用 server） |
| `provider.auth.respond` | `{ instanceId, flowId, interactionId, response }`，response 为 browser(accept/decline)、terminal(data<=4096/binary/size)、credentials(values)、plaintextStorage(allow) | `ProviderAuthState` | 否 | terminal 输入按 UTF-16 code unit 分批，4096 上限 |
| `provider.auth.complete` | `{ instanceId, flowId, callbackUrl }` | `ProviderAuthState` | 否 | 粘贴最终重定向 URL / 一次性 code |
| `provider.auth.cancel` | `{ instanceId, flowId }` | `ProviderAuthState` | 否 | 取消进行中的 flow |
| `provider.auth.removeMethod` | `{ instanceId, methodId }` | `ProviderAuthState` | 否 | 移除保存的账号/方法；`providers:manage` |
| `provider.auth.logout` | `{ instanceId }` | `ProviderAuthState` | 否 | 退出登录（会提示共享该登录的线程将停止） |
| `provider.install.subscribe` | `{ instanceId }` | `ProviderInstallState` | 是 | 安装进度/状态流 |
| `provider.install.start` | `{ instanceId }` | `ProviderInstallState` | 否 | 启动安装 |
| `provider.install.cancel` | `{ instanceId, operationId }` | `ProviderInstallState` | 否 | 取消下载/解压 |
| `provider.install.remove` | `{ instanceId }` | `ProviderInstallState` | 否 | 移除下载的 managed runtime（如 Antigravity） |
| `provider.chatgpt.handoff.subscribe` | `{ instanceId, environmentId, attemptId, returnUrl, profile }` | `ChatGptHandoffState`（auth/finished） | 是 | Codex ChatGPT 登录交接（桌面/远端） |
| `provider.chatgpt.reconnect-profile` | `{ instanceId, methodId }` | `ChatGptReconnectProfile \| null` | 否 | 读取可导入的 Codex CLI 配置 |
| `provider.chatgpt.import-profile` | `{ instanceId, profile }` | `ProviderAuthState` | 否 | 导入 Codex CLI 登录 |
| `server.updateProvider` | `{ provider, targetVersion?, instanceId? }` | `{ providers }` | 否 | 更新 provider CLI；`providers:manage`；错误 `ServerProviderUpdateError` |
| `server.refreshProviders` | 见 §3.2 | `{ providers }` | 否 | 刷新快照 |
| `server.updateSettings` | `{ patch, providerInstanceMutation? }` | `ServerSettingsUpdateResult` | 否 | 写实例 create/upsert/remove、模型偏好、高级设置等；`settings:write` |
| `server.checkSecretSource` | `{ source: SecretReference }` | `SecretSourceCheckResult` | 否 | 校验外部 secret source；需 `settings:write + providers:manage` |
| `server.searchAcpRegistry` / `server.prepareAcpRegistryAgent` | ACP registry 搜索/准备 | 结果 | 否 | ACP registry 驱动的 AddProvider 入口 |
| `server.uninstallAcpRegistryManagedBinary` | ACP managed binary | 结果 | 否 | 详情页 More 菜单 program action |
| `server.acceptAcpRegistryUrlAuth` | ACP url auth action | 结果 | 否 | URL 认证提示的 `Continue authentication` |
| `server.list/import/deleteAcpRegistrySessions` / `list/set/disableAcpRegistryProviders` / `logoutAcpRegistry` | ACP 会话/提供商管理 | 结果 | 否 | `AcpSessionManagementSection` |

`ProviderInstallState`：`driver`、`operationId`、`phase`（idle/downloading/extracting/
verifying/succeeded/failed/cancelled）、`downloadedBytes`、`totalBytes`、`version`、
`installedVersion`、`executablePath?`、`source?: managed|local`、`canRemove`、`message`。
错误安全约束：`ProviderSetupError.detail` 不含 OAuth code/URL/native token 数据。

### 4.3 客户端纯逻辑

- `providerInstanceSettings.ts`：`deriveProviderInstanceRows`、`resolveProviderInstanceEnablement`、
  `canManageProviderAccount`、`canWriteProviderOverride`、`classifyProviderEnvironmentAccess`、
  `resolveRemoteOperateAccess`、`providerEnvironmentUnavailableText`、
  `providerInstanceFailureText`、`planProviderInstanceUpdate`、`buildProviderInstanceOverridePatch`、
  `settleProviderInstanceSave`、`providerInstanceRemovalPrompt`、`readCodexSetupMode`、
  `removedInstanceManagedAgent`、`withProvider*` 系列不可变更新、`providerEnvironmentWithoutNames`
  / `withGenericProviderEnvironment`（signInKey 专用变量隔离）。
- `providerSignInRouting.ts`：`isLocalConnection`、`prefersClientCallback`、
  `readProviderAuthCallbackMode`（按连接是否本地/是否携带 client callback 能力选择
  `server`/`client` callbackMode）。
- `providerModels.ts`：`listProviderModels` / `foldProviderModels` / `bulkHideModels` /
  `moveProviderModel` / `hideModelsPatch` / `orderModelsPatch` / `favoriteModelPatch` /
  `providerModelsForDisplay` / `supportsCustomModels`。
- `providerStatus.ts`：`providerStatusTone`、`providerAccountStatus`、`providerVersionState`、
  `installedProviderVersion`、`hasProviderCompatibilityWarning`。
- `providerUpdate.ts`：`isProviderUpdateActive`、更新按钮/canInstallVersion 判定。
- `providerAdvanced.ts`：`backgroundActivityOverrideSettings`、
  `resolveServerBackgroundActivitySettings`（health refresh interval 属于 backgroundActivity
  的 override；旧字段 `providerHealthRefreshInterval` 兼容读取）。
- `codexCliSwitch.ts`：`useCodexCliSwitch` 的纯逻辑（`offer` kind：`updateServer` / `ready`/
  `switchBack` 判定与文案键）。
- `providerInstall.ts`：`providerRuntimeState`（installed/running/failed/install offer/
  customBinary/vendorInstallerNote 等）。
- `providerSettingsForm.ts`：schema → 字段派生与值读取/校验/写回。
- `customModelEditor.ts`：`customModelSlugProblem`、自定义模型选项编辑状态派生与校验。

当前实现：`t3_client::commands` 已有 `UPDATE_SETTINGS`、`REFRESH_PROVIDERS`、
`PROVIDER_AUTH_SUBSCRIBE`、`START_PROVIDER_AUTH`、`LOGOUT_PROVIDER_AUTH`、
`CANCEL_PROVIDER_AUTH`；`connection`/`supervisor` 能订阅 `provider.auth.subscribe` 并在选中
实例变化时重建流；`t3_shared::provider_models` 已实现 `list_provider_models` /
`bulk_hide_models` / `move_provider_model` 与 Toggle 逻辑的模型偏好纯逻辑（缺 fold/kept 行、
`hideModelsPatch` 等 patch 生成已由 UI 处直接拼接）；`t3_shared::provider` 实现
`derive_provider_rows` / `toggle_provider_instance` / `ProviderStatusTone`。尚无：
`provider.auth.respond/complete/removeMethod`、`provider.install.*`、`server.updateProvider`、
`provider.chatgpt.*`、ACP registry、`server.checkSecretSource`，以及对应的能力标记、managed
policy、多环境 scope 状态。

## 5. 平台/宿主能力

- `providerSignInRouting`（`apps/web/src/components/settings/providerSignInRouting.ts`）：
  `callbackMode: "client"` 仅在本地连接且支持 client callback 时使用，否则 `"server"`；
  `returnUrl` 由宿主生成。桌面端另有 `localApi`/`desktopBridge`：
  - `shell.openExternal(url)` 打开登录/文档链接（非 web URL 拒绝）；
  - `dialogs.confirm` 做登出/移除/删除确认；
  - `clipboard` 复制登录链接/安装命令；
  - `desktopBridge` 存在时提供本地窗口与 macOS/Windows/Linux 平台行为差异。
- `window.open` 前若 `interaction.type === "browser" && requiresConsent`，需先
  `provider.auth.respond { response: { type: "browser", action: "accept" } }`；用户 Decline 则
  发 `decline`。
- `SecretReference`/外部 secret source：环境变量值可为字符串或 `SecretReference`
  （存储时编码为 `value: ""` + `secret` 兼容旧端，解码还原为 `value: secret` 且 `sensitive: true`）；
  `SecretSourceInput` 支持直接输入或选择外部 source，`server.checkSecretSource` 做检查。
- `ProviderAuthMethod.type` 有 `agent`/`terminal`/`credentials`，对应不同交互；`agent` 方式可
  关联外部 agent 登录（如 ACP）。
- 当前 Rust 仅桌面端单机直连 `t3_client`；无 `providerSignInRouting` 的 server/client
  callbackMode、无 `shell.openExternal`/clipboard 打开登录链接、无外部 secret source。

## 6. 端到端流程图（登录/安装）

1. 页面选行 → 订阅 `provider.auth.subscribe`（+ 需要安装时 `provider.install.subscribe`）。
2. 用户点击 `Sign in`/`Connect` → `provider.auth.start { instanceId, methodId?, returnUrl?,
   callbackMode? }`；状态流进入 `starting` → `waiting`。
3. server 返回 `interaction`：
   - browser：客户端按 `requiresConsent` 先 respond accept，再打开 URL；用户粘贴 callbackUrl/code
     → `provider.auth.complete { instanceId, flowId, callbackUrl }`；
   - deviceCode：显示 code 与 URL，轮询状态流；
   - terminal：界面挂 `ProviderAuthTerminal`，输入经 `provider.auth.respond`（terminal）回传；
   - credentials：表单字段经 respond（credentials）提交；
   - plaintextStorage：确认后 respond（plaintextStorage）。
4. `phase` 到 `succeeded` 后 server 刷新 provider snapshot/auth 状态，UI toast `Signed in to
   {provider}`；`failed`/`cancelled` 结束流并展示错误/可重试。
5. 安装：`provider.install.start` → 状态流 `downloading/extracting/verifying`（百分比/取消
   `provider.install.cancel`）→ `succeeded` toast `Installed {name}`；需要登录时
   `justInstalled` 自动展示认证区；失败/需手动安装时展示 vendor installer/command 提示。

当前实现仅覆盖第 1、2 步的简化路径（start/logout/cancel 与简单状态显示），无交互回传、
complete、安装流与成功 toast。

## 7. 本仓库已接线命令与能力缺口矩阵

| 能力 | 当前 Rust 支持 | 缺口 |
| --- | --- | --- |
| `server.refreshProviders` | `REFRESH_PROVIDERS`，固定 refreshModels/reloadSecrets | 参数按场景拆分（last checked/modelCatalogOnly/limitsOnly/workspaceSnapshotsOnDemand），多环境 |
| `server.updateSettings` patch | 有（providerInstanceMutation + model prefs + advanced + project override） | 写后乐观队列/失败回滚/SaveMark、managed lock 校验、`server.checkSecretSource` |
| `provider.auth.subscribe/start/cancel/logout` | 有 | 缺 methods 默认选择、callbackMode、returnUrl、scope 守卫 |
| `provider.auth.respond/complete/removeMethod` | 无 | 交互表单/终端/粘贴回调/移除保存方法 |
| `provider.install.*` + install state | 无 | 契约、订阅流、安装进度/取消/移除、program actions |
| `server.updateProvider` | 无 | 版本 advisory 按钮与更新状态 |
| `provider.chatgpt.*` | 无 | Codex 托管登录/导入/交接（`CodexSetupSection`） |
| ACP registry RPC + session management | 无 | AddProvider 搜索/准备、详情 More 卸载、会话管理分区 |
| 多环境 scope/权限 | 无（单桌面直连） | `classifyProviderEnvironmentAccess`、只读/加载/不可用占位、URL 深链 |
| 能力标记 | 部分（environment caps 子集） | `projectProviderInstanceOverrides`、`secretSourceCheck`、`usageLimitSources`、`modelCatalogRefresh` 等传入 UI |
| managed policy | 无 | allowedDrivers/lockedInstanceFields/ManagedControl/ManagedNotice |
| 平台桥（openExternal/clipboard/confirm） | 部分（rune-kit 交互，无 confirm 弹窗） | 登录链接外部打开、复制 toast、移除/登出确认、callback 粘贴 |
