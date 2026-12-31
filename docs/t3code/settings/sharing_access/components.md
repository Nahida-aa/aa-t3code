# Sharing & access 页面组件细节

对照基准：本机 t3code 源码（`apps/web/src/routes/_chat.settings.access.tsx`、
`apps/web/src/components/settings/ConnectionsSettings.tsx`、`AccessClientsSettings.tsx`、
`AccessSettingsSection.tsx`、`AccessRevokeDialog.tsx`、`AuthorizedClientsSettings.tsx`、
`settingsLayout.tsx`、`settingsSearch.ts`，以及
`packages/client-runtime/src/accessSettings.ts`、`accessMatrix.ts`、`environmentMatrix.ts`、
`environmentAccess.ts`）。以下全部为源码事实，不靠截图推算。

## 0. 页面入口与视图分支

- 路由 `/settings/access` → `ConnectionsSettings view="access"` → `<AccessSettings />`
  （`ConnectionsSettings.tsx:180-186`、`:198-292`）。
- `AccessSettings` 按**环境数量**切换两套布局：
  - `several = candidates.length > 1` 且 `machine === null`（未选中某个环境）：
    `<AccessClientsSettings environmentId={null} />` + `<AccessSettingsSection />`。
    即**两个区块**：`Clients` 与 `Settings`。
  - 否则（只有一个环境，或 URL 带了 `?machine=<id>`）：
    `<ConnectionsSettingsContent view="access" accessEnvironmentId={...} renderClients={...} />`；
    该分支内依次渲染单环境的 `Clients` 子表、`ConnectDeviceApprovalSettings`、
    `SharedThreadsSettings`，以及以环境 label 为标题的 `SettingsSection`（`connections-environment`），
    里面是「本机 / 主环境」的设置（MCP URL、网络访问、WSL、重启等）。
- **「第二个区块」有两个答案，取决于走哪条分支**（这是最容易看错的地方）：
  - **单环境 / 选中环境**（`candidates.length <= 1` 或 URL 带 `?machine=`）：走
    `ConnectionsSettingsContent view="access"`。其最后一个区块是
    [ConnectionsSettings.tsx:1185](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/ConnectionsSettings.tsx:1185)
    的 `SettingsSection`，**带图标** `EnvironmentMachineIcon`（16pt），
    标题是 `accessEnvironment?.label ?? (desktopBridge ? "This machine" : "Primary environment")`
    （`settingsSearch.ts:1771` 中 `connections-environment` 的标题也是 `This machine`），
    不是 `Settings`；右侧 `headerAction` 是 `More actions for this machine` 的
    `EllipsisIcon` 菜单（Pin/Unpin、`EnvironmentIconMenu`、Rename…）。
    该分支的区块顺序：`Clients`（单环境子表，带 `createLink` 与 `Use in another app (MCP)`）
    → `ConnectDeviceApprovalSettings`（有等待批准的请求时）
    → `SharedThreadsSettings`（已连接时）→ 上述带机器图标的环境区块。
  - **多环境且未选中**（`several && machine === null`）：只渲染 `Clients` + `Settings`
    两个区块，其中 `Settings` 即 `AccessSettingsSection.tsx:125`
    `title={gt\`Settings\`}`，**无图标**，副标题
    `A change applies to every environment that is connected and allows it.`（`:126`）。
- 在 `Settings` 区块里，每一行的**开关标题**来自 `settingsSearch.ts:1713-1766`，
  不是 `ACCESS_SETTINGS` 的短标签：

  | `ACCESS_SETTINGS` 短标签 | 实际显示标题（`settingsSearch.ts`） | 搜索 id |
  | --- | --- | --- |
  | `Require approval` | `Require approval for new devices` | `connect-device-approval` |
  | `Managed tunnel` | `T3 Connect` | `t3-connect` |
  | `Preview tunnel` | `Preview tunnel` | `preview-tunnel` |
  | `Agent activity` | `Publish agent activity` | `publish-agent-activity` |
  | `Hold webhooks` | `Hold webhooks while offline` | `hold-webhooks-while-offline` |

  顺序固定为 `ACCESS_SETTINGS`（`accessSettings.ts:50-81`）：approval → tunnel → preview → activity → webhooks。

