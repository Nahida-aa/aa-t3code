# 终端 UI 组件与交互

事实源包归属（上游目录层级）：
- 渲染后端独立包 `@t3tools/terminal-ghostty`：
  [surface.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/terminal-ghostty/src/surface.ts)
  （导出 `GhosttyTerminalSurface`）、`core.ts`、`renderer.ts`、`runtime.ts`、`keyCodes.ts`、
  `links.ts`、`host.ts`、`vendor/`（两份 WASM）与 `fonts/`；见 [capabilities.md](./capabilities.md) §2。
- `apps/web/src/components/` **顶层**的 thread 级面板（与 `components/chat/` 是兄弟，不在 chat 内）：
  [ThreadTerminalDrawer.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/ThreadTerminalDrawer.tsx)
  （聊天画布下方抽屉，导出 `TerminalViewport` 与 `terminalThemeFromApp`）、
  [PersistentThreadTerminals.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/PersistentThreadTerminals.tsx)
  （右面板持久化终端 `PersistentThreadTerminalDrawer` / `PersistentThreadTerminalPanel`）。
- `apps/web/src/components/chat/` 内的编排与行组件：
  [ChatTerminalDrawers.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/ChatTerminalDrawers.tsx)
  （由 `ChatView.tsx:4945` 挂载，把顶层 `PersistentThreadTerminalDrawer` 接进聊天视图）、
  [ShellCommandBlock.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/ShellCommandBlock.tsx)、
  [TerminalContextInlineChip.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/TerminalContextInlineChip.tsx)、
  [ComposerPendingTerminalContexts.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/chat/ComposerPendingTerminalContexts.tsx)。
- 其他复用 surface 的入口：
  [settings/ProviderAuthTerminal.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/ProviderAuthTerminal.tsx)、
  [settings/SettingsFontPreviews.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsFontPreviews.tsx)、
  [onboarding/WelcomePage.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/onboarding/WelcomePage.tsx:112)（导入 `TerminalViewport`）。
- 交互纯逻辑：[useThreadTerminalActions.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/terminal/useThreadTerminalActions.ts)、
  [terminalInputWriter.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/terminal/terminalInputWriter.ts)、
  [closingTerminals.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/terminal/closingTerminals.ts)、
  [cycleThreadTerminal.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/lib/cycleThreadTerminal.ts)、
  [terminalCloseConfirm.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/lib/terminalCloseConfirm.ts)、
  [terminalCloseShortcut.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/lib/terminalCloseShortcut.ts)、
  [revealThreadTerminal.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/lib/revealThreadTerminal.ts)、
  [terminalFocus.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/lib/terminalFocus.ts)、
  [projectScriptTerminal.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/lib/projectScriptTerminal.ts)。

配套规格：[data-model.md](./data-model.md)（契约与数据模型）、
[capabilities.md](./capabilities.md)（client-runtime 状态机与 Ghostty 渲染后端）、
[todo.md](./todo.md)（对齐清单）。

本客户端现状：`crates/t3_contracts`、`crates/t3_client`、`crates/t3_ui` 均**尚无 terminal
RPC 契约、运行时与终端视图**；上游按 `@t3tools/terminal-ghostty` 独立承载渲染后端，本客户端
若新增终端 crate 应遵循同一分层（见 [todo.md](./todo.md)）。`grep terminal` 仅命中 `provider_setup.rs` 的 provider auth
终端、`supervisor.rs` 的 `is_terminal()` 状态判定，以及
`connection/session_permissions.rs:48-55` 的 `terminal:read` / `terminal:operate` 权限文案。

## 1. 入口与形态

