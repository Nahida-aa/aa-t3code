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

- 纯逻辑：`derive_timeline_minimap_items`、`timeline_minimap_rail_height`、
  `timeline_minimap_mark_top`，间距 `TIMELINE_MINIMAP_ITEM_SPACING = 8.0`、
  最大轨道高 `TIMELINE_MINIMAP_MAX_HEIGHT = 360.0`（均在 `t3_shared`）。
- 显示条件：`items.len() >= MIN_ITEMS`（`2.0`，上游 `TIMELINE_MINIMAP_MIN_ITEMS`）
  且 `side_gutter >= PERSISTENT_GUTTER`（`48.0`，上游 `TIMELINE_MINIMAP_PERSISTENT_GUTTER`，
  见 `MessagesTimeline.logic.ts:347`）。
- 几何：命中区 `hit_left = 32.0`（`TIMELINE_MINIMAP_HIT_STRIP_LEFT`）、
  `hit_width = min(40.0, gutter_w - 32.0)`（`TIMELINE_MINIMAP_HIT_STRIP_MAX_WIDTH`），
  导航按钮仅在 `hit_width >= 14.0`（`NAVIGATION_REACH`）时显示；每条标记高
  `MARK_HEIGHT = 2.0`、命中区高 `MARK_HIT_HEIGHT = 12.0`，`radius(1)`。
- 默认态与悬停态（对齐 `TimelineMinimap.tsx:358-376`、`MessagesTimeline.logic.ts:432-447`）：
  未悬停时 `activeIndex = null` → `activeDistance = null`，所有条落到
  `scale-x-[0.333]` 的最小宽度 7.992pt（`TIMELINE_MINIMAP_IDLE_STRIP_WIDTH`）
  与 `muted/25`，无高亮；`active_idx` 仅用于 prev/next 导航的当前轮次。
  鱼眼只在指针悬停轨道时生效：`on_hover_change` 清空 `s.timeline_minimap_hover`，
  `on_pointer_move_local` 按 `resolveTimelineMinimapIndexFromPointer` 的进度四舍五入
  换算出悬停索引，再以该索引为中心逐级展开（纯逻辑在
  `t3_shared::timeline::timeline_minimap_strip_width`：24 / 16.008 / 10.008 / 7.992pt），
  并按 `timeline_minimap_strip_alpha` 随条宽比例线性递进（0.60 / 0.425 / 0.294 / 0.25）。
  上游 `after:bg-foreground/55` 的 in-view 高亮依赖视口滚动位置追踪，尚待接入。
- 交互：每条 `timeline-minimap-mark-{idx}` 为 `role("button")`，
  `.label(mark_label(item))` 取用户正文前 80 字 + 助手正文前 120 字；
  轨道上下为 `timeline-minimap-prev` / `timeline-minimap-next`（`CHEVRON_UP` / `CHEVRON_DOWN`，
  16pt `p.fg.alpha(0.9)`，禁用时 `0.25`），对齐上游 `NAVIGATION_PLACEMENT`：
  箭头中心位于条左侧 +4pt（`left-1 -translate-x-1/2`），与轨道两端各距 6pt，
  和非选中条左缘对齐；`hit_width >= 14` 时才显示。点击设置 `s.timeline_minimap_active`
  并 `tx.scroll_into_view_in("timeline", 目标行 dom_key)`；标记条 key 为
  `timeline-minimap-bar-{idx}`。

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
- `--timeline-demo` 场景未选中线程，标题栏当前标题为回退文案 `New Thread`；
  面包屑据此断言无项目段（见 `check_tree.py` 全局断言）。
