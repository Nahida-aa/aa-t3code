# 聊天区对齐清单

上游基准见 [components.md](./components.md)。按上游 `ChatView` / `MessagesTimeline` /
`ChatComposer` / `TimelineMinimap` 的实际结构逐项核对。

## 已完成

- [x] 居中聊天 lane（`comfortable` 768 / `wide` 1024 / `full` 不限）与双侧 gutter，
      宽度设置走 `UiPrefs.chat_width` 与 `settings/appearance/interface.rs` 唯一入口。
- [x] 时间线行纯逻辑派生 `t3_shared::timeline`（11 种 `TimelineRowKind`、稳定 `turn-item-{id}`、
      streaming 与连续用户消息分组标记）。
- [x] 时间线分类渲染首层（用户右对齐气泡、助手无卡片正文、过程卡片、计划高亮卡、
      系统提示居中、错误 destructive 语义、Streaming 状态、rune-kit Markdown）。
- [x] 左侧轮次导航条 `timeline_minimap`（48pt gutter 阈值、24×2pt 标记、点击
      `scroll_into_view`、激活轮次高亮），纯几何逻辑在 `t3_shared`。
- [x] 底部单行 `composer` 与 `send`，通过 `t3_client::commands::send_user_message` 发送。
- [x] proof 覆盖：`--scene timeline-demo` 验证全部 11 类行标签、顺序、minimap 位置与标记。

## 待对齐 / 已完成项

- [ ] **空会话态 `DraftHeroHeadline`**：上游 `DraftHeroHeadline.tsx:78` 显示项目选择、
      欢迎文案与快捷入口；当前仅一行提示「选择一个线程，时间线将在 subscribeThread 快照到达后显示」。
- [ ] **Composer 完整形态**：上游 `ChatComposer.tsx` 包含多行富文本、附件/图片/语音、
      模型与 effort 选择、斜杠命令菜单、权限/配额/审批横幅、队列与 stash；
      当前仅单行纯文本 + `Send`。
- [ ] **消息行交互与富展示**：上游 `MessagesTimeline.tsx` 含工作项折叠/展开、
      Markdown 文件/线程/引用 chip、代码块复制、diff/终端/命令输出面板、
      消息操作菜单、选中工具栏、流式停止与复制快照。
- [ ] **滚动与定位**：上游 `pageScrollController.ts` / `TIMELINE_MINIMAP_TARGET_OFFSET`
      支持 stick-bottom、新消息跟随、轮次定位偏移；当前 `ScrollSpec { stick_bottom: false }`
      且 minimap 跳转仅调用 `scroll_into_view`。
- [ ] **minimap 完整交互**：上游 `TimelineMinimap.tsx` 有 `TIMELINE_MINIMAP_MIN_ITEMS = 2`
      阈值、前后导航按钮、指针 hover 预览与精细指针模式限制；当前只有标记点击。
- [ ] **连续用户消息视觉收紧**：`TimelineRow` 已派生 `grouped_with_previous/next`，
      但 `timeline.rs` 尚未消费这两个字段。

## 明确不实现（已决策跳过）

以下上游聊天区能力依赖尚未接入的协议/业务能力或属于非必要交互，当前明确跳过，不建占位 UI：

- **分享/访客/只读会话**：`GuestShareControls`、`ChatGptSharingControl`、
  `ReadOnlyThreadTimeline`、`ReadOnlyComposerBar`、`LinkedThreadPage` / `SideThreadPane`；
  依赖 guest share 与 linked thread 协议。
- **MCP / 画布 / 语音 / 自动化**：`McpAppFrame`、`McpSignIn*`、
  `ChatCanvas`、`GlobalVoiceInputIndicator`、`ThreadAutomationsPanel`；
  依赖对应 server 能力与富媒体渲染。
- **背景工作与子线程审批**：`BackgroundWorkDetails`、`ChildThreadApprovals`、
  `NativeChildWorkDialog`、`QueuedRunsControl`；依赖后台会话与审批流协议。
- **详情卡与 PR/Issue 行**：`ThreadDetailsPanel` / `ThreadDetailsPrRow` /
  `ThreadDetailsIssueRows`；依赖 GitHub 集成数据。
