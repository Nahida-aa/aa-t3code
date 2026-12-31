# Providers 页面组件细节

对照基准：本机 t3code 源码（`apps/web/src/routes/_chat.settings.providers.tsx`、
`apps/web/src/components/settings/ProviderSettingsPanel.tsx`、`ProviderInstanceRow.tsx`、
`ProviderInstanceDetail.tsx`、`ProviderInstanceParts.tsx`、`ProviderSettingsForm.tsx`、
`ProviderAuthenticationSection.tsx`、`ProviderSetupSection.tsx`、
`ProviderEnvironmentSection.tsx`、`ProviderModelsSection.tsx`、
`ProviderAccentColorPicker.tsx`、`AddProviderInstanceDialog.tsx`、
`SecretProviderDialog.tsx`、`SecretSourceInput.tsx`、`CodexCliSwitch.tsx`、
`CodexSetupSection.tsx`、`ProviderWizardAuthenticationStep.tsx`、
`ProviderAuthTerminal.tsx`、`CustomModelEditor.tsx`、`AcpSessionManagementSection.tsx`、
`UsageProviderSettings.tsx`、`TextGeneratorsSettings.tsx`、`IntervalSecondsField.tsx`、`settingsLayout.tsx`，
以及 `packages/client-runtime/src/{providerInstanceSettings,providerModels,providerStatus,providerUpdate,providerAdvanced,providerSignIn,providerEnvironmentVariables,providerSettingsForm,customModelEditor,providerInstall,newProvider,codexCliSwitch}.ts`）。
以下全部为源码事实；「当前实现」指本仓库 `crates/t3_ui/src/settings/providers/`、
`crates/t3_shared/src/{provider,provider_models}.rs`、`crates/t3_contracts/src/{provider,provider_setup,server_settings}.rs`。

## 0. 页面入口与总体布局

### 0.1 路由

- `/settings/providers`（`_chat.settings.providers.tsx`）读取 search：
  `environmentId?: EnvironmentId`、`instanceId?: ProviderInstanceId`（无效值被丢弃）。
- 页面从 `useSettingsScope()` 取当前环境（project/checkout scope 还会传该环境下成员的
  `projectIds`）；无环境且配置未就绪显示 `SettingsLoadingNotice`；无环境时按 scope 显示
  `Reconnect {label} to set up its providers.` 或 `Connect an environment to set up its providers.`。
- 渲染 `ProviderSettingsPanel { environmentId, instanceId, projectIds }`。
- `ProviderSettingsPanel` 通过 URL `instanceId` 控制选中项：`openInstance(id | null)` 用
  `navigate({ search, replace: true, resetScroll: false })` 更新查询参数；离开页面后不再写入。

### 0.2 访问判定与占位

`AccessGatedProviderSettings` 用 `classifyProviderEnvironmentAccess` 把
`connection.phase`、`serverConfig !== null`、`resolveRemoteOperateAccess(session...)`
（需要 `providers:manage` scope）合成：

- `error` / `unavailable` / `loading(config|permissions)`：渲染
  `EnvironmentUnavailablePlaceholder`（机器图标 + `providerEnvironmentUnavailableText`
  的 title/description，错误存在时用 `ExpandableText` 折叠展示，不显示 spinner）。
- `read-only`：仍渲染 `EnvironmentProviderSettings readOnly`，顶部显示 info Alert
  `Limited permissions` / `This session can view {environment}'s providers but can't change their settings.`。
- `editable`：完整可写。

### 0.3 `EnvironmentProviderSettings` 权限与数据

- `canAddProvider = !readOnly && managedPolicy?.limits?.providers?.allowedDrivers?.length !== 0`
  （策略允许 0 个 driver 时不显示 Add provider）。
- `canWriteSettings = useEnvironmentScope(AuthSettingsWriteScope)`；
  `canManageProviders = useEnvironmentScope(AuthProvidersManageScope)`；
  `canRefreshProviders = useEnvironmentScope(AuthOrchestrationReadScope)`。
- 数据来源：环境设置（`settings.providerInstances` / model preferences 等）、
  `useManagedPolicy`、环境 session grant、server provider snapshot（忽略 `checkedAt` 派生的
  `providersIgnoringCheckedAtAtom`，避免刷新导致整页重渲染）。
- 模型偏好写入使用 `outstandingModelWrites` / `settleModelWrite` 的乐观队列：
  `modelSettings` 在本地依次应用 patch，失败回滚，快速连点基于前一次结果。
- `supportsProjectProviderOverrides` 来自
  `serverConfig.environment.capabilities.projectProviderInstanceOverrides === true`。
- 行派发 `deriveProviderInstanceRows(settings, serverProviders, openInstanceId)`；若 URL 指定
  的 instance 已不存在，不回退选中别的 provider（`openRow` 为 `undefined`，显示
  `This provider is no longer available on this device.`）；列表为空显示
  `No providers yet. Add one to start working with an agent.`。
- RPC：`server.refreshProviders`（`auth` 需 `AuthOrchestrationReadScope`）、
  `server.updateProvider`（`providers:manage`）、
  `server.uninstallAcpRegistryManagedBinary`、
  `server.acceptAcpRegistryUrlAuth`、`server.updateSettings`（含 `providerInstanceMutation`、
  model preference patch、project override、advanced 设置）。

### 0.4 页面布局与区块顺序

`<SettingsPageContainer className="@container/providers">` 内：

