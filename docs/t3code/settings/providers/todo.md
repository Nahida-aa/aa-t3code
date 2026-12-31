# Providers 页面对齐清单

对照基准：本机 t3code 源码；组件细节见 [components.md](components.md)、能力/权限/RPC 见
[capabilities.md](capabilities.md)、数据模型见 [data-model.md](data-model.md)。

当前实现：`crates/t3_ui/src/settings/providers/{mod,advanced}.rs`、
`crates/t3_ui/src/settings/providers/providers/{mod,add_provider,appearance,authentication,environment_variables,models}.rs`；
数据层 `crates/t3_contracts/src/{provider,provider_setup,server_settings}.rs`、
`crates/t3_shared/src/{provider,provider_models}.rs`；运行时
`crates/t3_client/src/{commands,supervisor,connection/transport}.rs`；proof
`scripts/proof/{providers_demo,providers_codex}.json` + `scripts/check_tree.py --providers-demo/
--providers-codex`。

> 结论：**§1 数据模型、共享纯逻辑与客户端运行时已补齐；页面仍处于「单连接 + 简化状态机」
> 阶段**：Provider 列表/双栏详情、Account 基础 start/cancel/logout、Launch settings 环境变量、
> Appearance、Models（收藏/隐藏/排序/批量/自定义增删）、Add provider 简化模态、Advanced
> 已可用；与上游相比 UI 侧仍缺完整认证交互/安装流程、driver schema 表单与 secret source、
> Codex 托管登录、ACP registry、模型折叠/编辑器/乐观队列接入、managed policy 限制、多环境
> scope/只读与更新 advisory 展示（底层 pure logic/契约已就绪，见 §2 逐组件对齐）。

## 1. 数据模型与运行时（先做）

### 1.1 契约（`t3_contracts`）

- [x] `ServerProvider` 补齐（见 data-model §1）：`badgeLabel`、`iconUrl`、
  `supportsTextGeneration`、`nativeSessions`、`usageLimits`、`updateRequiredModels`、
  `subProviders`、`modelsRetained`、`modelsIncomplete`、`versionAdvisory`、
  `compatibilityAdvisory`、`updateState`、`runtimePaths`、`supportedRuntimeModes`；
  `ServerProviderAuth` 补 `action`、`subscriptionSharing`、`profileId`、`workspaceId`、
  `endpointUnknown`；`ServerProviderModel` 补 `aliases`、`isLegacy`、`supportsTextGeneration`、
  `supportsAudioInput`，并把 `capabilities` 强类型到 `ModelCapabilities`（含
  `optionDescriptors`）。
- [x] `ProviderInstanceConfig` 强类型化：`environment`（`ProviderInstanceEnvironmentVariable`
  含 `value: String | SecretReference`、`sensitive`、`valueRedacted`，编码/解码兼容）、
  `usageAccess: allowed|denied`、`config: Value`；新增 `ProviderInstanceMutation`
  （create/upsert/remove）与 `default_instance_id_for_driver`。
- [x] `ServerSettingsSnapshot` 补 `projectSettingsOverrides`（含 `providerInstances`）、
  `usageLimitSources`、`textGenerators`、`secretProviders`；新增 `ServerSettingsPatch` 强类型
  （`setModelFavorites`/`setModelsHidden`/`setProviderModelOrder`/`providerInstances`/
  `projectSettingsOverrides`/`autoUpdateProviders`/`backgroundActivity`/`usageLimitSources`/
  `textGenerators`/`secretProviders`）与 `ServerSettingsError` 语义；UI 不再手拼 JSON。
- [x] `ProviderAuthState` 对齐 `providerSetup.ts`：phase 七态、`methods[]`（含 `canRemove`、
  `type`）、`interaction`（browser/deviceCode/terminal/credentials/plaintextStorage）、
  `credentialOwner`；新增 `ProviderAuthResponse`/`ProviderAuthStartInput`/
  `ProviderAuthRespondInput`/`ProviderAuthCompleteInput`/`ProviderAuthRemoveMethodInput`、
  `ProviderInstallState`/`ProviderInstallCancelInput`。
