# UI 对齐评审清单（从实际返工中提炼）

用于 review 任何涉及 Rune GUI（`crates/t3_shared` / `crates/t3_ui` / 各端薄 app）UI 的改动。每条都对应本仓库真实踩过的坑，
不是泛泛的最佳实践。评审时逐条对照 diff 与 `just prove` 结果。

## 1. 同一概念只能有一份实现

一个视觉元素（项目图标、面板切换按钮、窗口按钮、连接状态）无论出现在多少个位置，
必须调用同一个构造器，不允许「这里写一份、那里再写一份」。

| 概念 | 唯一入口 | 使用点 |
| --- | --- | --- |
| 项目图标 | `t3_ui::project_tile::project_tile_named` / `project_tile_for`（颜色与 monogram 算法在 `t3_shared::project`） | Projects 按钮、Projects 菜单、侧边栏线程行 |
| 面板切换按钮 | `chrome::SidebarIconButton::build`（内部 `rune_kit::IconButton`，Ghost Large + 6pt 圆角/侧边栏 skin，`pressed` 态与 hover 同底色） | `sidebar-toggle`、`right-panel-toggle`、`titlebar-thread-details-toggle`、`sidebar-settings` |
| 窗口三按钮 | `caption_buttons`（内部 `aa_ui_rune::window_buttons::caption_buttons`） | `sidebar-control` overlay（左侧）、titlebar、右面板 header（右侧） |
| 设置区块标题行 | `t3_ui::settings::settings_section_with_title_action` | Environments 的 Map / List 两种视图 |
| 设置操作按钮 | `t3_ui::settings::styled_action_button`（`action_button` / `env_action_button`） | SettingsRow 操作、Environments 行内按钮 |
| Typography 字体族行 | `t3_ui::settings::appearance::typography::font_family_row`（`FontFamilySlot`） | Interface / Monospace / Prompt / Terminal 四行 |
| General Display 下拉 | `t3_ui::settings::general::display::display_select_menu` | `settings/mod.rs` 的 layer overlay |
| 侧边栏线程过滤 | `thread_visible` | 侧边栏可见计数与线程行列表（同一判断，只算一次） |
| 项目范围选择器 | `sidebar::header::projects_menu::projects_menu` | 侧边栏 Projects 按钮、空会话 hero 项目选择器、Settings → Projects 范围句与 Add project |
| 侧边栏线程状态/徽标 | `t3_shared::thread_status`（纯派生）+ `t3_client::sidebar::resolve_thread_status`（shell JSON 投影） | 线程行右上角 `statusNode ?? activityTime`、行变淡、时长缓存；`ThreadStatusTone` → 主题 `*-foreground` token |
| Background activity | `t3_ui::settings::background_activity` + `t3_shared::background_activity`（对齐 `BackgroundActivitySettingsRow` / Dialog） | 预设选择清空 overrides；弹窗各字段走 `backgroundActivityOverridePatch` 保留其余 resolved 值；interval 控件统一用 `settings::interval_seconds_field`，不重复手写 stepper |
| Maintenance 设置 | `t3_ui::settings::maintenance` + `t3_contracts::server_settings::ServerSettingsSnapshot`（对齐 `MaintenanceSettingsPanel.tsx` Updates/Background/Diagnostics） | 所有开关必须真实写回 `server.updateSettings`；diagnostics 展示 config snapshot 真实数据，不写死版本 |
| Providers 设置 | `t3_ui::settings::providers` + `t3_shared::provider`（对齐 `ProviderSettingsPanel.tsx` / `ProviderInstanceRow.tsx` / `providerStatus.ts`） | 开关写入走 `server.updateSettings` 的 `providerInstanceMutation`；`ProviderInstanceConfig` 必须 flatten 保留未知字段（environment/usageAccess）；health check interval 走 `backgroundActivity` custom overrides，Reset 需移除 override 并保留其它字段 |
| 时间线轮次导航条 | `t3_ui::chat::timeline_minimap` + `t3_shared::timeline::derive_timeline_minimap_items`（对齐 `TimelineMinimap.tsx` / `timelineMinimapItems.ts`） | 只标用户消息轮次；位于居中聊天 lane 左侧 gutter（48pt 阈值），不要和 sidebar resize rail/滚动条混用 |
| 状态目录 | `apps/desktop/src/app/state_paths.rs` 的 `state_dir` / `state_path`（对齐 `DesktopStatePaths.ts`） | prefs、connection-catalog、client-settings |
| 交互控件基础语义 | `rune_kit::Select` / `Combobox` / `Menu` / `Dialog` / `Switch` 等 | 先查 `.agents/rune-kit-components.md`；t3code 配色用 `t3_ui::theme::kit(&palette)` |
| General Display 下拉 | `rune_kit::Select` + `SelectState`（key `display-language` / `display-time-format`） | 触发器 `-trigger`、listbox `-content`、选项 `-option-{id}`；overlay 挂在窗口根 layer |
| Settings 重置按钮与继承标记 | `t3_ui::settings::setting_reset_button` / `setting_reset_button_with_help`、`settings_row_with_title_actions`、`scoped_settings::setting_inheritance_badge`（`LAYERS` 12pt） | Settings → Chat 全部 11 行、General Display 3 行、Appearance Interface 5 行与 Typography 字体行；`maintenance-continue-threads` 额外接入项目覆盖来源与「Reset to inherited value」；来源解析在 `t3_shared::project_settings`，patch 在 `t3_client::scoped_settings`（详见 `docs/t3code/settings/reset-button.md`） |
| 卡片内 Advanced 折叠 | `t3_ui::settings::advanced_settings_row`（`min-h-40`、12pt chevron + 12pt/500 标题，作为 `SettingsSection` 末行；整行 `selection_enabled(false)` + `on_hover_change` 实现 `hover:text-foreground` 与 pointer 光标） | Settings → Chat 的 Composer 段；与 `folded_settings_section`（独立卡片，用于 Load balancing / PR routing）区分，不要误用 |
| Chat 设置 | `t3_ui::settings::chat` + `t3_shared::chat_settings` + `t3_shared::prefs::ChatSettingsPrefs` | 8 个 `SettingsSection`、11 项；6 个 Select 共用 `chat_select`；`/settings/chat` 属 device-only，不显示范围句 |
| 环境行壳 | `t3_ui::settings::environment_row_shell` | Environments 列表行与 `LoadBalancingSettings` 行 |
| Load balancing 设置区块 | `t3_ui::settings::load_balancing::{LoadBalancingSettings, LoadPreference, summarize_load_preferences}`（key 派生 `-header` / `-switch` / `-body` / `-row-{idx}` / `-select-{idx}`） | Environments 页；选项走 `rune_kit::Select`，权重按桶归一（`loadPreferenceForWeight`）；环境数 < 2 时隐藏（对齐上游） |
| Composer 模型选择器 | `t3_ui::chat::provider_model_picker::{model_button, model_picker_popup, effort_column, active_provider}` + `t3_shared::chat_settings::{composer_model_label, composer_model_options, composer_default_model_selection}` | 上游 `ProviderModelPicker` 触发器（16pt provider 图标 `composer-trigger-provider-icon` + 模型名 + chevron；无选中模型显示 `Choose model`）与 `server.updateSettings` patch；弹层为 `popover::raised/anchored(Placement::TopStart)` + `Dismiss::non_modal` 的 552×346pt 三栏（44pt provider 竖栏（Favorites / provider 图标 / 选中条 / 底部 Add provider）+ 316pt `Search models...` 与模型行（收藏星 hover 显隐、收藏持久化、收藏优先排序、不可用态、滚动渐隐）+ 192pt `ComposerEffortColumn`（按 `isDefault` 显示默认思考等级勾））；模型行含 `sub_provider` / `notice` 弱色次要文字，触发器模型名后带 muted 思考等级后缀；按 `handleModelClick` / `handleInstanceModelChange` 传精确 `(instanceId, model)` 且选模型后不关闭弹层，第三栏从 `capabilities.option_descriptors` 渲染并写回 `textGenerationModelSelection.options`；PickerFooter 待 traits/runtimeMode 契约，唯一实现在 `chat/provider_model_picker.rs` |
| 提供商品牌图标 | `t3_ui::provider_icon::{provider_glyph, provider_driver_icon, composer_provider_icon}` | Settings → Providers 与 Composer 模型选择器共用一份 driver → 品牌图标映射；模型触发器 16pt 圆形图标对齐 `ProviderInstanceIcon`（`accentColor` 背景），不要在两处各写品牌表 |
| Settings → Voice | `t3_ui::settings::voice::{mod, transcription, read_aloud}` + `SettingsNavSection::Voice` + `t3_shared::prefs::VoicePrefs` + `t3_client::voice::{fetch_speech_status, transcribe_pcm}` | 上游 `VoiceSettingsPanel` 的 Transcription 区已接线语言与识别开关并展示真实 `/api/voice/status`；Read aloud 为显式占位（`rune/speech` TTS 未启用）。语音采集唯一入口在 `chat::composer::voice`，不要在视图里重复拉 PCM 或拼 `/api/voice/transcribe` body |
| 主区域 Composer 卡片与主操作 | `t3_ui::chat::composer::{composer, primary_action}` + `composer::footer::composer_footer` + `chat::provider_model_picker::{model_button, model_picker_popup}` + `composer::prompt_editor::{prompt_editor, composer_is_running, submit_message}` + `composer::voice::{voice_button, voice_notice, start_recording, stop_recording, drain_voice_results}` + `t3_shared::chat_settings::{DEFAULT_COMPOSER_PLACEHOLDER, enter_submission_intent, resolve_composer_dispatch_mode, submit_button_label, composer_model_label, composer_model_options}` + `t3_client::commands::send_user_message_with_dispatch` + `t3_client::voice` + `t3_shared::prefs::VoicePrefs` | `rounded-2xl` 玻璃卡片 + `data-chat-composer-footer` 两行：左侧 attach（`tx.open_files` → `@path`）、右侧模型选择器（16pt 圆形 provider 图标 + 读 `textGenerationModelSelection`、`server.updateSettings` patch）→ `composer-voice`（`Start voice input` / `Stop voice input` / `Transcribing…` + `ComposerSpeechNotice`）→ 32pt 圆形 `message-action` 箭头按钮（`submitLabel`、`hover:bg-message-action-hover`、`hover:scale-105`、`<mod>-click` 翻转跟进行为）；多行 `composer-tiptap` 输入框；`sendShortcut` / `followUpBehavior` 与运行态判定只在这几处纯逻辑中解释并映射到 `message.dispatch`，不要在视图里重复解析快捷键 |

