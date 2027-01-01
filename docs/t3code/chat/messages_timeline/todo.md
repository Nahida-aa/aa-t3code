# MessagesTimeline（时间线）对齐清单

上游基准见 [components.md](./components.md)，总览见上层
[../components.md](../components.md) 与 [../todo.md](../todo.md)。
按 t3code 的 `TimelineEntry → MessagesTimelineRow → 行组件 → 滚动定位` 顺序推进。

## 已完成

- [x] 术语与分层确认：chat 内消息滚动区 = `timeline`（时间线），
      thread = 会话实体；本目录覆盖 `MessagesTimeline` 主时间线。
- [x] 首层纯逻辑派生 `t3_shared::timeline`：`TimelineRowKind` 11 类、
      `derive_timeline_rows`（沿用服务端 `position` 顺序、对重复/空
      `source_item_id` 追加 `-N` 后缀去重、streaming、连续用户消息分组标记）、
      稳定 `turn-item-{id}` dom_key（视图与 proof 共用）。
- [x] 分类渲染首层 `chat/timeline.rs`：用户右对齐气泡、助手无卡片正文（rune-kit Markdown）、
      过程卡片、计划高亮卡、系统提示居中、错误 destructive 语义、`Streaming…`；
      连续用户消息 4 / 16 / 8pt 间距与 6 / 14pt 气泡圆角。
- [x] 空会话态 `DraftHeroHeadline`（`chat/draft_hero.rs`）与 `ScrollSpec::stick_bottom()`。
- [x] 左侧轮次导航 `chat/timeline_minimap.rs` + `t3_shared::timeline` 纯几何逻辑；
      跳转限定在 `timeline` 视口内。
- [x] proof 覆盖：`--scene timeline-demo` 全部 11 类行标签、顺序、minimap 位置与标记；
      `--minimap-hover` / `--minimap-preview` 交互断言（悬停展开条宽、
      预览气泡；注意不含点击跳转的 `TIMELINE_MINIMAP_TARGET_OFFSET` 与键盘导航）。

## 待对齐

### 1. 数据模型与行派生

- [x] 两段派生首层：`TimelineEntry`（`Message`/`ProposedPlan`/`Work`/`Event`，
      对应上游 `session-logic.ts:112` 中服务端可见的 4 种）、
      `MessagesTimelineRowContent`（`Message`/`ProposedPlan`/`Work`/`WorkToggle`/`Event`）、
      `project_timeline_entries` / `derive_messages_timeline_rows`，
      以及接入 UI 的 `derive_grouped_timeline_rows`（含 `toolCallVisibility` 过滤、
      连续工具调用折叠为 `WorkToggle`、按组展开）。单测 +
      `--timeline-demo` / `--timeline-tool-call-visibility` / `--timeline-work-toggle` proof。
- [ ] `TimelineEntry` 其余 4 种本地输入 kind（`html-render` / `home-widget` /
      `sent-message` / `mcp-app`）与 `WorkLogEntry` 完整字段、
      `useIncrementalTimelineEntries` 增量投影、`resolveThreadSwitchTimeline`。
- [ ] `MessagesTimelineRowContent` 其余 14 种：`worktree-setup` / `work-live` /
      `working` / `thinking` / `viewed-images` / `turn-fold` / `attempt-fold` /
      `context-compaction` / `assistant-meta` / `event` 细分 /
      `html-render` / `sent-message` / `home-widget` / `mcp-app`，
      并带 `historyEndOrdinal`。
- [ ] 行状态稳定复用：`computeStableMessagesTimelineRows` / `sameRowsInput`
      / `useTimelineRows` 缓存，流式更新不重建整行；Labs `foldBackgroundUpdates`。
- [x] `toolCallVisibility` 接线：`t3_shared::timeline::timeline_row_hidden_by_tool_call_visibility`
      （对齐 `work-log/presentation.ts:534-549`），`chat::mod::chat_view` 按
      `chat_prefs.tool_call_visibility` 过滤行；单测 + `--timeline-tool-call-visibility` proof。
      注：上游 `hideSuccessful` 依赖 `toolLifecycleStatus` 与失败指示，本客户端
      `TurnItem` 尚无该字段，故暂按所有可隐藏工具调用类行处理；失败为独立 `Error` 行。
- [ ] `deriveRevertTurnCountByUserMessageId`、`timelineRowHistoryEndOrdinal`、
      `turnDetail` / `nextTurnDetailAnnouncement` 无障碍播报。

### 2. 行组件与交互

- [x] 用户消息行附件 chip 与 steer 标签首层：`TurnItem::UserMessage` 补
      `attachments: Vec<ChatAttachment>` / `input_intent`，`t3_shared::timeline`
      的 `format_attachment_size` / `lone_image_frame_size` /
      `attachment_chip_label` / `is_steer_intent` / `continues_steer` 与单测；
      `chat/timeline.rs` 渲染 Steer 标签、图片/文件/未知附件 chip。
      新增 `--scene timeline-attachments` + `--timeline-attachments` proof。
