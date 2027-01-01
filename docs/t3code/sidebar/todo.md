# t3code 侧边栏对齐清单

对照基准：本机 t3code 桌面端 Electron（`apps/web/src/components/Sidebar.tsx`、
`sidebar/SidebarChrome.tsx`、`sidebar/SidebarThreadHeader.tsx`、`sidebar/SidebarThreadGroup.tsx`、
`sidebar/SidebarThreadRow.tsx`、`ui/sidebar.tsx`、`packages/shared/src/sidebarRowLayout.ts`、
`packages/client-runtime/src/threadRowLayout.ts`、`relativeTime.ts`）。

## 明确不实现（已决策跳过）

以下两项是**明确不做**的产品决策，不是待办；仅记录上游差异，避免后续重复评估：

- **T3 Code 字标**：上游 `sidebar/SidebarChrome.tsx:182-220` 的 `SidebarBrand`
  （`T3Wordmark` + 灰色 `Code`）位于顶部栏；我们的顶部栏只有窗口按钮 + 折叠按钮。
  用户已判定为非必要，不实现。
- **前进/后退导航**：上游 `sidebar/SidebarChrome.tsx:92-99`、`138-180` 的
  `HistoryNavigationButton`（`ArrowLeftIcon` / `ArrowRightIcon`，带快捷键 tooltip 与 disabled 态）
  依赖 `navigationHistory`；属于非必要 Navigation 功能，不实现。

## 待对齐 / 已完成项
- [x] **折叠按钮位置**：上游 `AppSidebarLayout.tsx:397-427` 把 `SidebarTrigger` 放在
      `data-sidebar-control` overlay（窗口三键右侧、侧边栏外），折叠后仍存在；
      已新增 root 顶层 `sidebar-control` overlay（`chrome::sidebar_control_overlay`），
      统一承载左侧窗口按钮与常驻 `sidebar-toggle`，折叠/展开只切换图标、文案与
      `sidebar_open`；侧边栏顶栏只保留拖拽区，标题栏按 overlay 宽度留白。
- [x] **项目范围 chip**：上游 `Sidebar.tsx:3900-3927` 在搜索行下方有
      `Show all projects` outline chip（ListFilter + 项目名 + X，点击清空范围）；
      已在 `sidebar_project_scope_chip` 实现，保留 projects 按钮橙色筛选圆点，
      `check_tree.py --filtered` / `--filtered-cleared` 覆盖显示与点击清除。
- [x] **分组标题（Working / Snoozed / Settled 货架）**：上游 `Sidebar.tsx:2607-2615`
      / `4447-4495` 与 `collapsible-section-header.tsx`：Working / Snoozed 仅在 count > 0
      时显示，Settled 始终显示；32pt、muted、计数 + 折叠箭头、`mt-auto` 贴底、空货架不可点、
      Snoozed/Settled 默认折叠。分区优先级对齐 `partitionThreadList` / `effectiveSnoozed`
      （`t3_shared::thread_status`），shell 字段投影在 `t3_client::sidebar::resolve_thread_section`，
      `AppState` 保存 `expanded_shelves` 并支持点击切换。Pinned / Active 的水平分割线标题属于
      拖拽态（`SidebarDragBoundary`），未实现拖拽故不适用。
- [x] **状态徽标**：上游 `SidebarThreadRow.tsx:1651-1654` / `ThreadTopStatusLabel` 的
      `time` 槽位是 `statusNode ?? activityTime`，运行中显示 `Working 48s`、未读完成显示
      `Done`、失败显示 `Failed`；已移除旧第三行占位。纯状态派生在
      `t3_shared::thread_status`（对齐 `threadStatus.ts` / `threadSettled.ts` /
      `threadSort.ts` / `models.ts` / `SidebarThreadRow.tsx`），原始 shell JSON 投影在
      `t3_client::sidebar::resolve_thread_status`；`ThreadRow` 携带派生状态、徽标、
      `WorkingDuration` 缓存（`poll` 定时刷新）、活动时间、未读/woke，侧边栏按
      `statusNode ?? activityTime` 渲染 14pt lucide 实心/虚线图标 + 12/500 标签，并使用
      主题 `error/warning/info/success/guest/indigo-foreground` token。已补单测与
      live `Failed` proof 断言（图标/文案颜色 `#ff6467`）。7 个实心图标在 `aa-stack`
      改为无 `<mask>` 的 `fill-rule="evenodd"` 镂空路径（Rune 图集不合成 SVG mask），
      与上游 `FilledGlyphIcon` 的图案一致。
- [ ] **项目范围菜单**：上游 `SidebarProjectScopeMenu.tsx`（18KB）支持多项目筛选、
      环境过滤、添加项目、打开项目设置；我们的 `sidebar/header/projects_menu.rs` 只有基础项目选择。
