# Settings → Chat 对齐清单

对照基准：[components.md](components.md) 与上游
[SettingsPanels.tsx:1345](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:1345)
的 `ChatSettingsPanel`。当前实现：`crates/t3_ui/src/settings/chat/`，
按上游 `SettingsSection` 拆分为 `composer.rs` / `follow_ups.rs` /
`subagents_and_side_chats.rs` / `file_links.rs` / `opening_threads.rs` /
`activity.rs` / `screen_reader.rs`，`mod.rs` 仅留共享构造与页面组合。

## 1. 数据模型与持久化

- [x] `crates/t3_shared/src/prefs.rs` 新增 `ChatSettingsPrefs`（11 字段），
      默认值对齐 `ClientSettingsSchema` / `DEFAULT_CLIENT_SETTINGS`；
      枚举值经 `validated()` 归一化到上游 `Schema.Literals` 值域，serde 使用 camelCase。
      这些是客户端本地设置，不写入 `server.updateSettings`；设备偏好
      `resizeImageAttachments` 同存 `UiPrefs.chat`（无状态目录与多端适配一致）。
- [x] `crates/t3_ui/src/app.rs`：`AppState.chat_prefs` 从 `UiPrefs.chat` 加载并经 `persist_ui` 写回。
- [x] `/settings/chat` 位于上游 `SETTINGS_DEVICE_ONLY_PATHS`，不显示范围句
      （`settings/mod.rs::shows_settings_scope` 对 Chat 返回 `false`）。
- [x] 纯逻辑放 `t3_shared::chat_settings`：`<mod>` 按平台 `⌘`/`Ctrl`、
      `followUpBehavior` 说明随 `sendShortcut` 变化、`sideThreadOpenTarget` 说明随当前值变化、
      各 Select 值域与标签顺序。

## 2. 页面结构与区块

- [x] 唯一入口 `SettingsNavSection::Chat`（`"/settings/chat"`，标题 `Chat`，
      `message-square-text` 图标），加入 `NAV_GROUPS` Preferences 组，
      `search_terms` 同步 `settingsSearch.ts` 的 11 项。
- [x] `composer.rs`：Composer 段（`Rich text composer`、`Send shortcut`、
      `Resize image attachments`、折叠的 `Advanced` 内 `Show skills in slash menu`）。
- [x] `Follow-ups` 段：`Follow-up behavior`（`Queue` / `Steer`）。
- [x] `Subagents and side chats` 段：`Open subagents and side chats in`（`Side panel` / `Main view`）。
- [x] `File links` 段：`Open file links in`（`Dialog` / `Side panel`）。
- [x] `Opening threads` 段：`Open threads at your last message`。
- [x] `Activity` 段：`Tool calls in chat`（`Show all` / `Hide successful` / `Hide all` / `Zen`）。
- [x] `Screen reader` 段：`Screen reader announcements`（`Status only` / `Status and messages` / `Everything`）
      与 `Screen reader window title`。
- [x] 每行复用 `settings::settings_row_with_reset` / `setting_reset_button`：
      值偏离默认时显示 `Undo2` 重置按钮，点击写回 `ChatSettingsPrefs::default()`。

## 3. 行为接线

- [x] `sendShortcut` 接入 GUI composer：Enter / `<mod>+Enter` 的发送与多行行为
      （`t3_shared::chat_settings::composer_requires_modifier` / `enter_submission_intent`
      + `t3_ui::chat::composer::composer_submit_key`；2026-12-31）。
- [x] `followUpBehavior` 接入 composer 发送态：agent 运行时 queue 与 steer 的选择
      （`resolve_composer_dispatch_mode` + `send_user_message_with_dispatch`；运行态暂以
      时间线 streaming 项近似，待活跃 `runId` / `phase` 投影后细化；2026-12-31）。
- [ ] `resizeImageAttachments` 接入图片附件处理：最长边 2000px 缩放或保留原图（<=10 MB）。
- [ ] `openThreadsAtLastUserMessage` 接入会话打开时的滚动锚点。
- [ ] `toolCallVisibility` 接入时间线渲染（含 `Zen` 仅显示最终回答；审批/提问/错误始终显示）。
- [ ] `sideThreadOpenTarget` / `fileLinkOpenTarget` 接入点击打开位置（`<mod>`/中键反向）。
- [ ] `screenReaderAnnouncements` / `screenReaderWindowTitle` 为 a11y 预留（窗口标题需宿主支持）。

## 4. 测试 / proof / 文档门槛

- [x] 纯逻辑单测：`t3_shared::prefs` 默认值/校验/serde，`t3_shared::chat_settings`
      选项文案与动态说明文案随 `sendShortcut` / 当前值变化。
- [x] proof 场景 `scripts/proof/settings_chat.json` + `justfile` `settings_chat`
      + `scripts/check_tree.py --settings-chat`：全部 8 段、11 设置项、默认值与重置按钮行为之外
      的结构断言（既有断言未放宽）。
- [x] 同步 `docs/07-official-client-development.md`、`docs/08-ui-parity-review-checklist.md`。