- 我们当前 `crates/t3_ui/src/settings/sharing_access/mod.rs` 把第二个区块写死为
  `Settings`（无图标、无环境标签/机器图标/更多菜单），行标题写成
  `Require device approval` / `Preview tunnel` / `Publish agent activity`，
  且是只读文本 `"Off"`、缺少 `Managed tunnel (T3 Connect)` 与
  `Hold webhooks while offline`；另外 `Clients` 区块的构造直接写在 `mod.rs` 里，
  应迁到 `sharing_access/clients.rs`（目前是空文件）。

## 1. 区块一：`Clients`（`AccessClientsSettings.tsx`）

section id `all-clients`，标题 `Clients`，说明
`Every device and browser that can connect, and when each environment last saw it.`
（`:179-182`）。

### 1.1 headerAction（标题右侧按钮，从左到右）
1. `Use in another app (MCP)`（`PlugIcon`）：仅单环境视图（`single !== null`）显示，outline xs。
2. `Sign out all other clients`（`destructive-outline` xs）：仅 `otherClientsTargets(...)` 非空时显示；
   点击打开 `AccessRevokeDialog`，含可选「Require approval for new devices」复选框。
3. `Create link`（`PlusIcon` + `Menu`）：
   - 多环境视图：下拉菜单列出 `linkable = environments.filter(e => e.online && e.canCreateLink)`，
     每项为 `EnvironmentMachineIcon` + 环境 label，点击 `onCreateLink(environmentId)`。
   - 单环境视图：直接用传入的 `props.createLink`。

### 1.2 顶部错误行
`unread = environments.filter(e => e.failure !== null)`：每个读取访问列表失败的环境一行
`SettingsRow`，title=环境 label，description=`Couldn't check who has access`，status 为红色
`errorDisplayMessage(failure.error) ?? "The environment request failed."`，control 为
`Try again`（重试中显示 `Checking…`），点击 `refreshAccess(environmentId)`（`:244-260`）。

### 1.3 `ClientsTable`（`:290-383`）
- 列：第一列 `Client`（`StickyCell`，`sticky left-0 z-10`，横向滚动时固定，宽度
  `w-40 sm:w-72`），其余每列一个环境（`accessColumns` = `online && read !== "denied"`），
  表头为 `EnvironmentMachineIcon` + 环境 label（带 tooltip）。
- 最小宽度：`calc(10rem + environments * 8rem)`，`sm` 为 `calc(18rem + environments * 8rem)`。
- 分组（每组只在非空时出现，组间有 `bg-muted/20` 分隔行与组标题）：
  1. `Devices`：`kind !== "sessions" && kind !== "link"`（即 `self` / `device` / `request`）
  2. `Other clients`：`kind === "sessions"`
  3. `Pairing links`：`kind === "link"`
- 行可点击，打开 `ClientDetails`；`request` 行若有等待环境则跳到该环境页面（`onOpenRequest`）。
- `ClientName`（`:397-433`）：
  - 图标：link 行用 `LinkIcon`，否则 `row.machine === null` 时用
    `CLIENT_ICONS[deviceType]`（`desktop: MonitorIcon`、`mobile: SmartphoneIcon`、
    `tablet: TabletIcon`、`bot: BotIcon`、`unknown: GlobeIcon`），
    否则用 `EnvironmentMachineIcon`。
  - 第一行：`row.name`（14pt/500）；第二行：`row.detail`，`detailTone === "warning"` 时
    用 `text-warning-foreground`，否则 `text-muted-foreground`。
- `AccessState`（`:435-474`）：由 `matrixState(row, environment)` 决定：
  - `none`：`–`（muted/60，sr-only 为 `Not added`）
  - `time` 且 `now`：`bg-success` 绿点 + `label`
  - `waiting`：`text-warning-foreground` + `Wants access`
  - 其它：muted + `label`（`Offline` / `Needs sign-in` / `Checking…` / `Couldn't check` / …）
  - **例外**：link 行且 `state.kind === "time"` 时用 `LinkTimeLeft`，按秒自行倒计时
    （`openLinkLeft(expiresAt - nowMs)`），不重绘整表。
- `rows.length === 0` 时显示 `emptyAccessNote(environments)` 的 muted 12pt 文本。

### 1.4 表下方说明与对话框
- 多行 muted 12pt 注释：`offlineAccessNote` / `hiddenAccessNote` / `pairingLinksDeniedNote`，
  去重后逐行显示（`:263-271`）。
