# MessagesTimeline（时间线）组件与数据模型

术语：t3code 把 chat 区域内展示消息与工作项的滚动区叫 **timeline（时间线）**；
`thread`（会话/线程）是侧边栏里的整条对话实体，`timeline` 是该 thread 内部按时间顺序展开的行。
UI 上通常不显示「时间线」标题；无障碍/测试里出现过 `aria-label="Message timeline"`、
`aria-label="Timeline"`、`aria-label="Side chat timeline"`。
本目录只覆盖主时间线，不含 composer 与 minimap 的完整样式细节（见上层
[components.md](../components.md) §3–§4）。

上游事实源（均为本机源码，不靠截图推算）：

- [MessagesTimeline.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/MessagesTimeline.tsx:406)、
  [MessagesTimeline.logic.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/MessagesTimeline.logic.ts:581)、
  [ThreadTimeline.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/ThreadTimeline.tsx:19)、
  [session-logic.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/session-logic.ts:75)、
  [timelineViewport.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/timelineViewport.ts:299)、
  [timelineScrollAnchoring.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/timelineScrollAnchoring.ts:10)、
  [useTimelineFollow.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/useTimelineFollow.ts:213)、
  [useTimelineRows.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/useTimelineRows.ts:53)、
  [TimelineUserMessageRow.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/TimelineUserMessageRow.tsx)、
  [TimelineAssistantRows.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/TimelineAssistantRows.tsx)、
  [TimelineWorkGroupRows.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/TimelineWorkGroupRows.tsx)、
  [TimelineWorkEntryRow.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/TimelineWorkEntryRow.tsx)、
  [TimelineMinimap.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/TimelineMinimap.tsx)。

本客户端事实源：

- [crates/t3_shared/src/timeline.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_shared/src/timeline.rs)、
  [crates/t3_ui/src/chat/timeline.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/chat/timeline.rs)、
  [crates/t3_ui/src/chat/mod.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/chat/mod.rs)、
  [crates/t3_ui/src/chat/timeline_minimap.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/chat/timeline_minimap.rs)。

## 1. 两段派生：TimelineEntry → MessagesTimelineRow

上游把时间线数据分成两层，不要把服务端 turn item 直接当行渲染：

1. **输入条目 `TimelineEntry`**（`session-logic.ts:112`）：从 `visibleTurnItems` +
   `nodes` + `messages` 投影出的时间顺序条目，8 种 kind：
   `message`（含 `projectedItem`、`optimistic`）、`proposed-plan`、`html-render`、
   `home-widget`、`sent-message`、`mcp-app`、`work`（`WorkLogEntry`）、`event`
   （`OrchestrationV2ProjectedTurnItem`）；公共尾部字段 `attempt?` / `historyOrdinal?`。
   `ThreadTimeline.tsx` 通过 `useIncrementalTimelineEntries` 增量维护该数组，
   并用 `resolveThreadSwitchTimeline` 在切线程时保留上一条已就绪时间线避免闪空。
2. **渲染行 `MessagesTimelineRow`**（`MessagesTimeline.logic.ts:581`）：
   `deriveMessagesTimelineRows(input, resolve)` 把 `TimelineEntry` 归并为 19 种行内容
   （`MessagesTimelineRowContent`），外层再带 `continuesWorkLog` / `historyEndOrdinal`：

   | `kind` | 含义 |
   | --- | --- |
   | `worktree-setup` | 工作树准备状态（可 `embedded`） |
   | `work` | 折叠后的一组 `WorkLogEntry`（`groupedEntries`） |
   | `work-live` | 当前活跃工作分组（`expanded`/`active`/可选 `thought`） |
   | `working` | 忙碌行，可带运行 agents 数量与 `compacting` |
   | `thinking` | 思考行（`label`/`groupId`/`expanded`） |
   | `work-toggle` | 工具调用折叠开关（`hiddenCount`/`summary`/`summaryKind`/`hasFailure`） |
   | `viewed-images` | 折叠工具组上方仍保留的已查看图片 |
   | `turn-fold` / `attempt-fold` | 轮次/尝试折叠行 |
   | `context-compaction` | 上下文压缩行（`tokenCounts`/`active`/`compacted`/`failed`） |
   | `message` | 用户或助手消息（`message`/`projectedItem`/`groupedWithNext`/`groupedWithPrevious`/`continuesSteer`/`assistantMetaBelow`/`revertTurnCount`） |
   | `assistant-meta` | 从消息下移的助手元信息/复制按钮行 |
   | `event` | 单个 turn item 事件（`projectedItem`/`subagents`/`agentDisclosure`/`stoppedBy`） |
   | `proposed-plan` | 计划卡片 |
   | `html-render` / `mcp-app` | 内嵌 HTML / MCP 应用 |
   | `sent-message` | 已发送但尚未落库的本地消息 |
   | `home-widget` | 首页小组件 |

   其中 `toolCallVisibility` 通过 `workEntryHiddenByToolCallVisibility` 控制工作项可见性；
   `foldBackgroundUpdates`（Labs）会在新回复替换旧后台更新时折叠之。
   `stableMessagesTimelineRows` / `computeStableMessagesTimelineRows` 按 `id` 复用行状态，
   流式更新只重建受影响行；`useTimelineRows.ts` 以 `timelineEntries` 数组身份做缓存键。

