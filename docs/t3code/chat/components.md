# 聊天区（Chat）组件细节

对照基准：本机 t3code 源码与 `t3_shared` 纯逻辑，全部为源码事实，不靠截图推算。

- 上游：
  [ChatView.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/ChatView.tsx:4235)、
  [MessagesTimeline.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/MessagesTimeline.tsx:1909)、
  [MessagesTimeline.logic.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/MessagesTimeline.logic.ts:341)、
  [TimelineMinimap.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/TimelineMinimap.tsx:193)、
  [ChatComposer.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/ChatComposer.tsx)、
  [DraftHeroHeadline.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/DraftHeroHeadline.tsx:78)。
- 本客户端：
  [chat/mod.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/chat/mod.rs)、
  [chat/timeline.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/chat/timeline.rs)、
  [chat/timeline_minimap.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/chat/timeline_minimap.rs)、
  [chat/composer.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/chat/composer.rs)、
  [t3_shared/src/timeline.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_shared/src/timeline.rs)、
  [app.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/app.rs:814)、
  [app.rs::scene_timeline_demo](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/app.rs:920)。

## 0. 视图树位置

`app::view` 中 `chat::chat_view` 是 `main` 的第二个子节点，位于 `titlebar` 之下（`app.rs:814-882`）：

```
root
├── sidebar
├── main
│   ├── titlebar            ← 34pt
│   └── chat::chat_view     ← 本页
├── right_panel
├── sidebar-control / resize rails / layer
```

## 1. `chat_view` 外壳（`chat/mod.rs`）

- 根 `chat-view`：`px(12)`（`CHAT_PAD = 12.0`）、`py(10)`、`gap(10)`、`grow(1)`、`min_h(0)`；
  背景沿用 `root` 的 `t.bg`。
- `shell-ready` 标记：`s.threads` 非空时渲染一个无视觉的 `el().key("shell-ready")`，
  proof 脚本用它等待 WS shell 快照真正到达，避免静态 UI 已可见但线程列表为空时继续点击。
  （早期版本曾用「项目 N · 线程 N · 时间线 N 项」诊断统计行承载该 key，上游 `ChatView`
  并无此行，已移除。）
- `chat-stage`：横向三段 `[左 gutter] [chat-width] [右 gutter]`，宽度由
  `main_width - CHAT_PAD * 2` 与 `s.chat_width` 决定：
  - `comfortable` → `lane_max = 768.0`
  - `wide` → `lane_max = 1024.0`
  - `full` → `lane_max = f32::MAX`
  - `lane_w = inner_w.min(lane_max)`，`side_gutter = (inner_w - lane_w) / 2`。
  - `s.chat_width` 由 `t3_shared::prefs::UiPrefs` 校验（仅允许上述三值，默认 `comfortable`），
    设置入口在 `settings/appearance/interface.rs` 的 `Chat width` 行。
- `chat-width`：居中纵向列，含 `content`（`grow(1)` + `timeline`）与 `composer`。
- 左 gutter 满足条件时渲染 `timeline_minimap`，否则 `el().w(side_gutter)` 占位。

## 2. 时间线行派生（`t3_shared/src/timeline.rs`）

纯逻辑在 `t3_shared`，视图不重复分类：

- `TimelineRowKind` 共 11 类，对齐上游 `TurnItem`：
  `UserMessage` / `AssistantMessage` / `Reasoning` / `ProposedPlan` / `TodoList` /
  `FileChange` / `CommandExecution` / `Notification` / `SystemNotice` / `Error` / `Other`。
- `TimelineRowKind::label()` 依次为 `You` / `Assistant` / `Thought` / `Plan` / `Todo` /
  `File change` / `Command` / `Notice` / `System` / `Error` / `Item`。
- `is_work()` 覆盖 `Reasoning | TodoList | FileChange | CommandExecution`（后续可折叠为 work group）；
  `is_message()` 覆盖 `UserMessage | AssistantMessage`。
- `derive_timeline_rows(&[ProjectedTurnItem])`：按 `position` 排序、去重 `source_item_id`、
  标记 `streaming` 与连续用户消息 `grouped_with_previous` / `grouped_with_next`。
