# 仓库地图与事实源

## 分层

```
apps/desktop/        Rune 原生桌面客户端（aa-t3code-desktop；当前已落地）
apps/web/            web 客户端占位包（aa-t3code-web，wasm cdylib 结构；暂不开发功能）
  计划中的 apps/ios、apps/android、apps/cli 均为客户端，各自提供平台适配
crates/t3_client/   所有客户端共享的 Rust 客户端运行时（对应 t3code client-runtime）：auth、连接监管、状态机、投影、命令、onboarding、platform 文档
crates/t3_contracts/ serde 类型：ServerConfig / ShellStreamItem / ThreadStreamItem / projection / ClientSettings
crates/t3_protocol/ WS 帧、effect/rpc JSON 消息、分块与心跳
crates/t3_shared/   全客户端共享的非 GUI 核心（默认不依赖 Rune/文件系统）：UiPrefs、主题色板、侧边栏宽度、项目算法、时间格式化；可选 `fs` feature 提供宿主文件持久化（仅桌面/CLI 等启用）
crates/t3_ui/       Rune GUI 共享层：状态/视图（app、sidebar、chat、settings、chrome）与组件（theme、settings 原语、project_tile），可被桌面/web/iOS/Android 的 Rune 端共享
aa_ui_rune/         跨项目 Rune 原语（aa-stack/packages/ui/aa_ui_rune）：icons、window_buttons（图标按钮直接用 rune-kit）
scripts/            proof 交互脚本与 check_tree.py 结构断言
docs/               上游源码研究、官方开发流程、UI 对齐评审清单
```

约束：**非渲染逻辑一律在 `crates/t3_client`**；`crates/t3_ui::app::view` 只读 `AppState`，网络/状态机在后台线程通过 `Receiver<ClientEvent>` 回传，`poll` 更新状态与视图。`t3_ui` 不直接访问桌面路径/文件系统：偏好、目录、client settings 的加载/保存由各端薄 app 实现 `t3_ui::app::UiHost` 注入。

**多客户端边界**：共享 crate（`t3_contracts` / `t3_protocol` / `t3_client` / `t3_shared`）是**所有客户端**的共同基础，不得依赖 Rune、具体 UI 或无条件的桌面文件系统/原生 HTTP；平台能力由各客户端 app 适配。`t3_shared` 默认不启用文件系统，`atomic_write` 位于可选 `fs` feature 之后（仅桌面/CLI 等有文件系统的 app 显式开启，wasm 目标启用会触发 `compile_error!`）。当前 `t3_client` 仍直接依赖原生 `ureq` / `tungstenite`，且 `t3_client::onboarding` 内含 HTTP 调用——接入 web/WASM 前应参考 `opencode-kit` 用 `[target.'cfg(target_arch = "wasm32")'.dependencies]` 或 feature 拆分传输与纯协议/状态。Rune 支持桌面、web(WASM)、iOS、Android，因此 GUI 端可共享 `t3_ui` 与共享视图/状态库；但**每个目标端仍应有独立薄 app 包**（`apps/desktop`、占位 `apps/web`、未来 `apps/ios`、`apps/android`、`apps/cli`）：web 需要 wasm `cdylib` + wasm-bindgen，iOS 需要 `staticlib` + Xcode，Android 需要 `cdylib` + Gradle，CLI 不能依赖 Rune GPU 依赖图。`apps/desktop/src/app/state_paths.rs` 与 `DesktopHost` 的文件读写是桌面端平台适配，不假定被 web/mobile/CLI 复用；共享 UI/视图从各端 app 提升到库 crate（如 `opencode-desktop` 作为 lib 被 `apps/web` 在 wasm32 依赖）。命名区分只在真实目标边界使用，共享库内靠 `cfg`/feature 处理差异。

**client-runtime 对应关系**：`crates/t3_client` 就是 t3code `packages/client-runtime` 的 Rust 对应层（纯客户端逻辑、不依赖 Rune）：`auth` ↔ 认证/发现，`connection`/`supervisor` ↔ 连接监管，`state`/`shell`/`timeline` ↔ 领域状态与投影，`commands` ↔ operations；`apps/desktop` 只做渲染与平台交互，对应上游 `apps/web` / `apps/desktop`。
**UI 归属**：跨客户端纯逻辑/数据模型 → `crates/t3_shared`（默认不依赖 Rune/文件系统，含 CLI 在内的所有客户端共用；宿主文件持久化 `atomic_write` 由可选 `fs` feature 提供、仅桌面/CLI 等 app 开启）；跨项目通用 Rune 原语 → `aa_ui_rune`；Rune GUI 共享状态/视图/组件与 t3code 视觉语义 → `crates/t3_ui`（绑定 Rune/rune-kit，可被桌面/web/iOS/Android 的 Rune 端共享，CLI 不用）；各端平台入口、打包与存储适配 → `apps/*` 薄包。非渲染运行时逻辑放 `t3_client`/`t3_contracts`。