1. 只读提示（见上）。
2. **Providers**（`SettingsSection variant="plain"`，`description={<UncheckedProvidersNote />}`）：
   - `headerAction`（从左到右）：`ProviderLastChecked`（刷新中显示 `Checking…`，否则按
     `providerLastCheckedAtAtom` 相对时间显示 `Checked {time} ago`；无有效时间时不渲染）、
     `Refresh provider status` 图标按钮（`RefreshIcon refreshing`，无
     `AuthOrchestrationReadScope` 时禁用，用 ref 防重复进入）、`ProviderUpdatesAction`、
     `Add provider` 按钮（`PlusIcon`，仅 `canAddProvider`）。
   - `SettingsGroup divided={false}`：`@min-[48rem]/providers` 时变为两栏
     `grid-cols-[15rem_minmax(0,1fr)]`、高度 `min(48rem, calc(100dvh - 16.5rem))`、最小
     `28rem`；窄屏上下堆叠（左侧列表横向滚动）。
   - 左栏：`rows.length > 0` 时 `ScrollArea` + `<nav aria-label="Providers">`，逐行
     `ProviderInstanceRow`；行宽 `w-56`（宽屏 `w-full`）。
   - 右栏：`openRow` 存在时 `ScrollArea` + `space-y-6 py-4` 内 `ProviderInstanceEntry`；
     否则显示空态/失效态文案。
3. `UsageProviderSettings`（`usageLimitSources` 用量来源设置，按环境加载）。
4. `TextGeneratorsSettings`：仅策略未设置 `allowedDrivers` 时渲染（allow-list 下 server 丢弃
   text generators）。
5. **Advanced**（`SettingsSection`）：
   - `Automatically update provider CLIs` 开关：`settings.autoUpdateProviders`，
     写 `{ autoUpdateProviders }`，禁用条件 `readOnly || !canManageProviders`。
   - `Provider health check interval`：`IntervalSecondsField`（`min=0`、步进
     `PROVIDER_HEALTH_INTERVAL_STEP_SECONDS`、减/加/输入 labels），右侧显示 `second(s)`；
     顶部有 `PolicyTooltip`；仅当当前值与预设值不同时显示 `SettingResetButton`（重置
     `providerHealthRefreshInterval: undefined`）。写入走
     `backgroundActivityOverrideSettings(settings.backgroundActivity, resolved, { providerHealthRefreshInterval })`。
   - `CompactIdleThreadsRow`。
6. `AddProviderInstanceDialog`（`isAddInstanceDialogOpen && !readOnly`）：关闭时若已创建则
   `onOpenInstance(createdInstanceId)`；`signInAfterAdding={false}`（登录在详情页内进行）。

- 当前实现：`crates/t3_ui/src/settings/providers/mod.rs` 组装 `Providers` 区块与双栏列表/详情，
  `environment_variables.rs::view` 渲染 `Launch settings` 分区（内含 `Environment variables`
  分组、Add variable / Save changes / Discard），`advanced.rs` 实现 Advanced 两行 + Reset；
  刷新与 Add provider、模型偏好/隐藏/排序/收藏、`providerInstanceMutation` 均已有。尚无多环境
  scope/URL 深链、只读/不可用占位、`ProviderLastChecked`、`ProviderUpdatesAction`、
  `UncheckedProvidersNote`、`UsageProviderSettings`、`TextGeneratorsSettings`、
  `CompactIdleThreadsRow`；详情缺安装/更新/移除等 program action 与
  `ProviderSetupSection`/`CodexSetupSection` 分支，且 `Launch settings` 内尚无 driver schema
  字段与 secret source/managed lock。

## 1. 列表行：`ProviderInstanceRow`

`ProviderInstanceRow.tsx`：

- 数据来自 `providerInstanceView({ instance, provider, projectOverride, isUpdateDispatching })`：
  - `name = providerInstanceName(instance)`；
  - `switchedOn = projectOverride?.effectiveEnabled ?? resolveProviderInstanceEnabled(instance)`；
  - `enabled = switchedOn || projectOverride?.mixed`（部分 checkout 开启时仍显示状态）；
  - `tone = providerStatusTone(provider, enabled)`；`summary = getProviderInstanceSummary`；
    `versionLabel = installedProviderVersion(provider)`；
    `version = providerVersionState(provider, { enabled, dispatching })`；
    `hasCompatibilityWarning = enabled && hasProviderCompatibilityWarning(provider)`。
- 结构：`<button>`（选中 `aria-current="true"`，选中时 `scrollIntoList` 把被 URL 指向但滚出
  可视区的行滚回列表），图标列固定 `w-8`（禁用降透明），名称 `text-sm`（禁用 muted）、
  版本标签 `tabular-nums`、版本警告图标（`version.problem` 或
  `hasCompatibilityWarning` 显示 `ArrowUpCircleIcon`；仅 `checkFailed` 用 `InfoIcon`，
  屏幕阅读器文案 `versionNotice`）。
- 第二行：状态圆点（`success/warning/danger/muted` 对应 `bg-success/bg-warning/
  bg-destructive/bg-muted-foreground/50`）+ 进度/摘要；若处于 green dot 且无 progress 则显示
  `summary.account`（plan），并把 `summary.headline` 放进 `sr-only`。

当前实现：`mod.rs::provider_list` 已展示图标、名称、版本、状态点与 headline，但无选中
滚动定位、版本警告图标、account/plan 行、row 的 update dispatching 状态；列表行点击通过
`select_provider_instance` 同步 display name/auth 订阅/环境变量草稿。

## 2. 详情：`ProviderInstanceDetail`