**踩坑记录**：项目图标先改成 `project_tile`，但线程行仍是早期占位符 `◆`；
用户指出后才发现两处没同步。两侧面板切换按钮也因分别手写，出现 28×28 与 22×22 不一致。

**评审动作**：新增/修改任何 UI 元素时，先 `grep` 同类元素的所有出现位置；
若出现第二份构造代码，先抽公共函数再改样式。

## 2. 图标直接从上游 SVG 导入，不手写近似

- 所有图标统一放在仓库根 `aa-stack/assets/icons/*.svg`，gpui、iced 与 Rune 共用同一目录；
  Rune 不再维护 `packages/ui/aa_ui_rune/assets/icons` 局部副本。文件名冲突但图案不同的图标用
  `-1`/`_1`/`_filled` 等后缀区分。
- `aa_ui_rune/build.rs` 编译期扫描根资产，为每个 SVG 自动生成 `UPPER_SNAKE_CASE` 的 `Icon`
  静态常量（`generic_close` → `GENERIC_CLOSE`、`chevron-down-1` → `CHEVRON_DOWN_1`），
  `Icon.name` 为文件 stem、`Icon.view` 从根 `<svg viewBox>` 或 `width` 解析；新增/删除 SVG
  无需手改图标清单，应用端直接使用生成常量名。