## apps/desktop 文件职责（薄入口 + 桌面平台适配）

| 文件 | 职责 | 注意 |
| --- | --- | --- |
| `main.rs` | 极薄入口：声明平台模块并组装 `AppSpec`（窗口尺寸、`Scenes`、`app::initial`/`poll`/`view`、titlebar） | 不在这里写状态或视图逻辑 |
| `host.rs` | `DesktopHost` 实现 `t3_ui::app::UiHost`，把偏好/目录/client settings 读写接到桌面文件存储 | 只做平台存储适配；共享视图不含文件系统耦合 |
| `app/mod.rs` | 桌面平台适配子模块声明（对齐上游 `apps/desktop/src/app/*`） | 只放桌面端平台适配，不放共享 UI/状态 |
| `app/state_paths.rs` | 当前 Rune 桌面端的状态目录解析（对应上游 `DesktopStatePaths.ts`）：`~/.t3/{dev,userdata}`、`T3CODE_HOME`（支持 `~`）、测试覆盖 `AA_T3CODE_STATE` | 桌面端私有平台适配；共享 crate 与其他客户端不依赖此模块；app 内其他模块不自行读 HOME/环境变量 |
| `background_activity.rs` | Background activity 预设/解析、profile option、shared policy、`BackgroundActivityOverridePatch` 与写回 helper（供 Providers Advanced / Maintenance Background activity 弹窗共享） |
| `prefs.rs` | 桌面端 `UiPrefs` 文件持久化（状态目录下 `ui.json`，读写走 `t3_shared::atomic_write`） | 桌面 `Cargo.toml` 显式启用 `t3_shared` 的 `fs` feature；偏好模型/校验在 `t3_shared::prefs`（`t3_ui::prefs` re-export）；有 UI 暂无消费者的字段必须写显式占位注释 |
| `environments.rs` | 桌面端 `ConnectionCatalogDocument` / `ClientSettings` 文件读写 | 路径来自 `crate::app::state_paths`；JSON 读写走 `t3_shared::atomic_write`；文档结构在 `t3_client::platform::storage_document`，`ClientSettings` 契约在 `t3_contracts::settings`，配对流在 `t3_client::onboarding` |

## crates/t3_ui 文件职责（Rune GUI 共享状态/视图/组件）