`ProviderInstanceDetail.tsx` 接收 `instance`、`driverOption`（本 build 认识的
`ProviderClientDefinition`；未知 driver 为 `undefined`，仅保留配置）、`provider`、
`readOnly`、`canWriteSettings`、`projectOverride`、`secretSources`、`account`、`codexCliSwitch`、
`managedRuntime`、`acpProjects`、模型偏好与动作回调。

### 2.1 顶部 header 与状态区

- header：
  - `ProviderTitleIcon`（`ProviderInstanceIcon`；`accentColor` 存在时显示着色徽标；ACP registry
    非 local 时用 `agentId`/`registryIconUrl`）。
  - 名称 + `driverOption.badgeLabel`（warning Badge）。
  - 副标题：`progress ?? summary.headline`；`!accountRows && email && enabled &&
    provider.auth.status === "authenticated"` 时追加可点击揭示的 `AccountEmail`
    （`RedactedSensitiveText`）；有 `versionLabel` 追加版本。
  - 右侧：More 菜单（`MoreVertical`，仅 `!readOnly && (onRemove || programActions.length > 0)`，
    受 `ManagedControl` 锁定限制；列出 `programActions`（如安装/重装/移除下载 runtime），分隔后
    是 `Remove provider` 或 `Reset to defaults`（默认实例且无显式配置时 `onRemove` 为
    `undefined`，不显示菜单项）；`ManagedControl` denied 时禁用）；`ProviderEnableControl`。
- 状态区（`space-y-3 px-3 sm:px-4`）：
  - `projectOverride` 提示：`Turning it on or off applies to this project. Everything below
    applies to the whole environment.`。
  - `codexCliSwitch.notice`。
  - project override 开启但设备端 provider 关闭时：info Alert
    `{name} is off for this environment. Turn it on there to install it or sign in.` +
    `Turn on` 按钮（受 `enableDenial` 管理控制）。
  - `provider.auth.action`（`AcpRegistryUrlAuthAction`）存在时：warning Alert `Sign in to continue`，
    展示 `action.message` 与 `action.url`，`Continue authentication` 按钮打开 URL 并调用
    `onAcceptUrlAuth(action)`。
  - 问题/缺失程序 Alert（`showsProblem`：tone 为 warning/danger 且未被 account 行修复、
    非重装、无 progress）：`Alert variant` 按 tone；title 用 `missing?.title` 或
    `summary.headline`；detail 用 `missing?.detail ?? summary.detail`；`missing.installCommand`
    显示 `ManualCommand`（复制按钮 + toast）；非只读时 `Edit command` 按钮聚焦
    `provider-instance-{id}-binaryPath` 输入框。
  - `advisory` Alert（`providerVersionState` 的更新/兼容建议）：`strongAdvisory`（兼容警告或
    重装）用 warning，否则 info；`checkFailed` 用 `InfoIcon`，否则 `ArrowUpCircleIcon`；
    title/detail/problem/`updateCommand`（不可由本端执行或尝试失败时显示复制命令）；
    可执行更新时 `ProviderUpdateButton`（`Updating` spinner、`onRunUpdate(targetVersion)`）。
  - `restartNotice` Alert：info 提示重启后生效。
- 当前实现：`mod.rs::provider_detail` 仅有 header（图标、名称、headline、Retired 文案或
  开关）、`detail` 文本 + meta 行（Version/Authentication/Email/Endpoint/Models 数），随后
  Account / Environment variables / Appearance / Models；无版本/更新/兼容 advisory、缺失程序
  提示与安装命令、URL 认证提示、More 菜单（重装/移除/重置）、Project override、只读状态、
  Codex CLI 切换与 managed runtime。

### 2.2 Account 分区

`<SettingsSection title="Account" hideTitle ...>` 的 `accountRows` 由
`ProviderInstanceEntry` 根据 driver/状态选择：

- `driver === "antigravity"` → `ProviderSetupSection`（含 `managedRuntime: true`、
  `binaryPath = configuredBinaryPath(instance.config)`）。
- `driver === "codex"` 且 `readCodexSetupMode(config) === "managed"` → `CodexSetupSection`
  （ChatGPT 托管登录/导入/切换账号等）。
- `readOnly` → 仅 `keyRow`（如果配置了 API key 类 `signInKey`）。
- `provider.setup?.canInstall === true` → `ProviderSetupSection`（安装行 + 认证行；
  `justInstalled={installPhase === "succeeded"}`）。
- `keyRow` 存在（用户选择或已配置 API key）→ `keyRow`。
- `liveProvider` 且 `canManageProviderAccount(provider)`（`provider.setup` 可认证，且非
  cursor 等不支持）→ `ProviderAuthenticationSection`。
- 仅有 `signInKey` 时显示一行 `Account`：description 对 cursor 且
  `canAuthenticate === false` 显示 `Uses the CURSOR_API_KEY set on {environment}.`；
  provider 被禁用时显示 `providerAccountStatus`；control 为 `signInKey.action` 按钮。
- 之后渲染 `codexCliSwitch.switchBack`（ChatGPT 切回 CLI 的行）。
- `driverOption` 存在时渲染 `ProviderSettingsForm part="signIn"`（以 schema 字段的
  `signIn` 归属拆分登录字段，写回 `withProviderConfig(instance, config)`；受 instance
  `config` 的 managed lock 限制；只读时 inert + 降透明）。
- `readsUsage`（`PROVIDER_PRESENTATION` 中有该 driver）时显示 `Show in Usage` 开关：
  `checked={instance.usageAccess === "allowed"}`，切换写
  `{ ...instance, usageAccess: "allowed" | "denied" }`，描述 `usageAccessReadsSentence`。
