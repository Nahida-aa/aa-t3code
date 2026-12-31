# Providers 数据模型与客户端纯逻辑

对照基准：本机 t3code 源码（`packages/contracts/src/{server,providerInstance,providerSetup,settings,managedPolicy,secretReference,acpRegistry,model}.ts`、
`packages/shared/src/{model,serverSettings,backgroundActivitySettings}.ts`、
`packages/client-runtime/src/{providerInstanceSettings,providerModels,providerStatus,providerUpdate,providerAdvanced,providerSignIn,providerEnvironmentVariables,providerSettingsForm,customModelEditor,providerInstall,providerSignInRouting,codexCliSwitch,modelOrdering,modelTraits}.ts`、
`apps/server/src/ws.ts`）。
「当前实现」指本仓库相关 Rust 契约、共享纯逻辑与客户端。

## 1. `ServerProvider` 快照契约（`packages/contracts/src/server.ts`）

`ServerProvider` 是 server 推送给客户端（`server.subscribeServerConfig` 的 `providers` 字段）及
`server.refreshProviders` / `server.updateProvider` 返回的元素：

| 分组 | 字段（camelCase） | 说明 |
| --- | --- | --- |
| 标识 | `instanceId`、`driver`、`displayName?`、`accentColor?`、`iconUrl?`、`badgeLabel?` | instanceId 才用于路由；`iconUrl` 只允许 driver 受信 origin；`badgeLabel` 是驱动级 badge |
| 运行能力 | `supportedRuntimeModes?`、`supportsConversationRollback?`、`supportsTextGeneration?`、`investigatesCheckout?`、`mcpStartupFailures?`、`continuation {groupKey}?`、`showInteractionModeToggle?`、`reportsContextWindow?`、`configurableProviders?`、`runtimePaths {homePath, shadowHomePath}?` | 设置页用 `supportsTextGeneration` 决定 Text generators、`setup` 决定 Account 能力等 |
| Setup | `setup { canAuthenticate, canInstall, documentationUrl? }` | Account / 安装区判定；`canAuthenticate` 缺省按可用处理，显式 false 禁用登录 |
| 会话 | `nativeSessions { canList, canLoad, canResume, canDelete? }?` | ACP 会话管理 |
| 状态 | `enabled`、`installed`、`version: string\|null`、`installedVersion?: string\|null`、`status: ready\|warning\|error\|disabled`、`auth`、`checkedAt`、`message?`、`availability?: available\|unavailable`、`unavailableReason?` | `version` 为 server/provider 报告版本；`installedVersion` 为本地 CLI 报告版本（null=未知；缺省沿用 version） |
| 认证 | `auth { status: authenticated\|unauthenticated\|unknown, type?, label?, email?, action?: AcpRegistryUrlAuthAction, canLogout?, subscriptionSharing?, profileId?, workspaceId?, endpoint?, endpointUnknown? }` | `action` 用于 URL 认证提示；`endpoint` 为自定义端点 origin，`endpointUnknown` 表示路由不可读可能发往自定义端点 |
| 模型 | `models: ServerProviderModel[]`、`subProviders?: {name, unavailableReason?}[]`、`updateRequiredModels?: {slug,name,badge?,minVersion}[]` | `modelsRetained`（失败检查后保留旧模型）、`modelsIncomplete`（ready 检查模型可能不全，客户端保留旧列表）、`models` 分组按 `subProvider` 对应 `subProviders` 顺序 |
| 目录 | `slashCommands: {name, description?, input?: {hint}}[]`、`skills: {name, description?, path, scope?, enabled, displayName?, shortDescription?, userInvocationOnly?, userInvocable?}[]`、`workspaceSnapshots?: [...]`、`workspaceRescannedAt?`、`catalogDigest?`、`loadedCatalogDigest?`（仅客户端） | Provider 设置页主要关心模型，目录与 ACP/driver 细节留给会话管理 |
| 用量 | `usageLimits?: ServerProviderUsageLimits`、`usageLimitsCheckedAt?`（增量戳） | Usage 来源/用量限制 |
| 版本/兼容 | `versionAdvisory?: { status: unknown\|current\|behind_latest, currentVersion, latestVersion, updateCommand, canUpdate, canInstallVersion?, checkFailed?, checkedAt, message }`、`compatibilityAdvisory?: { status: unknown\|supported\|graceful\|unsupported\|broken, latestVersionStatus?, message, recommendedVersion, recommendedRange }`、`updateState?: { status: idle\|queued\|running\|succeeded\|failed\|unchanged, startedAt, finishedAt, message, output }` | 详情页 advisory/更新按钮；`versionAdvisory.checkFailed` 用 Info 图标，其余 advisory 用 ArrowUpCircle |
| 增量 | `ServerProviderDelta`、`ServerProviderCheckStamp { checkedAt?, usageLimitsCheckedAt? }`、`providersIgnoringCheckedAtAtom`、`providerLastCheckedAtAtom`、`providerManualRefreshStampAtom` | 配置流增量合并，避免 checkedAt 变化引起整页重渲染 |

