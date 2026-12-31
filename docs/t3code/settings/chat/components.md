# Settings → Chat 页面组件细节

对照基准：本机 t3code 源码
[SettingsPanels.tsx:1345](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:1345)
的 `ChatSettingsPanel`（路由 `_chat.settings.chat.tsx` → `/settings/chat`），
以及 `settingsSearch.ts` 的 Chat 设置项、[settings.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/settings.ts)
的 `UnifiedSettings` 默认值、`useResizeImageAttachments.ts`。以下均为源码事实。

## 0. 模块划分

上游 `ChatSettingsPanel` 由 8 个 `SettingsSection` 组成，本客户端对应
`crates/t3_ui/src/settings/chat/`（`composer.rs` 等按段拆分）：

| 上游段（行号） | 标题 | 设置项 id |
| --- | --- | --- |
| `subsection("composer")` (`:1364`) | Composer | `composer-rich-text`、`send-shortcut`、`resize-image-attachments`、`skills-in-slash-menu`（`AdvancedSettings` 折叠行，与前三行同属一张 `SettingsGroup` 卡片，非独立卡片） |
| `Follow-ups` (`:1480`) | Follow-ups | `follow-up-behavior` |
| `Subagents and side chats` (`:1525`) | Subagents and side chats | `side-thread-open-target` |
| `subsection("file-links")` (`:1590`) | File links | `file-link-open-target` |
| `Opening threads` (`:1611`) | Opening threads | `open-threads-at-last-user-message` |
| `subsection("activity")` (`:1667`) | Activity | `tool-call-visibility` |
| `subsection("screen-reader")` (`:1671`) | Screen reader | `screen-reader-announcements`、`screen-reader-window-title` |

`ChatSettingsPanel` 使用 `useScopedSettings` / `useUpdateScopedSettings`；
但 `/settings/chat` 在 `SettingsScopeSentence.tsx:66` 的 `SETTINGS_DEVICE_ONLY_PATHS` 内，
因此不渲染 「Applying settings for …」范围句（本客户端
`settings/mod.rs::shows_settings_scope` 对 Chat 返回 `false`）。
除 `resize-image-attachments` 为设备偏好外，其余 10 项属于 `ClientSettingsSchema`，
由宿主本地持久化（`UiPrefs.chat`），不写入 `server.updateSettings`。

## 1. Composer (`composer.rs`)

| 设置项 | 控件 | 值域/默认值 | 说明文案 |
| --- | --- | --- | --- |
| `composer-rich-text` | Switch | `true` | `Show formatted Markdown as you type.`；写 `composerRichTextEnabled`。 |
| `send-shortcut` | Select | `"enter"` / `"mod-enter-multiline"` / `"mod-enter"`，默认 `"enter"` | `Choose when Enter sends a prompt or inserts a new line`。`mod` 在 macOS 显示 `⌘`，其他平台显示 `Ctrl`；选项文案分别为 `Enter`、`<mod> + Enter for multiline prompts`、`<mod> + Enter always`。 |
| `resize-image-attachments` | Switch | `true` | **设备偏好**（`devicePreference`），存 `localStorage["t3code.resizeImageAttachments"]`，不进入 server settings。`Scale attached images to at most 2000px on the longest edge. Turn off to keep original dimensions up to 10 MB; some providers reject oversized images in long threads. Saved on this device.` |
| `skills-in-slash-menu` | Switch（`AdvancedSettings` 折叠内） | `true` | `Also include skills in the / command menu. Skills always appear when you type $.`；写 `showSkillsInSlashMenu`。 |

每行在值偏离 `DEFAULT_UNIFIED_SETTINGS` 时显示 `SettingResetButton`（`resetAction`），这是所有 Settings 面板共用的机制，详见 [reset-button.md](../reset-button.md)。

## 2. Follow-ups