- `AccessRevokeDialog`：撤销确认，失败时保持打开以重试；支持可选
  `Require approval for new devices` 勾选框（`AccessRevokeDialog.tsx:232-309`）。
- `ClientDetails`（`:565-706`）：对话框标题 `row.name`；说明为
  `Separate sessions with the same name`（sessions 且多 place）或
  `What each environment says about this client`。
  每个 `PlaceRow`（`:708-743`）：`EnvironmentMachineIcon` + 环境 label +
  `accessPlaceDetails(place, row.kind, formatDate, m)` + ` · ` +
  `AccessScopeSummary(scopes)`，右侧为 `accessPlaceLabel` 状态与 `Revoke` 按钮
  （仅 `canWrite && read === "ready" && sessions.length > 0` 或设备撤销目标时可点）。
  多个环境需要撤销时底部额外按钮 `Revoke on {N} environments`。
  撤销后行消失但标题保留（`name` state 不随 `row` 清空）。
- `LinkDetails`（`:503-563`）：标题 `Pairing link`，副标题环境 label，内容为单个
  `PairingLinkListRow`。

## 2. `PairingLinkListRow`（`AuthorizedClientsSettings.tsx:152-...`）

配对链接创建/展示的核心行：
- 过期（`expiresAtMs <= nowMs`）直接返回 `null`。
- 左侧：黄色 `ConnectionStatusDot`（tooltip `Link created at {createdAt}`）+ `pairingLink.label ?? "Pairing link"`；
  第二行 `{formatExpiresInLabel} · <AccessScopeSummary scopes>`；
  若 `mayBeUsed` 额外显示 `It may have been used already. This connection can't tell.`；
  无 credential 时显示 `Create a new link to share from this client.`；
  有 credential 但无可分享 URL 时按 `canEnableNetworkAccess` 显示网络访问提示或「复制 token」提示。
- 右侧按钮：
  - `Share`（`QrCodeIcon`，可复制且 `shareablePairingUrl` 非空时）：展开/收起 QR 面板。
  - `Show link` / `Show code`（剪贴板不可用时的 `DialogTrigger`）或 `Copy code`；
    复制失败则打开 reveal dialog 显示完整值。
  - `Revoke`（`destructive-outline`，`canRevoke` 门控，撤销中 `Revoking…`）。
- QR 面板：按 `pairingShareOptions` 选择 endpoint，渲染 `QRCodeSvg`（132pt，level M，margin 2）。
- 新创建的链接（`sharing.newestLinkId`）由 `AccessClientsSettings` 自动打开对应详情对话框
  （`:154-160`），`credentials` map 保存服务端不再返回的 token。

## 3. 区块二：`Settings`（`AccessSettingsSection.tsx`）

section id `access-settings`，**仅 `environments.length > 0` 时渲染**（`:122`）。
标题 `Settings`，说明 `A change applies to every environment that is connected and allows it.`。

### 3.1 五个开关（`AccessSettingsSection.tsx:128-152`）
每项由 `ACCESS_SETTINGS` 顺序 + `setting(SEARCH_IDS[id]).title` 得到标题，
`descriptions[id]` 得到说明：

| id | 标题 | 说明 |
| --- | --- | --- |
| `approval` | Require approval for new devices | Devices that sign in to your T3 Connect account wait until someone already connected approves them. |
| `tunnel` | T3 Connect | Makes environments available to your other devices through T3 Connect. |
| `preview` | Preview tunnel | Lets other devices open an environment's local servers. Off: browser tabs stream from it instead. |
| `activity` | Publish agent activity | Sends activity to mobile notifications and Live Activities. Works without T3 Connect. |
| `webhooks` | Hold webhooks while offline | Keeps webhook requests for up to 24 hours while an environment is offline, then delivers them. |

显示规则：
- `accessSettingPresence(id, settings)` 为 `hidden` → 不渲染；`checking` → 描述显示 `Checking…`。
- 未登录 T3 Connect（`signedIn === false`）时：`approval` 与 `preview` 仍显示开关；
  `tunnel` 显示 `SignInButton`（`Sign in`）；`activity` / `webhooks` 不渲染。
- 每个开关是 `scopedSwitch` 的多环境聚合：`state.value` / `state.mixed` /
  `state.disabled` / `state.note` / `state.details`；保存中超过 500ms 显示 `Spinner`；
  保存失败弹 stacked error toast，带 `Try again` 只对失败环境重试。