`ServerProviderModel`（`server.ts:105`）：

```ts
{
  slug: string; name: string; shortName?: string;
  subProvider?: string; aliases?: string[]; badge?: "new";
  isCustom: boolean; isDefault?: boolean; isLegacy?: boolean;
  notice?: string; supportsTextGeneration?: boolean; supportsAudioInput?: boolean;
  capabilities: ModelCapabilities | null; // optionDescriptors 等
}
```

能力标签（`describeModelCapabilities`）：`optionDescriptors` 中存在 `fastMode` 或
`serviceTier` select（含 `fast` 选项/Fast 标签）标 `Fast mode`；若其他模型有 reasoning 控制且当前
非自定义、capabilities 非 null、slug 不是 `default`/`auto` 且无 reasoning descriptor 标
`No reasoning`。当前 Rust `ServerProviderModel` 仅解析部分字段，`capabilities` 保留原始
`Value`，`has_reasoning_control` 通过检查 `reasoningEffort|effort|reasoning|thinking` id 判断；
无 `Fast mode` 标签、`isLegacy`、`supportsTextGeneration`、`aliases`、`subProvider` 等字段。

## 2. Provider Instance 配置契约（`providerInstance.ts`）

- `ProviderDriverKind` / `ProviderInstanceId`：trimmed，最长 64，匹配
  `/^[a-zA-Z][a-zA-Z0-9_-]*$/`。
- `ProviderInstanceConfig`（`providerInstances` map value）：
  ```ts
  {
    driver: ProviderDriverKind;
    displayName?: string;
    accentColor?: string;
    environment?: Array<{
      name: string;              // /^[a-zA-Z_][a-zA-Z0-9_]*$/，最长128
      value: string | SecretReference;
      sensitive: boolean;
      valueRedacted?: boolean;   // server 脱敏标记
    }>;
    enabled?: boolean;
    usageAccess?: "allowed" | "denied"; // 是否允许 T3 读本地用量文件/登录；未设置表示未询问
    config?: unknown;            // driver 自定义 schema；未知 driver 需原样 round-trip
  }
  ```
- 环境变量编码：`SecretReference` 存在时存为 `{ name, value: "", sensitive, valueRedacted?, secret }`，
  解码还原为 `{ name, value: secret, sensitive: true }`；`providerEnvironmentWithoutNames` /
  `withGenericProviderEnvironment` 防止一个变量既有专用字段又留在 generic environment。
- `ProviderInstanceMutation`：`create { instanceId, instance }`、`upsert { instanceId, instance }`、
  `remove { instanceId }`；随 `server.updateSettings` 的 `providerInstanceMutation` 发送，
  服务端写入后返回脱敏的 `ServerSettings`。
- `defaultInstanceIdForDriver(driver)`：默认实例 ID 即 driver 名。
- `resolveProviderInstanceEnabled(instance)`：
  - `driver === "grok"` 永远 false；
  - `instance.enabled === false` 或 `config.enabled === false` → false；
  - 否则 `instance.enabled ?? configEnabled ?? defaultEnabledForDriver(driver)`；
  - `DEFAULT_DISABLED_PROVIDER_DRIVERS`：`cursor`、`githubCopilot`、`fx`、`kiro`、`muse`、`pi`、
    `opencode`、`antigravity` 默认关闭；
  - `DEFAULT_ENABLED_DEFAULT_INSTANCES` 与默认槽位：`codex`、`claudeAgent` 无显式配置也始终
    列出且默认开启。