- 当前实现：`authentication.rs` 仅按签名状态显示 Account 行、description 与
  `Sign in` / `Cancel` / `Sign out` 按钮，子组件 `ProviderSetupSection` / `keyRow` /
  `usageAccess` / signIn schema 表单 / Codex managed 均为缺失。

### 2.3 Launch settings 分区

`<SettingsSection title="Launch settings">`：

- 若 `managedRuntime` 存在（Codex managed）用 `CodexManagedRuntimeFields` 替换 launch 字段。
- 否则 `driverOption` 存在时渲染 `ProviderSettingsForm part="launch"`（launch 字段；
  `acpRegistry` 且 `config.source === "local"` 时额外 `ProviderCommandArguments` 参数行列表，
  支持 `commandArgs` 编辑与 SaveMark）。
- `driverOption` 不存在（本 build 未知 driver）显示 `Not supported` 行；grok 优先显示
  `provider.unavailableReason`；否则说明 `This provider uses {driver}, which this version of
  T3 Code doesn't include. Its settings are kept.`。
- 环境变量区受 instance lock 控制：`instanceLocks.wholeEnvironment` 时整体 inert、显示
  `ManagedNotice` 与降透明；传给 `ProviderEnvironmentSection` 的 `environment` 先去掉了由
  `signInKey.name` 等专用字段管理的变量名（`providerEnvironmentWithoutNames`），
  回写时用 `withGenericProviderEnvironment` 合并保留这些专用变量。
- `ProviderEnvironmentSection` 被内嵌在 Launch settings 中，无独立标题（见 §6）。

### 2.4 Appearance 分区

`<SettingsSection title="Appearance">` 一行 `Display name`：

- description `Shown in the model picker and in threads.`，带 `SaveMark`。
- control 左侧 `ProviderAccentColorPicker layout="inline"`，右侧 `DraftInput`
  （value `instance.displayName ?? ""`，placeholder `driverOption?.label ?? "Provider name"`，
  onCommit 写 `withProviderDisplayName`，写 `withProviderAccentColor`）。
- 只读时 inert + 降透明。

### 2.5 ACP Session Management 与 Models

- `provider?.driver === "acpRegistry"` 时在 Appearance 后插入
  `AcpSessionManagementSection`（环境 + instance + provider + 该环境项目列表 + readOnly）。
- `driverOption !== undefined` 时在最后渲染 `ProviderModelsSection`（见 §8）；未知 driver 不
  显示 Models。

当前实现：`appearance.rs` 已对齐 Appearance 行（color picker 含 Clear color；display name
输入 + 保存按钮；未接入 SaveMark/自动重新聚焦/只读降透明）；`mod.rs` 将 Account /
Launch settings（`environment_variables::view`，内含 Environment variables 分组）/
Appearance / Models 依次排布，缺少 driver schema 字段（signIn/launch）与 ACP Session
Management。

## 3. `ProviderAuthenticationSection`

`ProviderAuthenticationSection.tsx`（883 行）：

- 查询 `provider.auth.subscribe { instanceId }` 的 `ProviderAuthState`；命令：
  `provider.auth.start`、`provider.auth.respond`、`provider.auth.complete`、
  `provider.auth.cancel`、`provider.auth.logout`。所有动作串行（`pendingRef`），失败在行内
  `role="alert"` 显示 `thrownErrorMessage`；成功结束用 `useFinishedToast` 弹
  `Signed in to {provider}`；登出先 `dialogs.confirm`（Stop running threads that share this
  sign-in, history kept）+ `providerSignOutNote`，成功后 toast `Signed out of {provider}`。
- Row：`title="Account"`；description：
  - 已登录且非 active 且存在 email：`Signed in as <AccountEmail>`（可点击揭示邮箱）；
  - 否则 `SignInStatus busy={showsProgress}` + `accountDescription`：
    - active：`starting` 显示 `auth.message ?? (usesCredentials ? "Connecting…" : "Starting
      sign-in…")`；等待浏览器（`waiting` 且有 `authorizationUrl`/browser/deviceCode）显示
      `Waiting for you to finish in your browser…`；有 interaction 时说明
      `Complete sign-in in the terminal below.` / `Enter your credentials below.` /
      `Choose how to save your sign-in below.`；`verifying` 显示 `Checking credentials and
      loading models…` 或 `Checking your account…`；
    - 未登录且可启动、存在 API key 方式、`unauthenticated`、单环境或需外部 setup 时显示
      `keyText.choice`；
    - 否则 `providerAccountStatus(provider, auth, { discovering, checking, environment })`
      （多环境时带环境名，避免在错误设备上登录）。
- control 分支：
  - 查询错误：`Retry` 按钮（刷新查询）。
  - active：
    - 有 `url` 时 `Open sign-in page`（`window.open` 前如 `interaction.type === "browser" &&
      requiresConsent` 先 `respond { type:"browser", action:"accept" }`，桌面/无桥接时用
      `shell.openExternal`；非 web URL 报错 `This sign-in link is not a web address, so it was
      not opened.`）+ `CopySignInLinkButton`（复制，成功且需同意时记录 accept；失败提示
      `Could not copy the sign-in link.`）；
    - 有 `flowId` 时 `Cancel`（`provider.auth.cancel`）。
  - 非 active 且需要外部 setup：`documentationUrl` 时 `Open docs` 链接。
  - 已登录：
    - `ProviderAccountMenu`：`switchLabel`（`canAuthenticate !== false && canStart` 时
      `usesCredentials ? "Reconnect" : "Switch account"`）；多个 methods 时菜单分组
      `Sign in with`、单 method 时直接菜单项；`signInKey` 额外菜单项；`Sign out`（
      `provider.auth.canLogout ?? provider.setup?.canAuthenticate`；被阻止
      `signOutBlocked` 时禁用并 tooltip）；`switchLabel === null && onSignOut === null`
      不渲染。
  - 未登录且 `setup.canAuthenticate !== false`：选项为 `keyText` 时显示 `Use API key` 按钮
    （若同时有 `apiKey` method，`methods.length === 2` 时拆出来，按钮走 key method 启动；
    key 保存不需要安装程序但 key 登录需要）；`StartSignInButton`（多 method 为下拉菜单，
    否则单按钮；label `Connect`/`Sign in`，失败为 `Retry connection`/`Retry sign-in`；
    primary 仅 `auth.status === "unauthenticated"` 或快照不健康时突出）。
