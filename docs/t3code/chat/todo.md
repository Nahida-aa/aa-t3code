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
- [x] 连续用户消息视觉收紧：`timeline.rs` 消费 `grouped_with_previous/next`，
      按上游 `MessagesTimeline.tsx:2196-2218` 调整行底间距（4 / 16 / 8pt）与气泡圆角（6 / 14pt）。
- [x] 滚动与定位基础：`timeline` 使用 `ScrollSpec::stick_bottom()` 跟随新消息；
      minimap 跳转走 `tx.scroll_into_view_in("timeline", ...)` 限定在会话视口内。
- [x] 左侧轮次导航条 `timeline_minimap`（48pt gutter 阈值、`MIN_ITEMS = 2`、24×2pt 标记、
      `timeline-minimap-prev/next` 导航按钮、激活轮次高亮），纯几何逻辑在 `t3_shared`。
- [x] 空会话态 `DraftHeroHeadline`：`chat/draft_hero.rs` 居中显示
      `What should we build in <project>?` / `Choose a project to start` / `Add a project to start`，
      项目选择器复用 `projects_menu`（动态 anchor `s.projects_menu_anchor`），
      次级行 `or start without a project` 清除项目范围。
- [x] Composer 基础形态：`composer-surface` 16pt 圆角卡片 + 边框、多行输入
      （Return 提交 / Shift+Return 换行）、pill 形 Send 按钮随可发送态切换填充，
      通过 `t3_client::commands::send_user_message` 发送。
- [x] proof 覆盖：`--scene timeline-demo` 验证全部 11 类行标签、顺序、minimap 位置与标记；
      `--new-thread` / `--draft-hero-project-picker` 验证空会话态与项目选择器；
      `--composer-send-enabled` 验证 Send 可发送态。

## 待对齐

- [ ] **Composer 完整形态**：上游 `ChatComposer.tsx` 包含附件/图片/语音、
      模型与 effort 选择、斜杠命令菜单、权限/配额/审批横幅、队列与 stash。
- [ ] **消息行交互与富展示**：上游 `MessagesTimeline.tsx` 含工作项折叠/展开、
      Markdown 文件/线程/引用 chip、代码块复制、diff/终端/命令输出面板、
      消息操作菜单、选中工具栏、流式停止与复制快照。
- [ ] **minimap 剩余样式与交互细节**（明细见 `components.md` §4.1）：
      指针悬停预览气泡（`dropdown-glass`、`w-80`、`rounded-xl p-3`、用户正文单行 + 助手 3 行）、
      导航箭头 hover/focus 显隐与 `data-pressed` 态（上游 20pt 按钮 / 12pt icon）、
      `data-in-view` 的 `foreground/55` 前景高亮与离散颜色档、`TIMELINE_MINIMAP_TARGET_OFFSET = 24`
      与滚动可见范围驱动的 `currentIndex`、轨道高度动态上限与 strip 合并
      （`resolveTimelineMinimapMarkCount`）、非持久 gutter 的精细指针淡入档位与 focus ring、
      绘制/命中分层与 `resolveTimelineMinimapPreview` 的 Markdown 纯文本化。
      鱼眼变宽与渐进高亮已实现。
- [ ] **分享/访客/只读会话**：`GuestShareControls`、`ChatGptSharingControl`、
      `ReadOnlyThreadTimeline`、`ReadOnlyComposerBar`、`LinkedThreadPage` / `SideThreadPane`。
- [ ] **MCP / 画布 / 语音 / 自动化**：`McpAppFrame`、`McpSignIn*`、
      `ChatCanvas`、`GlobalVoiceInputIndicator`、`ThreadAutomationsPanel`。
- [ ] **背景工作与子线程审批**：`BackgroundWorkDetails`、`ChildThreadApprovals`、
      `NativeChildWorkDialog`、`QueuedRunsControl`。
- [ ] **详情卡与 PR/Issue 行**：宽度足够时内联自动打开、外部点击不关闭、窄屏退化为 popover、
      标题栏 `SquareMenuIcon` 切换、Environment/Workspace 分区、
      分支/PR/Issue/Lineage 行与 `Choose what to show` 显示项菜单（16 项与默认值对齐上游，
      即时切换并持久化）已落地；Agent tasks（从真实 `todo_list` 派生）、Project scripts、
      Usage limits 与 Context window 已按上游纯逻辑接入；仍需接入 `ThreadDetailsPanel` 的
      变更/Git actions、开发服务器、机器负载等块，以及块拖拽重排。