- t3code 图标来自 `lucide-react v0.564.0` 的 `__iconNode`（`apps/web` 同款），文件名用
  kebab-case（如 `folder-open.svg` / `folder-plus.svg`），根级 `fill="none" stroke="currentColor"`；
  aacode 的实心变体同样放根资产目录，但按 Lucide 命名加 `_filled` 后缀（如
  `folder_open_filled.svg` → `icons::FOLDER_OPEN_FILLED`），两者不再共用同一文件名。
- Rune `Icon.body` 都是完整的独立 SVG 文档（含根 `<svg>`、`xmlns`、`viewBox`），可直接预览；
  Lucide 图标的 `fill="none" stroke="currentColor" stroke-width="2" ...` 直接写在根 `<svg>` 上，
  不额外包一层 `<g>`。
- `aa_icons` 与 `aa_ui_rune` 的 `build.rs` 都以文件名为唯一事实源：`aa_icons` 为每个枚举变体生成
  `#[strum(serialize = "<文件 stem>")]`，保证 `EnumString` / `IntoStaticStr` 与 SVG 路径精确对应；
  `aa_ui_rune` 生成全部 `Icon` 静态常量。

**踩坑记录**：手绘 `ListFilter` 用了「三个圆点 + 三条等长线」，与上游
`M2 5h20 / M6 12h12 / M9 19h6` 完全不同；导出 SVG 后又剥掉 `<svg>` 包装却没补 `<g>`，
导致搜索、New Thread、Projects 图标全部变成实心块。