- 交互内容（Row 内 children，按 `interaction.type`）：
  - `terminal` → `ProviderAuthTerminal`（懒加载；把用户输入按 4096 字符切片排队发
    `provider.auth.respond { response: { type:"terminal", data, ... } }`，失败提示终端不可用/
    无法发送）。
  - `credentials` → `ProviderAuthCredentialsForm`（字段 label + password/text input，
    提交 `respond { type:"credentials", values }`，按钮 `Connect` 或自定义 label）。
  - `plaintextStorage` → 说明 `plaintextStorageQuestion(name, environment)` +
    `ProviderAuthPlaintextChoice`（`Save without encryption` / `Don't save`，发
    `respond { type:"plaintextStorage", allow }`）。
  - `deviceCode` → `Enter code {userCode} in your browser.`。
  - `browser`（`acceptsCallback`）或无 interaction 但有 `url` → callback 表单：label 对
    claudeAgent 为 `Paste the code`（password input），否则
    `If the final localhost page does not load, paste its full URL here.`；提交
    `provider.auth.complete { flowId, callbackUrl }`，按钮 `Continue`。
- `ProviderWizardAuthenticationStep`（AddProvider 对话框中）复用同一行逻辑，仅展示
  start/respond/complete/cancel，并在成功后 `onFinish`；失败保留错误可重试。
- 当前实现：`authentication.rs` 仅解析 `ProviderAuthState` 的 phase/flow/status/email 并显示
  `Sign in`（`provider.auth.start { instanceId }`）、`Cancel`、`Sign out`
  （`provider.auth.logout { instanceId }`）；缺 `methods` 选择、`callbackMode`、浏览器 URL
  展示/打开/复制/callback 粘贴、device code、terminal、credentials、plaintextStorage、
  `provider.auth.respond`/`complete`/`removeMethod`、确认弹窗、Retry/toast、docs 链接与
  `signInKey` 流程。

## 4. `ProviderSetupSection`

`ProviderSetupSection.tsx`：

- 只读：一行 `Setup unavailable` / `Provider setup is read-only.`；
  无 `provider.setup`：一行 `Update required` / `Update this environment to manage {name}.`。
- 否则 `ProviderInstallationRow` + 可选 `keyRow`，否则 `ProviderAuthenticationSection`
  （`justInstalled={installPhase === "succeeded"}`）。
- `useProviderRuntime`：查询 `provider.install.subscribe` 与 `provider.auth.subscribe`；
  `providerRuntimeState` 派生 installed/running/failed/status/message/install offer
  （`vendorInstallerNote` 区分 vendor 安装器说明；`customBinary` 时提示 `Check the command
  below.`；`canInstall !== true` 时提示需自行安装或设置 command；`managedRuntime` 用于
  Antigravity 下载 runtime）。
- `ProviderInstallationRow`：title `Installation`，description `SignInStatus` 状态文本；
  有百分比时 `DownloadProgress`（`<progress>`，aria-label `{name} download`）；运行中显示
  `Cancel`（`provider.install.cancel { instanceId, operationId }`）；否则 offer 存在时
  `install` 按钮（`provider.install.start { instanceId }`，label 来自 runtime，正在安装时
  `Spinner`）；查询失败时 `Retry`；完成 toast `Installed {name}`。
- `useProviderProgramActions`（详情页 More 菜单）：
  - optional offer（已安装且非更新/非失败）→ 该安装/重装动作；
  - `runtime.canRemove` → `Remove downloaded runtime`（确认弹窗 `Remove the downloaded
    Antigravity runtime from {environment}? Google sign-in and thread history are kept.`，
    调 `provider.install.remove`，成功 toast）。
- 当前实现：未实现（无 `provider.install.*` 客户端命令与 UI；`provider_setup.rs` 仅解析
  `canAuthenticate/canInstall/documentationUrl`，无 install state 契约）。

## 5. `ProviderSettingsForm`

`ProviderSettingsForm.tsx` + `provider-settings-form.ts`：

- 根据 driver 的 `settingsSchema` 派生字段（`deriveProviderSettingsFields`），支持
  `part="signIn" | "launch"` 过滤；字段可带 `signIn` 标记、`secret`、`control`（`text`/
  `password`/`switch`/`select`/`textarea`）、`acceptsSecretReference`、`descriptionLink`、
  `clearWhenEmpty`、`accepts` 校验、`placeholder`、`short`/宽度。
- 控件：
  - `switch` → Switch（`readProviderConfigBoolean(..., defaultBooleanValue)`）；
  - `select` → Select（`readSelectValue`，选中首项即默认时保存空串）；
  - `textarea` → Textarea；
  - `secret && acceptsSecretReference && environmentId` → `SecretSettingsControl`
    （`SecretSourceInput` 可选外部 secret source / 直接输入；已配置时 Clear 按钮）；
  - `secret` → `SecretInput`（已配置时 Clear 按钮）；
  - 其他 → `DraftInput`（blur/Enter 提交；校验失败保留用户草稿并在下方显示
    `Enter a valid value. It was not saved.`）。