- `follow-up-behavior`：Select，值域 `queue` / `steer`，默认 `steer`，显示 `Queue` / `Steer`。
- 说明文案随 `sendShortcut` 变化：
  - `mod-enter-multiline`：`Queue follow-ups while the agent runs or steer the current run. Press <mod> + Enter for single-line prompts or <mod> + Shift + Enter for multiline prompts to do the opposite for one message.`
  - `mod-enter`：`Queue follow-ups while the agent runs or steer the current run. Press <mod> + Shift + Enter to do the opposite for one message.`
  - `enter`：`Queue follow-ups while the agent runs or steer the current run. Press <mod> + Enter to do the opposite for one message.`
- 写 `followUpBehavior`；偏离默认时带重置按钮。

## 3. Subagents and side chats

- `side-thread-open-target`：Select，值域 `panel` / `main`，默认 `panel`，
  显示 `Side panel` / `Main view`。
- 说明文案随当前值变化：
  - `panel`：`Where a click opens a subagent, a side chat, or a thread on a linked environment. <mod>-click or middle-click opens it in the main view instead.`
  - `main`：`Where a click opens a subagent, a side chat, or a thread on a linked environment. <mod>-click or middle-click opens it in the side panel instead.`
- 写 `sideThreadOpenTarget`；`aria-label` 为 `Open subagents and side chats in`。

## 4. File links

- `file-link-open-target`：Select，值域 `dialog` / `panel`，默认 `dialog`，
  显示 `Dialog` / `Side panel`。
- 说明：`Where a click on a file in the chat opens it. The dialog leaves the side panel as it is.`
- 写 `fileLinkOpenTarget`；`aria-label` 为 `Open file links in`。

## 5. Opening threads

- `open-threads-at-last-user-message`：Switch，默认 `false`。
- 说明：`Show your last message at the top with the reply below it, instead of jumping to the end.`
- 写 `openThreadsAtLastUserMessage`。

## 6. Activity（`ToolCallVisibilityRow`）

- `tool-call-visibility`：Select，四项按 `ToolCallVisibility.literals` 顺序：
  `showAll` → `Show all`、`hideSuccessful` → `Hide successful`、`hideAll` → `Hide all`、
  `zen` → `Zen`；默认 `showAll`。
- 说明：`Hide the commands, edits, and searches agents run. Hide successful keeps failures. Zen shows only final answers. Approvals, questions, and errors always show.`
- 写 `toolCallVisibility`；`aria-label` 为 `Tool calls in chat`。

## 7. Screen reader

- `screen-reader-announcements`：Select，三项按 `ScreenReaderAnnouncements.literals` 顺序：
  `status` → `Status only`、`messages` → `Status and messages`、`everything` → `Everything`；默认 `status`。
  说明：`What a screen reader hears from the open thread: a turn starting, needing you, and ending. Status and messages adds what the agent writes before its last message. Everything adds each step.`
- `screen-reader-window-title`：Switch，默认 `false`。
  说明：`Start the window title with the thread's status, like Needs approval, and its name, so screen readers read them first when you switch apps. Taskbars, shared screens, and time trackers see it too.`
- 分别写 `screenReaderAnnouncements` / `screenReaderWindowTitle`。

## 8. 搜索与导航

`settingsSearch.ts` 中 `/settings/chat` 的 11 个设置项 id 与标题：

`composer-rich-text` / `Rich text composer`、`send-shortcut` / `Send shortcut`、
`resize-image-attachments` / `Resize image attachments`、`skills-in-slash-menu` / `Show skills in slash menu`、
`follow-up-behavior` / `Follow-up behavior`、`side-thread-open-target` / `Open subagents and side chats in`、
`file-link-open-target` / `Open file links in`、`open-threads-at-last-user-message` / `Open threads at your last message`、
`tool-call-visibility` / `Tool calls in chat`、`screen-reader-announcements` / `Screen reader announcements`、
`screen-reader-window-title` / `Screen reader window title`。