| 文件 | 职责 |
| --- | --- |
| `app.rs` | 共享 `AppState`、`UiHost` trait、连接启动/持久化回调、`poll`、shell 投影、线程过滤等派生、根视图 `view()` 装配；`SCENES`（`two-environments`）供 headless 展示多环境设置 |
| `sidebar/mod.rs` | 左侧栏搜索、Projects 菜单入口、线程列表、拖拽宽度 rail | 过滤逻辑调用 `app::thread_visible` |
| `sidebar/header/` | 侧边栏头部：`mod.rs`（`sidebar-topbar` 拖拽区、搜索行、项目范围 chip）+ `projects_menu.rs`（Projects 范围弹出菜单） | 菜单锚定 `sidebar-projects`；窗口左侧按钮与 SidebarTrigger 在 `chrome::sidebar_control_overlay` |
| `sidebar/content/` | 侧边栏主体：线程行、状态槽、`Working`/`Snoozed`/`Settled` 货架与滚动容器 | 对齐 `Sidebar.tsx:4406-4495` |
| `sidebar/footer/` | 侧边栏底部设置入口 | |
| `settings/maintenance/mod.rs` / `settings/maintenance/background_activity.rs` | Settings → Maintenance：Updates（Provider update checks / Continue threads after restarts）、Background（Background activity 预设/Configure 弹窗、Keep awake while agents work）、Diagnostics（连接/版本/平台/host 真实数据） | 开关均通过 `server.updateSettings` patch 写回；写回仍依赖 `AppState.server_settings` |
| `settings/providers/{mod,advanced}.rs` + `settings/providers/providers/{mod,add_provider,authentication,environment_variables,appearance,models}.rs` | Settings → Agents → Providers 双栏列表与详情；按 t3code 组件拆分：`AddProviderInstanceDialog`（`providers/add_provider.rs`）、`ProviderAuthenticationSection`（`providers/authentication.rs`）、`ProviderEnvironmentSection`（`providers/environment_variables.rs`）、`ProviderAppearanceSection`（`providers/appearance.rs`）、`ProviderModelsSection`（`providers/models.rs`）、Advanced（`advanced.rs`）；RPC 包括 `server.refreshProviders`、`providerInstanceMutation`、模型偏好 patch 与 `provider.auth.*` 订阅/操作 | 对齐 t3code `ProviderSettingsPanel` / `ProviderInstanceRow` 等组件；安装（`provider.install.*`）、Usage / Text generation、更多操作菜单尚未接入 |
| `chat/mod.rs` / `chat/timeline.rs` / `chat/timeline_minimap.rs` / `chat/composer.rs` / `chat/draft_hero.rs` / `chat/thread_details_card.rs` | 居中聊天 lane、按 `TimelineRowKind` 分类渲染的 timeline、空会话欢迎区、左侧轮次导航条（minimap）、消息输入与发送（`chat_view`）、线程详情内联卡/popover 与显示项菜单 | 只读状态 + 回调修改；行 key 用稳定 `turn-item-{id}`；minimap 只在 lane 两侧 gutter ≥48pt 时显示，不对应 sidebar resize rail；详情卡按聊天 canvas 专属 placement 定位；细节见 `docs/t3code/chat/` |
| `chrome/mod.rs` / `chrome/titlebar.rs` / `chrome/right_panel.rs` | 共享窗口按钮/图标按钮/项目图标；标题栏（线程详情切换）；右面板 | 共用 `chrome` 内的唯一入口 |
| `chrome/panel_resize.rs` | 面板分割线拖拽 rail 唯一构造（15px 命中区 + 3px 居中高亮条，`Cursor::ResizeEw`；由根视图 overlay 放置） | 中心必须等于 1px 分割线中心 `left + 0.5` |
| `settings/mod.rs` | 设置模态壳：导航、页面分发（含 Maintenance/Labs/About）、select/弹层装配、`build_dialog`、共享类型与常量；re-export `primitives` 视觉原语与 `load_balancing` 组件 | 通用行/按钮/开关走 `primitives`；不要按 key 字符串在回调里分发字段 |
| `settings/primitives.rs` | Settings 视觉原语：`settings_group` / `settings_section*` / `settings_row` / `setting_row` / `action_button` / `switch_el*` / `folded_settings_section` / `number_stepper` / `settings_page_container` / `custom_row` / `environment_row_shell` | 通过 `t3_ui::settings::*` 导出 |
| `settings/load_balancing.rs` | `LoadBalancingSettings` 区块组件 + `LoadPreference` 权重桶归一/摘要、`LoadBalancingHost`（`SelectState` 宿主 trait）；对齐上游 `LoadBalancingSettings.tsx`（环境数 < 2 隐藏） | |
| `settings/general/mod.rs` + `sidebar.rs` / `display.rs` / `notifications.rs` / `confirmations.rs` / `privacy_telemetry.rs` | General 页按上游 `GeneralSettingsPanel` 分段；`display.rs` 持有显示下拉菜单（`rune_kit::Select` + `SelectState`，overlay 挂到窗口根 layer），后三个为上游预留模块 | 不要手写触发器/PopupList 代替 `Select`；文档见 `docs/t3code/settings/general/` |
| `settings/appearance/mod.rs` + `color_scheme.rs` / `themes.rs` / `interface.rs` / `typography.rs` | Appearance 页按上游 `AppearanceSettingsPanel` 拆段：`color_scheme` + `themes` 组合 Colors & themes、`interface`、`typography` | 字体族行走 `font_family_row`；文档见 `docs/t3code/settings/appearance/` |
| `settings/chat/{mod,composer,follow_ups,subagents_and_side_chats,file_links,opening_threads,activity,screen_reader}.rs` | Settings → Chat：按上游 `SettingsSection` 拆为 8 个模块、11 项客户端设置（`mod.rs` 仅留 `chat_select` 共享构造与页面组合；6 个 `rune_kit::Select` 共用 `chat_select`，`Advanced` 折叠，`SettingResetButton`），本地持久化在 `t3_shared::prefs::ChatSettingsPrefs` | 属 `ClientSettingsSchema`，不写 `server.updateSettings`；device-only 不显示范围句；纯文案在 `t3_shared::chat_settings`；文档见 `docs/t3code/settings/chat/` |
| `settings/environments/mod.rs` | Environments 页面组合（`env-page`）：`This app` 区块 + `Environments` 区块；定义 `EnvironmentsView`（`map`/`list` 偏好解析） | |
| `settings/environments/this_app.rs` | `This app` 区块：本机环境开关、说明文案与确认弹窗（`local_env_description` / `local_env_confirm_copy` / `confirm_dialog`） | |
| `settings/environments/environments/mod.rs` | `Environments` 区块：环境列表/行、`EnvironmentKind`、Load balancing、Pull request sharing（`sections`）与模态挂载（`dialogs`） | |
| `settings/environments/environments/add_environment_dialog.rs` | `AddEnvironmentDialog`：`Add environment` 模态（Remote link 卡片、Host/Pairing code、错误与提交，复用 `t3_client::onboarding`） | |
| `settings/environments/environments/rename_environment_dialog.rs` | `RenameEnvironmentDialog`：重命名模态、连接/capability 阻塞提示与 64 字符校验（同步 `server.updateSettings` `environmentName`） | |
| `settings/environments/environments/map.rs` | `Environments` 的 `FleetCanvas` 地图视图、路线状态/线型、点阵背景、工具栏/搜索/缩放/图例与 `FleetDetails`（`map::view` / `map_legend_bar`） | |
| `settings/sharing_access.rs` | Sharing & access 页 | |
| `theme.rs` | Rune 主题渲染：`t3_shared::theme` 的 hex 色板转 `Color`、`Theme::tok()`、`Palette -> rune_kit::Kit` 适配 `kit()`、`preview_colors()`、字体槽 `FontSlot` / `ui_font` / `set_active_fonts`、`color()`；re-export 共享主题偏好类型/常量 |
| `project_tile.rs` | `project_tile_named`（颜色/算法来自 `t3_shared::project`，并 re-export 其函数与 `PROJECT_ICON_COLORS`） |
| `shared/environment_machine_icon.rs` | `EnvironmentKind` 与 `EnvironmentMachineIcon` 构建器（`new(kind).size().color().build(&kit)`）：对齐 t3code `EnvironmentMachineIcon`，侧边栏线程行 / Settings 区块标题 / `Icon` 菜单等所有机器图标的唯一入口 |