- [ ] **更新胶囊 / 架构警告 / 宿主压力警告**：`SidebarUpdatePill.tsx`（26KB）、
      `SidebarProviderUpdatePill.tsx`、`SidebarHostPressureWarning.tsx`。
- [ ] **拖拽排序与项目文件夹**：`SidebarThreadGroup.tsx`（24KB）、
      `SidebarProjectFolderHeader.tsx`、`SidebarFolderDrop.tsx`。
- [ ] **搜索历史 / 全文消息搜索**：`SidebarSearchResults.tsx`、`SidebarRecentSearches`。
- [ ] **桌面端特有样式**：`--workspace-topbar-height: max(40px, env(titlebar-area-height, 52px))`
      (`index.css:199`)、`SidebarStageBackdrop`（媒体/环境识别背景）。

## 有意不对齐：侧边栏最小/最大宽度

上游 `threadSidebarWidth.ts` 的 `resolveThreadSidebarMinimumWidth(brandWidth, interfaceFontSize)` =
`max(13rem, 13 * fontSizeInterface, ceil(brandWidth))`，`brandWidth` 由
`SidebarBrandWidthProbe`（`SidebarChrome.tsx:111-136`）在运行时用 DOM 探针实测
（`workspace-titlebar-content-left` + 品牌字标 + Electron 窗口按钮占位 + `pr-3`）；
最大宽度 `resolveThreadSidebarMaximumWidth` = `max(min, floor(viewportWidth) - 40rem)`，
窄窗口下由 `min` 托底。

本客户端 `t3_shared::sidebar_width` 保留同一数学结构，但把 `brandWidth` 固化为
`SIDEBAR_BRAND_W = 171`（按上游常规桌面 CSS 变量估算），**不引入 DOM 探针**。
这导致实测中本端最小宽度、以及窄窗口下由 `min` 托底的最大宽度，可能比 t3code 更窄；
Linux 上也能观察到这一差异，并非某个平台的特例。当前决定是接受该差异、不做动态探针对齐，
仅保留 `13rem` / `13 * fontSizeInterface` / `40rem` 主内容下限与 `0.75` 折叠拖拽比例。

## 必要项（本轮对齐）

- [x] **时间格式**：上游行右侧是紧凑相对时间 `now` / `33m` / `3h` / `2d`
      （`packages/client-runtime/src/relativeTime.ts:95-117`、`SidebarThreadRow.tsx:212`）；
      我们显示绝对时间 `12-29 19:07`。
- [x] **行的第三行内容**：默认布局 `packages/shared/src/sidebarRowLayout.ts:49-62` 为
      `top: [projectIcon, projectName, spacer, time]`、`middle: [title]`、
      `bottom: [environment:wide, spacer, terminals, subagents, pullRequest, issues, agents]`；
      移除了原先硬塞的 `status + provider` 假第三行，并按 `SidebarThreadRow.tsx:1680`
      恢复真实的 `environment:wide` 行（14pt `SERVER` 图标 + `config.environment.label`，
      12/500 muted）；terminals/subagents/PR/issues/agents 尚无数据，按 `resolveSidebarRowLines`
      折叠。
- [x] **行/选中/hover 颜色**：已按上游 `packages/shared/src/themePalettes.ts`
      `T3_CODE_DARK_THEME_COLORS` 对齐（JS 注入的 `--app-theme-*` 优先于 `index.css:1479`
      的默认变量）：`sidebar_row_hover #131313`、`sidebar_row_active #1a1b1b`、
      `sidebar_row_selected #111111`、`sidebar_muted #a3a3a3`、
      `sidebar_fg #f1f3f7`、`sidebar_border #141414`。
      行元数据 `--secondary-label: #8f8f8f` 与 `sidebar_muted` 的细微差异暂不单列字段。
- [ ] **footer 图标组**：上游 `SidebarChrome.tsx:311-362` 为
      Settings / Pull requests / Issues / Usage / Wrapped 2026 五个图标；我们只有 Settings。
      其余 4 项依赖对应视图与 server 能力，尚无接线，按 AGENTS.md 不做无功能占位按钮。
      图标源可从上游 `lucide-react@0.564.0` 直接取得。

## 待对齐：纯样式 / 结构细节

以下均不依赖缺失的业务功能，可按上游 CSS 直接对齐：

