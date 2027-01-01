# opencode 终端实现本地参考（决策采纳）

本地源码：[opencode](/home/aa/repos/ai_ls/learn_ls/opencode) v2.7.0，Rune 桌面端终端。
**本客户端已决定采用此方案**作为 `crates/t3_terminal` 的 VT 后端路线；t3code server 的 RPC/事件契约事实仍以
[data-model.md](./data-model.md)、[capabilities.md](./capabilities.md) 为准。

## 1. 核心结论

opencode 不用 `alacritty_terminal`，也**不用 Ghostty WASM**，而是：

- **原生 `libghostty-vt` v1.4.0（commit `83fb95624b`）静态 C 库 + 受控 FFI**；
- **Rune `canvas()` 逐 cell 渲染**；
- **PTY 在服务端**，客户端通过 WebSocket 附着（`/api/pty`），与 t3code 的
  `terminal.open/attach/observe` 架构同构。

事实源：[crates/terminal/README.md](/home/aa/repos/ai_ls/learn_ls/opencode/packages/desktop/crates/terminal/README.md)、
[crates/terminal/src/lib.rs](/home/aa/repos/ai_ls/learn_ls/opencode/packages/desktop/crates/terminal/src/lib.rs)、
[features/terminal-surface/src/lib.rs](/home/aa/repos/ai_ls/learn_ls/opencode/packages/desktop/features/terminal-surface/src/lib.rs)。

## 2. 分层与模块

| crate / 模块 | 职责 |
| --- | --- |
| `crates/terminal`（[Cargo.toml](/home/aa/repos/ai_ls/learn_ls/opencode/packages/desktop/crates/terminal/Cargo.toml)） | 可嵌入 Rune 的 Ghostty-VT 核心：`VtCore`（native）/`WasmVtCore`（wasm32）、`connection.rs` 连接状态机、`persistent_pty.rs` PTY WebSocket worker、`types.rs` 快照与事件、`theme.rs` 色板、`ffi.rs` / `ghostty/` FFI 封装、`build.rs` 获取/构建 `libghostty-vt.a` |
| `features/terminal-surface` | Rune UI 层：`grid/paint.rs` 绘制、`grid/{cell,metrics,rows,pointer,hover_cache,...}`、分屏、shell 集成、find、links、paste guard、持久化、idle detach |
| `tools/terminal-wasm` | wasm32 独立的 `libghostty-vt` 引擎（`wasm32-freestanding`，无 SIMD），供 web 构建链接 |

**unsafe 纪律**（[lib.rs:4-7](/home/aa/repos/ai_ls/learn_ls/opencode/packages/desktop/crates/terminal/src/lib.rs:4)）：
`#![cfg_attr(not(target_arch = "wasm32"), deny(unsafe_code))]`，unsafe 只出现在 `ffi_fns`、`ghostty`
与 `inbox` 中单处 `polling::Poller::add`；`features/terminal-surface` 整体 `#![forbid(unsafe_code)]`。
注意我们 `crates/t3_ui` 是 `#![forbid(unsafe_code)]`，因此 FFI 必须隔离在 `crates/t3_terminal` 内。

## 3. 为什么选它（对 t3code server 场景的适配性）

1. **解析器语义与 server 完全一致**：t3code server 的 `terminalSequenceStateAfter` /
   `retainTerminalSnapshotHistory`（`apps/server/src/terminal/Manager.ts`）显式复刻 **libghostty-vt**
   的解析器状态机；选 `alacritty_terminal`/`vte` 需要额外做状态映射或放弃 `supportsSnapshotSequenceState`，
   而 `libghostty-vt` 天然对齐。
2. **已验证 Rune 可承载**：opencode 用 Rune `canvas()` + Ghostty cell 网格完成完整终端，
   直接消除了 [capabilities.md](./capabilities.md) 中「Rune 能否承载终端渲染」的未决风险。
3. **PTY 归属同构**：opencode 的 `persistent_pty.rs` 头部明确：「server owns the grid: the emulator
   only takes the canonical size it announces, and it answers terminal queries itself, so the emulator's
   replies are dropped」。t3code 同样由 server 持有 PTY 并处理查询串（`sanitizeTerminalHistoryChunk` /
   `recordOmittedQueries`），可直接照搬其「snapshot 恢复 + 后续流回放 + 尺寸帧 + 丢弃本地查询应答」结构。
4. **跨目标**：native 链接静态 `libghostty-vt.a`，wasm32 由 `tools/terminal-wasm` 的独立模块承载，
   符合我们多客户端（桌面/web）分层要求。

## 4. 需要落地的工程点

- `build.rs` 获取 `libghostty-vt.a` 的策略：opencode 用 SHA256 校验的官方 tarball + Zig 0.17.0 构建 +
  机器级缓存，支持 `GHOSTTY_VT_LIB` 离线覆盖。我们可直接借鉴其缓存与离线覆盖设计，避免每次全量构建。
- `VtCore` 的安全封装（RAII handle、`NonNull` 不跨线程、`!Send`/`!Sync`），把 unsafe 关在
  `crates/t3_terminal` 内。
- `TerminalSnapshot` / `RenderedCell` / `TerminalTheme` / `VtEvent` 等纯数据类型与 FFI 解耦，
  供 `t3_ui` 与 proof 使用。
- Rune 侧渲染：参考 [features/terminal-surface/src/grid/paint.rs](/home/aa/repos/ai_ls/learn_ls/opencode/packages/desktop/features/terminal-surface/src/grid/paint.rs)
  与 `grid/`，但以 `t3_ui::theme` 的色板与 `Kit` 为样式源，不引入 opencode-i18n / rune-knobs。

## 5. 与其他方案的对照

| 方案 | VT 后端 | 渲染 | 与 t3code server 解析器状态对齐 | 结论 |
| --- | --- | --- | --- | --- |
| opencode（本方案） | native `libghostty-vt` v1.4.0 FFI | Rune `canvas()` | 天然一致 | **采纳** |
| t3code web 上游 | `ghostty-vt.wasm` | HTML Canvas 2D | 天然一致 | web 端若需对齐可参考 |
| ELYTerminal / zed | fork 的 `alacritty_terminal` | GPUI `canvas()` | 需状态映射或关闭 `supportsSnapshotSequenceState` | 仅作结构参考，见 [elyterminal-reference.md](./elyterminal-reference.md) |