**评审动作**：任何新增图标先确认上游 SVG 路径，并检查完整 SVG 是否带根级描边属性；
`aa_ui_rune/src/icons.rs` 单测已覆盖根资产与生成常量一一对应、内嵌内容一致、lucide 根级描边属性。

**分层路由**：新增可复用组件前先判断归属——与具体 app/t3code 无关的放 `aa_ui_rune`；
跨客户端纯逻辑/数据模型放 `crates/t3_shared`（默认不依赖 Rune/文件系统；宿主文件持久化 `atomic_write` 由可选 `fs` feature 提供、仅桌面/CLI 等 app 启用）；t3code Rune 视觉/语义绑定的放 `crates/t3_ui`；只供单个页面使用的留在对应 `t3_ui` 功能模块；平台入口/存储适配在各端薄 app。
但在新建任何交互控件前，必须先查 rune-kit 是否已有（`.agents/rune-kit-components.md`）：
能用 `rune_kit::Select` / `Combobox` / `Menu` / `Dialog` / `Switch` 等就不手写、也不抽到
`t3_ui` / `aa_ui_rune`；应用内 `Kit` 一律来自 `t3_ui::theme::kit(&palette)`，禁止
`Kit::neutral(...)`（浅色主题会错色）。踩坑记录：General 的 Language / Time format 曾手写
`select_trigger` + `PopupList` + `display_select_open`，实际 rune-kit 已自带完整 `Select`
（ARIA、键盘、定位、`SelectState`），迁移后删除了这套重复实现。

## 3. 先读上游源码核实，不靠猜

对齐目标固定为 `t3code v0.1.18` 与 `aacode` / `aa-stack`。涉及「应该是什么样」的争议时，
直接读对应源码文件并在 `docs/07-official-client-development.md` 留出处。

已核实的关键事实（别再重推）：
- Projects 菜单 `baseKeys` 顺序：`Add project` → `All projects` → 各项目；
  `All projects` 用 `FolderIcon`，无筛选时触发按钮用 `ListFilterIcon`。
- 侧边栏最小宽度：`max(13rem, 13 × fontSizeInterface, ceil(brandWidth))`，
  `fontSizeInterface` 12–20，默认 16。
- 侧边栏线程行右上角槽位是 `statusNode ?? activityTime`：`resolveThreadStatusPresentation`
  在 `preparing/working/waiting/approval/input/action/request/limited/failed` 之后依次检查
  `woke`、`unread`，无内容才显示 `resolveThreadActivityTimestamp` 的相对时间；`WorkingDuration`
  取 `resolveThreadWorkingStartedAt`（waiting 取 `latestRun.completedAt`），`shellRuntime`
  仅在 `latestRunId != null`、awaited/长期后台任务 park 或 `activityRunStatus != null` 时存在。
  状态色：error/warning 来自各主题调色板，info/success/guest/indigo 固定 Tailwind
  blue/emerald/fuchsia/indigo（light 700/700/600/600，dark 400/400/300/300）。
- 设置模态遮罩：`#0a0a0a` 64% + `backdrop-filter: blur(4px)`；
  `rune_kit::Dialog` 默认 scrim 无模糊，需用 `headless::Dialog` 自定义 scrim。
- aacode 标题栏右槽顺序：状态文字 → 右面板切换 → 右侧窗口按钮；
  右面板展开时 `hide_right_controls`，切换按钮和右侧窗口按钮移入右面板 header。