本客户端当前对应：`t3_shared::timeline::TimelineRowKind` 共 11 类
（`UserMessage` / `AssistantMessage` / `Reasoning` / `ProposedPlan` / `TodoList` /
`FileChange` / `CommandExecution` / `Notification` / `SystemNotice` / `Error` / `Other`）。
注意这 11 类直接枚举 `TurnItem`；为渐进对齐上游两层模型，现另提供
`project_timeline_entries`（`TimelineEntry`：`Message` / `ProposedPlan` /
`Work` / `Event`）与 `derive_grouped_timeline_rows`（按 `toolCallVisibility`
过滤，并把连续的 `FileChange` / `CommandExecution` 折叠为 `WorkToggle`
行，`hidden_count` / `summary` / 点击展开子行），由 `chat_view` 实际使用。
`derive_timeline_rows(&[ProjectedTurnItem])` 仍是扁平基线：沿用服务端
`position` 顺序，对重复或空的 `source_item_id` 追加 `-N` 后缀去重，
标记 `streaming` 与连续用户消息 `grouped_with_previous`/`grouped_with_next`，
`TimelineRow::dom_key()` 统一为 `turn-item-{id}`（剥掉 id 自带前缀）。
与上游两层模型的差距见 `todo.md`。

## 2. 行组件与视觉细节（上游）

- `MessagesTimeline.tsx:1940-2010`：视口为 `TooltipScrollDismissArea` 包 `LegendList`，
  容器类名 `messages-timeline-scroll`、tabIndex `-1`、`data-workspace-focus-default`、
  `initialScrollAtEnd={!findActive && citationRequest === null && !opensAwayFromEnd}`。
  查找高亮、引用选择工具栏、时间线底部留白（`previewEndInset`）都挂在这一层。
- `TimelineUserMessageRow.tsx` / `.logic.ts`：用户气泡右对齐、连续用户消息间距
  4 / 16 / 8pt 与圆角 6 / 14pt（`MessagesTimeline.tsx:2196-2218`），
  文件/图片/视频 chip（`LONE_IMAGE_MIN_SIDE_PX = 24`、`LONE_VIDEO_LIMITS`）、
  附件与 steer 标签（`continuesSteer` 时仅在首条显示）。
  本客户端已实现附件 chip（`name · 2 KB` / `name · 1.5 MB`）、steer 标签与
  `format_attachment_size` / `lone_image_frame_size` / `continues_steer` 纯逻辑，
  尚无缩略图与视频预览。

- 计时文案（用户指出 t3code 会显示 `Working for …` / `Worked for …`）：
  上游 `TimelineWorkGroupRows.tsx:421` 的 `Working for <WorkingTimer />`
  与 `MessagesTimeline.logic.ts:1655-1666` 的 `Worked for {duration}` /
  `You stopped after {duration}`，时长格式来自
  `@t3tools/shared/orchestrationTimingCopy.ts:22-47`（`<60s` 为 `Ns`，
  否则 `Nm Ns` / `Nh Nm Ns`）。本客户端按 `created_at_ms` 在流式助手行显示
  `Working for Xs`、折叠工作项显示 `· Worked for Xs`；上游按服务器时钟
  `toServerClock(environmentId, Date.now())` 校准，本地用主机时钟近似。