- `buildProviderInstanceOverridePatch(settings, projectIds, instanceId, value)`：写
  `projectSettingsOverrides[projectId].providerInstances[instanceId].enabled`（value 为
  `undefined` 时删除该键）；每个项目即使为空也写 `providerInstances: {}`（否则旧 client 会保留
  旧 map）；整项为空时写 `null` 删除 override；需要 `requiredScopesForServerSettingsPatch` 的
  全部 scope。
- `planProviderInstanceUpdate`：把 `next` 与 `previous` 规划为 `ServerSettingsPatch`
  （可能含 `textGenerationModelSelection` 重置）与 `ProviderInstanceMutation upsert`；当关闭
  text generation provider 时把文本生成模型选择重置，并处理 `providerInstanceFieldsDropped`
  （旧 server 丢弃新字段如 `usageAccess` 的提示）。
- `resolveProviderInstanceEnablement` / `canWriteProviderOverride` / `canManageProviderAccount`
  （`setup.canAuthenticate === true` 或 `acpRegistry` 且已安装） /
  `providerInstanceName`（displayName → driver label → instanceId）。
- `ProviderInstanceRow`（`deriveProviderInstanceRows`）：按 `providerClients.definitions` 顺序
  为每个 driver 生成默认槽位（条件：非 cursor（或快照存在）/存在显式实例/默认启用/是当前
  `targetInstanceId`），再附加显式实例；`ALWAYS_LISTED_DRIVERS = codex, claudeAgent`；
  `isDefault` 表示默认槽位（移除时是 `Reset to defaults` 而非删除）；未知 driver 的显式实例
  保留在末尾。

当前 Rust：`crates/t3_contracts/src/provider.rs` 的 `ProviderInstanceConfig` 仅强类型
`driver/displayName/accentColor/enabled/config`，未知字段（含 `environment`/`usageAccess`）放
`extra: serde_json::Map` 并原样序列化保留；`ProviderSnapshot::from_config` 从 `ServerConfig`
解析 `providers` 与 `settings.providerInstances`，解析失败分别回退为空 map/vec。
`crates/t3_shared/src/provider.rs` 已实现 `provider_instance_name`、
`resolve_provider_instance_enabled`、`derive_provider_rows`、`toggle_provider_instance`、
`is_provider_switch_fixed`（grok）、`ProviderStatusTone`/`ProviderRow`，但行派生以 server
provider 顺序优先、显式实例补尾，未实现默认槽位（codex/claudeAgent 始终列出）、driver 默认
关闭集合（除 grok 外）、`usageAccess`/`environment` 强类型编辑、项目级 override、text
generator 联动重置、`planProviderInstanceUpdate`/乐观 save 跟踪。

## 3. Server Settings 与 Patch

### 3.1 `ServerSettings` 中与 Providers 相关的字段

（`packages/contracts/src/settings.ts`）

- `providerInstances: Record<ProviderInstanceId, ProviderInstanceConfig>`（默认 `{}`；未知 driver
  round-trip）。
- `favorites: ModelFavorites`（`Array<{ provider: string; model: string }>`，兼容旧版存于
  provider/model 的 favorite）。
- `providerModelPreferences: Record<ProviderInstanceId, { hiddenModels: string[]; modelOrder: string[] }>`。
- `projectSettingsOverrides: Record<ProjectId, { providerInstances?: Record<ProviderInstanceId,
  { enabled?: boolean }>, ...其他项目级覆盖 } | null>`。
- `autoUpdateProviders: boolean`（默认 false）；`enableProviderUpdateChecks: boolean`（默认 true）。
- `backgroundActivity: { schemaVersion?: 1; profile?; baseProfile?; overrides? }`，其中
  `overrides.providerHealthRefreshInterval`（`DurationFromMillis`）为 provider 健康检查间隔；
  旧字段 `providerHealthRefreshInterval` 仍可读取兼容。
