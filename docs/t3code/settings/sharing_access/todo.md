# Sharing & access 页面对齐清单

对照基准：本机 t3code 源码，组件细节见 [components.md](components.md)。
当前实现：`crates/t3_ui/src/settings/sharing_access/{mod,clients,connections,settings}.rs`。

## 结构/命名核对

- [x] **第二个区块名字（按分支区分）**：
  - 单环境 / 选中某环境时带图标的那个区块标题是
    `accessEnvironment?.label ?? (desktopBridge ? "This machine" : "Primary environment")`
    （`ConnectionsSettings.tsx:1185-1199`，`EnvironmentMachineIcon` +
    `More actions for this machine` 菜单），不是 `Settings`。
  - 多环境且未选中时才是 `AccessSettingsSection.tsx:125` 的无图标 `Settings` 区块
    （id `access-settings`，说明 `A change applies to every environment that is connected and allows it.`）。
    其中行标题来自 `settingsSearch.ts:1713-1766`，与 `ACCESS_SETTINGS` 短标签不同；
    我们当前写的 `Require device approval` 也不对，上游是 `Require approval for new devices`。
- [x] **单环境 / 多环境分支**：上游 `AccessSettings` 在 `candidates.length > 1 && machine === null`
      时只渲染 `Clients` + `Settings` 两个区块；单环境或选中某环境时走
      `ConnectionsSettingsContent view="access"`，包含单环境 Clients 子表、
      `ConnectDeviceApprovalSettings`、`SharedThreadsSettings` 与以环境 label 命名的区块。
      现已按 `env_catalog.targets.len() > 1` 分支组装。
- [x] **`clients.rs` 归位**：把 `Clients` 区块（及其表格/行/详情子组件）从 `mod.rs`
      移到 `crates/t3_ui/src/settings/sharing_access/clients.rs`，`mod.rs` 只做页面组装与
      单/多环境分支；`connections.rs` 承载单环境机器区块，`settings.rs` 承载多环境开关区块。

## Clients 区块

- [ ] **headerAction 按钮**：`Sign out all other clients`（`destructive-outline`，仅
      `otherClientsTargets` 非空）、`Create link`（多环境为 `Menu` 选环境，单环境为
      `props.createLink`）、`Use in another app (MCP)`（仅单环境）。
- [ ] **读取失败行**：`unread` 环境各一行 `Couldn't check who has access` + 红色错误 +
      `Try again`（`refreshAccess`）。
- [ ] **ClientsTable**：`Client` 固定首列 + 每环境一列（`accessColumns`）；
      最小宽度 `calc(10rem/18rem + N*8rem)`；表头 `EnvironmentMachineIcon` + label + tooltip。
- [ ] **三个分组**：`Devices` / `Other clients` / `Pairing links`，仅非空时显示，
      组标题 `bg-muted/20` 分隔行。
- [ ] **ClientName**：link 用 `LinkIcon`，`row.machine === null` 用 `deviceType` 图标
      （desktop/mobile/tablet/bot/unknown），否则 `EnvironmentMachineIcon`；
      第二行 `detail`，`warning` 色调。
- [ ] **AccessState**：`matrixState` 渲染 `–`（none）、绿点 + 时间（now）、
      `Wants access`（waiting）、`Offline` / `Needs sign-in` / `Checking…` 等；
      link 行 `time` 用 `LinkTimeLeft` 秒级倒计时。
- [ ] **空态与脚注**：`emptyAccessNote`、`offlineAccessNote`、`hiddenAccessNote`、
      `pairingLinksDeniedNote`。
- [ ] **ClientDetails 对话框**：标题/说明、每个 place 的 `PlaceRow`（机器图标、label、
      `accessPlaceDetails` + `AccessScopeSummary`、状态、`Revoke`）、
      多环境 `Revoke on {N} environments`，撤销后保留标题。
- [ ] **AccessRevokeDialog**：撤销确认 + `Require approval for new devices` 复选框 +
      失败重试。
- [ ] **LinkDetails / PairingLinkListRow**：`Pairing link` 对话框；过期行隐藏；
      黄色状态点 + `formatExpiresInLabel` + scopes；`Share` QR 面板、
      `Show link` / `Show code` / `Copy code`、`Revoke`；新建链接自动打开详情
      （`sharing.newestLinkId` / `credentials`）。

## 单环境机器图标区块（`connections.rs`）

- [x] **标题与图标**：环境 label（无则 `This machine`）+ `EnvironmentMachineIcon`（16pt）。
- [x] **`More actions for this machine` 按钮**：`ghost-muted` `size="icon-xs"` + 14pt `EllipsisIcon`。
- [x] **菜单 3 项**：`Pin`/`Unpin`（默认 `Pin`，`pinnedEnvironmentIds` 初始为空）、
      `Icon`（`EnvironmentIconMenu` 子菜单）、`Rename…`。
- [x] **`Icon` 子菜单**：`ENVIRONMENT_MACHINE_KINDS` 7 项单选/图标/标签/`detected` 或 `default`
      后缀；选择写 `updateSettings({ environmentIcon: next === detected ? null : next })`。
- [x] **`Version` 行**：`[serverVersion, displayUrl].filter(Boolean).join(" · ") || "Loading…"`，
      `displayUrl` 取 catalog 主目标 `httpBaseUrl`，不是 `hostname`。
- [ ] **权限/能力锁**：`environmentIconLock` / `environmentRenameLock` 的禁用提示文案。

## Settings 区块

- [x] **可见条件**：`environments.length === 0` 时整个区块不渲染（我们目前始终渲染）。
- [ ] **五个开关按序**：`Require approval for new devices`、`T3 Connect`、
      `Preview tunnel`、`Publish agent activity`、`Hold webhooks while offline`；
      `accessSettingPresence` 控制 hidden/checking；未登录时 `tunnel` 显示 `Sign in`，
      `activity`/`webhooks` 隐藏。
- [ ] **真实开关与写入**：`scopedSwitch` 多环境聚合（mixed/disabled/note/details）、
      500ms `Spinner`、保存失败 toast + 仅失败环境 `Try again`；关闭 `T3 Connect`
      前 `tunnelOffQuestion` 确认。
- [ ] **错误行**：`Tunnel not working`（+ `More info`）、
      `Couldn't check T3 Connect`（+ `Try again`）。
- [ ] **Your permissions**：`permissionsSummary` + `Show` 按钮 +
      权限矩阵对话框（`permissionRows` × 环境列）。

## 依赖的数据/协议（需先确认是否已有）

- [ ] `accessEnvironments` / `refreshAccess`（每个环境的 access 列表、failure、retrying）。
- [ ] `environmentCloudLinkState` / `cloudLinkCommands`（T3 Connect 状态、publishAgentActivity、
      holdWebhooksWhileOffline、端点与 QR URL）。
- [ ] `authEnvironment` 的 pairing link 创建/撤销、设备/session 撤销与权限 scope。
- [ ] `managedPolicy` 限制（`policyLock` / `isManagedSettingPath`）。
- [ ] `permissionsSummary` / `permissionRows` 权限矩阵。

## 参考

- 上游源码根：`/home/aa/repos/ade_ls/learn_ls/t3code`
- 组件逐一拆解：[components.md](components.md)