- `TimelineRow::dom_key()` 统一生成 `turn-item-{id}`，并剥离 id 自带的 `turn-item:` / `turn-item-`
  前缀，避免双重前缀；视图与 proof 均使用该稳定 key，流式更新不重建整行。

## 3. `timeline` 渲染（`chat/timeline.rs`）

首个渲染层切片，对齐上游 `MessagesTimeline.tsx`：

- 容器 `timeline`：`px(4)`、`py(4)`、`grow(1)`、`min_h(0)`、
  `ScrollSpec::stick_bottom()`（跟随内容底部，新消息/流式行自动可见）。
- 空态渲染 `chat::draft_hero::draft_hero`（对齐上游 `DraftHeroHeadline.tsx:78-285`）：
  已选定项目（`s.project_scope` 或唯一项目）时显示 `What should we build in <project>?`，
  有项目未选定时显示 `Choose a project to start`，无项目时显示 `Add a project to start`；
  标题 30pt/400（`text-3xl`），项目名 30pt/500，次级行 `or start without a project` 为 14pt muted。
  项目名按钮 key `draft-hero-project` 设置 `s.projects_menu_anchor = "draft-hero-project"`
  并复用 `sidebar/header/projects_menu.rs` 的动态锚点；次级行调用 `select_project_scope(s, "all")`。
- 行底间距由 `row_bottom_pad()` 统一施加在行容器上（上游 `MessagesTimeline.tsx:2196-2218`）：
  连续用户消息（`UserMessage && grouped_with_next`）4pt、普通用户消息 16pt、其余 8pt；
  连续用户消息的气泡圆角收紧为 6pt（否则 14pt，对齐 `TimelineUserMessageRow.tsx:829-830`）。
- 按 `TimelineRowKind` 分支渲染（`row_el`）：
  | 行类型 | 布局与样式 |
  | --- | --- |
  | `UserMessage` | 整行 `justify_end`；气泡 `max_w(560)`、`px(14) py(10)`、`radius(14)`、`fill(p.card)` |
  | `AssistantMessage` | 无卡片正文，`gap(4)` + `row_header` + Markdown 正文 |
  | `Reasoning` | 低对比度紧凑卡片：`px(10) py(7)`、`radius(8)`、`fill(p.surface_raised)` |
  | `ProposedPlan` | 高亮卡片：`px(12) py(9)`、`radius(10)`、`border(1, p.accent.alpha(0.55))`、`fill(p.accent_surface)` |
  | `TodoList` / `FileChange` / `CommandExecution` | 工作项卡片：`px(10) py(7)`、`radius(8)`、`fill(p.card)` |
  | `Notification` | `px(12) py(8)`、`radius(8)`、`border(1, p.border)`、`fill(p.surface_overlay)` |
  | `SystemNotice` | 整行 `justify_center`，显示正文或 `label()`，`wrap()` |
  | `Error` | `px(12) py(8)`、`radius(8)`、`border(1, p.destructive.alpha(0.55))`、`fill(p.destructive.alpha(0.08))` |
  | `Other` | `px(10) py(7)`、`radius(8)`、`fill(p.card)` |
- `row_header`：`label()` + `gap(6)`；`streaming` 时追加 `Streaming…`（颜色同 label 或 `t.indicator`）。
- `content_el`：正文经 `rune_kit::Markdown::new(md).selectable(true).build(kit)` 渲染；
  空正文显示 `—`。代码围栏复用 rune-kit 的 diff/sh 高亮。

## 4. `timeline_minimap`（`chat/timeline_minimap.rs`）

对齐上游 `TimelineMinimap.tsx` 与 `MessagesTimeline.logic.ts`：

- 纯逻辑（均在 `t3_shared::timeline`）：`derive_timeline_minimap_items`、
  `timeline_minimap_rail_height(item_count, timeline_viewport_h)`（动态上限
  `max(64, timeline_viewport_h - 236)`，对齐 `max(4rem, calc(100% - 14.75rem))`）、
  `timeline_minimap_mark_top`、`timeline_minimap_mark_count` / `timeline_minimap_mark_index`
  （5pt 最小间距合并 strip）、`timeline_minimap_current_index`、`timeline_minimap_turn_in_view`、
  `timeline_minimap_strip_width` / `timeline_minimap_strip_alpha`、`timeline_minimap_preview_text`。