- 每行带 `SaveMark`（saving/saved/failed，失败可 Retry；其他客户端写入覆盖未保存草稿时
  SaveMark 回到 idle）；`managed` 字段以管理原因禁用/只读。
- `ProviderCommandArguments`：`commandArgs` 行列表（`ArgumentRows`，blur 提交）。
- 当前实现：未实现 schema 驱动表单；详情页仅特化编辑 displayName/accentColor/environment
  与少数 config 字段（见 todo）。

## 6. `ProviderEnvironmentSection` 与 `ProviderSignInKeyRow`

`ProviderEnvironmentSection.tsx` + `provider-environment-variables.ts`：

- 草稿模型：`EnvironmentDraftRow { id, name, value, sensitive, valueRedacted? }`；
  `seedEnvironmentDraft` / `reconcileEnvironmentDraft` 保留 server 未确认的新行，
  按 name 复用行 id；`publishEnvironmentRows` 校验（名字
  `/^[a-zA-Z_][a-zA-Z0-9_]*$/`，空行跳过，非法行阻塞整张表的保存）后返回完整
  environment；`patchEnvironmentRow` 在编辑值时清 `valueRedacted`；
  `withEnvironmentRowSecret` 设置 SecretReference 时移除 `valueRedacted`。
- Row 布局：`title="Environment variables"` + `SaveMark`；description
  `Set each time this provider starts, for example an API key or a base URL.`；control
  `Add variable` 按钮。变量行：name `DraftInput`（monospace，宽度约 2/5，`VARIABLE_NAME`
  placeholder，已存储 secret 时 disabled）、value `SecretSourceInput`（sensitive）或
  `DraftInput`（plain），sensitive 锁定开关按钮（锁图标，tooltip 说明点击切换可见/隐藏；
  已存储 secret 不可切换）、移除 `X` 按钮。
- 提示/错误：未命名 `Not saved yet. Enter a name.`；非法名提示规则；同名
  `Another variable has this name. Only the last one is used.`；`valueRedacted` 行说明存
  secret 后改名/改明文需重输值；存在未保存行阻塞其他变量时显示
  `Changes to the other variables are saved once the marked one is fixed.`；管理策略接管的
  变量只显示 `name` + 管理原因（`ManagedNotice` 语义），不可编辑/删除；命名成被锁定变量会被
  拒绝并提示 managed reason。
- `ProviderSignInKeyRow`：API key 字段行（`signInKey.label/description/placeholder`），
  `SecretSourceInput`（已配置 redacted 时 configured；取消时删除该变量），已存在时
  `ClearFieldButton`。
- 当前实现：`environment_variables.rs` 已有草稿/校验/敏感值切换/redacted 保留/提示/
  `Environment variables` 分组；但无 `SecretSourceInput`/`SecretReference`、无管理策略锁定、
  无同名提示与不可保存行阻塞提示、无自动保存（当前需点 `Save changes`，而上游每行变更即保存
  并带 SaveMark）、无 `ProviderSignInKeyRow`（signInKey 专用 key 行）。

## 7. `ProviderAccentColorPicker`

`ProviderAccentColorPicker.tsx`：

- 触发按钮：已有颜色显示 `size-4 rounded-full` 色点，否则 `PaletteIcon`；aria-label
  `Change/Add accent color for {displayName}`；Popover 内 `ProviderCustomColorPanel`
  （`ColorSaturationValuePlane` + `ColorHueSlider` + hex Input + 可选 `Add color`；
  drag 只 preview 不写，释放才 commit；hex 简写等 Enter/blur/Add 才提交；底部已有颜色时
  `Clear color` 按钮）。
- `layout="stacked"` 仅用于排版时额外显示标题 `Accent color`；`inline` 直接渲染触发器。
- 当前实现：`appearance.rs` 已用 rune-kit ColorPicker + popover 实现色板、preview/commit、
  清色按钮；新增自定义模型/添加对话框也用同类 popover（颜色面板本身缺少 hex 输入与
  drag 预览语义，但视觉结构对齐）。

## 8. `ProviderModelsSection`

`ProviderModelsSection.tsx` + `providerModels.ts` + `customModelEditor.ts`：

- 输入：`models`（`providerModelsForDisplay(provider?.models, customModels)`：server
  返回的内置模型 + 自定义模型）、`customModels`、`hiddenModels`、`favoriteModels`、
  `modelOrder`、`canManageCustomModels`、`canWritePreferences`。
- 列表派生 `listProviderModels`：
  - 过滤 threshold 8；收藏/显示/隐藏三组（`Favorites` / `All` / `Hidden from picker`；
    无收藏时 `All` 不显示组标题；`flagMissingReasoning` 仅在其他模型有 reasoning 控制时标
    `No reasoning`，`Fast mode` 由 optionDescriptors 识别）；
  - 过滤时按名称/slug 搜索（`foldSearchText`），显示 `providerModelCounts`；
  - 折叠：`foldProviderModels`（超过 25 行折叠到 20 行，`Show all N models` / `Show all N
    matches` / `Show less`；刚移动/取消收藏的行保持在屏幕内 `keptSlugs`）。
- 批量隐藏：`bulkHideModels` 只针对内置模型与当前 shown，按钮 `Hide all`/`Show all`
  （筛选时为 `Hide N match(es)`）；成功后 toast 带 `Undo`（10s），失败可选不弹成功。