- [ ] 附件预览缩略图/视频播放、上下文 chips（`@file` 等）与
      `continuesSteer` 按连续消息折叠显示。
- [x] 助手消息行作者/复制首层：`MessageAuthorHeading` 语义（无可见作者文字，
      a11y 名 `T3 Code`）、`assistant-meta` 复制按钮（`Copy` → `Copied` 1.5s）
      与 `resolve_assistant_message_copy_state`（非空、非流式、终端回复才显示），
      单测 + `--timeline-assistant-meta` proof。
- [ ] `TimelineAssistantRows` 其余细节：Markdown 引用 chip、
      代码块复制与 diff/终端/命令输出面板（`TimelineWorkEntryRow`）。
- [x] `WorkToggle` 折叠开关首层：`hidden_count` / `summary` / 展开条目与
      点击切换（上游 `TimelineWorkGroupRows` 的 `work-toggle` 核心）；
      默认折叠连续工具调用。
- [x] `Working for …` / `Worked for …` 计时首层：`ProjectedTurnItem` /
      `TimelineRow` 补 `created_at_ms`，`t3_shared::timeline` 新增
      `format_whole_seconds_duration` / `working_for_label` / `worked_for_label`
      与单测；流式助手行显示 `Working for Xs`，折叠工作项摘要附加
      `· Worked for Xs`。新增 `--scene timeline-timers` proof。
- [ ] `TimelineWorkGroupRows` 其余细节：`hasFailure` / thought 预览、
      `work-live` 活跃组、`You stopped after …` 接入停止命令。
- [ ] 系统/生命周期行：`TimelineSystemDivider`、`V2LifecycleRow`、
      `TimelinePendingApprovalRow`、`TimelineOverlays`、`context-compaction` 行。
- [ ] 消息操作菜单、选中工具栏、引用/朗读/从此处阅读、停止流式与复制快照。

### 3. 滚动与定位

- [x] `TimelineFollow` 纯状态机与基础接线：`t3_shared::timeline` 的
      `TimelineFollow` / `TimelineFollowEvent` / `initial_timeline_follow` /
      `transition_timeline_follow` / `navigation_releases_follow` /
      `CHAT_TIMELINE_ANCHOR_OFFSET`；`AppState::timeline_follow` 由
      `observe_timeline_scroll` 的 `ScrollPos::source`（Direct/Momentum）
      驱动，`stick_bottom` 仅在 Following 时开启，minimap 跳转释放跟随；单测覆盖。
- [x] `apply_timeline_navigation` 纯逻辑（组合 `navigation_releases_follow` +
      `transition_timeline_follow`）与单测；Rune 侧按 `ScrollSource::Direct` /
      `Momentum` + 偏移方向映射 wheel/scroll，按 `on_key` 映射 KeyUp/KeyDown，
      minimap 跳转映射 command；`scroll_margin(24)` 落地
      `CHAT_TIMELINE_ANCHOR_OFFSET` / `TIMELINE_MINIMAP_TARGET_OFFSET`。
- [ ] `TimelineNavigation` 的 pointer 滚动条判定与 touch 独立事件（Rune
      `ScrollSource::Direct` 未细分 pointer/touch，当前按方向近似）。
- [x] `observe_timeline_run`（对齐 `timelineScrollAnchoring.ts:10-35`）与
      `remember_timeline_position`（100 项上限、`live_follow_enabled`）纯逻辑 + 单测；
      `AppState::select_thread` 统一切线程入口，保存旧线程滚动位置/释放态，
      切回时恢复 `TimelineFollow`；`observe_timeline_scroll` 按 `ScrollPos::source`
      驱动状态转移。
- [ ] 新轮次锚定尚未接到实时命令流（`observe_timeline_run` 纯逻辑已就绪，
      但本客户端暂无 `runId` / `messageId` 的观测输入），
      `CHAT_TIMELINE_ANCHOR_OFFSET = 24` 尚未作用于 `scroll_into_view_in`；
      `row_id` / `offset_within_row` 的细粒度位置恢复尚未实现（当前按 `scroll_offset`）。
- [ ] `useTimelinePositionRestore` / `useTimelineRewind` / `timelineScrollTarget`；
      `TimelineMinimap` 的 `TIMELINE_MINIMAP_TARGET_OFFSET = 24` 与键盘导航
      （明细见上层 `components.md` §4.1）。

### 4. 特殊会话形态

- [ ] 只读/分享/访客会话：`ReadOnlyThreadTimeline`、
      `GuestShareControls`、`ChatGptSharingControl`、`LinkedThreadPage` / `SideThreadPane`。
- [ ] MCP 与 HTML 嵌入：`McpAppFrame`、`HtmlRender`、`home-widget`。
- [ ] 后台工作与子线程审批：`BackgroundWorkDetails`、`ChildThreadApprovals`、
      `NativeChildWorkDialog`、`QueuedRunsControl`。

### 5. 验证门槛

- [ ] 每条行为改动补 `t3_shared` 纯逻辑单测与对应 `--script` proof 断言
      （见上层 `components.md` §6），`just check` + `just prove` 全绿。