- [x] **搜索行结构**：上游 `SidebarThreadHeader.tsx:66-119` 只有搜索框 + 一个 `SidebarHeaderIconButton`（size-7 = 28pt）的 New thread；项目范围按钮 `SidebarProjectScopeMenu.tsx:275` 复用同一构造器，仅在 `hasProjects` 时出现。已按 `hasProjects` 条件渲染 `sidebar-projects`，筛选圆点改为 `top 4 / right 4 / 6pt + 2pt ring-sidebar`（`SidebarProjectScopeMenu.tsx:315-320`）；按钮仍是 28pt 独立构造，未复用同一函数（视觉等价）。
- [x] **搜索框样式与状态**：上游 `SidebarThreadHeader.tsx:67` 为 `h-8 px-2 py-1.5 gap-2 rounded-md text-sm font-medium`，搜索图标用 `--sidebar-icon-color`（muted 与 sidebar 底色 85:15 混色）。已对齐 `h 32 / px 8 / gap 8 / radius 6`、14pt/500 输入字号与 `st.muted.mix(st.bg, 0.15)` 图标色。**剩余差异**：Rune 无 `focus-within` 样式选择器，未实现聚焦高亮与 `ring-1 ring-ring/70`。
- [x] **货架标题**：上游 `collapsible-section-header.tsx:24-46` 为 `h-8 px-2 gap-2 rounded-md text-xs font-medium`，label 与计数之间有一条 `h-px min-w-2 flex-1 bg-sidebar-border/50` 细线，外层 `mx-0.5`。已补齐 1px 细线、`mx-0.5`、12/500 标题与 12/400 计数；折叠箭头仍切换两个 chevron 图标（上游是 `ChevronDownIcon` 旋转 -90°，视觉等价），计数无 `tabular-nums`（Rune 无该字体特性开关）。
- [x] **线程行卡片**：已抽出 `sidebar/content/sidebar_thread_row.rs`，对齐 `px 10pt / py 8pt / radius 6pt`、`<li> py 2pt`、top 行 `h 20pt gap 6pt`、middle 行 `mt 4pt h 20pt`、bottom 行 `mt 2pt min-h 16pt`、无第三行 78pt 高、14pt 标题按 `shouldRecede` 用 400/500 字重；recede 标题 hover 恢复与状态槽 `secondary_label` 见下文「行内图标」清单。
- [x] **容器间距与 footer 图标尺寸**：`SidebarGroup` 对齐 `p 8pt`、`SidebarMenu` `gap 4pt`、列表项 `<li> py 2pt`；`SidebarIconButton` 新增 `.size(px)`，footer 设置按钮对齐 32pt（`ui/sidebar.tsx:932`），其余 header 按钮保持 28pt。
- [x] **项目范围 chip**：上游 `Sidebar.tsx:3937-3962` 为 `mt-1 px-2` + `Button variant="outline" size="xs"`（h 28pt、radius 6pt、px 8pt、16pt 图标）；已对齐 `h 28 / px 8 / radius 6 / pt 4` 与 16pt 图标。

## 待对齐：行内图标、草稿与悬停按钮

### 本轮直接对齐（纯样式，不依赖新数据）

- [x] **设备图标大小与第三行配色**：上游 `SidebarThreadRow.tsx:1610-1615` 的 `environment:wide` 为
      `EnvironmentMachineIcon className="size-3.5 shrink-0 text-icon-muted"`（14pt，hover 详情卡里的
      `SidebarThreadRow.tsx:398` 才是 12pt），环境文字为 `text-secondary-label text-xs`（12/400）。
      已对齐 14pt `icon_muted` 图标与 12/400 `secondary_label` 文字。
- [x] **项目 monogram 字体**：上游 `ProjectMonogram.tsx:21-47` 为 `size-4` 容器 + `rounded-[25%]` +
      `currentColor 14%` 底色 + `font-mono 8.25pt / 700`（单字 `textLength=6`、双字 `12`）；
      本地 `project_tile.rs` 改为 `Family::Mono` 8.25pt / 700（按 `size/16` 缩放）。
- [x] **项目名与状态槽文本**：上游 `projectName` 为 `text-xs font-normal text-secondary-label`
      （`SidebarThreadRow.tsx:1721-1731`）；状态槽时间为 `text-secondary-label text-xs tabular-nums`
      （`:2327`）。已在 `t3_shared::theme::ThemePalette` / `t3_ui::theme::Palette` 单列
      `secondary_label`（`themePalettes.ts` 的 `secondaryLabel`：dark `#818181`、light `#71717b`），
      项目名、环境标签与活动时间均改用它；徽标标签保持 12/500 语义色。
- [x] **非 active 行的项目图标弱化与标题 hover 恢复**：上游 `DIMMED_PROJECT_ICON_CLASS_NAME`
      （`SidebarThreadRow.tsx:266`、`2050-2053`）为 `opacity-40 grayscale`，hover / focus-within 恢复；
      标题 `text-sidebar-foreground/75` 在 hover 恢复（`:1466`）。Rune 无 `group-hover` / `grayscale`，
      通过 `AppState::sidebar_hovered_thread` + `on_hover_change` 切换 0.4 alpha 与标题色近似。