- `TimelineAssistantRows.tsx` / `turnDetailAnnouncement.ts`：每个助手消息的
  `MessageAuthorHeading`（`sr-only` 的 `T3 Code`）、`assistant-meta` 复制按钮、
  流式状态、turn detail 无障碍播报（`turnDetail` / `nextTurnDetailAnnouncement`）。
  本客户端已实现 sr-only 作者名与 `assistant-meta` 复制按钮（`Copy` → `Copied`），
  尚无 turn detail 播报与引用 chip。
- `TimelineWorkGroupRows.tsx` / `TimelineWorkEntryRow.tsx` / `TimelineWorkEntryRow.logic.ts`：
  工具组折叠展开、`workEntryCommandDescription`、`buildToolCallExpandedBody`、
  `sliceThoughtPreviewSource`、`workToneIconClassName`、终端/diff/命令输出面板。
- `TimelineSystemDivider.tsx`（`New session` 等系统分隔）、
  `TimelinePendingApprovalRow.tsx`、`V2LifecycleRow.tsx`、`TimelineOverlays.tsx`。

本客户端 `chat/timeline.rs` 的首层分类渲染：用户右对齐气泡（`max_w(560)`、
`px(14) py(10)`、`radius(14)`）、助手无卡片正文（rune-kit Markdown）、
过程卡片（`Reasoning`/`TodoList`/`FileChange`/`CommandExecution`）、
计划高亮卡、系统提示居中、错误 destructive 语义、`row_header` 的 `label()` +
`Streaming…`。

## 3. 滚动与定位

上游把「是否跟随底部」做成显式状态机，而不是每次渲染都强制滚到底：

- `timelineViewport.ts:299-360`：`TimelineFollow = { mode: "following" } |
  { mode: "released", atEnd: boolean }`；`navigationReleasesFollow` 按导航来源
  （wheel / key / pointer / touch / scroll / command）决定是否释放跟随；
  `initialTimelineFollow(followEnd)`、`transitionTimelineFollow(state, event)`
  处理 `navigated` / `followEnd` / `reachedEnd` / `leftEnd`。
- `timelineScrollAnchoring.ts`：`observeTimelineRun` 判断何时需要把新轮次锚定到
  `anchorMessageId`；`CHAT_TIMELINE_ANCHOR_OFFSET = 24`（对齐标题栏渐隐高度）；
  `TimelineScrollMode = "following-end" | "anchoring-new-turn" | "free-scrolling"`；
  `rememberTimelinePosition` / `readTimelinePosition` 按 threadKey 记忆滚动位置。
- `useTimelineFollow.ts`、`useTimelinePositionRestore.ts`、`useTimelineRewind.ts`、
  `timelineScrollTarget.ts`：跟随、恢复、回退与跳转目标计算。

本客户端已在 `t3_shared::timeline` 落地 `TimelineFollow` /
`TimelineFollowEvent` / `initial_timeline_follow` / `transition_timeline_follow` /
`navigation_releases_follow` / `CHAT_TIMELINE_ANCHOR_OFFSET` 的纯逻辑与单测；
`AppState::timeline_follow` 由 `observe_timeline_scroll` 按 Rune
`ScrollPos::source`（Direct/Momentum 视为用户输入）驱动，`ScrollSpec.stick_bottom`
仅在 Following 时开启，minimap 跳转释放跟随。
`AppState::select_thread` 是切线程唯一入口，保存旧线程的 `scroll_offset` /
跟随态并在切回时恢复（`remember_timeline_position` 100 项上限）；
`toolCallVisibility` 已按 `timeline_row_hidden_by_tool_call_visibility`
接入 `chat_view` 的派生行过滤。
`scroll_margin(CHAT_TIMELINE_ANCHOR_OFFSET)`（24pt）已作用于时间线视口，
minimap 跳转与锚定复用该 reveal inset；`apply_timeline_navigation` 将
wheel/key/scroll/command 导航映射到 `TimelineFollow`，Rune 侧由
`ScrollSource::Direct`/`Momentum` + 偏移方向与 `on_key` 驱动。
尚无实时 run 锚定输入、`useTimelineRewind` 与 pointer 滚动条细分判定。

## 4. 与上游尚未对齐的清单

以 [todo.md](./todo.md) 为准；概括为：19 种行 kind 的完整派生、工作项折叠/展开与
工具输出面板、消息操作与引用/查找、滚动跟随状态机与位置恢复、只读/分享/子线程审批、
MCP 与 HTML 渲染嵌入。