- aacode 窗口按钮默认无背景，hover/press 才出现圆形色块；
  Rune `own_frame` 自带按钮硬编码 `ROUND_ALPHA = 0.1`，故用 `controls(false)` 自绘。
- 主题 token 的唯一事实源是 `T3_CODE_DARK_THEME_COLORS` / `T3_CODE_LIGHT_THEME_COLORS`
  （`themePalettes.ts`，dark canvas 由 web `getStandardThemeColors("dark")` 覆盖为 `#000000`）；
  设置页第一张卡片叫 `T3 Code`（`id: "default"`，[ThemePreviewCircles.tsx:59](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/ThemePreviewCircles.tsx:59)），
  第二张才是 `t3-chat`；选中 `T3 Code` 时 `html` 无 `data-theme-id`，走 `index.css` 变量回退。
  浏览器实测 `html.dark` 默认深色：根级 `--background: #000`、`--sidebar: var(--card)` =
  `color-mix(in srgb, oklch(14.5% 0 none) 97%, #fff)` ≈ `#111111`，但侧边栏容器带
  `data-app-sidebar`（[AppSidebarLayout.tsx:501](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/AppSidebarLayout.tsx:501)），
  该作用域的 `--card: #000; --sidebar: var(--card)`（[index.css:1478-1486](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/index.css:1478)）
  使实际 `bg-sidebar` 计算值为 `rgb(0, 0, 0)`，与 `bg-background` 主画布相同；
  视觉层次来自 `index.css` 的 `--surface-grain`（`feTurbulence fractalNoise`，
  `baseFrequency 0.9`、`numOctaves 4`、`stitchTiles stitch`、`opacity 0.035`、
  `256px 256px` 平铺）与侧边栏行 hover/selected、1px 分割线。桌面端 Electron 实测
  侧边栏空白区为 `(9~14)` 噪点提亮、主画布为 `(0,0,0)`（主区域 grain 被不透明
  `bg-background` 子层盖住）；headless 浏览器预览对该 SVG 几乎不提亮，不能用它
  判断两侧是否同色（详见 `docs/t3code/browser-inspection.md`）。我们在
  `surface_grain::pixels()` 用 Perlin 4 octaves 生成同参数 256×256 噪点纹理，
  通过 `El::pixels_tile` 只叠在侧边栏表面，底色保持上游原值；
  内置深色主题 Grove/Ocean/Ember/Iris 的 sidebar 明度才高于 canvas（`t3_chat` 深色相反）。
  控件边框与 switch off 轨道都走 `input`（`border-input` / `data-unchecked:bg-input`），
  不要再造 `control_border` / `switch_off`。外观 `System` 用 `cx.system_dark()` 解析
  （Rune 的 `cx.system_dark()` 不被 `set_color_scheme` 覆盖），同时 `Tx::set_color_scheme`
  仅用于同步原生 chrome。
- Rune 的 `on_drag` 不会自动给光标；可拖拽分割线 rail 必须显式 `El::cursor(Cursor::ResizeEw)`，
  否则悬停仍是箭头。rail 统一用 `chrome::panel_resize::vertical_resize_handle`：15px 命中区 +
  3px 居中高亮条（`hover_group`/`group_fill`），中心必须等于 1px 分割线几何中心
  （`divider_x + 0.5`），并作为根视图 overlay 叠在面板之后（不要塞进面板内部，否则中心偏向一侧）。
  已覆盖 `sidebar-resize` / `right-panel-resize`（单测 `resize_handles_center_on_dividers_and_show_resize_cursor`，
  check_tree 对齐断言含拖拽后）。
- `ConnectionsSettings` 的 `Environments` 标题行：`titleAction` = `ToggleGroup`
  `Map` / `List`（`bg-input/40 p-0.5` + `h-6 px-2.5 text-xs`），`headerAction` =
  `Add environment`；宽屏默认 Map（`pickedEnvironmentsView ?? "map"`），窄屏强制 List。
  两种视图共用同一个 `SettingsSection` 标题行，只切换 body。

## 4. 位置/布局按参考实现的组件结构，而不只是图标形状