- `usageLimitSources`、`textGenerators`、`secretProviders`（Provider 页 Usage/Text/Secret 设置）。
- 其他高级开关：`continueThreadsAfterServerUpdate`、`keepAwakeWhileAgentsWork`、
  `requireConnectDeviceApproval`、`enablePreviewTunnel` 等（Providers Advanced 区域只用到
  provider 相关项，其余在对应设置页）。

### 3.2 `ServerSettingsPatch` 中与 Providers 相关的字段

（`settings.ts:2340-2560`）

| patch 字段 | 形态 | 语义 |
| --- | --- | --- |
| `setModelFavorites` | `Array<{ provider, model, favorite: boolean }>` | 逐项增删模型收藏；服务端按 provider/model 合并，未知 provider 保留 |
| `setModelsHidden` | `Array<{ provider, model, hidden: boolean }>` | 逐项隐藏/显示内置模型；自定义模型始终显示 |
| `setProviderModelOrder` | `{ provider: ProviderInstanceId, modelOrder: string[] }` | 重写单个 provider 的模型顺序（整列表） |
| `favorites` / `providerModelPreferences` / `migrateModelPreferences` | 整对象/迁移 | `migrateModelPreferences` 仅在未设置时应用；新 UI 用逐项 patch，整对象留给旧端/迁移 |
| `providerInstances` | `Record<ProviderInstanceId, ProviderInstanceConfig>` | 整 map 替换；新 UI 的单实例保存通过 `providerInstanceMutation` 避免并发覆盖 |
| `projectSettingsOverrides` | `Record<ProjectId, ProviderSettingsOverrides \| null>` | 逐项目替换；其中省略 `providerInstances` 时保留已存值，`null` 删除项目 override；空 map 也必须发送 `providerInstances`（兼容旧端） |
| `autoUpdateProviders` | `boolean` | 自动更新 provider CLI |
| `backgroundActivity` | `{ profile?, baseProfile?, overrides? }` | 改 `providerHealthRefreshInterval` 等；`backgroundActivityOverrideSettings(settings.backgroundActivity, resolved, overrides)` 负责合并 |
| `providerHealthRefreshInterval` | `DurationFromMillis` | 旧顶层字段（兼容） |
| `usageLimitSources` | `Record<Id, Config \| null>` | 逐项 merge，null 删除 |
| `textGenerators` | `Record<ProviderInstanceId, TextGeneratorConfig \| TextGeneratorUpdate \| null>` | 逐项 merge；`TextGeneratorUpdate` 需 `textGeneratorUpdates` capability |
| `secretProviders` | `Record<SecretProviderId, SecretProviderConfigWrite \| null>` | 外部 secret provider 配置 |
| `setProjectMcpServer` 等无关字段 | — | 不属于 Provider 页 |

写入语义：`server.updateSettings` payload `{ patch, providerInstanceMutation? }`；服务端在同一
写锁下应用常规 patch 与 instance mutation，返回脱敏 settings（敏感字段替换为
`{ __redacted: true }` 类标记或 `valueRedacted`），失败返回 `ServerSettingsError`
（`settingsPath`、`operation: read|write|write-managed-setting|use-disallowed-provider`、
`providerInstanceId?`、`environmentVariable?`、`managedBy?`）。`readManagedSetting`/
`write-managed-setting` 保护策略锁定路径；`use-disallowed-provider` 阻止被禁 driver。

客户端 `applyServerSettingsPatch`（`packages/shared/src/serverSettings.ts`）是纯函数，供乐观
更新与测试复用；`resolveModelPreferences` 处理旧 `favorites` 与 `providerModelPreferences` 的
归一化；`resolveModelFavoriteSlug` 把旧 alias favorite 映射回主 slug。