- [x] 测试：为每个新契约补 serde round-trip/未知字段保留/缺失字段默认值测试（真实 server
  snapshot 样例）。

### 1.2 运行时（`t3_client`）

- [x] 命令常量与 unary 调用：`provider.auth.respond`、`provider.auth.complete`、
  `provider.auth.removeMethod`、`provider.install.start/cancel/remove`、
  `server.updateProvider`、`provider.chatgpt.reconnect-profile`、
  `provider.chatgpt.import-profile`、ACP registry 系列、`server.checkSecretSource`。
- [ ] 订阅流：`provider.install.subscribe`（按选中实例重建，类似 `provider.auth.subscribe`）；
  `provider.chatgpt.handoff.subscribe`；把 install state 增量/状态事件转 `ClientEvent`；
  `provider.auth.subscribe` 初始状态与错误处理对齐。
  （install subscribe 与 Raw 帧转发已接入；handoff 订阅待 Codex 组件阶段补。）
- [x] `Supervisor` 在选中 provider 变化/页面关闭时正确释放/重建 auth + install 订阅；
  重连恢复订阅、不自动重放写操作；unary 错误（`ProviderSetupError`/`ServerSettingsError`）
  转可展示文案（不含 OAuth code/token）。
- [x] 服务端能力解析：`projectProviderInstanceOverrides`、`secretSourceCheck`、
  `usageLimitSources`、`modelCatalogRefresh`、`providerWorkspaceSnapshotsOnDemand`、
  `textGeneratorUpdates`、`projectSettingsOverrides` 等暴露给 UI（依赖
  `docs/t3code/settings/environments` §1.3 的能力结构）。
- [x] managed policy 解析（`allowedDrivers`、`instances`、`lockedInstanceFields`）与
  `server.updateSettings` `write-managed-setting`/`use-disallowed-provider` 错误透传。
- [ ] 测试：mock server 的 subscribe/frame/错误路径单测；真实 dev-server 的 `#[ignore]` e2e
  覆盖 auth start/respond/complete/cancel/logout（可用已有 fake provider 或录制快照）。
  （已补 subscribe frame / 错误文案 / 载荷单测；e2e 待 auth UI 接入后补。）

### 1.3 共享纯逻辑（`t3_shared`，先补模型再写 UI）

- [x] 行派生对齐 `deriveProviderInstanceRows`：内置 driver 顺序/默认槽位
  （codex、claudeAgent 始终列出）、默认关闭 driver 集合、`targetInstanceId` 保留、未知
  driver 显式实例保留、`isDefault` 标记；项目 override 生效值与 mixed 状态。
- [x] `resolveProviderInstanceEnabled` 完善（grok 固定关闭、config.enabled 双向写回、
  默认关闭集合）与 `planProviderInstanceUpdate`（关闭 text generation provider 时重置模型
  选择、字段丢弃检测）统一到共享层。
- [x] 状态/版本纯逻辑：`providerStatusTone` 全量、`providerVersionState`、
  `hasProviderCompatibilityWarning`、`isProviderUpdateActive`、`providerAccountStatus`
  （含 discovering/checking/多环境文案）、`installedProviderVersion`。
- [x] 模型列表补齐：`fold_provider_models`（>25 折到 20 + favorite/custom/kept）、`held` 参数、
  `describe_model_capabilities`（Fast mode / No reasoning）、`providerModelLists` 的乐观
  `writes` 重放与 alias favorite 归一化、`hideModelsPatch`/`orderModelsPatch`/
  `favoriteModelPatch`、`supports_custom_models` driver 判定、`custom_model_slug_problem`
  与上游对齐、自定义模型选项编辑（`CustomModelEditor` 数据校验/合并）。