**踩坑记录**：右面板切换按钮一开始只换了图标，仍固定放在标题栏最右，
未参考 aacode 的「右槽 + 展开后移入右面板 header + 隐藏右侧窗口按钮」结构。

**评审动作**：改按钮/面板位置时，同时对照参考实现的容器层级与条件显隐逻辑。

## 5. 改一处时同步检查所有依赖它的地方

视图文案、key、尺寸、顺序的改动会波及：
- `scripts/check_tree.py` 的结构断言（例如移除「已连接」后，
  `--interacted` / `--new-thread` 的断言要改为检查时间线与草稿状态）；
- `scripts/proof/*.json` 的点击目标（例如菜单前两项顺序变化后，
  项目行 key 改为 `projects-menu-project-{idx}` 以免受固定项影响）；
- `justfile` 的 `proof_cases` 表（新增/改名 proof 脚本时同时补 `scripts/check_tree.py` 断言）；
- `docs/07-official-client-development.md` 的对齐记录。

**评审动作**：`git diff` 中每删/改一个 key 或文案，全局 `grep` 确认脚本与断言同步更新。

## 6. 验证门槛

提交前必须全部通过：
- `just check`：fmt + clippy `-D warnings` + 单测
- `just e2e`：真实 server 集成测试（需 `just dev-server` 常开）
- `just prove`：基础快照 + 29 条 `--script` 的 `--tree` 结构断言（warnings=0）+ `--snap` 外观证据

`just prove` 已覆盖的关键回归：
窗口按钮静止填充透明、折叠侧边栏后三键不消失、`backdropBlur=4`、Labs 与登录入口、
Projects 菜单前两项顺序、右面板展开后切换按钮在 header 内、连接/同步状态文案不出现、
Map/List 切换与双击/划词片段选择。

结构断言之外，至少看一次 `--snap` 截图：实心图标、按钮消失、错位等视觉问题
在 `--tree` 的 rect/fill 中不一定能看出来。

## 7. 空快照 / 陈旧 HTTP 回退快照

`ShellState::apply_snapshot` 必须同时挡住两类快照，否则侧边栏会被清空：
1. 瞬时全空快照（无 `event_log_id`、seq=0、无项目/线程）；
2. **陈旧 HTTP 回退快照**：`event_log_id=None`、sequence 不前进、有项目但 `threads=[]`。
   这是 `snapshot-required` → `GET /api/orchestration/shell` 回退时，server 事件日志
   尚未回放完造成的；`crates/t3_client/src/shell.rs` 已有单测覆盖。

proof 脚本首条事件统一 `wait` 数据依赖 key `shell-ready`（仅 `threads` 非空时出现），
`--at 30.0` 与 `wait_s: 30.0` 保证 WS 握手慢时不会在空快照上继续点击。
若仍偶发失败，重启 `just dev-server` 再跑；不要为绕过它放宽断言。

## 8. Rune 与 React 的差异（参考 Rune `REACT.md`）

Rune 官方迁移指南位于 `rune/REACT.md`（本机 `~/.cargo/git/checkouts/rune-*/REACT.md`）。
与本项目直接相关的规则：

- 组件 + props → `fn(&S, &mut Cx<S>) -> El`；`useState` → `AppState` 字段 + `on_press`
  直接改 `&mut S`。所有状态集中在一个 `S`，`view` 只读。
- `key` 是保留身份的唯一依据（`.key(..)`）；key 漂移会导致滚动/焦点/输入状态丢失，
  且 Rune 会报 unkeyed sibling shift 警告。
- `display: none` → `El::hidden(true)` 保留挂载状态；真正卸载会重置滚动/焦点/字段。
- 文本默认**不折行**，长段落需要 `.wrap()` 且要有宽度约束（如 `.max_w(...)`）。
- `.grow(1.0)` 的滚动容器必须有界高度祖先 + `.min_h(0.0)`，否则会塌陷。
- 模态焦点用 `.autofocus()` / `.modal_tx(..)` / `.focus_return(..)` 管理；
  焦点落在带 `on_edit` 的 `TextEdit` 上会阻止同一模态内静态文本的双击/划词选择。
- `poll` 仅在可见状态变化时返回 `true`；`wake_after` 轮询会在 `just prove` 日志里
  产生 idle window 警告（debug 构建提示，非错误）。