当前 Rust：`crates/t3_contracts/src/server_settings.rs` 的 `ServerSettingsSnapshot` 只解析
`enableProviderUpdateChecks`、`autoUpdateProviders`、`continueThreadsAfterServerUpdate`、
`keepAwakeWhileAgentsWork`、`requireConnectDeviceApproval`、`previewTunnel`、`backgroundActivity`、
`backgroundActivityProfile`、`providerHealthRefreshInterval`（legacy）、`favorites`、
`providerModelPreferences`、`environmentName`、`environmentIcon`；`projectSettingsOverrides`、
`usageLimitSources`、`textGenerators`、`secretProviders` 未建模（仍留在原始 `settings`）。
`ProviderModelPreferences`/`ModelFavorite` 结构与上游一致；无 `ServerSettingsPatch` 强类型，
写 patch 在 UI 处用 `serde_json::json!` 拼装（已覆盖 `providerInstanceMutation`、
`setModelsHidden`、`setProviderModelOrder`、`setModelFavorites`、`projectSettingsOverrides`、
`autoUpdateProviders`、`backgroundActivity`）。

## 4. 客户端纯逻辑模块

### 4.1 `providerInstanceSettings.ts`

- 访问/权限：`isProviderSettingsEnvironmentAvailable`、`classifyProviderEnvironmentAccess`、
  `resolveRemoteOperateAccess`、`providerEnvironmentUnavailableText`、`canManageProviderAccount`、
  `canWriteProviderOverride`、`requiredScopesForServerSettingsPatch`（项目 override 需要
  `settings:write` 等）。
- 行派生与启停：`deriveProviderInstanceRows`、`resolveProviderInstanceEnabled`、
  `resolveProjectProviderInstanceEnabled`、`resolveProviderInstanceEnablement`、
  `isProviderSwitchFixed`、`withProviderEnabled`、`withCodexSetupMode`、
  `providerInstanceName`。
- 配置编辑：`withProviderDisplayName`、`withProviderAccentColor`、
  `withProviderConfig`、`withProviderEnvironment`、`withGenericProviderEnvironment`、
  `providerEnvironmentWithoutNames`、`readProviderConfigText`、`readCodexSetupMode`。
- 保存规划：`planProviderInstanceUpdate`、`startProviderInstanceSave`、
  `trackProviderInstance`、`observeProviderInstance`、`finishProviderInstanceSave`、
  `rebaseProviderInstance`、`settleProviderInstanceSave`；
  `providerInstanceFailureText`、`providerInstanceRemovalPrompt`、
  `removedInstanceManagedAgent`、`providerEnvironmentUnavailableText`。
- 文本生成：`resolveTextGenerationProvider`、`chooseSeparateModel`（关闭 provider 时重置选择）。

### 4.2 `providerModels.ts` + `customModelEditor.ts`

- `providerModelsForDisplay(liveModels, customModels)`：先 server 非 custom 模型，再
  `customModels` 中未与 server slug 冲突的项（沿用 live custom capability，name 取自定义）；
  custom models 来自 `readInstanceCustomModels(instance.config)`。
- `listProviderModels({models, hiddenModels, favoriteModels, modelOrder}, held, filter)`：
  - 未上报的 favorite 也生成占位行（slug/name=slug、无 capabilities），以便能取消收藏；
  - `sortModelsForProviderInstance` 按 `modelOrder` 中位置排序，未列出者保持原顺序；
  - 组：favorite → visible → hidden；`held` map 让刚切换隐藏的行留在原组（`hidden` 标记仍
    按 hiddenModels）；自定义模型不计 hidden；
  - `filterable = 模型总数 > 8`（`FILTER_THRESHOLD`）；过滤匹配 name/slug（`foldSearchText`）；
  - `allBuiltInHidden`、`favoriteCount`、`hiddenCount`、`flagMissingReasoning`。
- `foldProviderModels(rows, kept)`：行数 `>25` 时只保留前 `20` 行 + 全部 favorite/custom/`kept`；
  `FOLD_ROWS=20`、`FOLD_THRESHOLD=25`。移动/取消收藏的行用 `kept` 保持可见。
- `bulkHideModels`：只作用于 shown 中的内置模型；存在任一可见则全隐藏（返回 `hidden:true` 与
  可见 slug），否则全部显示（返回全部 shown 内置 slug）。
- `moveProviderModel(rows, slug, to)`：同组内移动到位置/上下；跨组或越界返回 null；返回完整
  新 `modelOrder`（按 rows 顺序）。