## crates/t3_shared 文件职责（跨客户端共享非 GUI 核心，默认不依赖 Rune/文件系统）

| 文件 | 职责 |
| --- | --- |
| `atomic_write.rs` | **可选 `fs` feature**（非默认）：原子字节写 `write_file_atomically`（临时文件 + fsync + rename、Unix 权限保留、symlink 跟随、失败清理）与 JSON 文件读写 `load_json` / `save_json` / `JsonFileError`（对齐上游 `packages/shared/src/atomicWrite.ts`）；默认关闭，web/WASM 不得启用 |
| `prefs.rs` | `UiPrefs` 模型、默认值、合法范围校验与界面偏好常量（不触碰文件系统） |
| `theme.rs` | `ThemeId` / `AppearanceMode`（默认 `System`，`resolve(system_dark)`）/ `Appearance`、对比度/玻璃透明度常量与 `ThemePalette` 色板数据（hex 字符串，对齐上游 `T3_CODE_*_THEME_COLORS`） |
| `sidebar_width.rs` | 侧边栏默认/最小宽度、视口约束与拖拽折叠判断（t3code `threadSidebarWidth.ts`） |
| `project.rs` | 项目图标配色 `PROJECT_ICON_COLORS`、`project_monogram`、`project_color_index` |
| `timestamp.rs` | 线程行时间格式化 `format_thread_timestamp`（`locale` / `24-hour` / `12-hour`） |
| `server_settings.rs` | Server settings 强类型子集 `ServerSettingsSnapshot`：`enableProviderUpdateChecks` / `autoUpdateProviders` / `continueThreadsAfterServerUpdate` / `keepAwakeWhileAgentsWork` / backgroundActivity / `favorites` / `providerModelPreferences` 与 legacy 回退 |
| `provider.rs` | Provider settings 纯逻辑：`resolve_provider_instance_enabled` / `with_provider_enabled` / `toggle_provider_instance` 与 `derive_provider_rows`（状态摘要、名称、版本、模型列表，无 Rune） |
| `provider_models.rs` | `ProviderModelsSection` 纯逻辑：收藏/可见/隐藏分组、modelOrder 排序、过滤阈值、批量隐藏、自定义模型 ID 校验与 display 合并（无 Rune/JSON） |
| `timeline.rs` | 时间线行派生 `derive_timeline_rows` + `TimelineRowKind` / `TimelineRow`（分类、稳定行 id、流式状态、连续用户分组）与 minimap 索引 `derive_timeline_minimap_items` / rail 高度与标记位置计算（无 Rune） |
| `thread_details.rs` | `ThreadDetailsPanel` 纯逻辑：`THREAD_DETAILS_ITEMS` / `THREAD_DETAILS_BLOCKS` 与上游默认值、可见性/排序解析、`ThreadDetailsPrefs` 与 `ThreadDetailsData`（分支/PR/Issue/Lineage/Tags 从 thread shell JSON 派生） |