- 关闭 `tunnel` 前若 `tunnelOffQuestion` 非空，弹确认对话框
  `Turn off the managed tunnel?`（会断开本设备连接 / 无法在此重新开启）。

### 3.2 额外行
- `tunnelProblems(settings, m)`：每个异常隧道一行 `Tunnel not working`，description=环境 label，
  status 为红色消息 + `More info` 链接。
- `linkFailure !== null`：每个环境一行 `Couldn't check T3 Connect`，红色
  `errorDisplayMessage(linkFailure.error) ?? "The environment request failed."` +
  `Try again` 按钮。
- 最后一行 `Your permissions`：description 为 `permissionsSummary(environments)`（或 `Checking…`），
  control `Show` 按钮打开 `Your permissions` 对话框，表格为
  `permissionRows(environments, m)` × 各环境的 `matrixStateLabel(matrixState(...))`
  （权限矩阵，见 `accessMatrix.ts:946-1038`）。

## 3.5 单环境的机器图标区块（`ConnectionsSettings.tsx:1185-1285`）

- 标题：`accessEnvironment?.label ?? (desktopBridge ? "This machine" : "Primary environment")`，
  左侧 16pt `EnvironmentMachineIcon`，右侧 `headerAction` 为 `More actions for this machine`
  按钮（`variant="ghost-muted" size="icon-xs"` + `EllipsisIcon size-3.5`，即 22×22pt、14pt 图标）。
- `More actions for this machine` 菜单有 **3 项**（`:1205-1240`）：
  1. `Pin` / `Unpin`（仅 `accessEnvironment` 存在时），带 `PinIcon` / `PinOffIcon`；
     `accessEnvironment.pinned` 来自 `entry.pinned === true`（`presentation.ts:290`），
     `pinnedEnvironmentIds` 默认 `[]`（`storageDocument.ts:59`），因此新连接默认显示 `Pin`；
  2. `<EnvironmentIconMenu environmentId={accessEnvironmentId} serverConfig={accessServerConfig} />`
     （`EnvironmentIconPicker.tsx:27-88`）：`MenuSub`，trigger 为 `EnvironmentMachineIcon` + `Icon`，
     子菜单是 `MenuRadioGroup`，选中项用 `data-checked:bg-foreground/[0.08]` 背景色标记
     （`ui/menu.tsx:264-285`，不渲染 radio 圆点）；覆盖 `ENVIRONMENT_MACHINE_KINDS` 顺序
     `server, cloud, linux, desktop, laptop, mac-mini, mac-studio`，
     标签 `Server / Cloud VM / Linux/WSL / Desktop / Laptop / Mini PC / Workstation`；
     `detected` 项（`environment.platform.machine`）在同行右侧显示 `detected` 小字
     （`shrink-0 text-xs text-muted-foreground`，不换行），
     无自动检测时 `desktop` 显示 `default`；选择写
     `updateSettings({ environmentIcon: next === detected ? null : next })`；
  3. `Rename…`，带 `PencilIcon`。
- `Version` 行（`:1243-1285`）描述为
  `[primaryServerConfig.environment.serverVersion, primaryEnvironment?.displayUrl ?? null]
    .filter(Boolean).join(" · ") || "Loading…"`，
  其中 `displayUrl` 来自 `connectionCatalogDisplayUrl(entry)` 的
  `PrimaryConnectionTarget.httpBaseUrl`（`packages/client-runtime/src/connection/presentation.ts:236`），
  **不是** `config.hostname`。

## 4. 与当前实现的差异（待办依据）

当前 `crates/t3_ui/src/settings/sharing_access/` 已按分支拆分为
`mod.rs` / `clients.rs` / `connections.rs` / `settings.rs`，机器图标区块与
`More actions for this machine`（3 项含 `Icon` 子菜单）、`Version` 行的
`serverVersion · displayUrl` 已对齐；剩余差异：
- `Clients` 区块的 headerAction 与矩阵表格、分组、详情/撤销对话框、pairing link 尚未对齐；
- 多环境 `Settings` 区块的 3 个 cloud-link 开关待协议支持，真实开关/权限矩阵尚未对齐。

详细对齐清单见 [todo.md](todo.md)。