- [x] **多项目重叠图标**：上游 `SidebarProjectScopeMenu.tsx:284-300` 多选项目时最多两个
      `size-3.5` 图标，第二个带 `-ml-1 rounded-[25%] bg-sidebar ring-2 ring-sidebar`；
      本地 `sidebar/header/mod.rs` 用 24×16 容器 + 两个 14pt tile，第二个左移 4pt 并带 2pt `st.bg` 边框。

### 依赖数据 / 命令接线（规划后续）

- [ ] **第三行右侧图标**：默认 bottom 行 `environment:wide, spacer, terminals, subagents,
      pullRequest, issues, agents`（`packages/shared/src/sidebarRowLayout.ts:49-62`），图标 12–14pt、
      `gap-1.5` 6pt，整行带 `-mr-0.75 pr-0.75` 留白（`SidebarThreadRow.tsx:265`）。top 行右侧还有
      `pinIndicator`（`PinIcon size-3` 12pt、`text-muted-foreground/65`，hover 切 `PinOffIcon`，
      `:1570-1603`）、`hostPressureIcon`、`terminalStatusIcon`、`issueBadge`。
      `t3_client::sidebar::thread_status_input` 已解析 `pinnedAt`，可先接 pin；其余需 shell 数据投影。
- [ ] **草稿状态**：上游 `useThreadHasUnsentDraft`（`composerDraftStore.ts:5284`）是本地 composer 草稿
      状态。有草稿时卡片底色 `bg-warning/4 hover:bg-warning/8`（`SidebarThreadRow.tsx:631,1371`）、
      top 行首部 `SquarePenIcon size-3 text-warning-foreground`（`draftPenClassName` :632，
      `draftIndicator` :1549-1567），status slot hover 替换出 `Discard draft`（`XIcon size-3.5`，
      :2345-2363）。本地 `AppState` 尚无 composer 草稿状态，需先接线。
- [ ] **悬停才显示的按钮**：上游 status slot 在 `settlementSupported || showSnoozeButton ||
      hasUnsentDraft` 时，hover / focus-visible 将 `statusNode ?? RelativeTimeLabel`
      （12pt `secondary-label` + `tabular-nums`）置为 `absolute right-0 opacity-0`，浮出按钮组
      （`SidebarThreadRow.tsx:2310-2398`）：
      `Discard draft`（`XIcon size-3.5`）、`Snooze`（`ClockIcon size-3`，Woke 时
      `AlarmClockFilledIcon size-3 text-info-foreground`）、`Settle`（`CheckIcon size-3.5` + "Settle"）。
      菜单打开期间保持按钮可见。需先有 Settle / Snooze 命令与草稿状态。

## 后续规划（依赖数据 / 命令接线）

按依赖顺序推进，不先做无功能占位：

1. **pin 指示**：`t3_client::sidebar::thread_status_input` 已解析 `pinnedAt`，投影到 `ThreadRow::is_pinned` 后
   在 top 行状态槽前渲染 `PinIcon size-3`（12pt，`text-muted-foreground/65`），hover 切 `PinOffIcon`；
   取消置顶需对应 RPC 命令。
2. **第三行右侧徽标与 top 行辅助图标**：从 shell 投影 `terminals` / `subagents` / `pullRequest` /
   `issues` / `agents` / `hostPressure`，统一用 12–14pt + `gap-1.5` + `secondary-label` 渲染，
   并给行加 `-mr-0.75 pr-0.75` 留白。
3. **草稿状态**：在 `AppState` 引入 composer 草稿映射（对应上游 `composerDraftStore`），
   有草稿时卡片底色 `warning/4 hover:warning/8`、top 行首部 12pt `SquarePenIcon warning-foreground`，
   并在 status slot hover 组里提供 `Discard draft`（14pt `XIcon`）。
4. **Settle / Snooze 悬停按钮组**：接对应 RPC 命令后，把 status slot 改为「标签 ↔ 操作组」原位替换
   （`absolute right-0 opacity-0` + `group-any-hover`，菜单打开期间保持按钮可见），
   按钮规格为 `Discard draft` 14pt `XIcon`、`Snooze` 12pt `ClockIcon` /
   `AlarmClockFilledIcon`（Woke + `info-foreground`）、`Settle` 14pt `CheckIcon` + "Settle"。

## 参考

- 视觉对照截图：`tmp/proof/head.png`（我们的）、桌面端 Electron 实拍见
  `docs/t3code/browser-inspection.md`。
- 未解决的 grain 亮度差异见 `docs/issues/surface-grain-brightness.md`。