- Row（`ProviderModelRow`，memo）：
  - 名称 + 可选 `custom` 标记；slug 在 slug 不重复名称时显示（monospace）；能力标签；
  - 上下移动按钮（同组内、不可筛选、hover/focus 显示；边界 disabled）；
  - 自定义模型 More 菜单：`Edit name and options`（打开 `CustomModelEditor`）+
    destructive `Remove`（确认弹窗 `Remove {name}? This also removes its options, favorite and
    place in the list.`，删除后会 `forgetModel` 清 modelOrder/favorite）；
  - 收藏星标（无权限时不可用；未收藏时 hover/focus 显示；`Remove/Add from favorites`）；
  - 隐藏 Switch（`checked={!hidden}`，自定义模型 disabled 且 tooltip
    `Custom models are always shown in the picker`；无权限 disabled；隐藏行文字 muted）。
- Add custom model：header button（`PlusIcon`，`aria-expanded`），展开表单含 `Model ID`
  输入（Enter 提交、Esc 取消、防 IME 229 组合）、校验
  `customModelSlugProblem`（长度/格式/重复）、保存中禁用、成功后清 filter 并滚到新行；
  `supportsCustomModels(driver)`（antigravity 不支持）。
- 空态/描述：无模型 `No models yet. They appear here once this provider is set up.`；
  无偏好写权限 `This connection lacks permission to change settings on the selected
  environment.`；有内置模型 `Turn a model off to hide it from the model picker.`。
- 当前实现：`models.rs` 已实现分组/筛选/收藏/隐藏/排序/批量隐藏/添加/移除自定义模型、
  描述与空态；但缺折叠（showAll/fold）、kept/held 行保持、能力标签、批量 toast+Undo、
  自定义模型编辑（`CustomModelEditor` 全套选项编辑）与删除确认、保存中/失败 SaveMark、
  无偏好写权限文案、仅自定义模型行菜单列、`supportsCustomModels` 之外的 driver
  能力判断（当前直接 `driver != "antigravity"`）、slug 校验规则与上游
  `customModelSlugProblem` 的完整对齐。

## 9. Codex 专用组件

- `useCodexCliSwitch`：根据 `codexCliSwitch` / `chatGptSwitchBack` 纯逻辑给出：
  - `notice`：warning Alert `CODEX_CLI_SWITCH.title/body`（`offer.kind === "updateServer"`
    追加 updateServer 文案；`kind === "ready"` 提供 action 按钮，确认后
    `onUpdate(offer.next)`；确认 prompt 带 provider name/environment/email）；
  - `switchBack`：SettingsRow（title/reason/action 按钮 `CHATGPT_SWITCH_BACK`），确认后写
    回 CLI 模式。
- `CodexSetupSection`：ChatGPT 托管登录完整流程（`provider.auth.*` +
  `chatGpt*` RPC）：方法选择（`CHATGPT_METHOD`/`OTHER_CHATGPT_ACCOUNT_METHOD`、
  `savedChatGptAccounts`、`chatGptSignInHint`）、浏览器授权/人工粘贴 callback、
  install 状态与 `managedCodexStatus`/`managedCodexUpdateAvailable`、账号切换/导入
  （`chatGptImportProfile`/`chatGptReconnectProfile`）、`provider.auth.removeMethod`、
  移除登录警告 `chatGptSignOutWarning`、`handoff`（`chatGptHandoffSubscribe` /
  callbackMode server/client / returnUrl 写回 `instanceId`）、桌面/远端
  `providerSignInRouting`（`isLocalConnection`/`prefersClientCallback`/
  `readProviderAuthCallbackMode`）。
- `AddManagedCodexAccountDialog`：AddProvider 选择 ChatGPT 账号时复用该流程，创建后
  `onAccountCreated(id, "codex")`。
- 当前实现：均未实现；`providerSignInRouting` 的 callbackMode 与托管 Codex 字段缺失。

## 10. `AddProviderInstanceDialog`

`AddProviderInstanceDialog.tsx`：

- Wizard 两步骤：`Provider` → `Details`（`WizardSteps` 可点击回退/前进，带 summary）。
- Step 0（选择）：
  - 内置 provider 网格 `ProviderOptionGrid`（两列 radio；`NEW_PROVIDER_DEFINITIONS` 排序
    featured 优先；已 `addedDrivers` 标记 `Added`；带 `badgeLabel`；受 managed policy
    `isManagedDriverAllowed` 过滤；默认选中第一个未添加的 driver）。
  - `acpRegistry` 允许时：`AcpRegistrySearchStep`（搜索结果、`prepare` 状态、
    `onPrepared(agent)` 进入 agent choice；`onManualConfiguration()` 进 `agentId` 手填；
    `onLocalConfiguration()` 进 `command` 本地命令）。
  - Step 0 footer：`Cancel` / `Next`（options 为空时无 Next）；`isPreparingAgent` 时禁用。
