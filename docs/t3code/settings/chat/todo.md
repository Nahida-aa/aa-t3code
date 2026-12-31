# Settings → Chat 对齐清单

对照基准：[components.md](components.md) 与上游
[SettingsPanels.tsx:1345](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:1345)
的 `ChatSettingsPanel`。当前实现：`crates/t3_ui/src/settings/chat/`（待接线）。

## 1. 数据模型与持久化

- [ ] `crates/t3_contracts/src/settings.rs` 补齐 Chat 相关 `UnifiedSettings` 字段及默认值：
      `composerRichTextEnabled` (`true`)、`sendShortcut` (`"enter"`)、
      `followUpBehavior` (`"steer"`)、`sideThreadOpenTarget` (`"panel"`)、
      `fileLinkOpenTarget` (`"dialog"`)、`showSkillsInSlashMenu` (`true`)、
      `toolCallVisibility` (`"showAll"`)、`openThreadsAtLastUserMessage` (`false`)、
      `screenReaderAnnouncements` (`"status"`)、`screenReaderWindowTitle` (`false`)；
      缺失字段按上游 `withDecodingDefault` 回退，写 `updateSettings` 时保持 camelCase。
- [ ] 设备偏好 `resizeImageAttachments`（默认 `true`）单独持久化到宿主本地状态，
      对应上游 `localStorage["t3code.resizeImageAttachments"]`，不写入 server settings。
- [ ] 设置作用域：`ChatSettingsPanel` 使用 `useScopedSettings` /
      `useUpdateScopedSettings`，范围句与 `settings/mod.rs::settings_scope_sentence` 共用。
- [ ] 纯逻辑（放 `t3_shared`）：`sendShortcut` 选项文案（`<mod>` 按平台 `⌘`/`Ctrl`）、
      `followUpBehavior` 说明文案随 `sendShortcut` 变化、`sideThreadOpenTarget` 说明文案、
      `toolCallVisibility` / `screenReaderAnnouncements` 值域与标签顺序。

## 2. 页面结构与区块

- [ ] 唯一入口 `SettingsNavSection::Chat`（`"/settings/chat"`，标题 `Chat`），
      加入 `NAV_GROUPS`，并把 `shows_settings_scope` 纳入 Chat（上游 `SettingsPageContainer`
      统一渲染范围句）。
- [ ] `composer.rs`：Composer 段（`Rich text composer`、`Send shortcut`、
      `Resize image attachments`、折叠的 `AdvancedSettings` 内 `Show skills in slash menu`）。
- [ ] `Follow-ups` 段：`Follow-up behavior`（`Queue` / `Steer`）。
- [ ] `Subagents and side chats` 段：`Open subagents and side chats in`（`Side panel` / `Main view`）。
- [ ] `File links` 段：`Open file links in`（`Dialog` / `Side panel`）。
- [ ] `Opening threads` 段：`Open threads at your last message`。
- [ ] `Activity` 段：`Tool calls in chat`（`Show all` / `Hide successful` / `Hide all` / `Zen`）。
- [ ] `Screen reader` 段：`Screen reader announcements`（`Status only` / `Status and messages` / `Everything`）
      与 `Screen reader window title`。
- [ ] 每行 `SettingResetButton`：值偏离默认时显示，点击写回 `DEFAULT_UNIFIED_SETTINGS`。
- [ ] 设置搜索：`settingsSearch.ts` 的 11 个 Chat 设置项 id/标题/搜索词同步到 `section.search_terms`。

## 3. 行为接线

- [ ] `sendShortcut` 接入 GUI composer：Enter / `<mod>+Enter` 的发送与多行行为。
- [ ] `followUpBehavior` 接入 composer 发送态：agent 运行时 queue 与 steer 的选择。
- [ ] `resizeImageAttachments` 接入图片附件处理：最长边 2000px 缩放或保留原图（<=10 MB）。
- [ ] `openThreadsAtLastUserMessage` 接入会话打开时的滚动锚点。
- [ ] `toolCallVisibility` 接入时间线渲染（含 `Zen` 仅显示最终回答；审批/提问/错误始终显示）。
- [ ] `sideThreadOpenTarget` / `fileLinkOpenTarget` 接入点击打开位置（`<mod>`/中键反向）。
- [ ] `screenReaderAnnouncements` / `screenReaderWindowTitle` 为 a11y 预留（窗口标题需宿主支持）。

## 4. 测试 / proof / 文档门槛

- [ ] 纯逻辑单测：默认值、枚举值域、选项文案与说明文案随 `sendShortcut` 变化。
- [ ] proof 场景：打开 Chat 设置页 + 各 Select 切换 + 重置按钮；`check_tree.py` 断言不放宽既有项。
- [ ] 同步 `docs/07-official-client-development.md`、`.agents/repo-map.md`、
      `justfile` proof_cases、`scripts/proof/*.json`。