## aa_ui_rune（跨项目原语，位于 aa-stack）

| 模块 | 职责 |
| --- | --- |
| `build.rs` + `src/icons.rs` | 编译期扫描 `aa-stack/assets/icons/*.svg` 生成全部 `Icon` 静态常量（`UPPER_SNAKE_CASE`） |
| `window_buttons.rs` | 窗口控件布局读取与自绘按钮（泛型 `S`） |
| `lib.rs` | 仅导出 `icons`、`window_buttons`；图标按钮统一用 `rune_kit::IconButton` |

## crates/t3_client 文件职责

| 文件 | 职责 |
| --- | --- |
| `auth.rs` | 本地 server 发现、dev/paired 凭据换 `ws_ticket`、HTTP shell 快照 |
| `connection.rs` | 同步 WebSocket `effect/rpc` 客户端：请求/分块/事件队列 |
| `state.rs` | 纯 `SupervisorState` 状态机：shell/线程游标、线程订阅切换、HTTP 回退；配套确定性 story 测试 |
| `supervisor.rs` | 后台线程驱动 `Connection` + `SupervisorState`，自动重连退避，消费 `Control` |
| `shell.rs` / `timeline.rs` | 领域投影：shell 项目/线程、线程时间线（含 text-delta UTF-16 偏移） |
| `commands.rs` | 命令 payload 构造（幂等 `commandId` / `messageId`） |
| `platform/storage_document.rs` | `ConnectionCatalogDocument`、`StoredTarget`、`StoredRoutingPermission` 与文档内变更逻辑（对应 t3code `client-runtime/src/platform/storageDocument.ts`） |
| `onboarding.rs` | 远程环境配对：host 归一化、完整配对 URL 解析（`parse_pairing_url_fields` / `parse_remote_pairing_fields`）、descriptor 拉取、「token-exchange」兑换 bearer token（对应 `client-runtime/src/connection/onboarding.ts` 与 `ConnectionsSettings.logic.ts`） |

## 上游/参考位置（只读）

- t3code 官方：`/home/aa/repos/ade_ls/learn_ls/t3code/`
  - 连接/订阅文档：`docs/internals/09_connection-runtime.md`、`10_web-ui.md`
  - 客户端状态：`packages/client-runtime/src/**`
  - 设置/侧边栏 UI：`apps/web/src/components/settings/**`、`components/sidebar/**`、`index.css`
- Rune：`/home/aa/repos/ui_ls/learn_ls/rune/`（pin `5f6a44bebfe71ff04f8e9eadd8fa63f0735800f2`）
  - 迁移指南：`REACT.md`；元素/拖拽/文本 API：`crates/rune-el/src/**`
  - headless 验证：`crates/rune-headless`、`rune/src/tooling/headless`
- 本地参考实现：`/home/aa/repos/ide_ls/aacode/`（只读）
- 跨项目 Rune 库（可修改并单独提交）：`/home/aa/repos/lib_ls/aa-stack/packages/ui/aa_ui_rune`

## 文档地图

| 文档 | 内容 |
| --- | --- |
| `docs/01`–`06` | t3code 协议、订阅、命令、认证、落地方案研究笔记 |
| `docs/07` | 官方开发流程对照 + 本仓库决策/对齐变更日志（每次改动追加） |
| `docs/08` | UI 对齐评审清单：唯一入口表、上游图标、Rune/React 差异、验证门槛 |
| `.agents/rune-kit-components.md` | rune-kit 组件清单、`Kit` 主题桥接与「先查组件库再手写」规则 |