- [x] 环境变量纯逻辑：`reconcileEnvironmentDraft`（保留未确认行）、`publishEnvironmentRows`
  校验（空行跳过、非法名阻塞整表、同名提示）、`valueRedacted` 语义、`SecretReference`
  编解码、`withGenericProviderEnvironment`/`providerEnvironmentWithoutNames`；
  managed lock 判定（`config.binaryPath`/`config.launchArgs`/`environment.<NAME>`/整体
  environment）。
- [x] `providerSignInRouting`（本地/远端 callbackMode）、`readCodexSetupMode`、
  `resolveTextGenerationProvider`/`chooseSeparateModel`、`backgroundActivity` 覆盖合并
  （已有 `advanced.rs` 内逻辑抽到共享层并可测）。
- [x] driver 元数据下沉：`ProviderClientDefinition`（driver/label/badge/icon/默认实例/
  `settingsSchema`/是否支持自定义模型/usage 是否可读）从 UI 硬编码（`provider_glyph`、
  `PROVIDER_OPTIONS`）收敛到共享/契约层单一数据源。
- [x] 测试：每条纯逻辑至少一组单测（真实 snapshot 数据；覆盖边界：未上报 favorite、
  隐藏全部、跨组移动、折叠保持行、旧字段兼容、secret ref、项目 override 合并等）。

## 2. 页面/组件对齐（依赖 §1）

### 2.1 页面外壳与详情 header

- [ ] 访问状态与只读：接入 `classifyProviderEnvironmentAccess` 的
  loading/config|permissions、unavailable、error、read-only；只读 info Alert 与禁用全部
  写操作（若多环境尚未落地，先按当前单连接映射 connected/error 并留只读分支；完整依赖
  `environments` 页 §1.2 多连接）。
- [ ] 列表/详情：`ProviderLastChecked`（`Checked … ago`/`Checking…`）、
  `UncheckedProvidersNote`、`ProviderUpdatesAction` 容器（更新检查/批量更新入口）；
  刷新按钮按 `AuthOrchestrationReadScope` 禁用与 ref 防重入；Add provider 按
  `canAddProvider`（readOnly/managed allowedDrivers）显示。
- [ ] 详情 header 对齐：driver badge、progress/headline、可点击揭示邮箱、版本标签；
  状态区 project override/off-for-environment/URL 认证/缺失程序（含安装命令复制 + Edit
  command 聚焦）/advisory（warning/info、checkFailed Info 图标、updateCommand 复制）/
  更新按钮（`server.updateProvider` + 更新中禁用/状态）/restartNotice。
- [ ] More 菜单与移除：program actions（重装/移除下载 runtime 确认）、
  `Remove provider`/`Reset to defaults` 确认与 `providerInstanceMutation`（默认实例无显式
  配置时不显示；受 managed 锁限制）；删除后选中项回退策略与 toast；失败内联错误。
- [ ] `ProviderInstanceRow`：选中态滚动定位、版本警告图标（`versionState.problem`/
  `hasCompatibilityWarning`）、状态点 + progress + account plan 子行、disabled muted。
- [ ] 项目级开关（等 `projectProviderInstanceOverrides` capability）：`ProviderEnableControl`
  与 `ProjectOverrideInheritance`（eff/mixed、`Turning it on or off applies to this project`
  提示、写 `buildProviderInstanceOverridePatch`）。
- [ ] 测试/ proof：覆盖只读提示、advisory/缺失程序、移除确认、项目 override（可用 demo
  数据）；`--providers-demo`/`--providers-codex` 增加断言。

### 2.2 Account / Setup / Codex

- [ ] `ProviderSetupSection`：安装行（`provider.install.subscribe` 进度百分比/Cancel/
  Install/Retry/成功 toast）、`justInstalled` 自动展示认证区、vendor installer/自定义命令
  提示、`canInstall` 缺失文案、未知/只读占位。