- 聊天列边距与 lane 宽度（对齐 `index.css:171, 2670-2678, 3002-3016`）：
  `chat_pad` 在视口 `>= 640pt` 时为 `48`（`sm: 3rem`），手机档为 `12`（`0.75rem`）；
  lane 上限 comfortable `736`（`46rem`）、wide `1152`（`72rem`）、full 不限。
  `side_gutter = chat_pad + (inner_w - lane_w) / 2` 对齐上游
  `lane.left - viewport.left`（`MessagesTimeline.tsx:1391-1393`），因含 `chat_pad` 基线，
  桌面端不会因窗口稍窄就消失；`side_gutter.round() >= 48` 为常驻档
  （`resolveTimelineMinimapHasPersistentGutter`）。
- 显示条件：`items.len() >= MIN_ITEMS`（`2`，上游 `TIMELINE_MINIMAP_MIN_ITEMS`）即挂载；
  常驻档直接显示，非持久档（`side_gutter.round() < 48`）默认 `opacity-0`，
  仅指针悬停命中区时淡入（对齐 `TimelineMinimap.tsx:204, 328-330`）。
  本端 `sidebar-resize` 手柄跨过 `main_x` 右缘约 7.5pt，故窄档命中区右移 8pt
  以避开手柄（上游手柄在命中区右侧）。
- 几何：minimap 以 `.absolute(0,0)` 挂在 `chat-view` 内、位于滚动容器之外，
  painted 层从聊天列左缘起算；持久档命中区 `left = 32`、
  `hit_width = min(40.0, side_gutter - 32)`（`resolveTimelineMinimapHitStrip`），
  非持久档 `left = 8`、`hit_width = min(8.0, side_gutter - 8)`；
  导航按钮仅在 `hit_width >= 14.0`（`NAVIGATION_REACH`）时显示；每条标记高
  `MARK_HEIGHT = 2.0`、命中区高 `MARK_HIT_HEIGHT = 12.0`（以条中心上下各扩 5pt），`radius(1)`。
  导航箭头中心在条左 +4pt，上下箭头距轨道（高度 `rail_h`）两端各 6pt，
  与条条中心距离同为 6pt（对齐 `bottom/top-[calc(100%+6px)]`）。
- 默认态与悬停态（对齐 `TimelineMinimap.tsx:358-376`、`MessagesTimeline.logic.ts:432-447`）：
  未悬停时 `activeIndex = null` → `activeDistance = null`，所有条落到
  `scale-x-[0.333]` 的最小宽度 7.992pt（`TIMELINE_MINIMAP_IDLE_STRIP_WIDTH`）
  与 `muted/25`，无高亮；`current_idx` 由 `in_view` 首个可见轮次、点击轮次或最后一轮决定。
  鱼眼只在指针悬停轨道时生效：`on_hover_change` 清空 `s.minimap.hover`，
  `on_pointer_move_local` 按 `resolveTimelineMinimapIndexFromPointer` 的进度四舍五入
  换算出悬停索引，再以该索引为中心逐级展开（24 / 16.008 / 10.008 / 7.992pt）。
  底色为离散两档（`muted/60` 激活、`muted/25` 其余），视口内轮次再叠加
  `foreground/55` 前景高亮（`data-in-view`）。
- 悬停预览气泡（`TimelineMinimap.tsx:394-417`）：绘制在 `layer` 上避免被 gutter 裁切，
  `pin(main_x + 32, bubble_top)`、`w(320)`、`radius(12)`、`p(12)`、
  `surface_overlay/0.8` + `backdrop_blur(12)` + `border(1, p.border/0.65)` + `shadow`；
  气泡为 `block` 垂直布局：用户正文 14pt/500 单行截断在上，助手正文
  14pt/400 最多 3 行在下（有助手正文时按 63pt 高居中，单行时按 41.5pt 高居中，
  对齐 `-translate-y-1/2`）；两行文本经 `timeline_minimap_preview_text` 去常见
  Markdown markup（强调、行内代码、链接目标、标题/引用前缀、围栏标记）、折叠空白
  并截断到 1500 字。
