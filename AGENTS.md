# aa-t3code Agent 指南

本仓库是**直连 t3code server 的多客户端项目**：Rune 原生桌面客户端（当前 `apps/desktop`）先落地，**web、CLI、移动端同为客户端**，初期目标是把各客户端做齐。Rune 本身支持 macOS/Windows/Linux、web(WASM)、iOS、Android，因此 Rune GUI 端可共享 `crates/t3_ui` 与应用库；CLI 不依赖 Rune。客户端运行时在 `crates/t3_client`，跨客户端纯逻辑/数据模型（偏好、主题色板、侧边栏宽度等）在 `crates/t3_shared`（默认不依赖文件系统；宿主文件持久化 `atomic_write` 由可选 `fs` feature 提供，仅桌面/CLI 等有文件系统的 app 开启，web/WASM 不得开启），各端的平台适配（状态路径、文件/存储、网络传输）通过各端 app 包与 target-specific 依赖/feature 隔离。日常主要由 agent 开发，因此把事实源、验证门槛与复用纪律写在这里；细节在 `.agents/`：

- `.agents/workflow.md` — 从读代码到提交的工作流原则、验证矩阵、失败处理
- `.agents/repo-map.md` — 分层/文件地图与每一层该去哪里查上游事实
- `.agents/conventions.md` — 代码约定与真实踩过的 AI 反模式
- `.agents/rune-kit-components.md` — rune-kit 已有组件清单、`Kit` 主题桥接与「不要重复造控件」规则

## 开工前

1. 先读本文件与任务相关的 `.agents/*.md`。
2. 改 UI / 设置页 / 侧边栏 / proof 前，**必读** [docs/08-ui-parity-review-checklist.md](docs/08-ui-parity-review-checklist.md)。
3. 涉及跨文件/跨 crate 重构或新增能力前，先读 [docs/README.md](docs/README.md) 定位对应主题文档；改完同步更新 [docs/07-official-client-development.md](docs/07-official-client-development.md) 决定日志。
4. 不靠猜：涉及 t3code / Rune 行为的判断，先读对应源码（路径见 `.agents/repo-map.md`）。已有文档可能与代码漂移，以当前源码与实际调用点为准。

## 不可协商的规则

- **好代码优先于最小 diff**：流程灵活但必须正确；接受并鼓励在需要时做重构级改动（跨文件、跨 crate、调整分层），不要为了少改而保留错误抽象、重复实现或临时补丁。范围由设计正确性决定，不由 diff 大小决定。
- **先找唯一入口再写第二份**：同类 UI 元素/选项/输入框/路径解析只能有一份构造器。新增或改样式前先 `grep` 所有同类出现位置，抽公共函数再改（详见 docs/08 §1 与 `.agents/conventions.md`）。
- **多客户端分层**：所有客户端共享 `crates/t3_contracts` / `t3_protocol` / 客户端运行时 `t3_client` / 纯逻辑与模型 `t3_shared`（默认不依赖 Rune 或文件系统；`atomic_write` 由可选 `fs` feature 门控，桌面启用、wasm 目标启用会编译报错）；共享 crate 不得假设单一平台（当前 `t3_client` 的 `ureq`/`tungstenite` 需按 `target_arch = "wasm32"` 等拆分，参考 opencode-kit）。**一个目标端一个薄 app 包**（桌面 `apps/desktop`、web `apps/web`、移动端 `apps/ios`/`apps/android`、CLI `apps/cli`），平台入口/打包（Xcode/Gradle/wasm-bindgen）与 target-specific 依赖放各端 app；Rune GUI 的视图/状态尽量抽到共享库（`crates/t3_ui` 及按需的 app 库），CLI 不依赖 Rune。命名区分只在真实客户端/目标边界使用，共享库内避免 `Desktop*` 前缀，用 `cfg(target_arch/os)` 与 feature 处理差异。
- **写控件前先查 rune-kit**：任何 select / 菜单 / 开关 / 弹层 / 输入框，先查 `.agents/rune-kit-components.md` 与 `rune-kit-core` 导出；能用 rune-kit 的不手写，不把重复实现放进 `t3_ui` 或 `aa_ui_rune`。t3code 组件统一用 `t3_ui::theme::kit(&palette)` 构造 `Kit`；不要写 `Kit::neutral(...)`。
- **行为改动必须有测试**：每个 bug 修复或行为变化都补针对该场景的测试（优先用真实数据/真实路径复现）；只改实现不加测试视为未完成。
- **不许为通过验证放宽断言**：proof 的 `check_tree.py` / `scripts/proof/*.json` 是回归保护，不是障碍。修实现或修脚本目标，不放宽期望。
- **改动可验证**：提交前至少通过 `just check`；涉及 UI / 交互时补跑 `just prove` 并看 `tmp/proof/head.png`；涉及真实 server 协议时跑 `just e2e`（需 `just dev-server` 常开）。
- **文档与代码同步**：改 key/文案/尺寸/顺序/设置项接线时，全局搜索 `scripts/check_tree.py`、`scripts/proof/*.json`、`justfile` 的 `proof_cases`、`docs/` 并同步。
- **临时文件只放仓库 `tmp/`**（已 gitignore）。禁止用系统 `/tmp/`（tmpfs，曾因残留塞满导致 OOM）。
- **凭据不入库**：dev token 在 `tmp/dev-auth-token`，不提交、不写进文档；一次性配对 token 可直接打印或填入工具参数使用。
- **不要贴近乎的占位或死代码**：设置项要么真正接线，要么在字段注释/文档中明确写为「已有 UI、待对应视图接入的显式占位」；不留 `Box::leak`、按 key 字符串分发的隐藏字段路由、只写不读的字段。
- **不确定就问**：两个合理设计、要改公开接口或要删看似无用的代码（先确认它是否有明确需求痕迹）时，用问题工具确认后再动手；不要擅自覆盖或回滚用户的未提交改动。
- **提交**：改动后自行 commit（`aa <Nahida-aa@outlook.com>`，默认分支 `main`，conventional commit）；不主动 push，只有完成任务确需时才推送并告知用户。