- [ ] `ProviderAuthenticationSection` 全交互：methods 菜单（多 method/`apiKey` 特殊情况）、
  account 行描述与邮箱揭示、active 状态的浏览器打开/复制（consent 先 accept，非 web URL
  拒绝、Clipboard 失败提示）、callback 粘贴（url/code、claudeAgent 专用文案）、deviceCode
  展示、terminal 终端输入队列（4096 切片 + 失败提示）、credentials 表单、plaintextStorage
  确认、`provider.auth.complete/respond` 提交、Retry、登出确认与 toast、docs 链接、
  `signInKey` 选择/重设、`signInKey` 专用行。
- [ ] `Show in Usage` 开关（`usageAccess` allowed/denied + 描述）；`UsageProviderSettings`
  与 `usageLimitSources` 写入/刷新（受 capability/readOnly）。
- [ ] `CodexCliSwitch`：托管/CLI 切换警告 notice、确认弹窗、`setupMode` 写回与旧 server
  `updateServer` 分支；`switchBack` 行。
- [ ] `CodexSetupSection`（ChatGPT 托管）：saved accounts、浏览器授权/粘贴、install 状态与
  managed Codex runtime、import/reconnect profile、removeMethod、handoff（桌面/远端）、
  `ProviderSignInRouting` 的 callbackMode/returnUrl。
- [ ] `ProviderSettingsForm`：driver `settingsSchema` 驱动 signIn/launch 字段（text/password/
  switch/select/textarea）、secret 与 `SecretSourceInput`、校验错误、managed lock 禁用及
  原因、SaveMark；ACP local 命令参数行。
- [ ] `TextGeneratorsSettings`（受 managed allowedDrivers 隐藏）与
  `AcpSessionManagementSection`（ACP registry provider、项目列表、会话导入/删除）。
- [ ] `SecretProviderDialog`/`SecretSourceInput`/`server.checkSecretSource` 接入环境变量与
  配置 secret 字段。
- [ ] 测试/ proof：auth 各 interaction 的纯逻辑单测；proof 至少覆盖安装/认证按钮状态、只读/
  managed 禁用、Codex 分支（可用 demo 数据/事件脚本模拟）。

### 2.3 Launch settings / Environment variables

- [ ] 自动保存语义：字段级 blur/Enter 提交与 `SaveMark`（saving/saved/failed+Retry、外部
  写入覆盖草稿回 idle），移除整表 `Save changes` 手动按钮（保留失败内联错误）；新增行
  自动追踪 `reconcileEnvironmentDraft`，被管理/锁定变量只读显示原因。
- [ ] `valueRedacted` 行：改值/改名需重输或改 SecretReference；空行/非法名/同名提示与阻塞
  行为对齐上游；移除行/清空字段语义（`clearWhenEmpty`）。
- [ ] `SecretSourceInput` 支持外部 source 与 direct input；`ProviderSignInKeyRow` 替代特化
  key 行；`providerEnvironmentWithoutNames` 防重复变量。
- [ ] 同步 `AppState` 的草稿状态到新模型（切换选中时保留未确认草稿/覆盖策略与上游一致），
  确保 `environment_variables::sync_drafts` 不再只在切换时重建导致丢失编辑。
- [ ] 测试/ proof：环境变量增删改/redacted/sensitive/非法名/secret ref 单测；proof 覆盖
  Launch settings 的保存状态与错误提示。

### 2.4 Appearance

- [ ] 对齐 SaveMark、校验错误保留草稿、只读 inert + 降透明、Enter/blur 提交与自动聚焦
  `Edit command` 的输入框联动。
- [ ] 颜色面板补 hex 输入、drag 只 preview 释放 commit、Enter/blur 提交、简写 hex 归一化；
  复用同一 `ProviderAccentColorPicker` 到 AddProvider/Appearance（避免第二套颜色实现）。
- [ ] 测试/ proof：颜色归一化/回写单测；proof 断言 disabled/只读与保存标记。

### 2.5 Models