- Step 1（Details）按 choice 类型：
  - agent：名称/版本与 `Docs`/`Source` 外链；acp Agent 的注册配置默认
    `acpRegistryAgentConfig(agent)`。
  - codex 且允许 ChatGPT 账号且无 `setupMode` managed lock：`CodexAccountChoice`
    （默认 `cli`；切换 ChatGPT 显示 warning 说明 T3 Code 会安装自己的 Codex 并用浏览器登录，
    提交时转 `AddManagedCodexAccountDialog`）。
  - `MultipleAccountsNote`。
  - 非 ChatGPT 路径：`Name`（placeholder `e.g. Work`，校验 `newProviderNameProblem`）、
    本地命令/手填 agentId 时展示对应的 `ProviderSettingsForm`（必填 commandPath/agentId，
    校验 `acpManualProblems` 并聚焦 `[data-required]`）、`Accent color`。
  - `Advanced` Collapsible（默认收起，校验失败涉及 advanced 字段时自动展开）：
    `Instance ID`（默认由名称/已占用 ID 推导 `newProviderInstanceId`，校验
    `newProviderInstanceIdProblem`，说明不可后改）、provider/agentId 的配置字段
    `ProviderSettingsForm`（含 managed locks）、本地命令 choice 的
    `ProviderEnvironmentSection`。
  - 提交 `persistProviderInstance({ operation: "create", instanceId, instance:
    newProviderInstance({ driver, label, accentColor, config, environment,
    instanceIdOverride }) })`；忙态 `Adding…`；失败内联 Alert（关闭后失败弹 toast）；
    成功 toast `{name} added` 并关闭；对 codex/agent/agentId 在 `signInAfterAdding` 时进入
    `ProviderWizardAuthenticationStep`（标题 `Sign in to {name}`），否则直接关闭；
    `onCreated(id, driver)` 始终回调。
  - `canManageProviders` 无权限显示 info Alert，提交按钮禁用；无权限还阻止保存。
  - 组件关闭/卸载时若保存仍进行，结果改发 toast。
- 当前实现：`add_provider.rs` 为单页模态（非 wizard）：内置 provider 网格（`PROVIDER_OPTIONS`，
  已有 `Added` 标记/ID 推导），名称/ID/accent color 字段，提交 `providerInstanceMutation`
  create 并重启 form。缺 wizard steps、`Advanced` 折叠、schema 配置字段、environment
  变量、ACP registry search/agent/manual 本地命令/registry ID 三入口、Codex ChatGPT 账号
  分支与 `MultipleAccountsNote`、managed driver 过滤、`canManageProviders` 权限提示、
  install/sign-in 后续步骤、失败 toast/`onCreated` 回跳（当前提交后需手动选行）。

## 11. 其他与 Providers 页相关的设置组件

- `UsageProviderSettings`：`settings.usageLimitSources` 的增删改（API key / 本地文件等
  来源），受环境权限与 readOnly。
- `TextGeneratorsSettings`：按 `serverProviders` 配置文本生成 provider/model，server 策略
  `limits.providers.allowedDrivers` 存在时由 server 移除，故页面隐藏。
- `AcpSessionManagementSection`：ACP registry provider 的会话管理（环境 + 项目列表），
  读写项目级会话/配置；依赖 `acpRegistry` 驱动的 provider 字段与项目列表。
- `SecretProviderDialog` / `SecretSourceInput`：管理/选择外部 secret source（环境变量或
  外部密钥源），在环境变量与配置字段 secret 输入中共用；`secretSources` 通过
  `useSecretSources(environmentId)` 提供。
- 当前实现均未接入（Provider 页没有 Usage 来源 / Text generators / ACP 会话 / secret
  source RPC 与 UI）。

## 12. 当前实现总览与组件缺口

| 上游组件/能力 | 当前 Rust 状态 | 差距摘要 |
| --- | --- | --- |
| 路由深链 `environmentId/instanceId` | 无（单桌面连接，选中态存 `AppState`） | 无多环境 scope、URL search、重连占位与只读提示 |
| 列表 + 状态点/版本/摘要 | 部分（`provider_list` / `derive_provider_rows`） | 无版本警告、account/plan、更新 dispatching、列表滚动定位 |
| Provider 详情 header/状态/菜单 | 部分（`provider_detail` + meta 行） | 无 setup/advisory/缺失程序/URL 认证/Project override/More 菜单/只读 |
| ProviderAuthenticationSection | 部分（`authentication.rs` 仅 start/cancel/logout + 状态） | 缺 methods/callback/browser/terminal/credentials/plaintextStorage/respond/complete/retry/toast/signInKey |
| ProviderSetupSection + install RPC/state | 无 | 缺 `provider.install.*`、`ProviderSetupSection`、program actions |
| Codex CLI switch / CodexSetupSection / ChatGPT 账号 | 无 | 缺 `codexCliSwitch`、`CodexSetupSection`、handoff/导入/托管 runtime |
| ProviderSettingsForm（schema 驱动 signIn/launch 字段） | 无（仅 custom 字段编辑） | 缺 per-driver schema 表单、secret source、managed lock、SaveMark |
| ProviderEnvironmentSection / Launch settings | 部分（草稿/校验/redacted/敏感切换 + 手动 Save/Discard） | 缺自动保存 SaveMark、secret reference/source、managed locks、signInKey 专用行；缺 driver schema launch 字段 |
| ProviderModelsSection | 大部分（列表/筛选/收藏/隐藏/排序/批量/增删自定义模型） | 缺折叠、能力标签、Undo toast、CustomModelEditor、删除确认、权限文案 |
| Appearance | 基本对齐 | 缺 SaveMark、只读 inert、自动聚焦/校验反馈 |
| AddProviderInstanceDialog | 简化模态 | 缺两页 wizard、Advanced/config/env、ACP 三入口、Codex 账号分支、权限/失败处理 |
| Usage / Text generators / ACP 会话 / Secret sources | 无 | 缺对应 RPC、状态与组件 |
| Advanced（autoUpdate + health interval） | 已对齐 | 缺 policy tooltip/managed lock/只读状态与 CompactIdleThreadsRow |