- `providerModelCounts`：`"N models · K favorites · H hidden"`（单数处理）。
- `providerModelLists({description, providers, settings, writes, legacyFavorites})`：把未确认
  `writes` 依次 `applyServerSettingsPatch` 到 settings，读取 `favorites` 与当前 instance 的
  preferences 与 custom models，解析 favorite alias slug，返回 UI 所需的列表；`hiddenModels` /
  `modelOrder` 为 providerModelPreferences[instanceId] 的值。
- 写入：`hideModelsPatch(provider, models, hidden)`、`orderModelsPatch(provider, order)`、
  `favoriteModelPatch(provider, model, favorite)`；`outstandingModelWrites` /
  `settleModelWrite` 维护乐观队列（失败时 saved=null 丢弃，回滚到 server 状态）。
- 自定义模型：`supportsCustomModels(driver)`（antigravity 不支持）；`customModelSlugProblem`
  校验（非空、长度上限 256、不能与内置或已有自定义模型 slug 重复）；`CustomModelEditor` 保存
  `config.customModels` 的 `{ slug, name?, capabilities? }` 定义（name 缺省等于 slug、
  capabilities 可编辑 optionDescriptors）；删除自定义模型同时清理 favorite/modelOrder/hidden；
  自定义模型不能隐藏（永远出现在 picker）。
- 未命名/描述：`shownModelsLabel` 返回 `"N of M shown"` / `None yet`。

当前 Rust：`crates/t3_shared/src/provider_models.rs` 已实现 `list_provider_models`（含未上报
favorite 占位行、三组排序、过滤阈值 8、`bulk_hide_models`、`move_provider_model`、
`provider_model_counts`、`provider_models_for_display`、`custom_model_slug_problem`、
`has_reasoning_control`）与 6 组单测；相比上游缺：`held` 参数与折叠（fold/kept）、
`describeModelCapabilities`（Fast mode/No reasoning 标签）、`providerModelLists` 的乐观 writes
重放与 alias favorite 归一化、customModelEditor 的完整选项编辑/校验、`supportsCustomModels`
的 driver 判定（UI 现用 `driver != "antigravity"` 特判）、`hideModelsPatch` 等 patch 构造仍
直接在 UI 中拼装。

### 4.3 `providerStatus.ts` / `providerUpdate.ts` / `providerAdvanced.ts`

- `providerStatusTone(provider, enabled)`：disabled/muted、ready→success、warning→warning、
  error→danger；`providerAccountStatus(provider, auth, { discovering, checking, environment })`
  把未安装/未登录/多环境/检查中等组合成 Account 行描述；
  `installedProviderVersion` 取 `installedVersion ?? version`（已安装才显示 `v` 前缀处理）；
  `providerVersionState` 合并 versionAdvisory/compatibilityAdvisory/updateState 生成
  headline/detail/problem/advisory/canUpdate/checkFailed 等；
  `hasProviderCompatibilityWarning`（status 为 graceful/unsupported/broken 或
  latestVersionStatus 不支持时）。
- `isProviderUpdateActive(updateState)`：queued/running；`server.updateProvider` 触发后按钮
  spinner 并可显示目标版本。
- `backgroundActivityOverrideSettings(backgroundActivity, resolved, overrides)`：
  合并并写入自定义覆盖；`resolveServerBackgroundActivitySettings(settings)` 解析当前 profile/
  baseProfile/overrides；旧字段 `providerHealthRefreshInterval` 兼容读取。

当前 Rust：`crates/t3_shared/src/provider.rs` 实现 `provider_summary` 对应大部分
`getProviderInstanceSummary` 文案（Off/Checking/Unavailable/Not installed/Not signed in/
Needs attention/Signed in/Ready），但无 API 型 `providerAccountStatus`、版本 advisory/
updateState 解析、账号 plan 展示、`providerVersionState`；`t3_client` 无
`server.updateProvider`。`advanced.rs` 只读写 `autoUpdateProviders` 与
`backgroundActivity.overrides.providerHealthRefreshInterval`（经
`BackgroundActivitySettings` 强类型），已含 legacy 字段读取。

### 4.4 `providerEnvironmentVariables.ts` / `providerSettingsForm.ts`