- [ ] 列表：折叠（>25 折到 20 + `Show all N models`/`Show all N matches`/`Show less`）、
  `kept` 行保持（移动/取消收藏后不跳出视口）、能力标签（Fast mode / No reasoning，按
  `describeModelCapabilities`）、counts 文案、自定义模型 `custom` 标记与 slug 显示规则。
- [ ] 行交互：自定义模型 More 菜单（`Edit name and options` 打开 `CustomModelEditor`、
  删除确认 + 清理 favorite/order/hidden）、隐藏 Switch tooltip/无权限禁用、收藏星标
  hover/focus 规则、上下移动按同组边界禁用、拖拽（若上游支持）。
- [ ] 批量隐藏：`Hide all`/`Show all`（筛选时为 `Hide N match(es)`）、成功 toast + 10s Undo、
  失败不弹成功；`outlined` 选中态/`shownModelsLabel`（若 picker 复用）。
- [ ] 自定义模型：`CustomModelEditor` 编辑 name/capabilities（optionDescriptors）、
  `supportsCustomModels` driver 判定、IME 229 组合处理、保存失败保留输入、保存后清 filter 并
  滚到新行。
- [ ] 乐观写入队列：`ModelPreferenceWrite`/`outstandingModelWrites`/`settleModelWrite`，
  快速连点/失败回滚/其他端写入合并；`canWritePreferences` 缺失权限文案与禁用。
- [ ] 测试/ proof：折叠/held/能力标签/乐观队列/编辑器校验单测；proof 扩展模型折叠、隐藏
  Undo、自定义模型编辑/删除确认。

### 2.6 AddProviderInstanceDialog

- [ ] 两页 Wizard（Provider → Details，步骤条可回退、summary）；`ProviderOptionGrid` 两列
  radio + featured 排序 + Added 标记 + managed driver 过滤 + 默认选中第一个未添加项。
- [ ] ACP registry 三入口：搜索结果/prepare、`agentId` 手填、本地命令 `command`（含
  `ProviderSettingsForm` 必填校验/聚焦 `[data-required]`、`ProviderEnvironmentSection`）。
- [ ] Details：名称/实例 ID 校验与自动推导、accent color（复用 picker）、Codex ChatGPT 账号
  选择（`CodexAccountChoice` + 警告 + `AddManagedCodexAccountDialog`）、
  `MultipleAccountsNote`、`Advanced` 折叠（实例 ID/config schema 字段/环境变量，校验失败
  自动展开）。
- [ ] 提交语义：`newProviderInstance`/`providerInstanceMutation create`、`Adding…`、
  内联错误/关闭后 toast、成功 toast + `onCreated(id, driver)` 回跳选中、失败不关闭；
  `signInAfterAdding` 流程（向导内 `ProviderWizardAuthenticationStep` 或关闭后详情登录）；
  `canManageProviders` 无权限 info Alert + 禁用提交。
- [ ] 测试/ proof：ID/名称校验、managed 过滤、ACP 参数校验、Codex 分支单测；proof 覆盖
  向导两页、Advanced 展开、创建后自动选中/登录步骤。

### 2.7 Providers Advanced

- [ ] `Automatically update provider CLIs`：只读/`canManageProviders` 禁用、managed lock、
  `enabled` 与失败回滚。
- [ ] `Provider health check interval`：`IntervalSecondsField` 精确对齐（min=0、步进常量、
  减/加/输入 label、单位、`PolicyTooltip`、Reset 仅偏离预设时显示、managed 禁用），
  写入 `backgroundActivityOverrideSettings`；`CompactIdleThreadsRow`。
- [ ] 测试/proof：间隔输入边界、Reset 出现/隐藏、只读/managed 禁用。

## 3. 测试 / proof / 文档门槛