- 交互：每条 `timeline-minimap-mark-{idx}` 为 `role("button")`，
  `.label(mark_label(item))` 取用户正文前 80 字 + 助手正文前 120 字；
  轨道上下为 `timeline-minimap-prev` / `timeline-minimap-next`（`CHEVRON_UP` / `CHEVRON_DOWN`），
  20pt 按钮配 12pt icon、默认图标 `opacity(0)`，轨道或箭头悬停时淡入，
  当前悬停箭头且可用时填充 `p.hover`；箭头中心位于条左侧 +4pt
  （`left-1 -translate-x-1/2`），与轨道两端各距 6pt。点击设置 `s.timeline_minimap_active`
  并 `tx.scroll_into_view_in("timeline", 目标行 dom_key)`；标记条 key 为
  `timeline-minimap-bar-{idx}`。
- in-view 追踪：`observe_turn_visibility` 通过 `on_layout_tx` 记录每个用户行矩形，
  `observe_timeline_scroll` 记录滚动视口矩形与偏移；`timeline_minimap_turn_in_view`
  按轮次跨越到下一个用户行的区间与视口相交判定，避免 `on_intersection` 在
  headless 下不触发的问题。

### 4.1 与上游尚未对齐的样式细节

逐项对照 `TimelineMinimap.tsx` / `MessagesTimeline.tsx` / `MessagesTimeline.logic.ts` 的**剩余**差异：

1. **过渡动画与 focus 环**（`TimelineMinimap.tsx:328-330, 340-345, 368, 494-495`）：
   上游箭头显隐、strip 的 `scale-x`/`opacity` 与非持久 gutter 淡入均为 150ms CSS 过渡；
   轨道 focus 有 `ring-2 ring-inset ring-ring/70`，箭头 `focus-visible` 有 `ring-2 ring-inset ring-ring`。
   本地为即时切换，无过渡动画与 focus ring。
2. **非持久 gutter 的指针/焦点细节**（`TimelineMinimap.tsx:204, 328-330`）：
   上游用 `[@media(pointer:fine)]:block` 限定精细指针，并在 `hoveredControl === null &&
   focus === null` 时 `opacity-0`。本地已实现 8pt 命中区与悬停淡入档位；
   未区分粗指针设备，且键盘 focus 触发淡入尚未接入。
3. **跳转目标偏移与键盘导航**（`MessagesTimeline.logic.ts:343`、`TimelineMinimap.tsx:250-299`）：
   上游 `TIMELINE_MINIMAP_TARGET_OFFSET = 24` 为跳转留导航箭头余量，
   轨道支持 ArrowUp/ArrowDown/Home/End/Escape 与 `step()`。
   本地跳转未加 24pt 偏移，仅支持指针点击与按钮导航。
4. **绘制/命中分层与文本处理**（`TimelineMinimap.tsx:104-121, 198-233, 315-324`、
   `timelineMinimapItems.ts:260-313`）：上游把命中区 `createPortal` 进 `scrollNode`、
   绘制层留在滚动容器外，避免 macOS 滚动回弹连带拖动；命中按钮用
   `before:-inset-y-1` 上下各扩 4pt，并支持 `passThrough` 拖拽穿透与 `onMouseButtonsReleased`
   释放兜底。预览文本经 `resolveTimelineMinimapPreview` 用 Markdown HAST 还原纯文本与
   chip/引用/composer 上下文；本地为单层绘制、固定 12pt 命中区，`timeline_minimap_preview_text`
   已覆盖常见 Markdown 语法与空白折叠，但尚未解析 HAST/chip/citation 等结构化节点。

## 5. `composer`（`chat/composer.rs`）

对齐上游 `ComposerSurface.tsx` / `ComposerPrimaryActions.tsx`：

- 容器 `composer-surface`：`px(8) py(8)`、`gap(8)`、`items_end`、`radius(16)`（`rounded-2xl`）、
  `border(1, p.border)`、`fill(t.card)`。