- 环境变量草稿：`seedEnvironmentDraft`（从 instance.environment 建立 rows）、
  `reconcileEnvironmentDraft`（server 更新时保留未确认的新行/按 name 复用 id）、
  `publishEnvironmentRows`（校验变量名并产出完整 environment）、`patchEnvironmentRow`、
  `withEnvironmentRowSecret`；非法名为空或不符合 `/^[a-zA-Z_][a-zA-Z0-9_]*$/` 阻塞整表保存；
  同名行只保留最后一条并提示；`valueRedacted` 行改值/改名需重输（或改为 secret reference）。
- `ProviderSettingsForm` schema 派生：`deriveProviderSettingsFields(driver, part)` 读取 driver
  的 `settingsSchema`（字段含 `key`、`label`、`description`、`control: text|password|switch|select|
  textarea`、`secret`、`acceptsSecretReference`、`accepts`、`placeholder`、`defaultValue`、
  `signIn` 标记、宽度等）；`readProviderConfig*`（text/boolean/select/raw）、
  `writeProviderConfigField`；`SecretSourceInput` 支持直接输入/SecretReference，已存在时
  `Clear`；`SaveMark` 状态机（idle/saving/saved/failed + retry，外部写入覆盖未保存草稿时回到
  idle）；`managed` lock 由 managed policy 决定禁用与原因。
- `providerEnvironmentDraft` / `secretSource` 的 RPC：`server.checkSecretSource` 校验引用。

当前 Rust：`environment_variables.rs` 已实现草稿、name 正则校验、敏感切换、redacted 保留、
`Save changes`/`Discard` 整表提交；不支持 `SecretReference`、外部 secret source、自动逐行
保存与 SaveMark、managed locks、同名提示与阻塞提示、signInKey 专用隔离；无
`ProviderSettingsForm` schema 表单。

### 4.5 `providerSignInRouting.ts` / `providerInstall.ts` / `codexCliSwitch.ts`

- `providerSignInRouting`：本地连接 + client callback 能力时 `callbackMode: "client"`，否则
  `"server"`；`ProviderAuthStartInput.returnUrl` 由宿主回调地址生成；桌面/远端登录 URL 打开走
  `shell.openExternal` 或 `window.open`。
- `providerInstall.ts`：`providerRuntimeState` 合并 `ProviderInstallState` 与 `ServerProvider`
  得出 installed/running/failed/progress/offer（安装/更新/重装动作、`vendorInstallerNote`、
  `customBinary`、`canInstall` 判断、`justInstalled`）。
- `codexCliSwitch.ts`：
  - `readCodexSetupMode(config)`：`config.setupMode === "managed"` 时 managed，否则 existing；
  - 托管/CLI 切换与 `chatGptSwitchBack` 文案/确认；`offer.kind === "updateServer"` 表示旧 server
    需要更新才能切换；`ready` 才能执行切换并写回 `setupMode` 与 `enabled: true`。
- `providerInstall` + `ProviderSetupSection` 的安装/更新 RPC 见 capabilities §4。

当前 Rust：均未实现对应模块（仅 `authentication.rs` 发起
`provider.auth.start { instanceId }` 与 logout/cancel，`mod.rs` 不做 callbackMode；无
install state、无 Codex 模式读取）。

## 5. 相关共享纯逻辑

- `packages/shared/src/serverSettings.ts`：`applyServerSettingsPatch`、
  `resolveModelPreferences`、`modelFavoriteChanges`、`resolveModelFavoriteSlug`。
- `packages/shared/src/model.ts`：`PROVIDER_DISPLAY_NAMES`、`CustomModelDefinition`、
  `ModelCapabilities`、`PROVIDER_PRESENTATION`（driver label/icon/usage 是否可读）。
- `packages/shared/src/backgroundActivitySettings.ts`：
  `getBackgroundActivityPresetSettings`、`resolveServerBackgroundActivitySettings`、
  `backgroundActivityOverrideSettings`。
- `packages/contracts/src/model.ts` 的 `PROVIDER_DISPLAY_NAMES` 为 provider 默认显示名来源；
  `providerClients`（`packages/client-runtime/src/providerClients.ts`）定义内置 driver 列表、
  `hasDefaultInstance`、`settingsSchema`、`badgeLabel`、ACP registry 元数据等。