- [ ] 每个契约/纯逻辑/行为改动补对应单测（见 §1.3/§2 各条），优先真实 snapshot 数据复现。
- [ ] `just check` 通过（fmt、clippy `-D warnings`、全 workspace 单测）。
- [ ] `just prove` 全量通过；扩展 `providers_demo`/`providers_codex` 覆盖：
  - 列表行/选中/详情/Launch settings/Models/Advanced 现有断言保留并补 disabled/只读/managed；
  - 认证状态（start/cancel/logout、回调粘贴/terminal/credentials 至少 demo 状态）；
  - 安装状态（进度/取消/成功 toast）；
  - 模型折叠/能力标签/自定义模型编辑/删除确认/Undo；
  - AddProvider wizard 两页/Advanced/Codex 账号/失败错误；
  - 详情 advisory/缺失程序/移除确认/项目 override。
- [ ] `scripts/check_tree.py` 同步新 key 与文案断言；`scripts/proof/*.json` 同步交互脚本；
  `justfile` 的 `proof_cases` 如需新增 provider 场景同步更新。
- [ ] `docs/07-official-client-development.md` 追加 Providers 对齐决策日志（不删历史）；
  本目录 4 份文档随实现同步更新；`docs/README.md` 索引补本目录链接。
- [ ] 本地提交（conventional commit），不 push；只提交 provider 相关文件，避免混入用户
  未提交的 appearance/general 变更。

## 4. 建议实施顺序

1. **契约 + 共享纯逻辑**：1.1 → 1.3（先让数据模型与纯逻辑有单测，UI 只做薄渲染）。
2. **运行时命令/流**：1.2（auth respond/complete/removeMethod、install、updateProvider、
   chatgpt/ACP 按需；先做 Account/Setup 所需的最小闭环）。
3. **继续部分组件对齐**：2.1（只读/占位/header/advisory/More 菜单）→ 2.3（自动保存 +
   secret ref）→ 2.5（Models 折叠/编辑器/乐观队列）→ 2.6（AddProvider wizard）。
4. **完整认证/安装/Codex**：2.2（交互全链路）→ 2.6 Codex/ACP 分支。
5. **附属能力**：2.7（Advanced 细节）、Usage/Text generators/ACP 会话/Secret source。
6. **验证与文档**：每阶段补单测 + proof 断言，最后统一 `just check`/`just prove` 与文档/日志。

## 5. 验证注意

- `just prove` 需 `just dev-server`（端口 13773）常开；proof 的 `--at 30.0` 等待连接；
  失败时先看 `tmp/proof/tree.json` 与 diff `scripts/proof` 结构。
- 单测不依赖 server；涉及网络/流用 mock event 或 `#[ignore]` e2e（`just e2e` 需 dev-server）。
- secret 相关断言不得输出真实 token/凭据；使用仓库 `tmp/` 临时文件，禁止系统 `/tmp/`。
- 不放宽 `check_tree.py` / proof JSON 的既有断言；实现偏差通过改代码或明确记录原因解决。
- 涉及用户当前未提交的 `settings/appearance/`、`settings/general/` 改动时不要暂存/覆盖。

## 6. 待与用户确认的设计点

- **多环境 scope**：完整只读/环境不可用/URL `environmentId/instanceId` 深链依赖 environments
  页的多连接与路由能力（见 `docs/t3code/settings/environments/todo.md` §1.2/§6）。是否先在
  当前单连接模型上落只读占位与选中态持久化，多环境等 environments 运行时就绪后接入？
- **平台桥**：登录链接外部打开/复制与确认弹窗在 Rune 桌面端用 `desktopBridge`/
  `shell.openExternal`/`dialogs.confirm` 的真实接口，还是先复用现有剪贴板/自定义弹层？
- **范围内能力**：ACP registry 搜索/会话管理、Codex ChatGPT 托管登录与 handoff、
  Usage/Text generators/Secret source 体量较大，是否本轮全部实现，还是先做内置
  provider（codex/claudeAgent/API key 型）主链路、将其列为后续 phase？
- **managed policy**：桌面端是否需要支持企业管理策略（`allowedDrivers`/锁定字段），还是先
  保留纯 UI 禁用接口、等策略来源能力确定后接入？