## 命令速查

```sh
just check      # cargo fmt --check + clippy -D warnings + 单测（不依赖 server）
just test       # 仅单测
just dev-server # 终端 A：启动本地 t3code dev server（端口 13773）
just e2e        # 真实 server 集成测试（#[ignore]，需 dev-server）
just prove      # headless --snap/--tree/--script 全量 proof（需 dev-server）
just dev-client # 真机 GUI 连接 dev server
just dev-hot    # rune dev 热更新开发
```

`CARGO_BUILD_WARNINGS=allow cargo check` 可用于快速看编译错误；提交门槛仍是 `just check`（clippy `-D warnings`）。

## 改动落点

| 改动类型 | 主要位置 |
| --- | --- |
| 协议帧 / RPC 编解码 | `crates/t3_protocol`, `crates/t3_contracts` |
| 跨客户端纯逻辑 / 数据模型（无 Rune） | `crates/t3_shared`（默认纯逻辑：`prefs::UiPrefs` 模型与校验、`theme` 偏好与色板数据、`sidebar_width`、`project` monogram/配色、`timestamp`、`timeline` 行派生与 minimap 索引、`provider` 状态与 enable 纯逻辑；可选 `fs` feature 下的 `atomic_write` 原子文件写与 JSON 读写，仅桌面/CLI 等宿主启用） |
| 连接、订阅状态机、游标、命令 | `crates/t3_client`（纯 Rust，不依赖 Rune；**所有客户端共享**，对应 t3code `packages/client-runtime`） |
| Rune GUI 共享状态/生命周期/根视图 | `crates/t3_ui/src/app.rs`（`AppState`、`UiHost`、`poll`、`view`）；平台入口在 `apps/desktop/src/main.rs`（仅组装 `AppSpec`） |
| Rune GUI 共享功能模块（按功能建目录） | `crates/t3_ui/src/settings/`（导航、General、Appearance、Environments 列表/`map` 地图、Sharing & access）、`sidebar/`、`chat/`（`chat/terminal/` 为 chat 内终端编排与行组件）、`chrome/`、`terminal/`（thread 级终端抽屉与右面板持久化终端的共享视口；偏好的纯模型/校验在 `t3_shared::prefs`，`t3_ui::prefs` 仅 re-export） |
| 终端网格/VT 与渲染后端（独立 crate，待落地） | `crates/t3_terminal`（对齐上游 `@t3tools/terminal-ghostty` 的边界，采用 opencode 的原生 `libghostty-vt` v1.4.0 FFI + Rune canvas 方案；unsafe 隔离在此 crate 内；事实源见 `docs/t3code/terminal/`，本地对照见 `opencode-terminal-reference.md` 与 `elyterminal-reference.md`） |
| Rune GUI 共享组件（主题/Settings 原语/项目图标） | `crates/t3_ui`（桌面/web/iOS/Android 的 Rune 端共享；CLI 不用 Rune；不放非 Rune 平台耦合逻辑） |
| 各端平台适配（状态路径、文件/浏览器存储、入口） | `apps/desktop/src/{main.rs,host.rs,prefs.rs,environments.rs,app/mod.rs,app/state_paths.rs}`；通过 `t3_ui::app::UiHost` 注入 |
| 跨项目 Rune 原语（图标、窗口按钮） | `aa_ui_rune`（`aa-stack/packages/ui/aa_ui_rune`）；图标按钮用 `rune_kit::IconButton` |
| proof / 结构断言 | `scripts/proof/*.json`, `scripts/check_tree.py`, `justfile` |
| 上游事实与变更日志 | `docs/07-official-client-development.md`（追加日志，不删历史） |
| UI 复用评审 | `docs/08-ui-parity-review-checklist.md` |

## 完成定义

一次任务完成需同时满足：
1. 代码体现唯一实现与正确分层（非渲染逻辑在 `t3_client`，不在视图里复制状态机）。
2. 新增/更新了针对本次改动的测试，或说明为何无法单测并给出 proof 覆盖。
3. `just check` 通过；UI/交互改动有 `just prove` 结果（失败时给出明确的阻塞原因与替代证据，不得谎报）。
4. 相关 `docs/07` 日志、`docs/08` 清单、proof 脚本与 `justfile` 已同步。
5. 已本地提交，工作区无意外残留（`git status` 仅剩预期的未跟踪临时文件）。