| 入口 | 文件 | 形态 |
| --- | --- | --- |
| thread 级终端抽屉（`components/` 顶层） | `ThreadTerminalDrawer.tsx`（2335 行） | 聊天画布下方抽屉，支持水平/垂直分屏、新终端、切换、关闭确认；导出 `TerminalViewport` 与 `terminalThemeFromApp` |
| 右面板持久化终端（`components/` 顶层） | `PersistentThreadTerminals.tsx` | `PersistentThreadTerminalDrawer` / `PersistentThreadTerminalPanel`，按 thread + 环境隔离；与抽屉终端按 `panelTerminalIds` 去重；由 `chat/ChatTerminalDrawers.tsx` 接进 ChatView |
| 欢迎页 | `onboarding/WelcomePage.tsx:112` | 复用 `TerminalViewport` |
| 时间线命令输出（`components/chat/`） | `ShellCommandBlock.tsx`、`ChatTerminalDrawers.tsx` | 命令执行行的终端输出与关联抽屉 |
| 终端上下文（`components/chat/`） | `TerminalContextInlineChip.tsx`、`ComposerPendingTerminalContexts.tsx` | 行内 chip 与 composer 待处理终端上下文导入 |
| 设置预览 | `settings/ProviderAuthTerminal.tsx`、`SettingsFontPreviews.tsx` | 复用 `GhosttyTerminalSurface` 做认证终端与字体预览 |

`PersistentThreadTerminalDrawer` 的权限由 `useEnvironmentScope(threadRef.environmentId,
AuthTerminalOperateScope)` 决定；`terminalUiStateStore` 按 thread 保存抽屉开关，
`rightPanelStore` 保存右面板 `surfaces` 中的 `terminal` 项及其 `terminalIds`。

## 2. 启动位置与标签

- 启动目录由 `resolveTerminalWorktreePath`（`ChatView.logic.ts`）、
  `useThreadWorkspace`、`useProject`、`useComposerDraftStore` 的草稿线程、
  以及 `projectScriptTerminal.ts` 的脚本运行覆盖上下文 `PersistentTerminalLaunchContext`
  共同决定；`projectScriptRuntimeEnv` 生成 `runtimeEnv`。
- 标签通过 `resolveTerminalSessionLabel(terminalId, summary, messages)` 解析
  （`@t3tools/shared/terminalLabelsCopy`），抽屉与右面板共用同一结果。

## 3. 抽屉交互与快捷键

- 快捷键标签由调用方传入：`toggleShortcutLabel`、`splitShortcutLabel`、
  `splitVerticalShortcutLabel`、`newShortcutLabel`、`closeShortcutLabel`；
  由 `ResolvedKeybindingsConfig` 解析。
- `cycleThreadTerminal`：在可见终端间循环；
  `revealThreadTerminal`：打开抽屉并定位到指定终端；
  `focusTerminal` / `focusActiveDrawerTerminal` / `focusTerminalViewport`（`lib/terminalFocus.ts`）：
  在可操作权限且可见时把焦点交给终端 viewport。
- 关闭确认：`isTerminalCloseConfirmPending`、`preventTerminalCloseShortcut`、
  `preventRepeatedTerminalCloseShortcut`；`closingTerminalIds` 跟踪关闭中的终端，
  避免重复触发 close。
- 输入写队列：`createTerminalInputWriter(onIdle)` / `terminalInputWriter(key)` 把
  按键、粘贴与渲染器查询应答串行化后交给 client-runtime 的 `write` 命令
  （分块与括号粘贴见 [data-model.md](./data-model.md) §5）。

## 4. 终端视口能力（由 Ghostty surface 提供）

`TerminalViewport` 承载 `GhosttyTerminalSurface`，具备：

- 字体加载与 Nerd Font 符号回退、Canvas 绘制与 cell 网格测量；
- 光标闪烁、滚动条、鼠标选择（单击/双击/三击）、复制、滚轮与触摸滚动；
- URL / 路径链接提取与悬停（250ms）以及点击打开
  （`openTerminalLinkInPreview.ts`、`isTerminalUrl` / `resolveTerminalLinkTarget`）；
- 查找高亮与终端快捷键（键码映射见 [capabilities.md](./capabilities.md) §2）。

## 5. 与当前 Rust 客户端的关系

`docs/README.md` 与 [04-commands-and-diffs.md](/home/aa/repos/ade_ls/aa-t3code/docs/04-commands-and-diffs.md)
已把 terminal RPC 列为按需 RPC 之一，但契约、运行时与 UI 均未落地；
实现顺序见 [todo.md](./todo.md)。
