# ELYTerminal 本地参考（Rust + GPUI 终端实现）

本地克隆：[ELYTerminal](/home/aa/repos/ui_ls/learn_ls/ELYTerminal)（MIT，GPUI 0.3 + Ely 组件，Rust 1.100，v0.2.12）。
这是**独立于 t3code 上游的另一套终端实现，仅作本地结构对照**，不是 t3code 契约事实源；
t3code 的 RPC/状态机事实仍以 [components.md](./components.md)、[data-model.md](./data-model.md)、
[capabilities.md](./capabilities.md) 为准。本客户端最终**采纳 opencode 的 `libghostty-vt` 方案**，
见 [opencode-terminal-reference.md](./opencode-terminal-reference.md)；本文件保留用于对照纯 Rust VT 路径与
`alacritty_terminal` fork 情况。

## 1. 为什么值得参考

t3code 上游渲染后端是 `@t3tools/terminal-ghostty`（Ghostty VT 的 WASM + Canvas 2D），
而本客户端是 Rune GUI；Rune 能否承载 WASM/Canvas 尚未论证（见 [capabilities.md](./capabilities.md) §3）。
ELYTerminal 提供了一条**纯 Rust 终端栈**的对照路径，可直接评估「不依赖 WASM」的可行性：

- VT 解析与网格用 `alacritty_terminal = 0.26`（patch 到 ELY 的 fork），而不是 Ghostty WASM；
- 渲染用 GPUI `canvas()` 按 cell 绘制（`src/term/paint.rs`），不是 HTML Canvas；
- 许可 MIT，盒线与按键编码沿用 Ghostty 代码（`LICENSE-GHOSTTY`），字体/主题资产各自 MIT/OFL。

## 2. 关键模块地图

入口 `src/term/mod.rs`，`TerminalView` 在 [view.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/view.rs)
（`TerminalEvent` 枚举 `Title / Folder / Bell / Shows / Ended / Exited / Dragged / Focused`，`BLINK = 600ms`）。

| 模块 | 文件 | 职责 |
| --- | --- | --- |
| PTY 与事件循环 | [pty.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/pty.rs) | `Pty` / `Launch` / `Listener` / `PtyEvent` / `Events`；`alacritty_terminal::event_loop`，字段含 cwd、env、shell 集成 |
| 网格绘制 | [paint.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/paint.rs) | `Look`（font/icons/cjk/cell/baseline/descent/cursor 色）、`grid()` 用 `canvas()` 逐行绘制 |
| 帧与墨迹 | [frame.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/frame.rs)、[ink.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/ink.rs) | 帧快照与 cell 样式抽象，绘制与状态分离 |
| 输入/键码 | [input.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/input.rs)、[keys.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/keys.rs) | 键编码、IME 组合文本（preedit）、清屏/查找/重置等动作 |
| 鼠标/指针/滚轮 | [mouse.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/mouse.rs)、[pointer.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/pointer.rs)、[wheel.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/wheel.rs) | 鼠标模式、点击命中、滚动 |
| 选择/链接/查找 | [tap.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/tap.rs)、[links.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/links.rs)、[find.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/find.rs) | 文本选择、URL/路径链接、查找高亮 |
| 字体 | [fonts.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/fonts.rs) | `MONO` / `ICONS` / `load_font` |
| 图形/剪贴板/通知 | [graphics.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/graphics.rs)、[clipboard.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/clipboard.rs)、[notify.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/notify.rs) | kitty 图形协议、OSC 5522 剪贴板、OSC 9/777/99 通知 |
| Shell 集成/状态 | [shell.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/shell.rs)、[status.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/status.rs)、[prompts.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/prompts.rs) | zsh/bash/fish/PowerShell 集成、OSC 133 标记、OSC 7501 状态 |
| 滚动条/缩放 | [scrollbar.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/scrollbar.rs)、[zoom.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/zoom.rs) | 滚动条与字号缩放 |

## 3. 可借鉴的设计点

1. **PTY 与渲染分离**：`Pty` 通过 `futures::channel::mpsc::unbounded` 推 `PtyEvent` 给 `TerminalView`，
   `Listener` 实现 `alacritty_terminal::event::EventListener`。我们这边 PTY 在 server 侧，
   客户端只收 `TerminalEvent` 流，因此可直接复用「事件流 → 帧快照 → 绘制」的分离结构。
2. **`Frame` / `Ink` / `Look` 三层快照**：把网格内容与显示样式（字体、cell 尺寸、主题色）解耦，
   方便把上游 `GhosttySnapshot` / `GhosttyTheme` 映射成我们的内部类型。
3. **cell 尺寸拟合窗口**：[cells.rs](/home/aa/repos/ui_ls/learn_ls/ELYTerminal/src/term/cells.rs) 处理
   「按 cell 数定窗口尺寸」的收敛（2s settle、3 次重试）。对应上游 `terminalGridSize` / `measureGhosttyCell`。
4. **IME 组合文本**：`TerminalView.marked: Option<String>` 直接画在光标处，避免输入法预编辑丢失。
5. **键码与鼠标模式**：可作为 Rune 侧键盘/鼠标映射的交叉校验源（与上游 `keyCodes.ts` 对照）。

## 4. 不可直接照搬的部分

- **PTY 本地启动**：ELYTerminal 自己 `spawn` 本地 PTY（`unix.rs` / `win32.rs` / ConPTY）；
  我们的 PTY 由 t3code server 持有，客户端只走 `terminal.open/attach/write/resize` RPC，
  因此 `src/term/pty.rs` 的进程管理逻辑不适用，只需参考其事件解码与 `Launch` 参数语义映射。
- **GPUI 0.3 与 Ely 组件**：本客户端用 Rune（`rune` / `rune-kit`），API 不兼容；
  只能借鉴结构划分与纯逻辑，不能复用其 `canvas()` 绘制实现。
- **会话/分组/右侧文件与 Git 面板**：属于独立终端应用功能，不是 t3code 客户端范围。

## 5. 对我们 `crates/t3_terminal` 的启示

- crate 内部建议按 ELYTerminal 的轴切分：`cell/frame`（网格与样式）、`input`（键码与写队列）、
  `surface`（渲染后端 trait 与 Rune 实现），与 `alacritty_terminal` 或 Ghostty WASM 的选择解耦。
- 先用本目录判断「纯 Rust VT 解析 + Rune 绘制」是否可行，再决定是否还需要引入 Ghostty WASM；
  决策记录写回 [todo.md](./todo.md) §3 与 `docs/07-official-client-development.md`。