- `modelOrdering.ts` 的 `sortModelsForProviderInstance` 按 modelOrder 稳定排序；
  `modelTraits.ts` 的 `isReasoningControl` 识别 reasoning descriptor。

当前 Rust 的对应实现分散在 `crates/t3_shared/src/provider.rs`、`provider_models.rs`、
`background_activity.rs`、`crates/t3_ui/src/settings/providers/*`；尚未把
`providerClients` 的 driver 元数据（label/schema/flags）完整下沉到共享层，driver 名称与图标
映射目前硬编码在 `t3_ui/src/settings/providers/mod.rs` 的 `provider_glyph` 与 `add_provider.rs`
的 `PROVIDER_OPTIONS` 中。

## 6. 当前 Rust 契约/纯逻辑与上游对照

| 模型/逻辑 | 上游 | 当前 Rust | 缺口 |
| --- | --- | --- | --- |
| `ServerProvider` 字段 | 全量（含 setup/auth/models/advisory/updateState/nativeSessions/usageLimits 等） | `provider.rs` 子集：instanceId/driver/displayName/accentColor/enabled/installed/version/installedVersion/status/auth 子集/message/availability/unavailableReason/models 子集/setup | 无 badgeLabel/iconUrl/versionAdvisory/compatibilityAdvisory/updateState/supportsTextGeneration/nativeSessions/usageLimits/subProviders/updateRequiredModels 等 |
| `ServerProviderModel` | slug/name/aliases/badge/isCustom/isDefault/isLegacy/notice/supportsTextGeneration/supportsAudioInput/capabilities + optionDescriptors 语义 | slug/name/shortName/subProvider/isCustom/isDefault/badge/notice/capabilities(Value) | 无 aliases/isLegacy/supportsTextGeneration/supportsAudioInput 强类型；capabilities 未类型化到 ModelCapabilities |
| `ProviderInstanceConfig` | 含 environment(SecretReference)/usageAccess/config | driver/displayName/accentColor/enabled/config + extra 保留 | environment/usageAccess 未强类型；无 mutation/create 契约结构（用 JSON 拼） |
| `ProviderInstanceMutation` | create/upsert/remove | 无强类型（UI 内嵌 JSON） | 需提升为 contracts 类型与测试 |
| `ServerSettings`（Provider 相关） | providerInstances/favorites/providerModelPreferences/projectSettingsOverrides/backgroundActivity/autoUpdateProviders/usageLimitSources/textGenerators/secretProviders | Snapshot 解析 autoUpdate/backgroundActivity/favorites/providerModelPreferences/environmentName 等 | 无 projectSettingsOverrides/usageLimitSources/textGenerators/secretProviders；无 `ServerSettingsPatch` 类型 |
| 行派生 | `deriveProviderInstanceRows`（definitions 顺序 + 默认槽位 + 未知 driver） | `derive_provider_rows`（providers 顺序 + 显式实例补尾） | 缺默认槽位/默认关闭 driver 集合/项目 override 生效值 |
| 启停/开关 | `resolveProviderInstanceEnabled` 等 | `resolve_provider_instance_enabled` + grok 锁 | 默认关闭集合、config.enabled 双向写回、项目 override 组合 |
| 模型列表 | list/fold/bulk/move/counts/display/custom/optimistic | list/bulk/move/counts/display/custom（无 fold/held/writes） | 折叠/held、能力标签、乐观 writes/alias、custom editor |
| 状态/版本 | providerStatus+providerUpdate | `provider_summary` 文案 | 版本 advisory/updateState/账号状态/多环境文案 |
| 环境变量 | 草稿+校验+secret ref+managed+SaveMark | 草稿+校验+redacted+Save | secret ref/source、managed、自动保存、signInKey 隔离 |
| Auth/Install/Codex | 完整状态机 | 仅 auth start/cancel/logout 与读取 `ProviderAuthState` | respond/complete/removeMethod、install、chatgpt、signInRouting |
| Driver 元数据 | providerClients + presentation | UI 内硬编码 provider_glyph/PROVIDER_OPTIONS | 下沉到共享层统一 label/icon/schema/flags |