- 输入框 `composer`：`text_input(&s.composer, ...)`，字体走
  `theme::ui_font_slot(TextStyle::new(s.font_size_prompt as f32, 400.0), FontSlot::Prompt)`，
  `grow(1)`、`padding(8)`、`radius(12)`、`color(t.text)`、
  placeholder「输入消息并发送…」、`label("Message")`，`on_edit` 写回 `s.composer`。
  默认多行（Rune `text_input` 默认行为，上游同样支持 Shift+Return 换行）；
  `on_submit(submit_message)` 绑定普通 Return 提交。
- 发送按钮 `send`：`px(14) py(8)`、`radius(999)`（pill）、`role("button")`、`label("Send")`。
  `can_send = !s.composer.text.trim().is_empty() && s.handle.is_some() && s.selected_thread.is_some()`：
  可发送时 `fill(t.indicator)` + 文字 `t.bg` + `on_press(submit_message)`；
  否则 `fill(p.border.alpha(0.4))` + 文字 `t.text_secondary`，不挂回调。
- `submit_message(s, _)`：取 `s.composer.text.trim()`，要求 `s.handle`、`s.selected_thread`
  存在且文本非空；清空输入与光标，使用 `t3_client::commands::new_command_id()` 生成
  `command_id` / `message_id`，通过 `handle.dispatch_command(t3_client::commands::send_user_message(...))`
  发送，并把 `s.status` 置为「已发送命令 {command_id}」。

## 6. proof 覆盖

- `--script` 全局（`check_tree.py`）：`composer` 为 `textbox`、`send` 为 `button`、
  `composer-surface` 为 16pt 圆角容器；`--settings` 等模态下背景会话的 `composer` 仍存在。
  `--composer-send-enabled` 输入文本后断言 `send` 从禁用填充变为 `t.indicator` 可发送态。
- `--scene timeline-demo`（`app.rs::scene_timeline_demo` + `check_tree.py:1363-1399`）：
  预置 11 条覆盖全部 `TimelineRowKind` 的 `TurnItem`，验证：
  - `turn-item-demo-{user,assistant,user-2,thought,plan,todo,file,command,notice,system,error}`
    全部存在且纵坐标递增；
  - `Assistant` / `Thought` / `Plan` / `Todo` / `File change` / `Command` / `Error` / `Streaming…`
    标签与「帮我检查 timeline 渲染」正文渲染；
  - `timeline-minimap` 位于 `timeline` 左侧、不越过侧边栏分割线（x ≥ 255），
    `timeline-minimap-mark-0` / `mark-1` 自上而下排列且不越过聊天 lane 左缘。
- `--new-thread` 全局断言 `draft-hero` / `draft-hero-project` 与 `Choose a project` 文案；
  `--draft-hero-project-picker` 断言点击 hero 项目名打开 `projects-menu-content`，
  复用同一 Projects 菜单（动态 anchor）。
- `--timeline-demo` 场景额外断言 `timeline-minimap-prev` / `next` 为 button，
  未悬停时全部为最小宽度 7.992pt（`scale-x-[0.333]`）且均为 `muted/25`；
  箭头中心相对条左缘 +4pt、与轨道两端各距 6pt。
- `--minimap-hover`（`scripts/proof/minimap_hover.json`）移动指针到 `timeline-minimap-rail`，
  断言悬停时鱼眼从最小宽度展开到 24pt 激活条且高亮随条宽递进。
- `--minimap-preview`（`scripts/proof/minimap_preview.json`）悬停首个条条，断言预览气泡
  两行垂直排列且同 x、第一行是用户提问、第二行是去 Markdown 的助手回复。
- `--minimap-medium`（`--size=900x760`）断言窗口缩小到 900pt 时 minimap 仍常驻（持久 gutter、
  条条可见、导航箭头存在、条条左缘为主列 +32pt）；`--minimap-narrow`（`--size=600x760`）
  断言手机档回落非持久悬停淡入（命中区保留、箭头隐藏、悬停后条条与预览气泡淡入）。
- `--timeline-demo` 场景未选中线程，标题栏当前标题为回退文案 `New Thread`；
  面包屑据此断言无项目段（见 `check_tree.py` 全局断言）。
