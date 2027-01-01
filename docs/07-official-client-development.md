# 7. 官方客户端开发流程（可借鉴部分）

对照 `/home/aa/repos/ade_ls/learn_ls/t3code` 的 `docs/internals/` 与目录结构核实。
结论：**官方流程绝大部分与语言无关**，我们只是把 TS/React/Effect 换成 Rust/Rune，分层、开发循环、验证纪律都可以直接搬过来。

## 7.1 官方的四层边界（与语言无关）

| 层 | 官方位置 | 职责 | 我们的对应 |
| --- | --- | --- | --- |
| Server | `apps/server` | 唯一权威：provider、终端、git、checkpoint、持久化 | 不动，直连 |
| Contracts | `packages/contracts` | 独立版本化的线协议边界，订阅只发客户端需要的字段 | `crates/t3_contracts` + `crates/t3_protocol` |
| Client runtime | `packages/client-runtime` | **无 React** 的共享连接与领域状态：auth、supervisor、游标、缓存、投影派生、排序过滤、草稿、命令 | `crates/t3_client`（本仓库的客户端运行时层，与 `client-runtime` 一一对应；目前偏薄，应继续加领域状态） |
| App / UI | `apps/web`、`apps/desktop`、`apps/mobile`、`apps/mobile-nitro` | 渲染、布局、平台适配、hooks | `apps/desktop`（Rune） |

依据 [01_architecture.md](/home/aa/repos/ade_ls/learn_ls/t3code/docs/internals/01_architecture.md)、
[18_client-parity.md](/home/aa/repos/ade_ls/learn_ls/t3code/docs/internals/18_client-parity.md)：
**非渲染逻辑一律放 `client-runtime`，应用里不写第二份**。web/desktop 的关系是「desktop 包装并扩展 web」，
不是独立协议客户端；每个 client 通过认证 RPC 控制同一个 server。

## 7.2 官方日常开发循环

1. **起 dev server**：`vp i` → `vp run dev`（server + web）或 `vp run dev:server`（仅 backend）。
   linked worktree 默认 `<worktree>/.t3/userdata`，首次从 `~/.t3/userdata/statev2.sqlite` 只读 seed；
   端口从 `[dev-runner]` 输出读（基础 13773 / 5733），`T3CODE_PORT_OFFSET` / `T3CODE_DEV_INSTANCE` 可覆盖。
   见 [00_development.md](/home/aa/repos/ade_ls/learn_ls/t3code/docs/operations/00_development.md)。
2. **可复用 dev 凭据**：`openssl rand -hex 32` 写进 gitignored `.env` 的 `T3CODE_DEV_AUTH_TOKEN`，
   只能通过 pairing URL 在浏览器里配对一次；**从不把 token 或启动 URL 提交/发布**。
   我们 `just dev-server` + `tmp/dev-auth-token` 是同一套思路。
3. **复现用 Replay (dev) agent**：`vp run dev` 自动注册本地 ACP agent，用录制 transcript 流式输出，
   不调用付费模型。这样开发客户端不需要真实 API key。
4. **改代码 → 静态检查**：`vp run check:changed`（CI 的快速检查：format、lint、knip、i18n、受影响包的 typecheck、
   邻近测试、React Compiler 覆盖率）；全量 `vp run check`。
5. **Story DSL 验证领域行为**：`packages/client-runtime/stories/*.story.ts` 用 `FakeHost` 精确编排
   `Thread.push` / `acceptSub` / `mount` / `unmount` / `expectHost`，不靠 sleep 或轮询。
6. **真机端到端证据**：`scripts/scenarios/*.e2e.ts` 用 e2e 驱动真实 server + web + Replay agent 出截图；
   `vp run scenarios:prove <file> --base main` 只在 base 失败且 head 通过时退出 0——即「证明修复」。
7. **PR 纪律**：`Surface Parity` 检查要求改动同时覆盖 web/desktop、mobile、mobile-nitro，
   以及 PR 模板的 `Surfaces` 与 `Verification` 两节；不允许「下个 PR 补」。

## 7.3 测试分层（最值得借鉴）

来自 [15_testing.md](/home/aa/repos/ade_ls/learn_ls/t3code/docs/internals/15_testing.md)：

- **Proof ≠ permanent test**：每个修复都要在 PR 留证据（复现命令、临时测试、scenario、trace、前后截图），
  但临时 proof 测完删掉。新测试的「留存门槛」是两条同时成立：
  1. 能抓到 TS/schema/lint/现有测试抓不到的真实回归；
  2. 普通用户会遇到且值得热修，或守护高后果区域（安全/权限/凭据、数据损坏、卡住的运行、**协议正确性**、迁移、git/worktree 安全、性能预算）。
- **不测**：类型/ schema 已保证的、trivial 逻辑、冒烟、mock 镜像、回调接线、静态 markup 的 props、
  纯视觉/文案/顺序/滚动/focus 微调。
- **Extend before add**：已有表/用例覆盖就加一行，不为一个 bug 新建独立测试文件；**在最低失败层测一次**。
- **等待方式**：绝不 sleep / 轮询 / timeout / retry / `Date.now()` 差值；等 `Deferred`、队列或 worker drain。
  lint 用 `t3code/no-wall-clock-in-tests`、`no-polling-loop-in-tests` 等强制执行。
- **测试基础设施与测试分离**：`testkit/` 里放可复用 harness 和 `PascalCase` fixture，里面不放 `*.test.ts`。

映射到我们：
- `t3_protocol` / `t3_contracts` 的线格式、serde 往返、游标构造 → **永久单测**（协议正确性，高后果）。
- `t3_client` 的 supervisor / 换票 / 快照回退 → **永久单测 + `#[ignore]` 真实 dev-server 集成测试**（后者用 `just e2e` 当 proof，不进默认测试）。
- Rune 视图的**正确性** → `--tree` 导出元素/样式/布局/a11y 树，用 `scripts/check_tree.py` 做结构化断言
  （标题栏几何、窗口按钮、composer、已连接状态、线程与时间线非空、`warnings == []`）；
  `--snap` 截图只作为**外观** proof，不靠肉眼读像素判断功能是否正确。

## 7.4 客户端运行时的硬约束（我们已经在做，还需补齐）

来自 [09_connection-runtime.md](/home/aa/repos/ade_ls/learn_ls/t3code/docs/internals/09_connection-runtime.md)
与 [18_client-parity.md](/home/aa/repos/ade_ls/learn_ls/t3code/docs/internals/18_client-parity.md)：

1. **唯一传输重试 owner**：一个 environment 只有一个 supervisor；TCP/HTTP 探针优先于盲目重连。
   我们有 `run_supervisor`，但还没有「探针存活会话再决定是否替换」。
2. **HTTP 授权与 socket 寿命分离**：HTTP 刷新失败绝不能拆掉健康 socket。我们目前换票在启动阶段一次性完成，
   还没有刷新逻辑；接入持久化/长时运行后需要补。
3. **传输健康 ≠ 数据新鲜**：config、shell、thread 各自维护同步状态；订阅失败不要标成 reconnecting。
4. **游标是 `(sequence, eventLogId)` 二元组**，缓存状态和游标在更新完成后一起提交；取消不得推进游标。
5. **订阅生命周期与缓存生命周期分离**：挂载的消费者共享一条 live stream，最后一个卸载时才停；
   短期缓存保留状态和 replay cursor 便于快速返回。**没人看的线程不要订阅**（server 把每个 subscriber 计为 viewer，
   并保持该线程的 provider session 加载）；后台预加载走有界 HTTP 快照 `GET /api/orchestration/threads/:threadId`。
   我们已改为只订阅当前选中线程，切换时发 `Interrupt` 释放旧 viewer；后台预加载暂未实现。
6. **命令幂等与重连不自动重放 mutation**：`dispatchCommand` 用 `commandId` 幂等；重连只恢复订阅，不重放写操作。
7. **Agent reach**：用户触发的能力必须能被 MCP 工具和定时任务通过同一 service method 触达，不能在 WS handler 里私写。

### 对「偶发空快照」的官方对照

官方 `environmentShells.ts` 里 `httpSnapshotFallback` **只在带着已持有游标恢复时**才发，
而且订阅总是带 `requestCompletionMarker: true`；无游标时直接让 server 给权威快照。
我们之前无条件发 `httpSnapshotFallback: true`，把一次直接快照变成
`snapshot-required` → HTTP 回退 → 重连，中间态可能返回 `eventLogId=None, threads=[]`。
现按官方条件修正 `Cursor::subscribe_shell_input`，并在 GUI 侧让空快照不覆盖已渲染列表
（[apps/desktop/src/app.rs](/home/aa/repos/ade_ls/aa-t3code/apps/desktop/src/app.rs) 有单测）。

## 7.4.1 每轮开发的验证流程（固定套路）

借鉴 t3code `docs/internals/15_testing.md` 与 Rune `skills/rune/SKILL.md`：

1. **先查源再写**：Rune API 以 pinned rev 的 `crates/**` 为准，t3code 协议以 `packages/contracts` 和
   `apps/server/src/ws.ts` 为准，aacode 样式以 `packages/apps/desktop/src/chrome.rs` 与
   `aa_ui_iced/src/shell/title_bar.rs` 为准（见 [06-auth-and-discovery.md](06-auth-and-discovery.md) 等映射文档）。
2. **改协议/状态机**：加纯确定性故事单测（最低失败层测一次，不 sleep / 不轮询）；
   真实 server 行为用 `#[ignore]` 集成测试，`just e2e` 串行跑。
3. **改 GUI**：`just prove` 一次产出三类证据：
   - `--tree` + `scripts/check_tree.py`：几何、a11y 标签、内容、`warnings == []` 的结构化断言；
   - `--script scripts/proof/interaction.json`：虚拟时钟驱动真实输入（tap / type），再对结果树断言；
   - `--snap`：仅作外观前后对比，不靠肉眼判断正确性。
4. **Proof ≠ permanent test**：一次性复现/验证脚本留在 `scripts/proof/` 与 `tmp/proof/`（后者 gitignored），
   只有「协议正确性、数据损坏、卡住的运行、高后果回归」才进永久单测；纯视觉/文案调整不新增测试。

## 7.5 我们能直接借鉴的「做法清单」

- [x] 独立 `contracts` crate，先锁线协议再写 UI；未知字段忽略以兼容 server 演进。
- [x] 非渲染逻辑集中在 `t3_client`，Rune view 只 `poll` channel 消费事件。
- [x] 本地 dev server + 固定 dev token + `just` 一键启动，凭据只留 gitignored 临时文件。
- [x] `#[ignore]` 真实 server 集成测试作为端到端 proof，默认 `cargo test` 保持快。
- [x] `--tree` 结构化断言 + `--script` 交互脚本 + `--snap` 视觉 proof（`just prove` 一次跑完）：
      对应 Rune 官方三件套，正确性问题优先看树与断言而非截图。
- [x] 把 `subscribeThread` 改成按「当前选中线程」订阅（`SupervisorHandle::select_thread` + `Control` 控制通道），
      切换时发 `effect/rpc` 的 `Interrupt`（含 `interruptors: []`）取消旧流，server 释放 viewer。
      `Connection` 将 `Exit::Failure([Interrupt])` 归类为 `ClientEvent::Cancelled` 而非连接失败；
      `real_server_select_thread_switches_stream` 验证了切换与取消。
- [x] 引入类似 `FakeHost` 的确定性状态机故事（[state.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_client/src/state.rs)）：
      纯 `SupervisorState` 无 socket / sleep / 轮询，脚本化验证 `snapshot-required` + HTTP 回退、
      `Resumable` 保留游标、单 active subscriber 与切换 Interrupt、重连游标保持与 `Cancelled` 幂等。
      真实 `supervisor` 复用同一状态机，避免测试与实现漂移。
- [x] 配好 `rune dev` 热更新环境：`rune-cli`（pinned rev 同款）、`dx 0.7.10`、
      `[features] hot = ["rune/hot"]`、`[profile.rune-hot]`、`rune.toml`；`just dev-hot` 常开客户端，
      函数体改动 live patch，结构性改动自动重建重启（dev server 仍由 `just dev-server` 常开）。
- [x] 建 `just check` / `just prove` 工作流（[justfile](/home/aa/repos/ade_ls/aa-t3code/justfile)）：
      `check` = fmt + clippy `-D warnings` + 单测；`prove` 同时产出 `tmp/proof/tree.json`（结构化断言）
      与 `tmp/proof/head.png`（外观证据），可选 `base=<ref>` 指明对比基线；`just e2e` 跑 5 个真实 server 集成测试。
- [x] 时间线用 `rune-kit::Markdown` 渲染：`TurnItem::markdown()` 把 `file_change` 转成 ```diff fence、
      `command_execution` 转成 sh 代码块、`todo_list` 转成任务清单、`reasoning` 转成引用块。
- [x] 加 `dispatchCommand` 幂等封装与命令层（[commands.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_client/src/commands.rs)）：
      `SupervisorHandle::dispatch_command` 走一元 RPC，结果由 `ClientEvent::CommandResult` 回报；
      `send_user_message` 生成幂等 `commandId`/`messageId` 并带 `dispatchMode: start_immediately`；
      GUI 加了输入框与 Send 按钮，`real_server_dispatch_command_is_idempotent` 验证了同一 `commandId` 去重。
- [x] Shell 与时间线增量（对齐官方 `shellReducer` / `orchestrationV2Projection` 最小子集）：
      [shell.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_client/src/shell.rs) 按 sequence 单调应用项目/线程 delta，
      `thread.patched` 缺失目标不推进游标；[timeline.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_client/src/timeline.rs)
      处理 `turn-item.updated` upsert 与真实 `text-delta` 的 UTF-16 offset 追加；`SupervisorState` 分开维护
      shell 游标与线程游标（首次选线程必须取完整快照，切线程重置，重连可用线程游标恢复）。
      GUI 侧删除选中线程时回退到首条并清空时间线，项目改名/删除同步刷新筛选。
- [x] 本地 UI 偏好持久化（[prefs.rs](/home/aa/repos/ade_ls/aa-t3code/apps/desktop/src/prefs.rs)）：
      侧边栏宽度/折叠状态写入 `$AA_T3CODE_STATE/ui.json`（`AA_T3CODE_STATE` 是状态目录，
      与 environments 的 catalog / client-settings 共用 `environments::state_dir`；未设置时
      `$XDG_CONFIG_HOME/aa-t3code/ui.json`，缺省 `~/.config/aa-t3code/ui.json`），损坏/非法宽度回退默认值；
      headless（`--tree`/`--script`/`--snap`）不读写，保证 `just prove` 可重复。
- [x] 把 `docs/` 维护成对官方 `docs/internals/` 的 Rust-client 映射，每加一个能力先对照契约与 parity 规则。
- [x] 标题栏与窗口按钮参考 [aacode](/home/aa/repos/ide_ls/aacode)（Catppuccin crust 底色、
      `项目 / 线程` 标题、34px 紧凑高度）与 t3code（macOS 红绿灯在左上 `x=16`、Linux/Windows 用
      `titleBarOverlay`）：**不固定三按钮在右上角**，由 Rune `own_frame(true)` 按桌面 `button-layout`
      （GNOME / KWin / XDG portal）决定左/右/分列，与 aacode `WindowButtonLayout` 同策略；
      `cx.chrome_insets()` 保证标题栏内容避开按钮。
- [x] 侧边栏视觉对齐 t3code 桌面版（[themePalettes.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/shared/src/themePalettes.ts)、
      [sidebar.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/ui/sidebar.tsx)、
      [SidebarChrome.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/sidebar/SidebarChrome.tsx)）：
      全高根布局 = 左侧纯黑侧边栏（`#000000`）+ 独立 1px 全高分割线（`#141414`）+ 右侧主画布（`#0a0a0a`），
      两者背景不同；侧边栏顶部 34px chrome（可拖窗、含折叠按钮）、底部固定 footer 放 Settings 图标按钮
      仅项目/线程列表滚动；4px 拖拽 rail 绝对定位贴合分割线，hover 高亮，双击复位。
      `scripts/check_tree.py` 断言背景色差异、分割线全高、footer/Settings 位置、折叠后主区域全宽、
      拖拽后分割线位置，并新增 `scripts/proof/sidebar_settings.json` 验证 Settings 点击反馈。
- [x] 对齐 t3code v0.1.18 侧边栏宽度约束与 aacode 双态切换图标：
      [threadSidebarWidth.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/threadSidebarWidth.ts)
      的 `resolveThreadSidebarMinimumWidth` = `max(13rem, 13×fontSizeInterface, ceil(brandWidth))`，
      最大宽度 = `viewport - 40rem`；`fontSizeInterface`（12–20，默认 16）持久化在 `prefs.rs` 并可在
      Appearance 设置中调整，字号 20 时最小宽度随之变为 260pt；拖拽原始宽度低于
      `min × 0.25`（`SIDEBAR_COLLAPSE_DRAG_RATIO=0.75`）时折叠侧边栏。
      侧边栏 toggle 参考 aacode `ThreadsSidebarLeftOpen/Closed`（左侧色块 80% / 10% 不透明），
      展开与折叠状态图标不同（[icons.rs](/home/aa/repos/lib_ls/aa-stack/packages/ui/aa_ui_rune/src/icons.rs)）。
- [x] 设置模态对话框（[settings.rs](/home/aa/repos/ade_ls/aa-t3code/apps/desktop/src/settings.rs)）：
      对齐 t3code v0.1.18 `AppRouteModal` + `SettingsSidebarNav`：全窗口遮罩 + 居中大面板
      （1200×760 窗口下 40pt 边距、1120×680）、左上角关闭按钮与 Esc/点击遮罩关闭，会话主区域在背景中保留；
      面板内为 `w-60`（240pt）分组导航（Preferences → Connections → More，顶部搜索过滤）
      + 48pt 面包屑 header + 右侧内容（General / Appearance / Environments / Diagnostics / About，
      含真实 config snapshot、宽度/字号微调、恢复默认、Connect 重试）。
      `just prove` 新增 `--settings` / `--settings-nav` / `--settings-close` / `--min-width` 四段断言。
- [x] 侧边栏顶部对齐 t3code `SidebarChromeHeader` + `SidebarThreadHeader`：
      折叠按钮改为纯 aacode 双态图标按钮（去掉 "Threads" 文字与计数）；其下为搜索框 +
      Projects 范围按钮 + New Thread 按钮。Projects 按钮按 `SidebarProjectScopeMenu` 特别设计：
      无筛选时用 `ListFilter` 图标，按范围显示项目颜色块/首字母（多选时两个重叠），筛选生效时右上角显示告警圆点；
      点击弹出 `PopupList` 锚定菜单。New Thread 用 `SquarePen` 图标进入草稿（模型选择接入后再派发 `thread.create`）。
      搜索框按标题/项目名过滤线程；侧边栏列表不再重复渲染 PROJECTS 区段。
- [x] 设置与 Projects 菜单深度对齐 t3code v0.1.18：
      [settingsSearch.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/settingsSearch.ts)
      的 More 组加入 `/settings/labs`（`FlaskConicalIcon`）；设置导航底部补
      [T3ConnectSidebarSignIn](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/clerk/T3ConnectSidebarSignIn.tsx)
      的 `LogInIcon` + "Sign in to T3 Connect" 登录入口；设置页的标题、分组、描述、数值等静态文本
      均用 Rune `El::selectable(true)` + `selection_group(true)` 支持选中复制。
      `rune_kit::Dialog` 默认 scrim 没有模糊，改用 `rune_kit::headless::Dialog` 自定义 scrim
      （`#0a0a0a` 64% + `backdrop_blur(4.0)`）对齐 `dialog-backdrop` 的 `blur(4px)`。
      [SidebarProjectScopeMenu.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/sidebar/SidebarProjectScopeMenu.tsx)
      的触发按钮改为弹出菜单（按 `baseKeys` 顺序：Add project / All projects / 项目行；
      All projects 行用 lucide `FolderIcon` + 右下选中标记），项目图标按
      [projectIconColors.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/projectIconColors.ts)
      与 [ProjectMonogram.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/ProjectMonogram.tsx)
      对齐：31 进制名字取色、14% 淡底、25% 圆角等宽双字母，选中项显示 `Check` 标记；
      三处项目图标（Projects 按钮、Projects 菜单、侧边栏线程行）统一走 `project_tile_named` /
      `project_tile_for`，面板切换按钮统一走 `sidebar_icon_button`，窗口按钮统一走 `caption_buttons`，
      避免同类元素实现多份导致改一处而另一处不同步；
      `ListFilterIcon` 等 lucide 图标全部从 t3code 同款 `lucide-react v0.564.0` 的 `__iconNode`
      导出为 SVG 并在 `aa_ui_rune/src/icons.rs` 中 `include_str!`，不手写近似路径
      （2026-12-28 起资源位于 `aa-stack/packages/ui/aa_ui_rune/assets/icons/`）。
      `just prove` 新增 `--projects-menu` / `--labs` 两段，并在设置断言中校验 `backdropBlur=4`、
      Labs 与登录入口；`--filtered` 改为点击弹出菜单中的项目行。
- [x] 窗口按钮与标题栏最右侧对齐 aacode（[title_bar.rs](/home/aa/repos/lib_ls/aa-stack/packages/ui/aa_ui_iced/src/shell/title_bar.rs)、
      [chrome.rs](/home/aa/repos/ide_ls/aacode/packages/apps/desktop/src/chrome.rs)）：
      Rune `own_frame` 自带的 Linux 圆形按钮默认带 `ROUND_ALPHA = 0.1` 静止底色，
      与 aacode「默认无背景、hover/press 才出现 20×20 圆形色块」不一致；
      改为 `Titlebar::new(...).controls(false).own_frame(true)` + 自绘 20×20 圆形窗口按钮
      （[window_buttons.rs](/home/aa/repos/lib_ls/aa-stack/packages/ui/aa_ui_rune/src/window_buttons.rs)），
      沿用 aacode 的 KWin → GNOME `button-layout` → 默认布局读取与 `Tx::minimize` /
      `toggle_maximized` / `request_user_close`。
      标题栏右槽按 aacode `TitleBar` 的「状态文字 → 右面板切换 → 右侧窗口按钮」排列，
      切换按钮与左侧 `sidebar-toggle` 对称（28×28、16px 图标）双态 `ThreadsSidebarRightOpen/Closed`；
      右面板展开时隐藏标题栏右槽与右侧窗口按钮（`hide_right_controls`），将它们移入
      右面板 header（aacode `RightSidebar` 同款），点击展开 1px 分割线 + 240pt 右面板；
      左侧窗口按钮在侧边栏展开时由 sidebar header 绘制、折叠时由 titlebar 接管，
      按钮为 24×24 圆形 hover（默认透明）+ 22pt 图标（与之前 Rune 原生符号观感一致）；
      `just prove` 校验窗口按钮静止填充透明、折叠后不消失与 `--right-panel` 切换按钮位置；
      标题栏与主区域去掉「已连接 / 已同步 / server URL」等常驻状态文字，保持画面干净。
- [x] Settings / Environments 严格对齐 t3code v0.1.18
      （[ConnectionsSettings.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/ConnectionsSettings.tsx)
      的 `Environments` 视图、[settingsLayout.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/settingsLayout.tsx)
      的 `SettingsSection` / `SettingsRow` / `SettingsPageContainer`、
      [SettingsGroup.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsGroup.tsx)、
      [EnvironmentRow.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/EnvironmentRow.tsx)、
      [SavedEnvironmentRows.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SavedEnvironmentRows.tsx)、
      [FoldedSettingsSection.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/FoldedSettingsSection.tsx)）：
      `settings.rs` 抽出共用的 `settings_section` / `settings_group` / `settings_row` /
      `environment_row` / `folded_settings_section` 原语，Environments 页面宽 831pt
      （对应 `max-w-4xl` + 左右 24pt 留白），标题行左侧 `Environments`、右侧 `Add environment`
      （lucide `Plus`），分组标题 `Pinned` / `Other environments`，EnvironmentRow 使用
      `Laptop` / `Server` 机器图标 + 名称 + `This machine · Connected` 副标题 +
      `Pin` / `PinOff`、`Switch`、`Ellipsis` 操作；下方为折叠的 `Load balancing` 与
      `Pull request sharing`。所需 lucide SVG 均从同款 `lucide-react v0.564.0` 导出。
      `just prove` 扩展 `--settings-nav` 校验结构、`--environments` 校验 Pin/折叠/Add
      交互；同时把 proof 采样时刻提到 `--at 10.0`，规避 dev server 冷启动订阅耗时
      导致的偶发空快照（不放松任何断言）。
- [x] Environments 接入真实持久化与配对（对齐 t3code v0.1.18
      [storageDocument.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/platform/storageDocument.ts)、
      [onboarding.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/client-runtime/src/connection/onboarding.ts)、
      [clientPersistenceStorage.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/clientPersistenceStorage.ts)）：
      新增 [environments.rs](/home/aa/repos/ade_ls/aa-t3code/apps/desktop/src/environments.rs)，
      实现 `ConnectionCatalogDocument`（`schemaVersion=1`、targets、disabled /
      pinned / removed、githubRoutingPermissions）与 `ClientSettings`
      （`loadBalancingEnabled` / `loadBalancingWeights`），存于 `~/.config/aa-t3code/`
      （headless 不落盘）；`Add environment` 走 `GET /.well-known/t3/environment`
      + `POST /oauth/token` 的 `environment-bootstrap` token exchange 真实配对；
      `EnvironmentRow` 的 Pin / Switch / More（Rename / Routes / Remove）均写回目录；
      `Load balancing` 支持自动均衡开关与逐环境偏好（Prefer / Normal /
      Less often / Manual only），`Pull request sharing` 支持逐环境权限
      （Off / Read PRs / Read and act）；`just prove` 新增 `--environments` 与
      `--environments-menu` 两段，覆盖交互与弹出菜单。
- [x] 设置界面组件与导航严格对齐 t3code v0.1.18
      （[settingsSearch.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/settingsSearch.ts)、
      [SettingsSidebarNav.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsSidebarNav.tsx)、
      [_chat.settings.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/routes/_chat.settings.tsx)、
      [SettingsBreadcrumb.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsBreadcrumb.tsx)、
      [AccessClientsSettings.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/AccessClientsSettings.tsx)、
      [AccessSettingsSection.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/AccessSettingsSection.tsx)）：
      导航按 `Preferences`（隐藏标题：General、Appearance）→ `Connections`
      （Environments、Sharing & access）→ `More`（隐藏标题：Maintenance、Labs、About）排列，
      图标为精确上游 SVG（`settings-2`、`shield-check`、`server`、`wrench`、
      `flask-conical`、`info`），搜索框 32pt 高 + `/` 快捷键提示；
      将原来塞在滚动内容里的 `Settings / 标题 + 关闭按钮` 提到内容区上方的
      48pt `header`（对齐 `SettingsBreadcrumb` + `AppRouteModalClose`）；
      所有设置页统一经 `settings_page_container`（`max-w-4xl` + `px-6 pt-6` 留白，
      内容宽 831pt 居中），`SettingsSection` 标题行 `min-h-7 px-4`、
      `SettingsRow` `py-3 gap-8`、`EnvironmentRow` 名称/副标题分两行、
      `FoldedSettingsSection` 改为单个带圆角边框的容器 + 内部分隔线；
      新增 `SettingsSection::SharingAccess`（`/settings/access`）页面，
      呈现 `Clients` + `Settings` 两节，设备审批、预览隧道等访问相关设置不再混入主区；
      按上游源码核实 `Pull request sharing` 在 v0.1.18 确实仍位于 `Environments`
      页（`ConnectionsSettings.tsx:1761`），故保持原位避免与上游偏离。
      `just prove` 新增 `--sharing-access` 段，并在通用设置断言中校验
      `settings-header`、`settings-search-kbd`、Sharing & access / Maintenance 导航入口。
- [x] Environments 收尾对齐与设置文本选择修复（对齐 t3code v0.1.18
      [EnvironmentRow.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/EnvironmentRow.tsx)、
      [FoldedSettingsSection.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/FoldedSettingsSection.tsx)、
      [LoadBalancingSettings.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/LoadBalancingSettings.tsx)、
      [PullRequestRoutingSettings.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/PullRequestRoutingSettings.tsx)）：
      `environment_row` 抽出纯身份行，`saved_actions` 只给已保存环境行加
      Pin / Switch / More，LB / PR 展开行仅保留右侧 `Select`（对应上游
      `EnvironmentRow` 的 `children` 插槽）；折叠标题补充 `ChevronRight` 展开旋转
      90°、摘要 `grow`、`Load balancing` Switch 位于折叠头右侧控制位；
      两段折叠说明段以 `max_w(SETTINGS_PAGE_W - 32).wrap()` 在容器内换行，
      不再溢出右边；设置文字统一起用上游 Tailwind 字体标度与显式选区颜色。
      设置文本无法双击/划片段的根因是模态打开时焦点自动落到带 `on_edit` 的
      `settings-search`（Rune modal focus + 聚焦 TextEdit 会阻止同模态内静态文本
      选择）；在 `settings-panel` 上标记 `.autofocus()` 让焦点落在面板本身，
      双击选词与拖选片段即恢复（最小 Rune 应用 A/B 复现并验证）。
      `just prove` 新增 `--selection` / `--selection-drag` 段断言 `Settings` 双击选词与 `Environ` 片段拖选。
- [x] Environments Map / List 切换（对齐 t3code v0.1.18
      [ConnectionsSettings.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/ConnectionsSettings.tsx:1635)、
      [toggle-group.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/ui/toggle-group.tsx)、
      [EnvironmentsMap.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/EnvironmentsMap.tsx)）：
      `SettingsSection` 扩展 `titleAction` / `headerAction`，Map 与 List 共用同一个
      `settings_section_with_title_action` 标题行（`Map` / `List` 分段切换 +
      `Add environment`）；`titleAction` 按上游 `ToggleGroup variant="segmented"`
      `bg-input/40 p-0.5`、`h-6 px-2.5 text-xs` 与选中态 `bg-input/72 text-foreground` 实现。
      默认 Map（`pickedEnvironmentsView ?? "map"`），偏好持久化在 `ui.json`
      的 `environments_view`；Map 视图提供 `Find a machine` 搜索框、机器连线画布
      （`Shape::line` + `canvas`）、机器卡片与选中详情栏。参考 Rune 官方
      [REACT.md](/home/aa/.cargo/git/checkouts/rune-c9b805e9ed8a3730/9041fe2/REACT.md)
      收敛状态到 `AppState`、保留稳定 `.key(..)`，并据此更新
      `docs/08-ui-parity-review-checklist.md` §8。`just prove` 新增
      `--env-view-toggle` 段。
- [x] Environments 细节二次对齐（对齐 t3code v0.1.18
      [ConnectionsSettings.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/ConnectionsSettings.tsx:1700)、
      [EnvironmentsMap.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/EnvironmentsMap.tsx:900)、
      [EnvironmentsMapDetails.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/EnvironmentsMapDetails.tsx:146)、
      [AddEnvironmentDialog.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/AddEnvironmentDialog.tsx:430)）：
      `Pinned` / `Other environments` 分组标题只在存在 pinned 环境时出现（全未 pinned 时不显示）；
      Map 工具栏按 `w-48` 搜索 + `No machine by that name` / `N match(es)` 状态 +
      精确 `circle-help` 图标，画布列标题 `This app` / `Environments` / `Linked machines`，
      详情栏默认 `FleetSummary`（`N machines, no links`），选中节点时复用统一 `environment_row`；
      Add Environment 补充 `Paste a full pairing URL here to fill both fields automatically.` 提示。
- [x] 核实桌面端开发服务器拓扑（对齐 t3code v0.1.18
      [dev-runner.ts](/home/aa/repos/ade_ls/learn_ls/t3code/scripts/dev-runner.ts:94)、
      [DesktopApp.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/desktop/src/app/DesktopApp.ts:240)、
      [DesktopBackendManager.ts](/home/aa/repos/ade_ls/learn_ls/t3code/apps/desktop/src/backend/DesktopBackendManager.ts)）：
      `dev:desktop` 只启动 Electron + Vite（`@t3tools/desktop` + `@t3tools/web`），
      不自动拉起后端；开发模式下 `T3CODE_PORT` 必填，否则报
      `T3CODE_PORT is required in desktop development`，需先单独运行 `dev:server`。
      只有打包后的桌面应用才由 `DesktopBackendManager` 自启内嵌 `/server/bin.mjs`。
      本项目的 `just dev-server` + `just dev-client` 分工与上游开发拓扑一致。
- [x] Map 图例 / 缩放按钮组与主题系统（对齐 t3code v0.1.18
      [EnvironmentsMap.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/EnvironmentsMap.tsx:1075)、
      [AppearanceSettingsPanel.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/AppearanceSettingsPanel.tsx)、
      [TypographySettings.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/TypographySettings.tsx)、
      [themePalettes.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/shared/src/themePalettes.ts:310)、
      [index.css](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/index.css:1470)）：
      Map 画布下方新增 `FleetLegend`（`In use` / `Standby` / `Offline` / `Link`，
      虚线图例使用 `StrokeStyle::with_dash_array`）与 `Zoom out` / `Zoom in` /
      `Fit the map to view` 按钮组，缩放按 0.8 / 1.25 作用于场景几何（0.5–2.0，Fit 复位 1.0）。
      新增 `theme.rs` 统一主题系统：默认 `T3 Code` 对应 `index.css` 深色变量
      （canvas `#0a0a0a`、sidebar `#000000`、border `rgb(255 255 255 / 8%)`），
      内置 `T3 Chat` / `Grove` / `Ocean` / `Ember` / `Iris` 的 OKLCH 调色板预转 sRGB，
      `AppearanceMode`（System/Light/Dark）、`appearanceContrast`、`glassOpacity`
      及 Typography 设置均持久化到 `ui.json` 并驱动 `tok::Theme`、侧边栏与设置页配色。
      `just prove` 新增 `--appearance` / `--appearance-theme` 两段，并在 Map 段断言图例与缩放按钮。
- [x] 默认深色配色纠偏与剩余 Appearance 设置接线（对齐 t3code v0.1.18
      [index.css](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/index.css:1398)、
      [index.css:1451](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/index.css:1451)、
      [themePalettes.ts](/home/aa/repos/ade_ls/learn_ls/t3code/packages/shared/src/themePalettes.ts:310)）：
      此前 `app_theme()` 的注释把主画布写成 `#0a0a0a` 并让侧边栏 `#000000` 比主区域更暗，
      与上游不符：`:root` dark 明确注释 "The canvas is true black, matching the sidebar"，
      `--background: #000`、`[data-app-sidebar]` dark `--background: #000`、
      `--border: rgb(255 255 255 / 8%)`（叠在 `#000` 上为 `#141414`，不是 `#1b1b1b`）、
      `--card: #111111`、`--muted: #0a0a0a`。`#0a0a0a` 其实只是侧边栏控件底色。
      侧边栏「比主区域浅」只在 Grove / Ocean / Ember / Iris 的深色主题出现
      （如 Grove canvas `#1b2821`、sidebar `#21362b`），T3 Chat 深色侧边栏反而更暗
      （`#171018` vs `#1f1a24`）；各主题 sidebar/canvas 已按 OKLCH 精确转换。
      Typography 补齐可编辑的 Interface / Monospace 字体族（经 `Family::intern` +
      `theme::ui_font` 应用于全部 67 处 `TextStyle`），`chatWidth` 驱动会话区最大宽度
      （768 / 1024 / 无上限），`glassOpacity` 驱动模态遮罩 alpha，`fontSizePrompt`
      驱动输入框字号；`sharedPanelWidth` / `wordWrap` / `separateFonts` 已持久化但
      对应多视图结构在本客户端尚不存在，暂不产生布局差异。
      `just prove` 同步更新默认色断言并新增字体族输入框与 `chat-width` 断言。
- [x] General → Display 区块与剩余 Appearance 设置完整接线（对齐 t3code v0.1.18
      [SettingsPanels.tsx:1209](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:1209)、
      [settingsSearch.ts:946](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/settingsSearch.ts:946)、
      [TypographySettings.tsx](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/TypographySettings.tsx)）：
      General 页新增 `Display` 区块：`Show usage consumed` 开关、
      `Language`（System default + `gt.config.json` 的 11 种语言）、
      `Time format`（System default / 12-hour / 24-hour），均持久化到 `ui.json`。
      Appearance 的 `Separate fonts` 现在引入四类字体槽位（`Sans` / `Prompt` /
      `Code` / `Terminal`，经 `theme::FontSlot` + `Family::intern` 应用），
      Typography 补齐 Prompt / Terminal 字体族输入框，Prompt 字体槽应用到 composer；
      `Shared panel width` 通过右面板左缘拖拽 rail（`right-panel-resize`）驱动共享宽度或
      每线程宽度 `per_thread_panel_widths`，双击复位 240pt；`Timestamp format` 驱动线程行时间
      （`locale` / `24-hour` / `12-hour`），切换后立即刷新行；`Word wrap` 驱动时间线标签换行
      （Rune Markdown 内部代码块固定换行，无公开开关）。
      `just prove` 新增 `--general-display` 段并在 `--settings` 断言 Display 区块三项。
- [x] AI 开发遗留清理（2026-12-28）：
      `settings.rs` 去掉 `setting_row` 的 `Box::leak`，合并 `action_button` / `env_action_button`
      为 `styled_action_button`，抽取 `font_family_row` 统一四个字体族输入行与
      `LANGUAGE_OPTIONS` / `TIME_FORMAT_OPTIONS` 常量；`env_text_field` 改为显式字段选择器，
      不再按 key 字符串分发。`AA_T3CODE_STATE` 统一按状态目录解释（`prefs.rs` 复用
      `environments::state_dir()`），移除重复的 `UiPrefs::font_size_interface`。
      侧边栏拖拽限幅改用 `cx.window_size()` 实测算出的当前视口宽度；`thread_row` 的
      `timestamp_format` 与 `word_wrap` 接线，代码/终端字号、`usageLimitsShowUsed`、
      `language` 在 `prefs.rs` 注明为待对应视图/文案系统的显式占位。
      主题 `tok()` 明暗改按画布亮度判断（原来只在 `#fcfcfc` 时误判）；`t3_client` 清理
      `Connection` 未消费的 `config_ready` / `shell_cursor` 与 `supervisor::run`，
      线程 `synchronized` 事件写入 `thread_cursor.event_log_id`，5 个 `#[ignore]` 集成测试
      共用 `test_support` 构造器。`justfile` 的 26 条 proof 脚本改为单循环表，移除 `sleep 3.0`
      （脚本首事件 `wait shell-ready` 已保证时机），`just prove` 输出不再维护重复清单。
- [x] UI 组件分层抽取（跨项目 vs t3code 专属，2026-12-28）：
      新增 `crates/t3_ui` 承载 t3code 专属可复用组件：[theme.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/theme.rs)
      （调色板/`Theme::tok`/字体槽）、[settings.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/settings.rs)
      （`settings_group`/`settings_section`/`settings_row`/`action_button`/`switch_el`/`folded_settings_section`/
      `number_stepper`/`settings_page_container`，回调泛型化为 `Fn(&mut S, ...)`）、
      [project_tile.rs](/home/aa/repos/ade_ls/aa-t3code/crates/t3_ui/src/project_tile.rs)（项目图标配色/算法）。
      跨项目原语下沉到 `aa_ui_rune`：图标资源与常量迁至
      `aa-stack/packages/ui/aa_ui_rune/assets/icons/` + `icons.rs`；窗口控件迁至
      `aa_ui_rune::window_buttons`（泛型 `S`）；`icon_button` 增加 `IconButtonPalette` /
      `icon_button_with_palette`，t3code `sidebar_icon_button` 改为复用该入口。
      说明：t3code 的 36 个 SVG 与 `aa-stack/assets/icons` 中 17 个同名但属不同套（lucide 24pt vs aacode 16pt），
      因此没有合并进 `aa-stack/assets/icons` 根目录，而是独立放在 `aa_ui_rune/assets/icons`。
- [x] 拆分 `main.rs` 为 entry + `app.rs` + 平铺功能模块（2026-12-28，对齐 opencode/aacode desktop 的
      `main.rs` 极薄入口 + `app.rs` 状态/生命周期模式）：`main.rs` 只声明模块并组装 `AppSpec`；
      [app.rs](/home/aa/repos/ade_ls/aa-t3code/apps/desktop/src/app.rs) 承载 `AppState`、连接/持久化、
      `poll`、shell 投影、侧边栏宽度/时间格式/线程过滤等纯派生、根视图 `view()` 装配及单测；
      其余按功能平铺在 `apps/desktop/src/`：`chrome.rs`、`sidebar.rs`、`session.rs`、`composer.rs`、
      `projects_menu.rs`、`titlebar.rs`、`right_panel.rs`（不造通用的 `view/` 目录）。
      清理了按源码字符串计数（`include_str!("main.rs")`）的脆弱测试。
- [x] 按功能目录整理模块（2026-12-28）：平铺文件改为 `sidebar/`（`mod.rs` + `projects_menu.rs`）、
      `session/`（`mod.rs` + `timeline.rs` + `composer.rs`）、`chrome/`（`mod.rs` + `titlebar.rs` +
      `right_panel.rs`）、`settings/`（`mod.rs` 壳/导航/弹层 + `general.rs` + `appearance.rs` +
      `environments_page.rs` + `environments_map.rs` + `sharing.rs`）；根视图仍在 `app.rs`，
      `main.rs` 保持入口；不留通用 `view/` 目录。
- [x] 目录/命名整理（2026-12-28）：`session/` 更名为 `chat/`（函数 `chat_view`，元素 key `chat-view`），
      避免与 t3code provider session / RPC session 概念歧义；`settings/environments_page.rs` 与
      `settings/environments_map.rs` 合并为嵌套目录 `settings/environments/{mod.rs,map.rs}`，
      `map` 作为 `environments` 子模块；settings 页面入口统一为模块内 `view()`，去掉 `_page` 后缀。
- [x] 设置模块命名收尾（2026-12-28）：`settings/sharing.rs` → `settings/sharing_access.rs`
      （与页面 `Sharing & access` 对齐）；`LANGUAGE_OPTIONS` / `TIME_FORMAT_OPTIONS`
      下沉到唯一使用方 `settings/general.rs`。
- [x] 复用 rune-kit `Select`（2026-12-28）：`t3_ui::theme::kit(&palette)` 把 t3code 调色板适配成
      `rune_kit::Kit`（应用内不再使用 `Kit::neutral`）；General 的 Language / Time format 从手写
      `select_trigger` + `PopupList` + `display_select_open` 迁移为 `rune_kit::Select::options`
      + `SelectState`（`build_trigger` / `build_overlay`，key `display-language` /
      `display-time-format`）。proof 拆为 `general_display`（关闭菜单后断言开关与选中文本）与
      `general_select`（打开菜单断言 listbox/option 与 `aria-expanded`），共 27 条。
      新增 `.agents/rune-kit-components.md` 并在 AGENTS / workflow / conventions / docs/08 固化
      「先查 rune-kit 再写控件、Kit 必须走主题桥接」的规则。

- [x] 明确客户端运行时对应关系与设置模块归属（2026-12-28）：在 `crates/t3_client` 文档、
      AGENTS / `.agents/repo-map.md` 明确 `crates/t3_client` 即 t3code `packages/client-runtime`
      的 Rust 对应层（无 Rune 依赖；`auth`/`connection`/`supervisor`/`state`/`shell`/`timeline`/`commands`）；
      `EnvironmentsView`（`pickedEnvironmentsView` 偏好解析）从 `settings/mod.rs` 移到
      `settings/environments/mod.rs`，由 `settings` 统一 re-export。
- [x] `ConnectionCatalogDocument` 下沉到客户端运行时（2026-12-28）：对齐 t3code
      `packages/client-runtime/src/platform/storageDocument.ts`，把 `StoredTarget` /
      `StoredRoutingPermission` / `ConnectionCatalogDocument` 及其文档变更逻辑从
      `apps/desktop/src/environments.rs` 移到 `crates/t3_client/src/platform/storage_document.rs`；
      app 的 `environments.rs` 只保留路径解析、文件读写与配对流程，并补充文档默认值、反序列化默认
      字段、重复 upsert 与 PR 权限切换的单测。
- [x] `ClientSettings` 下沉到契约层（2026-12-28）：对齐 `packages/contracts/src/settings.ts`，
      把 `ClientSettings` 及权重读写逻辑移到空的 `crates/t3_contracts/src/settings.rs` 并接入
      `pub mod settings`；serde 改为 `rename_all = "camelCase"`（`loadBalancingEnabled` /
      `loadBalancingWeights`），补默认值、默认权重移除与 camelCase 解码单测；app 的
      `environments.rs` 只保留文件读写（含 camelCase 落盘断言）。
- [x] 配对流程下沉到 `t3_client::onboarding`（2026-12-28）：把 `PairingResult`、
      `pair_remote_host`、`percent_encode` 从 `apps/desktop/src/environments.rs` 移到
      `crates/t3_client/src/onboarding.rs`（对应 `connection/onboarding.ts`），拆出 host URL
      归一化、descriptor/token 解析和 token-exchange body 纯函数，并补 host/token/descriptor
      单测；`apps/desktop` 移除已无用的 `ureq` 依赖，仅保留环境目录/设置文件读写。
- [x] 状态路径对齐上游 `DesktopStatePaths.ts`（2026-12-28）：新增 `apps/desktop/src/state_paths.rs`，
      `baseDir = $T3CODE_HOME`（支持 `~`）或 `~/.t3`，`stateDir = baseDir/dev`（未配置
      `T3CODE_HOME` 的 debug 构建）或 `baseDir/userdata`；保留 `AA_T3CODE_STATE` 作为测试/隔离的
      整目录覆盖。`prefs.rs` / `environments.rs` 改为只消费 `state_paths`，补默认目录、`~` 展开、
      显式 `T3CODE_HOME` 不区分 dev 子目录、空值回退与缺失 HOME 的单测。单目标 Rune 应用不引入
      上游桌面的 `Desktop*` 命名前缀。
- [x] 多客户端路线澄清（2026-12-28）：项目目标不仅包含当前 Rune 桌面端（`apps/desktop`），
      还要做 web、CLI、移动端客户端，初期先把各客户端做齐。据此修正文档与既定边界：
      `crates/t3_contracts` / `t3_protocol` / `t3_client` 为所有客户端共享层，不得依赖 Rune/桌面
      文件系统；`state_paths.rs`、文件持久化、`t3_ui` 是当前 Rune 桌面端私有适配；`t3_client` 当前
      直接依赖 `ureq`/`tungstenite` 与 onboarding HTTP，接入 web/WASM 前需将传输与纯协议/状态拆分或
      feature 化；多客户端命名区分（如未来 `apps/web`、各端 UI crate）属于真实架构边界，不再依赖
      「单目标应用不需前缀」的假设。
- [x] 修正多客户端 UI 与包结构判断（2026-12-28）：Rune 官方支持桌面、web(WASM)、
      iOS、Android（`WEB.md` / `IOS.md` / `ANDROID.md` 及 `examples/web-hello` / `ios-hello` /
      `android-hello`），因此 GUI 端可共享 Rune 视图与 `crates/t3_ui`，Claude 此前「t3_ui 仅桌面、
      web/mobile 另建 UI crate」的表述已更正。参考 Rune examples 与 opencode desktop 布局：
      **每个目标端一个薄 app 包**（不同的 `crate-type`、wasm-bindgen/Xcode/Gradle/打包与
      target-specific 依赖），共享逻辑与 Rune UI 放库 crate；`apps/web` 可像 opencode 一样在
      wasm32 下依赖桌面 app 的 lib，`apps/cli` 不引入 Rune；`t3_client` 需按 `target_arch = "wasm32"`
      拆分原生 `ureq`/`tungstenite` 与浏览器 fetch/WS（对齐 `opencode-kit` 的 target deps）。
- [x] Rune pin 升级与桌面端改名 + web 占位（2026-12-28）：Rune rev 升至
      `d04aa428d1ea50281e3973116af439692e8b488f`（同步 `aa_ui_rune`），纳入 230 个上游提交
      （Select 指针打开高亮当前项、Markdown inline code/table、a11y、web popup/web-platform-text 等）。
      注：紧随其后的 `947f29f183` 引入了 Linux 编译回归（`rune-host` 调用仅 windows/wasm/test-helpers
      可见的 `PaintState::set_suppress_under_punch`），先 pin 最后一个可编译提交，待上游修复后再跟进。
      Rune 桌面端由 `apps/t3code` 改名为 `apps/desktop`（包名 `aa-t3code-desktop`，显示标题仍为
      `aa-t3code`）；新增 `apps/web` 占位包（`aa-t3code-web`，wasm `cdylib` 结构，暂不开发功能）。
- [x] 桌面端状态文件原子写（2026-12-28）：新增 `apps/desktop/src/state_files.rs`，对齐上游
      `packages/shared/src/atomicWrite.ts` / `DesktopConnectionCatalogStore.writeDocument`：
      临时文件 + `sync_all` + rename、Unix `0600` 新文件并保留覆盖文件权限、写 symlink 时写目标、
      清理临时文件；读取/解码/写入错误显式返回，`prefs.rs`、`environments.rs`、`app.rs` 记录警告
      并保留启动回退。补单测：round-trip + 换行/临时文件清理、覆盖写、缺失返回 None、损坏 JSON 报错、
      写入失败保留原文件、权限保留、symlink 保留。
- [x] Load balancing 组件下沉 t3_ui（2026-12-29）：新增 `crates/t3_ui/src/settings/load_balancing.rs`，
      对齐上游 `apps/web/src/components/settings/LoadBalancingSettings.tsx`：
      - `LoadPreference` 枚举 + `ALL` 顺序（Prefer/Normal/Less often/Manual only）、
        `from_weight` 按桶归一（50/缺失→Normal、0→Manual only、<50→Less often、其余→Prefer）、
        `summarize_load_preferences` 摘要；移除 `environments.rs` 的 `LOAD_PREFERENCE_VALUES` /
        `load_preference_label` 精确匹配实现；
      - 控件从循环按钮改为 `rune_kit::Select`（宽 128、Field、关闭自动均衡时禁用），三处 select 展开状态
        由 `LoadBalancingHost` 存在 `AppState.env_lb_selects`；overlay 经 `settings_content` 传入的
        `page_overlays` 挂到窗口根 layer；
      - 对齐上游选项顺序；摘要显示当前跑非 Normal 环境或 `Off`；`environment_row_shell` 抽到 t3_ui
        供 Environments 列表与 load balancing 行共用；
      - proof 更新：`environments` 场景改为点开 select 并选 `Prefer`，check_tree 改验
        `env-load-balancing-row-0`；单测覆盖权重归一、摘要拼接与选项顺序。
      已知差异：上游在环境数 < 2 时隐藏该区块，我们的演示/证明数据只有 1 个环境，暂保留展示待对齐。
- [x] Rune GUI 共享层迁移 + Load balancing 隐藏对齐（2026-12-29）：
      - `apps/desktop/src/{app.rs,sidebar,chat,settings,chrome}` 整体迁入 `crates/t3_ui/src/`，
        `AppState` / `poll` / `view` 与所有页面、视图、组件均由 Rune GUI 端共享；`apps/desktop`
        收敛为薄入口（`main.rs`、`host.rs`、`prefs.rs`、`environments.rs`、`state_files.rs`、
        `state_paths.rs`），只保留桌面进程入口与状态文件持久化适配。
      - 平台存储边界：`t3_ui::app::UiHost`（`load/save_prefs`、`load/save_catalog`、
        `load/save_client_settings`）由桌面 `DesktopHost` 实现；`UiPrefs` 模型与校验移到
        `t3_ui::prefs`，桌面 `prefs.rs` 仅负责 `ui.json` 原子读写；`environments.rs` 仅保留
        catalog / client-settings 文件读写。`view` 不再直接触碰桌面路径或文件系统。
      - 设置原语保留在 `crates/t3_ui/src/settings/primitives.rs` 并经 `t3_ui::settings::*` 导出；
        `settings/mod.rs` 为设置模态壳，页面按 `general/appearance/environments/sharing_access`
        组织，`load_balancing.rs` 组件路径不变。
      - 对齐上游 `LoadBalancingSettings.tsx`：环境数 < 2 时不渲染该区块（`is_visible` 单测 +
        proof 默认单环境断言隐藏）；新增 `two-environments` headless 场景与
        `environments_load_balancing` proof 脚本，保留双环境下的 Switch / Select 交互验证
        （`just prove` 变为 28 条断言）。
      - `just check`（t3_ui 22 个单测，含迁移后的 `app` / `prefs` / `settings` 测试）与
        `just prove`（28 条断言）全部通过。
- [x] 新增跨客户端纯共享层 `crates/t3_shared`（2026-12-29）：
      - 不依赖 Rune / 平台文件系统，可供桌面、web、CLI、移动端共用；当前收纳：
        - `prefs.rs`：`UiPrefs` 模型、默认值、合法范围校验与界面偏好常量（原 `t3_ui/src/prefs.rs`）；
          `t3_ui` 仅 `pub use t3_shared::prefs` 保持路径可用。
        - `theme.rs`：`ThemeId` / `AppearanceMode` / `Appearance`、对比度/玻璃透明度常量、
          `ThemePalette` hex 色板数据（原 `t3_ui/src/theme.rs` 的纯数据部分）；Rune 端
          `t3_ui::theme` 只负责 hex → `Color`、`Theme::tok()`、`kit()` 适配与 `preview_colors()`。
        - `sidebar_width.rs`：默认/最小宽度、视口约束与拖拽折叠判断（原 `t3_ui/src/app.rs`）。
        - `project.rs`：图标配色、`project_monogram`、`project_color_index`（原 `t3_ui/src/project_tile.rs`）。
        - `timestamp.rs`：线程时间格式化 `format_thread_timestamp`（原 `t3_ui/src/app.rs`）。
      - 相关单测随纯逻辑迁入 `t3_shared`；`just check` 与 `just prove`（28 条断言）通过。
- [x] `t3_shared::atomic_write` 与 Environments 子模块整理（2026-12-29）：
      - 新增 `crates/t3_shared/src/atomic_write.rs`：通用原子字节写 `write_file_atomically`
        （临时文件 + fsync + rename、Unix 0600/保留权限、symlink 跟随目标、失败清理与错误返回），
        低层原子写测试迁入 shared；`apps/desktop/src/state_files.rs` 收敛为 JSON 包装
        （`load_json` / `save_json` / `JsonFileError`），桌面端依赖 `t3_shared`。
      - `crates/t3_ui/src/settings/environments/` 拆分为：
        - `mod.rs`：页面组合（`env-page`）与 `EnvironmentsView`；
        - `this_app.rs`：`This app` 区块（本机环境开关、说明、确认弹窗从 settings 壳移入）；
        - `environments/mod.rs`：`Environments` 区块（环境列表/添加/重命名/负载均衡/PR sharing）；
        - `environments/map.rs`：从原 `environments/map.rs` 迁入 `environments/environments/`。
      - proof key 与页面结构保持不变；`just check` / `just prove`（28 条断言）通过。
- [x] JSON 文件错误/读写归入 `t3_shared::atomic_write` + 桌面 `state_paths` 移入 `app/`（2026-12-29）：
      - `JsonFileError`、`load_json`、`save_json` 从 `apps/desktop/src/state_files.rs` 迁入
        `crates/t3_shared/src/atomic_write.rs`（`t3_shared` 新增 `serde_json` 依赖）；桌面
        `state_files.rs` 删除，`prefs.rs` / `environments.rs` 直接使用
        `t3_shared::atomic_write::{load_json, save_json, JsonFileError}`。
      - `apps/desktop/src/state_paths.rs` 移至 `apps/desktop/src/app/state_paths.rs`，由
        `apps/desktop/src/app/mod.rs` 声明；桌面端内部引用统一更新为 `crate::app::state_paths`，
        `main.rs` 的 `t3_ui::app` 导入改名为 `ui_app` 避免与平台 `app` 模块冲突。
      - `just check` 与 `just prove`（28 条断言）通过。
- [x] `t3_shared` 契约与 `fs` feature 边界整理（2026-12-29）：
      - 对齐上游 `packages/shared/src/atomicWrite.ts` 的定位（跨宿主非 GUI 共享核心，而非全端
        浏览器安全的纯逻辑）：`t3_shared` 默认不依赖 Rune/文件系统；`atomic_write`（原子写 +
        JSON 读写）移到可选 `fs` feature 之后，`serde_json` 改为 optional 依赖；wasm 目标启用
        `fs` 时触发明确的 `compile_error!`。
      - 桌面 `apps/desktop` 显式启用 `t3_shared = { ..., features = ["fs"] }`；`t3_ui` 与 web 等
        保持默认（纯逻辑）。
      - `just check` / `just test` 改为 `cargo test --workspace --offline`，补上此前漏跑的
        `t3_shared` 单测（通过桌面端 feature 统一，`atomic_write` 测试一并运行）。
      - 同步更新 `AGENTS.md`、`.agents/repo-map.md`、`.agents/conventions.md`、`docs/08` 的契约描述。

- [x] 外观/主题系统对齐 t3code 最新 token（2026-12-29）：
      - `AppearanceMode` 默认改为 `System`（未知偏好值回退 `System`），`resolve(system_dark)` 与
        Rune `cx.system_dark()`（始终保持 OS 外观、不被 `ColorScheme` 覆盖）/上游 `Scheme::is_dark`
        一致；`view` 每帧按 `s.theme(cx.system_dark())` 解析；`Appearance` 模式卡片点击同时
        `Tx::set_color_scheme(theme::color_scheme(mode))` 同步原生 chrome；桌面入口启动时在非
        headless 下按 `ui.json` 的 `appearance_mode` 调 `.color_scheme(...)`（headless 固定
        `ColorScheme::System`，保持 proof 可重复）。
      - 移除 `ThemeColors` 中间层，`Theme { palette, sidebar, appearance }` 直接由 `ThemePalette`
        构造；删除重复 token `control_border` / `switch_off` / `sidebar_control_surface`，控件统一
        使用 `Palette.input`（对齐上游 `border-input` 与 `switch data-unchecked:bg-input`），侧边栏
        行状态独立为 `sidebar_row_hover/active/selected`。
      - T3 Code 深/浅色 token 对齐 `T3_CODE_DARK_THEME_COLORS` / `T3_CODE_LIGHT_THEME_COLORS`
        （dark canvas 保持 web `getStandardThemeColors("dark")` 覆盖的 `#000000`）：dark
        `muted #818181`、`border #191919`、`input #1e1e1e`、`accent/action #346bf1`、
        `accent_surface/hover #141414`、`destructive #fb414a`、sidebar row `#131313/#1a1b1b/#111111`，
        `sidebar_border #141414`；light `canvas #fcfcfc`、`sidebar #fafafa`、`fg #27272a`、
        `border #e4e4e7`、`accent #1b4ed8`、`destructive #fb2c36`、sidebar row
        `#fcfcfc/#ffffff/#ffffff`。`apply_contrast` 对齐 `appearanceContrast.ts`
        （`base=min(c,100)%`、`border-boost=max(c-100,0)/4%`），作用于 `border/input/divider` 与
        `sidebar.border`。
      - `Theme::from_prefs(..., system_dark)` / `color_scheme()` / `AppState::theme(system_dark)`
        显式穿透；所有视图改为接收 `&Theme`（settings 子页接收 `Palette`），不再在视图内隐式读
        全局偏好。
      - proof/`check_tree.py` 同步新 token：settings/确认弹窗边框 `#191919`、destructive 按钮
        `#fb414a`、outline 按钮边框与开关关闭轨道 `#1e1e1e`；新增 `appearance_light` proof
        （点击 Light 模式卡片，断言 light canvas/sidebar/divider 与选中态）；`just check` 与
        `just prove`（29 条断言）通过。

- [x] 修复 onboarding token-exchange 请求体（2026-12-29）：`t3_client::onboarding::token_exchange_body`
      原格式化字符串在字段间带入大量字面空格，导致 `application/x-www-form-urlencoded` 字段名/值被污染；
      改为字段数组 + `&` 拼接并统一 `percent_encode`，单测改为精确断言完整 body 且不含任何空白。
      另修正 Appearance 模式卡片预览：显式 Light/Dark 卡片使用自身模式配色（`resolve(false)`），
      不再跟随当前解析结果。

- [x] 侧边栏 / 右面板分割线悬停显示 resize 光标（2026-12-29）：Rune 的 `on_drag` 不会自动给光标，
      为 `sidebar-resize` 与 `right-panel-resize` 加 `El::cursor(Cursor::ResizeEw)`（官方悬停 cursor
      API）；新增 `resize_handles_show_horizontal_resize_cursor` 单测，用 `rune::Runtime` +
      `pointer_move` 验证两个拖拽 rail 的当前光标为 `Cursor::ResizeEw`。

- [x] 面板拖拽 rail 与分割线同中心（2026-12-29）：此前 `sidebar-resize` 在侧边栏右缘内 4px
      （中心比 1px 分割线偏左 1.5px）、`right-panel-resize` 在右面板体内左侧 4px（中心比分割线
      偏右 2.5px），悬停高亮块明显偏向一侧。新增 `crates/t3_ui/src/chrome/panel_resize.rs`
      统一构造：15px 全高命中区（透明、`hover_group` + `Cursor::ResizeEw`）+ 3px 居中的高亮条
      （`group_fill(border)`，分割线左右各 1px），rail 以 `center = divider_left + 0.5` 居中并作为
      根视图 overlay 叠在主区域/面板之上，命中区可跨分割线两侧。`check_tree.py` 增加侧边栏
      （含拖拽后）与右面板的 handle/高亮条中心与分割线中心对齐断言；Runtime 单测更名为
      `resize_handles_center_on_dividers_and_show_resize_cursor`，覆盖分割线两侧悬停 cursor。
- [x] 时间线对齐第一步：共享行派生 + 分类渲染（2026-12-29）：
      - 新增 `crates/t3_shared/src/timeline.rs`（不依赖 Rune）：`TimelineRowKind` 覆盖
        user/assistant/reasoning/proposed_plan/todo/file_change/command/notification/
        system_notice/error/other，`derive_timeline_rows` 生成稳定行 id（缺省用
        `position-idx`、重复 source id 去重）、流式状态与连续用户消息 `grouped_with_*`
        标记；新增分类/稳定 id/分组单测。`t3_shared` 依赖 `t3_contracts`（dev 依赖
        `serde_json` 仅用于测试构造 Error failure）。
      - `crates/t3_ui/src/chat/timeline.rs` 改为按 `TimelineRowKind` 渲染：
        用户消息右对齐气泡、助手正文、思考/工具过程紧凑卡片、计划高亮卡片、
        通知/系统居中/错误 destructive 语义样式；流式行显示 `Streaming…`；
        行 key 从 `turn-item-{idx}` 改为稳定 `turn-item-{source_item_id}`。
      - 新增 `timeline-demo` headless 场景（覆盖全部 TurnItem 类型）与
        `scripts/proof/timeline_demo.json`，`check_tree.py --timeline-demo` 校验
        10 类行 key、顺序与标签；`just prove` 扩展为 30 条断言。
      - 尚未覆盖（后续切片）：工具活动分组/折叠、turn/attempt fold、滚动跟随释放与
        线程位置记忆、虚拟列表、minimap、历史加载、审批行与 clipboard/selection 操作。
- [x] 澄清默认主题侧边栏与主画布背景（2026-12-29）：核对上游 `index.css`（`:root:is(.dark,.dark *)` `--background:#000`、
      `[data-app-sidebar]:is(.dark,.dark *)` `--sidebar:var(--card)`=`#000`）与 `themeColors.ts:23-31`
      （`getStandardThemeColors("dark")` 把 `T3_CODE_DARK_THEME_COLORS.canvas` 的 `#0a0a0a` 覆盖为 `#000000`），
      默认 `T3 Code` 深色下侧边栏与主画布底色同为 `#000000`，视觉层次来自 `index.css` 的 `--surface-grain`
      （SVG fractalNoise，`opacity 0.035`，`body` 与 `bg-sidebar` / `bg-background` 的 `surface-grain` 表面均叠加）；
      仅 Grove/Ocean/Ember/Iris 深色内置主题的侧边栏比 canvas 浅。修正 `t3_ui/src/app.rs` 与
      `t3_ui/src/theme.rs` 中残留的「侧边栏纯黑 + 主区域 #0a0a0a」过时注释，并新增
      `canvas_and_sidebar_match_upstream_theme_palettes` 单测锁定 6 主题 × 深浅色的 canvas/sidebar 值。
- [x] 时间线左侧轮次导航条 TimelineMinimap（2026-12-29）：
      - `crates/t3_shared/src/timeline.rs` 新增 `TimelineMinimapItem` /
        `derive_timeline_minimap_items`（只为 UserMessage 行生成标记，收集该轮最后一个非空
        AssistantMessage 文本）与 `timeline_minimap_rail_height` /
        `timeline_minimap_mark_top`（8pt 间距、最大 360pt），补单测。
      - 新增 `crates/t3_ui/src/chat/timeline_minimap.rs`：在聊天 lane 左侧 gutter 渲染
        24×2px 横线，点击调用 `tx.scroll_into_view` 跳转并记录激活轮次；
        `PERSISTENT_GUTTER = 48pt` 对齐上游常驻阈值。
      - `chat_view` 改为居中 `chat-width` lane（按 `main_width` 推导 lane 宽度与左右 gutter），
        `timeline` / `minimap` 共用 `derive_timeline_rows` 结果；`AppState` 增加
        `timeline_minimap_active`。
      - `timeline-demo` 场景加入第二个用户轮次，`check_tree.py --timeline-demo` 校验
        minimap 位于侧边栏分割线与聊天 lane 之间、标记数量与轮次顺序；`just prove` 仍为
        30 条断言且全部通过。
- [x] 修正默认深色侧边栏背景为 `#111111`（2026-12-29）：用浏览器直接读取运行中的
      t3code 前端（`html.dark`、无 `data-theme-id`、无 `--app-theme-*`，即默认黑色模式）
      计算样式，得到主画布 `--background: #000`、`--sidebar: var(--card)` =
      `color-mix(in srgb, oklch(14.5% 0 none) 97%, #fff)` = `#111111`；此前误把
      `T3_CODE_DARK_THEME_COLORS.sidebar`（`#000000`）当成最终值，导致我们侧边栏与主画布同色。
      将 `t3_code_dark().sidebar` 改为 `#111111`，同步 `t3_shared`/`t3_ui` 单测、
      `check_tree.py` 侧边栏背景断言与注释；docs/08 同步实测事实。
- [x] 更正上一条：默认 `T3 Code` 深色侧边栏回到 `#000000`（2026-12-29）：继续在真实 t3code
      前端 DOM 上验证，发现侧边栏容器带 `data-app-sidebar`，其 `@variant dark` 作用域
      `--card: #000; --sidebar: var(--card)` 使 `bg-sidebar` 的实际计算值是 `rgb(0, 0, 0)`，
      上一条读到的 `#111111` 只是根级 `--sidebar`（未作用在侧边栏容器上）。因此把
      `t3_code_dark().sidebar` 改回 `#000000` 并同步所有断言/文档；侧边栏与主画布的视觉
      差异来自 `surface-grain`（SVG fractalNoise，opacity 0.035）与侧边栏行/边框层级。
      Rune 可用 `Pixels` + `PixelsWrap::Repeat` 复刻该噪点纹理（当前尚未接入）。
- [x] Settings 对齐第一阶段：Providers（2026-12-29）：
      - 新增 `crates/t3_contracts/src/provider.rs`：`ServerProvider` / `ServerProviderAuth` /
        `ServerProviderModel` / `ProviderInstanceConfig` / `ProviderSnapshot::from_config`，
        `ProviderInstanceConfig` 用 `extra` flatten 保留 `environment`、`usageAccess` 等未知字段，
        补 snapshot 解析与 Unknown 字段保留单测。
      - 新增 `crates/t3_shared/src/provider.rs`：对齐上游 `resolveProviderInstanceEnabled`、
        `withProviderEnabled`、`deriveProviderInstanceRows`、状态摘要（Off/Not installed/
        Not signed in/Needs attention/Unavailable/Signed in/Ready）与 `derive_provider_rows`；
        补充默认开关、toggle 无损写回、状态派生单测。
      - `t3_client` 支持通用一元 RPC：`Control::RequestUnary` /
        `SupervisorHandle::request_unary` + `commands::UPDATE_SETTINGS = "server.updateSettings"`。
      - `t3_ui` 新增 `settings/providers/mod.rs` + `advanced.rs`（Agents 分组 → Providers 导航，
        双栏列表 + 详情/模型列表/启用开关；Advanced 分组接入 `settings.autoUpdateProviders`
        开关），`AppState` 保存 `provider_snapshot`（含 `auto_update_providers`）与
        `selected_provider_instance`，`apply_config` 解析 snapshot；provider 开关写回
        `providerInstanceMutation.upsert`，自动更新写回 `patch.autoUpdateProviders`。
      - `settings_row` 标题与描述补 `.wrap()`，避免长文案产生布局溢出警告。
      - 新增 `provider-demo` 场景与 `scripts/proof/providers_demo.json`，`check_tree.py --providers-demo`
        验证导航、双栏布局、点击切换 provider 详情、状态文案与模型数量；`just prove` 扩展为
        31 条断言。
      - Settings 对照审计（当前仅完成 Providers 首屏）：
        已有面板 General / Appearance / Environments / Sharing & access / Maintenance / Labs / About
        + 新增 Providers；上游仍缺少 Agents（Tools / Threads / Browser / Devices / Scheduled tasks）、
        Code（Projects / Source control & issues / Worktrees）、Preferences（Chat / Diffs & PRs /
        Keybindings / Voice / SnapShots）等，且 Maintenance/Labs/About 仍含静态占位。
        Provider 后续待做：刷新状态/更新 CLI、新增与移除实例、登录/安装流程、模型收藏/偏好、
        project provider overrides、usage limit sources、text generators、autoUpdate/health interval。
- [x] 复刻 t3code `--surface-grain`（2026-12-29）：在浏览器中直接把上游 `index.css:2034`
      的 grain SVG 渲染到 256×256 canvas 并读取全部 65536 像素，实测结果为完全均匀的
      `rgba(0, 0, 0, 9)`（即 `rgba(0, 0, 0, 0.035)`，而非可见噪点）。在
      `Theme::from_prefs` 中对 `palette.bg` 与 `sidebar.bg` 于 sRGB 空间乘 `0.965`
      等价复刻这层遮罩（Rune `Color` 存线性光，需先 sRGB 编码再解码），同步更新
      `t3_ui` 全部 12 组主题色断言与 `check_tree.py` 浅色断言；默认深色 `#000000`
      乘 0.965 仍为 `#000000`。
- [x] Providers Advanced 补齐（2026-12-29）：
      - 新增 `crates/t3_contracts/src/background_activity.rs`：对齐 `BackgroundActivitySettings` /
        `BackgroundActivityOverrides` wire 结构（duration 以毫秒 number 序列化，解析兼容数字字符串/
        `{millis}`）；`ProviderSnapshot` 增加 `background_activity` 及 legacy
        `backgroundActivityProfile` / `providerHealthRefreshInterval` 回退字段。
      - 新增 `crates/t3_shared/src/background_activity.rs`：三档预设解析、custom overrides、
        legacy 回退、秒数换算与 `background_activity_override_settings`（30s 步进/Reset 语义），
        补单测。
      - `settings/providers/advanced.rs` 新增 `Provider health check interval` 行：减/加 30s、
        显示秒数、临时/预设差异时显示 Reset；写回 `server.updateSettings` 的
        `backgroundActivity` patch；`provider-demo` 展示 custom 60s 覆盖，proof 校验数值与 Reset。
- [x] Settings 对齐第二阶段：Maintenance（2026-12-29）：
      - 新增 `crates/t3_contracts/src/server_settings.rs`：`ServerSettingsSnapshot` 解析
        `enableProviderUpdateChecks`（默认 true）、`autoUpdateProviders`（默认 false）、
        `continueThreadsAfterServerUpdate`（默认 true）、`keepAwakeWhileAgentsWork`（默认 true）、
        `backgroundActivity` 与 legacy 回退字段；把 backgroundActivity/autoUpdate 从
        `ProviderSnapshot` 拆出到 `AppState.server_settings`，补 3 个单测。
      - 新增 `crates/t3_ui/src/settings/maintenance.rs`：Updates（Provider update checks /
        Continue threads after restarts）、Background（Keep awake while agents work）三个真实
        switch，经 `server.updateSettings` 写回；Diagnostics 保留连接状态、server version、
        platform/protocol、host/cwd 的真实 snapshot 数据。
      - 新增 `maintenance-demo` 场景 + `scripts/proof/maintenance_demo.json`，检查分区、
        设置行、真实诊断信息以及点击 update checks 开关后的状态；`just prove` 扩展为 32 条断言。
      - 尚待接入的 Maintenance 内容：Background activity profile 编辑、Compact idle threads、
        Storage cleanup、Agent feedback / View diagnostics 入口。
- [x] 按桌面端 Electron 实测重做 `--surface-grain`（2026-12-29）：用 spectacle 截取运行中的
      t3code 桌面端并量像素，侧边栏空白区为 `(9~14)` 噪点分布（众数 11、12），主画布为
      `(0,0,0)`；同页面在 headless 浏览器预览里两侧都只有 `(3~4)`，之前把 grain 误判为
      均匀 `rgba(0,0,0,0.035)` 黑遮罩并乘 `0.965` 的实现是错的。现移除该乘算，恢复全部
      12 组主题底色断言与 `check_tree.py` 浅色断言；新增 `t3_ui::surface_grain`，以
      Perlin 4 octaves（baseFrequency 0.9、stitchTiles、opacity 0.035、256×256）生成
      白色低 alpha 噪点 `Pixels`，在 `sidebar::sidebar` 用 `El::pixels_tile` 平铺于侧边栏
      表面（去掉 header/footer 的不透明 fill 以免遮盖 grain），主画布保持纯色。
- [x] Rune 升级到 `fae33333e03aef1b3c4aa2a9f8b656b482c37c19`（2026-12-29）：
      - 同步 `Cargo.toml` 与 `aa_ui_rune/Cargo.toml` 的 rune rev；相较 `d04aa428d1` 纳入 147 个提交，
        包括 scroll_to_bottom/focus-reveal 按 viewport 隔离、虚拟列表命中与超高行修正、Markdown
        拖选/表格/高亮缓存、单行输入粘贴换行处理、SegmentedControl 选中描边、web canvas 滚动与首帧等。
      - Linux `cargo check --workspace`、`just check`、`just prove`（32 条断言，含 providers/maintenance/
        timeline/environments proof）全部通过；确认 `947f29f183` Wayland native_view_under 不再阻塞当前构建。
      - `f45386f510` 将 rune-devtools 改为 tooling feature 门控；当前根依赖仍使用默认 feature（含
        devtools），headless tooling 正常；后续精简 feature 时需显式保留。
- [x] 用上游 SVG 真实烘焙纹理替换手写 Perlin `surface-grain`（2026-12-30）：Rune 的 SVG
      渲染器不支持 `feTurbulence`，之前手写 Perlin 近似并引入 `OPACITY=0.085` 校准系数。
      现改为用同引擎 Electron 把上游 `apps/web/src/index.css:2034` 的 SVG data URL 离线渲染
      成 256×256 灰度纹理（`crates/t3_ui/src/surface_grain_data.bin`，分布 `0~8`、众数 3、
      均值 3.15、边界无缝），嵌入 `surface_grain.rs`；按上游 `body` +
      `bg-sidebar surface-grain`（`apps/web/src/components/ui/sidebar.tsx:352`）在侧边栏叠
      两层 `El::pixels_tile`。移除全部手写噪声算法与强度魔法数，同步单测与
      `docs/t3code/browser-inspection.md`。

- [x] Maintenance Background activity 完成（2026-12-30）：
      - `t3_shared::background_activity` 新增 profile option 归一化、`background_activity_profile_settings`、
        `background_activity_shared_policy_settings`、`reset_background_activity_settings`、
        `BackgroundActivityOverridePatch` / `background_activity_override_patch` 与时间换算 helper，
        补 3 个单测（预设归一化、custom 保留、字段 patch）。
      - 新增 `t3_ui::settings::background_activity`：Maintenance 行（Balanced/Performance/Battery saver/
        Advanced 下拉 + Configure）与完整 `Background Activity` 弹窗（共享策略、Git fetch、Provider health、
        Host power active/idle 四个 interval、四个 pause 开关、Reset all/Done）；所有修改写回
        `server.updateSettings.backgroundActivity`。
      - 抽出 `settings::primitives::interval_seconds_field`（`-`/值/`+`），Providers Advanced 的
        provider health check interval 复用同一控件；`AppState` 增加 profile/policy select 状态与弹窗 open。
      - 新增 `maintenance_background_dialog` proof 场景（打开弹窗、Git fetch +5s、Provider health +30s、
        Pause on battery 开关），`just prove` 扩展为 33 条断言，全部通过；`just check` 通过。
      - 尚待接入：Maintenance 的 Compact idle threads、Storage cleanup、Agent feedback / View diagnostics；
        Labs 的实验开关与 About 的真实版本/法律链接。
- [x] 侧边栏对齐第一步 + 差异清单（2026-12-30）：新增 `docs/t3code/sidebar/todo.md`，逐项记录
      与上游 `Sidebar.tsx` / `SidebarChrome.tsx` / `SidebarThreadHeader.tsx` /
      `SidebarThreadGroup.tsx` / `SidebarThreadRow.tsx` / `threadRowLayout.ts` /
      `relativeTime.ts` 的差异，并区分必要项与非必要项（T3 Code 字标、后退/前进箭头、
      分组、状态徽标、footer 其余图标等列为非必要/待接入，不做无功能占位）。
      必要改动：`t3_shared::timestamp::format_compact_relative_time` 复刻上游
      `formatCompactRelativeTime`（`now` / `33m` / `3h` / `2d`），`ThreadRow.updated_at`
      改用相对时间；移除线程行中硬塞的第三行 `status + provider`，对齐上游默认行布局
      `top: [projectIcon, projectName, spacer, time]` + `middle: [title]`。
- [x] 图标资产统一到 `aa-stack/assets/icons`（2026-12-31）：
      - Rune 内联的 11 个工具图标（open/undo/redo/play/pause/cut/copy/paste/delete/split/export）
        全部提取为独立 SVG；随后将 `aa_ui_rune/assets/icons` 的 47 个文件合并进仓库根共享图标目录，
        移除 Rune 局部目录并改 `aa_ui_rune/src/icons.rs` 从根目录 `include_str!`。
      - 合并前去重 9 个完全相同文件；对仅 PascalCase 冲突的 4 个 Lucide 图标
        （`chevron-down`/`chevron-right`/`circle-help`/`square-pen`）按既有规则加 `-1` 后缀。
      - `aa_icons/build.rs` 改为逐变体 `#[strum(serialize = "<文件 stem>")]`，修复此前
        `folder_git_2`/`undo_2` 及 kebab-case 文件名无法反解析的 `test_no_dangling_icons`。
      - `aa_ui_rune` 7 项测试、`aa_icons` 6 项测试、`just check` 全部通过。
- [x] Rune 图标改为 build.rs 自动生成（2026-12-31）：
      - 新增 `aa_ui_rune/build.rs` 扫描仓库根 `assets/icons/*.svg`，在 `OUT_DIR` 生成全部 `Icon`
        静态常量；常量名按文件名转 `UPPER_SNAKE_CASE`，`Icon.name` 用文件 stem，`Icon.view`
        从根 `<svg viewBox>` / `width` 解析。`aa_ui_rune/src/icons.rs` 改为 `include!` 生成文件。
      - 不再保留旧语义别名，直接迁移应用端调用：`WINDOW_*` → `GENERIC_*`、`SIDEBAR_*` →
        `THREADS_SIDEBAR_*`、`FOLDER`/`PLUS`/`INFO`/`MAXIMIZE`/`COPY`/`ELLIPSIS`/`CIRCLE_HELP`/
        `CHEVRON_DOWN`/`CHEVRON_RIGHT`/`SQUARE_PEN` → `*_1` 等。
      - 测试改为校验全部根资产与生成常量一一对应、`Icon.body` 与文件字节一致、独立 SVG 格式及
        view 尺寸；`aa_ui_rune` 6 项测试、`just check` 通过。
- [x] Rune 升级到 `5f6a44bebfe71ff04f8e9eadd8fa63f0735800f2`（2026-12-31）：
      - 从 `fae33333e03` 前进 69 个提交（42 fix / 19 feat / 3 perf），包含文本输入滚动与 IME
        preedit 修复、`rune-edit` undo/redo `is_pristine` 修复、Combobox 24pt hit-slop、
        `OffscreenPlacement::ClampToNearest`、devtools tree JSON `effectiveFill`/`outline` 等。
      - 同步更新 aa-t3code、aa-stack 根与 `aa_ui_rune` 的 `rune`/`rune-kit` rev 与 Cargo.lock；
        `aa_ui_rune`、`just check` 验证通过。
- [x] 图标按钮迁移到 `rune_kit::IconButton`（2026-12-31）：
      - `sidebar_icon_button` 内部改用内置 `rune_kit::IconButton`（`ControlSize::Large` + `Ghost`
        + 侧边栏 `ButtonSkin`、6pt 圆角），移除临时对比按钮。
      - 删除 `aa_ui_rune` 重复的 `icon_button` / `icon_button_with_style` /
        `icon_button_with_palette` / `IconButtonPalette` / `IconButtonStyle` 实现；`just check`、
        `just prove` 验证通过。
- [x] `/settings/providers` 继续对齐（2026-12-31）：
      - 对齐 `SettingsSidebarNav`：Providers 导航改用 `BotIcon`（`BOT`），Environments 保持
        `SERVER`。
      - 对齐 `ProviderInstanceIcon`：列表行与详情标题按 driver 映射品牌图标（OpenAI、Claude、
        OpenRouter、Ollama、Copilot、Gemini、xAI 等），未知 driver 回退首字母 badge；详情补充
        账号 Email / Endpoint 元信息（`ProviderRow` 新增去空白的 `auth_email` / `auth_endpoint`）。
      - 新增 Providers 标题右侧 Refresh 按钮（`rune_kit::IconButton` + `REFRESH_CW`），真实调用
        `server.refreshProviders`（`refreshModels: true`、`reloadSecrets: true`）；`ClientEvent::CommandResult`
        增加 `tag` 以区分刷新响应并写回 provider snapshot；根资产新增 Lucide `refresh-cw.svg`。
      - 新增 `t3_shared` / `t3_ui` 单测覆盖邮箱/端点派生、driver 图标映射与刷新响应解析；
        proof 增加 `providers-refresh` 断言，`just check`、`just prove`（33 条脚本断言）通过。
- [x] `/settings/providers` 按 t3code 组件继续对齐：`ProviderAppearanceSection`（2026-12-31）：
      - 新增 `settings/providers/appearance.rs` 对应 t3code `ProviderAppearanceSection` /
        `ProviderAccentColorPicker`：Display name 输入（Enter 或保存按钮写回 `displayName`）与
        Accent color 按钮（`rune_kit::Popover` + `rune_kit::ColorPicker`，支持改色与 Clear color），
        均通过 `providerInstanceMutation` 写回并保留实例未知字段。
      - `t3_ui` 启用 `rune-kit` 的 `extra-widgets` feature 以使用内置 `ColorPicker`；
        `AppState` 新增 display-name 编辑态与 accent popover 状态，`poll` 在选中/切换 provider
        时同步输入值；`ProviderRow` 图标映射保持统一。
      - 新增 `t3_ui` 单测覆盖 accent hex 归一化与实例字段保留；proof 增加 Appearance 分组/输入框/
        Accent 按钮断言。
- [x] 侧边栏项目范围 chip（2026-12-31）：对齐上游 `Sidebar.tsx` 在搜索行下方渲染
      `Show all projects` outline chip（`ListFilter` + 项目名 + `X`，24pt 高 / 8pt 圆角 /
      1px `input` 边框，深色 `input/32`、浅色 `popover`，hover 相反提亮；项目名 `.truncate()`）。
      仅在已选项目、项目存在且过滤后线程非空时显示；点击清空 `project_scope` 并关闭菜单，
      保留 projects 按钮的筛选圆点。新增 proof `project_filter_clear` 与
      `check_tree.py --filtered-cleared`，并扩展 `--filtered` 断言 chip 位置、高度与 aria-label。


- [x] 侧边栏线程状态徽标（2026-12-31）：
      - 按上游 `packages/client-runtime/src/state/threadStatus.ts` / `threadSettled.ts` /
        `threadSort.ts` / `models.ts` 与 `SidebarThreadRow.tsx` 拆分两层：
        `t3_shared::thread_status` 放跨客户端纯模型/派生（请求优先级、连接状态、运行状态、
        未读完成、已读失败回落、活动时间、working 时长、snooze/raised-hand 唤醒、
        状态展示与可后退规则），`t3_client::sidebar::resolve_thread_status` 负责把原始
        `OrchestrationV2ThreadShell` JSON 投影成 `ThreadStatusInput`（对齐 `presentThreadShell`
        + `shellRuntime`，含 `latestRunCompletedAt` 缺失与显式 null 区分、`activityRunStartedAt`
        缺失/null 区分、后台任务 park 规则）。
      - `ThreadRow` 改为携带派生 `ThreadListStatus` / `ThreadStatusBadge` / 活动时间 /
        `is_unread` / `is_woke`；`poll` 每 100ms 仅当 `WorkingDuration` 或相对时间文案实际变化时
        返回 changed。侧边栏右上角槽位改为 `statusNode ?? activityTime`：14pt lucide
        实心/虚线图标（`CIRCLE_DASHED` / `CIRCLE_DOT_DASHED` / `UNPLUG` /
        `CIRCLE_HELP_FILLED` / `USER_ALERT_FILLED` / `USER_FILLED` / `SHIELD_ALERT_FILLED` /
        `CIRCLE_ALERT_FILLED` / `CIRCLE_CHECK_FILLED` / `ALARM_CLOCK_FILLED`）+
        12/500 标签 + 可选时长；按 `should_recede_thread_list_row` 淡化标题。
      - 调色板新增 `error_foreground` / `warning_foreground`（12 组主题）与
        `info/success/guest/indigo-foreground`（Tailwind 固定色，按明暗派生）；
        `t3_ui::theme::Palette::from_palette` 接收实际 `Appearance`。
      - 新增 `t3_shared` / `t3_client` / `t3_ui` 单测；live proof 基础断言两条失败线程显示
        `Failed` 与新实心错误图标（`#ff6467`，14pt）；`just check`、`just prove`（33 条脚本断言）通过。

- [x] 侧边栏折叠按钮对齐上游 overlay（2026-12-31）：
      - 对齐 `AppSidebarLayout.tsx:397-427` 的 `[data-sidebar-control]`：窗口左侧窗口按钮与
        `SidebarTrigger` 改为 root 顶层 `sidebar-control` overlay（`chrome::sidebar_control_overlay`），
        固定在左上角、位于侧边栏树之外；折叠/展开只切换 `sidebar_open`、图标（`PanelLeftClose` /
        `PanelLeft` 对应 `THREADS_SIDEBAR_LEFT_OPEN/CLOSED`）与文案，始终挂载不再搬家，
        修复开关侧边栏时左侧三按钮消失/重现的闪动。
      - 侧边栏 `sidebar-topbar` 只保留拖拽区；标题栏折叠时按 `sidebar_control_width` 留出
        overlay 宽度（`pl = overlay_w + 8`），避免面包屑与窗口按钮重叠；移除独立 `sidebar-expand`。
      - 新增 `chrome` 宽度单测；proof 断言展开/折叠两态 `sidebar-control` 均在 root 顶层、
        `sidebar-toggle` 与左侧窗口按钮都在其内且文案正确；`just check`、`just prove` 通过。

- [x] 侧边栏货架分区标题（2026-12-31）：
      - 对齐 `Sidebar.tsx:4447-4495` 的 Working / Snoozed / Settled 三个货架标题
        （`CollapsibleSectionHeader`：32pt 高、muted 12/500 文案、右侧计数与 chevron、
        `mt-auto` 贴底，空货架不可点击，Snoozed/Settled 默认折叠）。
      - `t3_shared::thread_status` 新增 `SidebarSection`、`effective_snoozed`、
        `resolve_thread_list_section`、`resolve_sidebar_section` 与 `pinned_at` 字段；
        `t3_client::sidebar::resolve_thread_section` 投影原始 shell JSON。
      - `ThreadRow` 携带 `section`；`AppState` 持有 `expanded_shelves` + `toggle_shelf`；
        `sidebar::shelf_header` / `thread_list_row` 抽出唯一构造器。
      - 新增 `t3_shared` / `t3_client` / `t3_ui` 单测；`check_tree.py` 断言三个货架标题
        高度 32pt；`just check`、`just prove`（33 条脚本断言）通过。

- [x] 实心状态图标镂空修复（2026-12-31）：
      - 发现 Rune 图标图集光栅化不合成 `<mask>`，导致上游 `FilledGlyphIcon`
        的 7 个实心状态图标（`CircleAlertFilled` / `CircleCheckFilled` /
        `CircleHelpFilled` / `ShieldAlertFilled` / `UserAlertFilled` / `UserFilled` /
        `AlarmClockFilled`）退化为纯色圆点，`Failed` 丢失中间的 `!`。
      - 在 `aa-stack` 中改为无 mask 的 `fill-rule="evenodd"` 复合路径镂空，
        保留与上游相同的外轮廓与镂空图案；`aa_ui_rune` 新增防回归单测
        `filled_status_icons_are_mask_free_evenodd_paths`。
      - proof 截图放大核对 `Failed` 已显示红色实心圆 + 黑色 `!`；`just check`、
        `just prove` 通过。

- [x] 侧边栏货架显示条件与线程行第三行校正（2026-12-31）：
      - 修正货架标题渲染条件对齐 `Sidebar.tsx:2607-2615`：Working / Snoozed 仅 count > 0
        显示，Settled 始终显示（此前 0 时也渲染三个标题）。
      - 恢复线程行真实第三行 `environment:wide`（`SidebarThreadRow.tsx:1680`）：
        `AppState.environment_label` 由 `ConfigStreamEvent::Snapshot` 的
        `config.environment.label` 提供，14pt `SERVER` 图标 + 12/500 muted 标签；
        不再只在 `status + provider` 假行与无第三行之间摇摆。
      - `check_tree.py` 补「Working/Snoozed 为 0 不显示，Settled 始终显示」断言；
        `just check`、`just prove` 与 `head.png` 核对通过。

- [x] Providers 组件逐项对齐（Add provider / Account / Launch settings / Models，2026-12-31）：
      - 按 t3code 组件拆分补全 `/settings/providers` 缺失组件：
        `AddProviderInstanceDialog`（`providers/add_provider.rs`，顶部 `Add provider` 打开模态、
        provider 选项/Display name/ID/Accent color，通过 `providerInstanceMutation { operation: "create" }`
        创建并选中；校验 ID 规则、默认名字/后缀与 codex `setupMode: "existing"` 对齐
        `newProvider.ts`）、`ProviderAuthenticationSection`（`providers/authentication.rs`，
        账号状态文案与 Sign in/Cancel/Sign out，基于 `provider.auth.subscribe` 流与
        `provider.auth.start|cancel|logout`；`t3_client` 新增订阅控制与 Raw 事件单测）、
        `ProviderEnvironmentSection`（`providers/environment.rs`，Launch settings 下
        environment 变量增删改、secret 引用保留与 upsert 写回）、
        `ProviderModelsSection`（`providers/models.rs`，收藏/可见/隐藏分组、过滤/批量隐藏、
        上下移动、可见开关、Add/Remove custom model 写入 `instance.config.customModels`；
        纯逻辑在 `t3_shared::provider_models`，偏好走 `setModelFavorites` /
        `setModelsHidden` / `setProviderModelOrder`，`ServerSettingsSnapshot` 新增解析
        `favorites` 与 `providerModelPreferences`）。
      - `ServerProvider` 新增 `setup`、`ServerProviderModel.capabilities`、`ServerProviderAuth.can_logout`；
        新增 `t3_contracts::provider_setup::{ServerProviderSetup, ProviderAuthState, ProviderAuthMethod}`。
      - 单测覆盖模型分组/排序/过滤/批量隐藏/自定义模型校验与配置保留、添加校验与默认值、
        账号文案、环境变量解析与 secret 保留、settings 解析与 auth Raw 事件；
        `check_tree.py --providers-demo` 增加 Account/Launch settings/Models/Add 按钮断言，
        新增 `providers_codex` proof（收藏模型、环境变量行、Sign out、Add provider 弹窗）。

- [x] Environments 组件逐项对齐（AddEnvironmentDialog / RenameEnvironmentDialog，2026-12-31）：
      - `Add environment` 由页内展开表单改为 t3code `AddEnvironmentDialog` 模态
        （`settings/environments/environments/add_environment_dialog.rs`）：标题
        `Add Environment` + 说明、Remote link 模式卡片（当前客户端无 SSH 桌面桥，不渲染
        SSH 卡片）、Host/Pairing code 字段、配对 URL 提示、错误行与全宽 `Add environment`
        按钮；关闭/点击遮罩/Escape 清空表单。移除旧的 `Current server / Connect` 行及
        不再使用的 `AppState::connect` / `launch` 字段。
      - `Rename…` 由页内区块改为 t3code `RenameEnvironmentDialog` 模态
        （`rename_environment_dialog.rs`）：Name 输入框（placeholder `Machine name`）、
        Cancel/Save、关闭按钮；对齐上游阻塞提示（未连接/远端环境 `Connect to this
        environment to rename it.`、旧 server `Update T3 Code on this environment to rename
        it.`）、名称未变化或超过 64 字符时禁用 Save、空名称回退机器名；保存同步
        `server.updateSettings` 的 `environmentName` patch。`ServerInfo` 新增解析
        `environment.capabilities.environmentName`。
      - `t3_client::onboarding` 新增 `parse_pairing_url_fields` /
        `parse_remote_pairing_fields`（对齐 `ConnectionsSettings.logic.ts`：query/hash
        `token`、hosted 链接 `host`+`token`、origin 归一化与必填错误文案），并补单测；
        新增共享图标 `chevrons-left-right-ellipsis`（aa-stack）用于 Remote link 卡片。
      - `check_tree.py` 的 `--environments` / `--environments-menu` 改为断言两个模态的
        layer/panel/标题/字段/按钮并确认旧页内区块消失；两个 proof 场景树断言通过。

- [x] Environments Map 组件细节对齐（2026-12-31）：
      - `map.rs` 补齐上游 `FleetCanvas` / `FleetScene` / `FleetLegend` / `FleetDetails` 细节：
        24*scale 点阵背景画布；节点卡片状态圆点（成功绿/未连接 muted）、选中 2px primary
        描边、禁用态降透明度与 muted 描边、标签两行截断；客户端胶囊节点描边/填充；
        路线按状态着色/线宽/虚线（In use success 1.75，Offline muted/60 1.0 dash 4 4），
        缩放时同步线宽/虚线/间距；图例线宽按 `ROUTE_STYLES.width + 0.25`。
      - 工具栏与交互对齐：搜索状态 `N match(es)` / `No machine by that name`（`role=status`）
        与 Enter 选中首个匹配；上游仅在有 linking ready 环境时显示 `Link several…`，
        当前无 peer link 能力故移除该占位按钮与帮助中的 Shift 多选说明（帮助改为项目符号列表）；
        点选同一节点再次点击取消选中。
      - 缩放状态改为 `Option<f32>`（`None` = 自动 fit / 上游 `held === null`），`Fit` 在自动
        fit 时禁用（`disabled` + 降透明度），缩放步进 0.8/1.25。
      - 详情栏对齐：默认 `FleetSummary`（`N machines, no links`）；选中环境复用带
        Pin/Switch/More 操作的 `EnvironmentRow`，副标题与 List 行共用
        `environment_subtitle`（`This machine · Connected` / `Remote link · Not connected`，
        关闭为 `Off`）；选中当前环境且未连接时提供 `Reconnect` 行（恢复
        `AppState::launch` 与 `app::reconnect`）；选中客户端显示 `This device` +
        `N of M connected` + `Each line from here is a saved route to an environment.`。
      - 新增单测覆盖路线状态/线宽虚线、搜索文案、FleetSummary/ClientDetails 计数与
        `reconnect` 无凭据提示；新增 `env_map_env_details`、`env_map_client_details`、
        `env_map_zoom` 三个 proof 场景并更新 `check_tree.py` 断言。

- [x] Sharing & access 单环境分支对齐（2026-12-31）：
      - 依据 `ConnectionsSettings.tsx:198-292`：单环境（选中状态）渲染 `Clients` +
        带 `EnvironmentMachineIcon` 的环境区块（`connections-environment`），而非多环境
        的 `Clients` + `Settings`。`sharing_access` 拆为 `clients` / `connections` /
        `settings` 三个子模块，`mod.rs` 按 `env_catalog.targets.len() > 1` 分支组装。
      - `primitives::settings_section_with_icon` 支持 16pt 标题图标与标题下说明；
        `connections.rs` 标题取 `info_label(s)`、图标取 `server_info.machine_kind.icon()`，
        右侧 `More actions for this machine` 菜单复用 `Rename…` 对话框，区块内 `Version`
        行显示 `server_version · hostname`。
      - `clients.rs` 对齐 `Clients` 标题与上游说明；`settings.rs` 按 `ACCESS_SETTINGS`
        顺序实现五个开关标题，`Require approval for new devices` / `Preview tunnel`
        通过 `server.updateSettings` 真实写入（`ServerSettingsSnapshot` 新增
        `require_connect_device_approval` 与 `preview_tunnel` 字段及单测）。
      - `check_tree.py` 的 `--sharing-access` 断言改为单环境结构；组件细节与待接线
        协议见 `docs/t3code/settings/sharing_access/components.md` 与 `todo.md`。

- [x] `SettingsSection` 改为构建器式（2026-12-31）：
      - 合并 `settings_section` / `settings_section_with_title_action` /
        `settings_section_with_icon` 为 `primitives::SettingsSection`（无 `Builder` 后缀），
        提供 `new(key, title)` + `.icon()` / `.description()` / `.title_action()` /
        `.header_action()` / `.rows()` / `.build(p)`，对齐 `rune-kit` 的 `.build(&kit)` 约定，
        消除 8 参数函数与 `*_with_*` 家族。
      - 导航枚举 `SettingsSection` 更名为 `SettingsNavSection`，避免与构建器同名；
        同步更新全部 17 处调用点与导入。

- [x] `SettingsSection::build` 改接收 `&Kit`（2026-12-31）：
      - 对齐 `rune-kit` 的 `.build(&k)` 约定：标题/说明/图标/分隔线与选中色统一读取
        `theme::kit(&p)` 的语义 token（`text_base` / `text_muted` / `icon_muted` /
        `border_strong` / `border_muted` / `layer_01` / `bg_accent`），
        新增 `kit_selection_color` 并在 `theme::kit_tests` / `primitives::tests` 中
        断言与 `Palette` 路径色值等价。
      - `settings_group` 同步改为 `&Kit`；17 处 `SettingsSection` 与 4 处
        `settings_group` 调用点迁移至 `&crate::theme::kit(&p)`。

- [x] 对齐 `More actions for this machine` 并收敛菜单状态（2026-12-31）：
      - `connections.rs` 的 `more_actions_button` 对齐 `ConnectionsSettings.tsx:1203-1213`
        的 `ghost-muted` `size="icon-xs"` 按钮 + 14pt `EllipsisIcon`（`icons::ELLIPSIS_1`），
        菜单项对齐 `Pin`/`Unpin` + `Rename…`，使用 `PopupItem::leading` 图标。
      - Rune 无组件局部状态（`Cx<S>` 为 `PhantomData`、`Tx` 为空句柄），菜单状态须放
        根 `AppState`；将原先分散的 `env_routes_open` 与 `access_machine_menu_open`
        收敛为 `settings::SettingsMenu` 枚举 + `AppState.settings_menu` 单字段
        （与 `rune_kit::SelectState` 的存放方式一致）。
      - 新增 `sharing_access_machine_menu` proof 场景与 `check_tree.py` 断言。

- [x] 对齐 `Version` 行与三项机器菜单（2026-12-31）：
      - `ConnectionsSettings.tsx:1243-1285` 的 `Version` 描述是
        `[serverVersion, displayUrl].filter(Boolean).join(" · ") || "Loading…"`，
        `displayUrl` 来自 `connectionCatalogDisplayUrl` 的 `PrimaryConnectionTarget.httpBaseUrl`，
        不是 `hostname`。`t3_protocol::http_base_url` 作为 `ws_url` 的逆变换还原
        HTTP base URL；`app::poll` 写 catalog 的 `http_base_url` 与 `connections::display_url`
        统一使用该值；新增 `http_base_url_inverts_ws_url` 与
        `version_description_joins_server_version_and_display_url` 单测。
      - 菜单补齐第 3 项 `EnvironmentIconMenu`（`EnvironmentIconPicker.tsx:27-88`）：
        从 `rune_kit::PopupList` 迁移到 `rune_kit::Menu` / `MenuItem::submenu` +
        `MenuItem::radio`（启用 `rune-kit` 的 `menu` feature），原生支持二级子菜单锚定；
        7 种 `ENVIRONMENT_MACHINE_KINDS`（`Server / Cloud VM / Linux/WSL / Desktop /
        Laptop / Mini PC / Workstation`）对应 `aa_ui_rune::icons::MACHINE_*`，
        `detected` / `default` 后缀与 `updateSettings({ environmentIcon: next === detected ? null : next })`
        写入均已对齐。`ServerInfo` 新增 `detected_machine_kind`，`EnvironmentKind`
        扩展为 7 种并附 `label()` / `as_setting_str()`。
      - `SettingsMenu::MachineMore` 收敛为 `{ icon_open: bool }`（无需 anchor，菜单锚定
        自身 trigger）；新增 `sharing_access_machine_icon_menu` proof 场景与
        `check_tree.py` 的 3 项菜单 + 7 项子菜单 + Version `displayUrl` 断言。

- [x] 修正 Pin 默认状态与机器图标（2026-12-31）：
      - 上游 `storageDocument.ts:59` 的 `pinnedEnvironmentIds: []`、`presentation.ts:290`
        的 `entry.pinned === true`，新连接默认未 pin，因此 `ConnectionsSettings.tsx:1225-1228`
        默认显示 `Pin`。此前 `app::poll` 与 `add_environment_dialog` 自造的「首个环境自动 pin」
        无上游依据，导致默认显示 `Unpin`；已移除两处自动 pin，菜单默认显示 `Pin`。
      - `EnvironmentKind::icon` 对齐上游 `ICON_BY_KIND`：server/cloud/linux/desktop/laptop
        用 lucide 对应图标 `SERVER` / `CLOUD` / `LINUX` / `MONITOR` / `LAPTOP`，
        只有上游自定义的 `mac-mini` / `mac-studio` 用 `MACHINE_MAC_MINI` / `MACHINE_MAC_STUDIO`；
        此前把 laptop 换成旧版 `MACHINE_LAPTOP` 导致形状与 t3code 不一致，已改回 `LAPTOP`。
      - `check_tree.py` 的 `--sharing-access-machine-menu` 改为断言默认 `option-pin`；
        `settings/mod.rs` 单测同步断言 `Desktop = monitor`、`Laptop = laptop`。
      - `EnvironmentIconMenu` 的 `detected` / `default` 后缀上游是同行右侧小字
        （`EnvironmentIconPicker.tsx:74-80`），`MenuItem::description` 会换行改为第二行；
        改用 `MenuItem::shortcut` 在同一行单选指示器左侧渲染纯文本，行高与其他项一致。

- [x] 统一线程侧边栏与 Settings 的机器图标（2026-12-31）：
      - 上游 `state/presentation.ts:396` 的 `machineByIdAtom` 对每个环境统一调用
        `resolveEnvironmentMachineKind(serverConfig)`，侧边栏 `SidebarThreadRow.tsx:398`、
        `SidebarEnvironmentFilter.tsx:84` 与 Settings 都渲染同一个 `EnvironmentMachineIcon`
        组件（仅 `className` 尺寸不同）。我们此前在 `sidebar/mod.rs` 写死 `icons::SERVER`，
        与 Sharing & access 的 `EnvironmentKind::icon()` 不一致。
      - 新增 `crates/t3_ui/src/shared/environment_machine_icon.rs`（`EnvironmentKind` +
        `environment_machine_icon(kind, size, color)`）作为全应用唯一机器图标入口，
        与上游 `EnvironmentMachineIcon` 对齐；侧边栏线程行（`size-3` = 12pt，对齐
        `SidebarThreadRow.tsx:398`）与 `connections.rs` 的 `Icon` 菜单项均改用它，
        与 Settings 区块标题共用 `server_info.machine_kind` 派生结果；
        `shared/environment_machine_icon.rs` 单测锁定 7 种图标映射，
        `check_tree.py --sharing-access` 断言侧边栏环境图标为 12pt。
      - `EnvironmentIconMenu` 选中效果对齐上游 `MenuRadioItem`（`ui/menu.tsx:264-285`）
        的 `data-checked:bg-foreground/[0.08]`：由 `MenuItem::radio` 改为
        `MenuItem::selected` + `Menu::selected_fill(p.fg.alpha(0.08))`，只显示背景色，
        不渲染 radio 圆点；proof 断言不再出现 `menuitemradio`。

- [x] `EnvironmentMachineIcon` 构建器化与上游默认值/Linux 图标修正（2026-12-31）：
      - `shared/environment_machine_icon.rs` 改为 `EnvironmentMachineIcon::new(kind)` +
        `.size(f32)`（默认 14pt，对齐 `rune::icon` 的尺寸必填语义）+
        `.color(Color)`（默认取 `theme::kit(&p).c.icon_muted`）+ `.build(&Kit)`，
        与 `rune-kit` 构建器约定一致；侧边栏与 `Icon` 菜单项均改用构建器。
      - 上游 `resolveEnvironmentMachineKind`（`packages/contracts/src/server.ts:1350`）
        缺省值是 `"server"`，不是 `Desktop`；`EnvironmentKind::default()` 与
        `resolve_environment_machine_kind` 回退值改为 `Server`。
      - 上游 `LinuxIcon`（`apps/web/src/components/Icons.tsx:69`）是实心 Tux 企鹅，
        `aa_ui_rune::icons::LINUX` 是描边款；在共享模块中直接定义上游 SVG 的
        `LINUX_TUX` 静态图标，使 `Linux/WSL` 与 t3code 一致。

- [x] 补充 Settings → Environments 的对照文档（2026-12-31）：
      `docs/t3code/settings/environments/{components,capabilities,data-model,todo}.md`，
      按 t3code 源码梳理页面区块与各组件（This app / Environments 标题栏与 Map-List /
      SavedBackendListRow 复合副标题与 Routes-Permissions / 移除确认与 T3 Connect 弹窗 /
      CloudRemoteEnvironmentRows / EnvironmentsMap 与 FleetDetails / Add-Rename 模态 /
      EnvironmentRoutesList / LinkedEnvironmentsSettings / Load balancing / Pull request
      routing / ServerUpdatesAction）细节，记录服务端 capability 与本地/账号能力门控、
      连接目录/目标/档案/凭据/路线/呈现/FleetGraph/PeerLink/CloudLink 数据模型，
      并列出当前 Rust 实现的模型缺口、分阶段实施顺序与待确认设计点。

- [x] 侧边栏按 header / content / footer 拆分（2026-12-31）：
      `sidebar/projects_menu.rs` 移至 `sidebar/header/projects_menu.rs`；
      `sidebar/header/mod.rs` 承载 `sidebar-topbar` 拖拽区、搜索行、项目范围 chip，
      `sidebar/content/mod.rs` 承载线程行/状态槽/货架与滚动主体，
      `sidebar/footer/mod.rs` 承载设置入口；`sidebar/mod.rs` 只做容器组装与右缘拖拽 rail。
      所有元素 key 保持不变；`app.rs` 与 `.agents/` 文档同步更新路径。
      侧边栏上方的标题栏与左上角窗口控制 overlay 位于 `chrome/titlebar.rs` 与
      `chrome/mod.rs::sidebar_control_overlay`，不属于侧边栏子树。

- [x] 新增 `docs/t3code/titlebar/` 组件文档与对齐清单（2026-12-31）：
      `components.md` 逐项拆解 `TITLEBAR_H = 34` 装配位置、主标题栏面包屑与右槽、
      `data-sidebar-control` overlay 与宽度计算、`caption_buttons` / `aa_ui_rune::window_buttons`
      系统布局、`right-panel-header` 接管、`sidebar_icon_button` 唯一入口、
      `sidebar-topbar` 拖拽区、`panel_resize` 与 proof 断言；
      `todo.md` 列出真实面包屑、字标、导航历史、右面板内容与快捷键 tooltip 等剩余差异。

- [x] Settings → Environments 数据模型层按 t3code 重建（2026-12-31）：
      - `crates/t3_client/src/connection/` 拆分为 `transport`（原 `connection.rs`）、
        `model`（`ConnectionTarget` / 失败模型 / `SupervisorConnectionState`）、
        `catalog`（`ConnectionProfile` / `ConnectionCredential` /
        `ConnectionRegistration` / `ConnectionCatalogEntry`）、
        `routes`（route id/label/kind、地址分类、插入排序、去重、移除清理、
        `pendingRouteOrder`）、`presentation`（`EnvironmentConnectionPresentation`
        状态文案、MCP URL）与 `pull_request_routing`（`connectionKey` 推导与权限查询），
        均附单测。
      - `platform/storage_document.rs` 的 `ConnectionCatalogDocument` 按上游补齐
        `profiles` / `credentials` / `remoteDpopTokens` / `unlistedEnvironmentIds` /
        `pinnedEnvironmentIds` / `lastConnectedRoutes`，JSON 使用上游 camelCase +
        `_tag` 形状；移除旧的 `StoredTarget` 与 `upsert_target`，改为
        `register_connection` / `set_routes` / `remove_connection` / `remove_route` /
        `set_pr_permission_for` 等文档内变更逻辑；PR 权限以 connectionKey 绑定。
      - `t3_contracts::environment::ExecutionEnvironmentCapabilities` 解析
        `environmentName` / `environmentIcon` / `serverSelfUpdate` / `serverInstallation` /
        `peerLinks` / `pullRequests` / `connectionProbe` 等能力；`ServerInfo` 用该强类型
        结构替代 `environment_name_capability`，`ServerSettingsSnapshot` 补
        `environmentName` / `environmentIcon`。
      - UI 接线：primary 不再写入 catalog targets，`environment_entries` 从 server 信息
        派生 primary entry 并与已保存 entries 合并；Add Environment 写
        `BearerConnectionRegistration`；Rename 同步 label；PR routing 走 connectionKey；
        Map/List/Load balancing/Sharing & access 迁移到 entry 视图。
      - 未完成（后续阶段）：多环境 supervisor 与 `EnvironmentConnectionPhase` 接入列表
        复合副标题、Routes/Permissions 展开、移除确认弹窗、剩余能力门控组件。

- [x] 补充 Settings → Providers 的对照文档（2026-12-31）：
      `docs/t3code/settings/providers/{components,capabilities,data-model,todo}.md`，
      按 t3code 源码梳理 `/settings/providers` 的路由/环境访问判定、Providers 双栏与
      列表行/详情 header/advisory/program actions、Account/Launch settings/Appearance/
      Models/Advanced、ProviderSettingsForm（driver schema + secret source）、
      ProviderEnvironmentSection 草稿与 secret ref、ProviderAuth/Install/Codex ChatGPT
      全交互、AddProviderInstanceDialog 两页 wizard 与 ACP/Codex 分支，记录 auth scopes/
      RPC 契约/能力标记/managed policy/失败语义，以及 `ServerProvider`/`ProviderInstanceConfig`/
      `ServerSettingsPatch`/`ServerSettings`/模型偏好/纯逻辑（status/models/环境变量/route/
      codex）数据模型；对照当前 Rust 实现列出模型与组件缺口、分阶段实施顺序、测试/proof
      门槛与待确认设计点（多环境 scope、平台桥、ACP/Codex/Usage 范围、managed policy）。

- [x] 对齐标题栏真实面包屑（2026-12-31）：`crates/t3_ui/src/chrome/titlebar.rs` 按上游
      `apps/web/src/components/chat/ChatHeader.tsx:305-487` 与 `WorkspaceBreadcrumb.tsx:11-73`
      重写：移除 `aa-t3code` 应用名前缀与 `projects[0]` 猜测，改为当前线程自身 `projectId`
      派生的 14pt 项目图标（`project_tile_for` 唯一入口）+ muted 项目名 + `/` + foreground
      当前线程标题（14pt/500、truncate），间距 12pt（`sm:gap-3`），分隔符 `icon_muted`；
      移除对 `s.settings_open` 的依赖（设置导航有独立的 `settings-header` / `SettingsBreadcrumb`，
      不替换主标题栏面包屑）。proof 全局断言同步更新为面包屑结构与无应用名前缀，
      `docs/t3code/titlebar/{components,todo}.md` 同步。

- [x] 拆分 Settings → Appearance / General 模块（2026-12-31）：按用户新建的目录将
      `appearance.rs` / `general.rs` 拆为 `appearance/{color_scheme,themes,interface,typography,mod}.rs`
      与 `general/{sidebar,display,notifications,confirmations,privacy_telemetry,mod}.rs`；
      上游 `GeneralSettingsPanel`（`SettingsPanels.tsx:887`）的 Notifications / Confirmations /
      Privacy & telemetry 三段因 `AppState` 尚未接入对应字段，仅保留带上游出处与接线说明的预留模块
      （无死代码、无假 UI）。新增 `docs/t3code/settings/{appearance,general}/{components,todo}.md`，
      同步 `.agents/repo-map.md`、`docs/08-ui-parity-review-checklist.md`、`docs/README.md`。
      全量 `just prove` 通过（head.png + 35 条 --script 断言）。

- [x] Providers 数据模型/共享纯逻辑/客户端运行时（Phase 1，2026-12-31）：
      - 契约：新增 `secret_reference.rs`（`SecretReference`、`SettingsSecretValue`、
        `SecretSourceCheckResult`）、`model.rs`（`ModelCapabilities` / `optionDescriptors` /
        provider option selection）、`managed_policy.rs`；补齐 `ServerProvider` / `ServerProviderAuth`
        / `ServerProviderModel`、`ProviderInstanceConfig.environment`（`SecretReference`
        编解码，解码 secret 强制 sensitive）与 `usageAccess`、`ProviderInstanceMutation`、
        `ProviderAuthState` / `ProviderAuthInteraction`（5 种）/ `ProviderAuthResponse` /
        `ProviderInstallState` 及输入，`ServerSettingsSnapshot` 强类型 `projectSettingsOverrides`
        / `usageLimitSources` / `textGenerators` / `secretProviders` / `textGenerationModelSelection`，
        `ServerSettingsPatch` / `ServerSettingsUpdatePayload` / `ServerSettingsError` 与
        `ExecutionEnvironmentCapabilities` 新能力；`ProviderSnapshot` 与 UI 测试按新契约迁移。
      - 共享纯逻辑：新增 `provider_clients.rs`（内置 driver 定义、图标/标签、settings fields
        单一数据源）、`provider_environment.rs`（环境变量草稿 seed/reconcile/publish、secret
        编解码、字段与通用环境合并、managed lock 判定）、`custom_model_editor.rs`（预设/选项
        编辑/校验/合并、保存收敛）；扩展 `provider.rs`（对齐 `deriveProviderInstanceRows`
        默认槽位与 target 保留、项目 override enablement/mixed 与 override patch、文本生成
        provider 规划、状态/版本/advisory/更新状态、sign-in routing、Codex setup mode、
        managed 拒绝）与 `provider_models.rs`（折叠/held/能力标签/批量隐藏/同组移动/alias
        收藏归一化/patch builders/乐观 writes 重放/typed settings patch 应用）。
      - 运行时：`t3_client` 补 `provider.auth.respond/complete/removeMethod`、
        `provider.install.start/cancel/remove/subscribe`、`server.updateProvider`、
        `provider.chatgpt.reconnect-profile/import-profile/handoff.subscribe`、ACP registry 与
        `server.checkSecretSource` 常量与载荷构造；`Supervisor` 增加 install 订阅生命周期与
        重连恢复；unary 失败将 `ProviderSetupError` / `ServerSettingsError` 转为安全展示文案。
      - 验证：`just check` 与全量 `just prove` 通过；providers demo 场景补显式 cursor
        instance 以匹配上游 `deriveProviderInstanceRows` 的默认关闭 driver 规则。
      下一步按 `docs/t3code/settings/providers/todo.md` §2 逐组件对齐 UI。

- [x] 补充 `docs/t3code/chat/` 组件文档（2026-12-31）：新增 `components.md`（`chat_view` 外壳与
      lane 宽度、`t3_shared::timeline` 行派生、`timeline` 11 类行样式、`timeline_minimap` 几何与
      48pt 阈值、`composer` 发送路径、proof 覆盖）与 `todo.md`（已完成、待对齐、明确不实现三段），
      并同步 `docs/README.md` 与 `.agents/repo-map.md`。仅补文档，无代码行为改动。

- [x] 推进聊天区对齐（2026-12-31）：
  `chat/timeline.rs` 消费 `grouped_with_previous/next` 收紧连续用户消息（行底 4/16/8pt、气泡圆角 6/14pt），
  启用 `ScrollSpec::stick_bottom()`；`chat/timeline_minimap.rs` 对齐 `MIN_ITEMS = 2` 与
  `timeline-minimap-prev/next` 导航按钮，跳转走 `scroll_into_view_in("timeline", ...)`；
  新增 `chat/draft_hero.rs` 空会话欢迎区（`What should we build in <project>?` 等），
  `projects_menu` 改为动态 anchor（`AppState.projects_menu_anchor`）以便 hero 复用。
  新增 proof 用例 `--draft-hero-project-picker`（36 条全绿），同步 `docs/t3code/chat/`。

- [x] 对齐 Composer 基础形态（2026-12-31）：`chat/composer.rs` 改为 `composer-surface`
      16pt 圆角卡片 + 边框、多行输入（Rune `text_input` 默认多行，`on_submit` 绑定 Return 提交、
      Shift+Return 换行）、pill 形 Send 按钮按 `can_send` 切换 `t.indicator` 可发送态与禁用态；
      新增 proof 用例 `--composer-send-enabled`（37 条全绿），`just check` 通过。

- [x] 移除主区域非上游诊断行并精确对齐 minimap fisheye（2026-12-31）：
      `chat/mod.rs` 删除「项目 N · 线程 N · 时间线 N 项」统计行（`shell-ready` 改为无视觉
      标记元素），对齐上游 `ChatView`；`t3_shared::timeline::timeline_minimap_strip_width`
      与 `chat/timeline_minimap.rs` 按 `TimelineMinimap.tsx:376-384` 实现条宽随距激活项
      24 / 16.008 / 10.008 / 7.992pt 递减、激活 `muted/60` 其余 `muted/25`、
      命中区 `left=32 width=min(40, gutter-32)`；proof 增加条宽断言并移除统计行断言，
      `docs/t3code/chat/`、`.agents/repo-map.md` 同步。

- [x] minimap 高亮随条宽渐进（2026-12-31）：`t3_shared::timeline::timeline_minimap_strip_alpha`
      以宽度比例 0.333..1.0 线性映射上游 `muted/25..muted/60`，`timeline_minimap.rs` 使用该
      透明度替代原先两档二元高亮；单测与 `--timeline-demo` 条宽/透明度递进断言同步。

- [x] 对齐 minimap 上下箭头位置（2026-12-31）：按上游 `TimelineMinimap.tsx:424-428`
      `NAVIGATION_PLACEMENT`（`left-1 -translate-x-1/2`、`bottom/top-[calc(100%+6px)]`）
      改为绝对定位，箭头中心在条左缘 +4pt、距轨道两端 6pt，16pt `p.fg/90` 图标；
      proof 增加对齐与间距断言，`docs/t3code/chat/components.md` 同步。

- [x] 重建 dev server 基线线程为 pi/aimock 确定性数据（2026-12-31）：
      删除两条自 12-27 起固定 `codex` 且累积 229/230 条 `Codex 0.118.0 does not work`
      错误的基线线程，按原两个项目重建 `pi / aimock/mock` 线程（`status=completed`、
      每条 3 个 turn item、`lastError=null`），消息 `proof from rune script` 命中 aimock
      确定性 fixture 回复；dev server `pi` 加 `launchArgs: "--no-approve"` 消除
      `Pi did not load project settings ... folder is not trusted` 噪声（注意 `launchArgs`
      是字符串而非数组）；`scripts/check_tree.py` 默认快照徽标断言由 `Failed`/`#ff6467`
      改为 `Done`/`#00d492`，proof 全量通过。

- [x] minimap 默认等宽、仅悬停启用鱼眼（2026-12-31）：按上游 `TimelineMinimap.tsx:358-376`
      修正默认态为全部 24pt 等宽、激活 `muted/60` 其余 `muted/25` 两档高亮；
      `AppState.timeline_minimap_hover` 由 `on_hover_change` / `on_pointer_move_local`
      按 `MessagesTimeline.logic.ts:432-447` 换算悬停索引，仅悬停时启用鱼眼收窄
      （24/16/10/8pt）与随宽度递进的 alpha；新增 `--minimap-hover` proof 用例
      （44 条全绿），`just check` 通过，`CLAUDE.local.md` 记录 Effect 源码位置。

- [x] 修正 minimap 未悬停宽度为最小档（2026-12-31）：上游 `TimelineMinimap.tsx:368-376`
      的 `w-6` 是基础宽度，实际渲染宽度由 `scale-x-*` 决定；未悬停时 `activeIndex = null`
      使 `activeDistance = null`，全部落到 `scale-x-[0.333]`（7.992pt）与 `muted/25`，
      悬停时以悬停项为中心鱼眼展开至 24 / 16 / 10 / 8pt 与渐进高亮。
      `t3_shared` 新增 `TIMELINE_MINIMAP_IDLE_STRIP_WIDTH` 与单测，
      `check_tree.py` 默认断言改为 7.992pt + 全 muted/25、`--minimap-hover` 断言展开到 24pt。

- [x] 标题栏加入线程详情切换按钮（2026-12-31）：按上游 `PanelLayoutControls.tsx:67-95`
      在右槽最左侧加入 `SquareMenuIcon`（16pt）的 `titlebar-thread-details-toggle`，
      复用 `sidebar_icon_button` 唯一构造器；新增 `chrome/thread_details.rs` 用
      `PopupList` 展示当前线程真实元数据（标题/项目/状态/活动时间），
      锚定切换按钮下方，`AppState.thread_details_open` 控制开关；
      `aa-stack/assets/icons/square_menu.svg` 对齐 Lucide `square-menu`；
      新增 `--thread-details` proof 用例（45 条），`docs/08` 唯一入口表与
      `.agents/repo-map.md` 同步。

- [x] 线程详情弹层补齐与图标着色修复（2026-12-31）：`square_menu.svg` 的 `stroke`
      必须放在根 `<svg>` 上才能被 Rune 保留为 `currentColor` 并按主题着色（此前写在子元素
      或硬编码 `#000` 导致图标与深色背景融为一体）。`t3_shared::thread_details` 新增
      上游 `THREAD_DETAILS_ITEMS` / `THREAD_DETAILS_BLOCKS` 的纯逻辑（可见性、默认值、
      排序与 `ThreadDetailsData` 从 shell JSON 的派生）与单测，并入 `UiPrefs` 持久化；
      `chrome/thread_details.rs` 据此渲染 Environment / Workspace / Branch & PR / Issue /
      Lineage / Tags 分区与 `Choose what to show` 显示项子菜单，点击即时切换并持久化。
      新增 `--thread-details-items` proof 用例（46 条全绿），`just check` 通过。

- [x] 线程详情按宽度自动内联打开且不因外部点击关闭（2026-12-31）：用户指出此前把
      详情当成「点击切换的 Popover」漏掉了上游 `rightPanelStore.ts` 的
      `DEFAULT_THREAD_PANEL_VISIBILITY = { inlineOpen: true, popoverOpen: false }`
      与 `threadDetailsCardLayout.ts` 的宽度阈值（280 + 12 + 32 + 12 + 640 = 976pt）。
      `t3_shared::thread_details` 补齐 `resolve_thread_details_card_layout` 与
      `ThreadPanelVisibility`（含 `migrate_to_inline`），`UiPrefs` 按线程持久化可见性；
      `chrome/thread_details.rs` 宽屏以内联卡片常驻右侧、聊天 lane 预留
      `liveCardReserve`、点击外部不关闭，窄屏退化为 popover 并沿用外部点击关闭；
      标题栏切换按钮按当前模式切换 `inlineOpen` / `popoverOpen`。
      新增 `--thread-details-narrow` / `--thread-details-inline` /
      `--thread-details-inline-toggle` proof 场景，justfile 支持按场景 `--size`，
      共 49 条全绿。

- [x] 新增 `/settings/projects` 与 `Applying settings for` 范围句（2026-12-31）：
      对齐上游 `settingsSearch.ts` 的 `Code` 导航分组（Projects 位于 Agents 与
      Connections 之间）和 `ProjectsSettings.tsx` 的「Choose a project」空态、
      `Import projects and their threads` 与 `Your projects` 列表；范围句复用
      侧边栏唯一 `projects_menu` 构造器选择项目，环境轴当前由 `ServerInfo.label`
      驱动，多环境项目分组/checkout 待 environments 对齐后接入。
      新增 `--projects` / `--projects-scope` proof 用例（51 条全绿）。

- [x] 内联详情卡改用聊天 canvas 专属定位（2026-12-31）：内联卡不是锚定标题栏按钮，
      而是按上游 `ThreadDetailsCard.tsx:209-213` 相对聊天 canvas 的
      `placement = resolveThreadDetailsCardLayout` 定位（right = 12pt、top =
      标题栏下缘 + 12pt + findBar inset、width = 280pt），因此 `PopupList::new`
      内联模式传空锚点；`--thread-details-inline` 断言改为校验相对 `main` /
      `titlebar` 的专属 placement（不再错误地与切换按钮右缘对齐）。

- [x] 线程详情卡迁入 `chat/thread_details_card.rs` 并接入区块顺序（2026-12-31）：
      按分层把详情卡从 `chrome/thread_details.rs` 移到 `chat/thread_details_card.rs`
      （聊天区视图归属 chat 模块，chrome 仅留标题栏切换按钮）；`build_items` 改为
      按 `resolve_thread_details_order` 的持久化顺序渲染区块，消除 `ThreadDetailsPrefs.order`
      只写不读；`Reset to default` 对齐上游 `RESET_THREAD_DETAILS_ITEMS` 清空可见性/顺序覆盖；
      popover 宽度对齐上游 `280+16=296pt`，PR/Issue 行补上 repository/scope/tracker；
      同步 `.agents/repo-map.md` 与 proof 宽度断言。

- [x] 线程详情切换按钮双向切换与 pressed 态（2026-12-31）：上游 `PanelLayoutControls.tsx:67-95`
      与 `useRightPanelActions.ts:292-306` 在两种呈现下都支持点击按钮切换：
      内联模式通过 `Toggle pressed={onPressedChange}` 关闭/打开，popover 模式通过
      `PopoverTrigger` 打开/关闭；`index.css:1730` 规定 pressed 与 hover 共用
      `--toolbar-control-hover`。唯一构造器 `sidebar_icon_button` 改为
      `chrome::SidebarIconButton::build(..., active, handler)` 接入 `.pressed(active)`，
      pressed 底色对齐 `st.hover`。新增 `--thread-details-inline-reopen` 与
      `--thread-details-popover-toggle` proof 场景及 pressed 态断言，共 51 条。

- [x] `Applying settings for` 抽为公共范围句并接入 Providers（2026-12-31）：
      上游 `settingsLayout.tsx` 的 `SettingsPageContainer` 统一渲染
      `<SettingsScopeSentence />`，我们之前只在 `settings/projects.rs` 里写了局部
      `scope_sentence`，导致 Providers 页看不到。按「同一概念只能有一份构造器」，
      抽到 `settings/mod.rs::settings_scope_sentence`，由 `shows_settings_scope`
      统一在 `Providers / Projects / Maintenance / Labs` 页顶部插入；
      `projects.rs` 不再持有副本。新增 `--providers-demo` 范围句断言。

- [x] Environments 模型/呈现对齐（2026-12-31）：`t3_client::connection::model` 补
      `connection_projection_phase`（对齐上游 `connectionProjectionPhase`），
      `catalog` 补 `load_balancing_environments`（排除 disabled/unsupported、pinned
      优先），`pull_request_routing` 补 `summarize_pull_request_routing`（read-write
      组先于 read 组、组内 `, `、组间 ` · `）。`Environments` 页的 Load balancing 与
      Pull request sharing 共用过滤后的环境列表；各补纯逻辑单测，proof 断言摘要文案。

- [x] 线程详情补接 Agent tasks / Project scripts / Usage limits / Context window
      （2026-12-31）：按上游 `ThreadDetailsTasks.tsx`、`ThreadDetailsUsage.tsx` 与
      `ThreadDetailsPanel.tsx` 在 `t3_shared::thread_details` 落纯逻辑
      `latest_task_steps`（从最后一个 `todo_list` turn item 取步骤）、
      `current_task_step`、`format_duration`、`limit_tone`、`context_tone`、
      `usage_limit_display_percent`、`ContextWindowData` 与
      `UsageLimitWindow::from_json`，均补单测；`ThreadDetailsData` 从真实 shell JSON
      派生 `usageLimits.windows` 与 `contextWindow`。`chat/thread_details_card.rs`
      按 `resolve_order` 与可见性开关接入这些区块及 `shell.projects[].scripts`，
      不制造无数据占位。`scene_timeline_demo` 的 `todo_list` 步骤改为上游
      `{id, text, status, durationMs}` 形态，新增 `--thread-details-tasks` proof 场景
      与 done/total、时长格式化断言，共 52 条。

- [x] Environments 多环境连接监管与呈现（2026-12-31）：按上游
      `createEnvironmentPresentationAtoms` / `createEnvironmentSummaryAtoms` 在
      `t3_client::connection::registry` 落纯投影（`present_environment`、
      `ordered_environment_ids`、`environment_presentations`、
      `environment_connection_summaries`、`list_status_text`、`status_title_text`）；
      `t3_client::connection::environment_pool` 为每个已保存且启用的 Bearer 环境
      维持独立 `SupervisorConnectionState` 与后台 supervisor 连接（退避、blocked、
      `ServerConfig` 事件），`t3_contracts::ServerConfig` 派生 `PartialEq` 便于快照比较。
      `AppState` 通过 `sync_environment_pool` / `drain_environment_pool` 消费事件，
      List/Map 行与详情副标题统一走 `connection_list_status`，不再写死
      `Not connected`。各纯逻辑补单测。

- [x] Settings Switch 统一改用 `rune_kit::Switch`（2026-12-31）：删除
      `settings/primitives.rs` 的手绘 `switch_el` / `switch_el_default`，16 处调用点
      直接使用 `rune_kit::Switch`（`.key().label().hide_label().control_size()
      .track_on_color(p.action).on_toggle_tx().build(&theme::kit(&p))`），
      `hide_label()` 保留 a11y 标签但不渲染可见文本以避免撑宽行。
      `theme::kit` 配置 `k.metrics.switch`：`Mini` = 30×18 + 14×14、
      `Small` = 38×22 + 18×18（inset 2，位移 16/12），`SwitchLook::flat`；
      `layer_04 = p.input` 作 unchecked 轨道，`knob` 暗色 `p.muted` /
      亮色 `p.bg`（对齐上游 `dark:data-unchecked:bg-muted-foreground`），
      `knob_on = p.action_fg`，`track_on_color(p.action)` 对齐自定义主题下
      `--primary = --app-theme-message-action`。`scripts/check_tree.py` 新增
      `switch_track()` 把轨道 fill 断言指向 rune-kit 的 `control` 子元素，
      尺寸/颜色断言强度不变；`theme::kit_tests` 补 metrics 与 knob 断言。

- [x] Settings → Chat 页面与客户端设置对齐（2026-12-31）：按上游
      `SettingsPanels.tsx:1345` 的 `ChatSettingsPanel` 与 `ClientSettingsSchema`
      落地 8 个 `SettingsSection`、11 个设置项（含 `Advanced` 折叠内的
      `Show skills in slash menu`）。全部 Chat 设置属于客户端设置（含设备偏好
      `resizeImageAttachments`），因此落 `t3_shared::prefs::ChatSettingsPrefs` /
      `UiPrefs.chat` 本地持久化，不走 `server.updateSettings`；枚举值经 `validated()`
      归一化，serde camelCase。纯文案逻辑在 `t3_shared::chat_settings`
      （`<mod>` 按平台 `⌘`/`Ctrl`，`follow-up` 说明随 `sendShortcut` 变化）。
      UI 唯一入口 `SettingsNavSection::Chat`（`message-square-text` 图标），
      `settings::settings_row_with_reset` / `setting_reset_button` 统一所有重置按钮，
      6 个 `rune_kit::Select` 共用 `chat_select` 构造且 overlay 挂根 layer。
      上游 `SETTINGS_DEVICE_ONLY_PATHS` 包含 `/settings/chat`，故不显示范围句。
      新增 `scripts/proof/settings_chat.json`、`justfile` `settings_chat` 与
      `check_tree.py --settings-chat` 结构断言，补纯逻辑单测。

- [x] Environments 路线列表与复合副标题（2026-12-31）：按上游
      `EnvironmentRoutesList.tsx` / `SavedEnvironmentRows.tsx` /
      `EnvironmentRow.tsx` 在 `t3_client::connection::registry` 补
      `saved_backend_status` / `environment_transport_label`，在 `routes.rs` 补
      `upsert_route_on_address`，在 `storage_document.rs` 补
      `add_route_from_registration` / `reorder_routes` /
      `reorder_routes_up` / `reorder_routes_down`（重排清除 lastConnectedRoute）；
      `t3_ui` 新增 `environments/environments/routes_list.rs` 统一路线行
      （`In use` / `Sign-in refused` 徽标、地址与自动发现/Connect 配对注解、
      上移/下移/删除、`Add route`）；List 行副标题增加 `Routes` / `N routes`
      展开按钮，Map 详情默认展开路线列表；`AddEnvironmentDialog` 支持
      `Add route` 模式把新配对插入目标环境。各纯逻辑补单测，proof 增加
      `--environments` 与 `--env-map-env-details` 路线断言。

- [x] Settings → Chat Composer 的 Advanced 折叠对齐（2026-12-31）：上游
      `AdvancedSettings.tsx:38` 是 `SettingsSection` 内 `SettingsGroup` 的末行
      （`rounded-b-xl`，`min-h-10`、12pt chevron、12pt/500 muted `Advanced`），
      与前三行共享一张卡片。新增 `settings::advanced_settings_row` 并替换
      原先误用的独立卡片 `folded_settings_section`；展开行分割线统一用 `p.border`。
      `--settings-chat` proof 增加 Advanced / skills 行位于 Composer 卡片矩形内的断言。

- [x] Chat Advanced 触发器 hover 与光标对齐（2026-12-31）：上游
      `AdvancedSettings.tsx:39` 的 `CollapsibleTrigger` 是按钮（`cursor-pointer`、
      `hover:text-foreground`）。`advanced_settings_row` 改用
      `selection_enabled(false)` 消除文本 I-beam 光标，并通过 `on_hover_change`
      在 `AppState.chat_advanced_hover` 上切换标题与 chevron 的 `muted → fg`；
      补 `rune::Runtime` 悬停单测与 `--settings-chat` 的 `role=button` /
      `cursor=pointer` 断言。

- [x] Environments PR Permissions 与 PR routing Select（2026-12-31）：按上游
      `SessionPermissions.tsx` / `authScopeOptions.ts` / `PullRequestRoutingSettings.tsx` /
      `pullRequestRoutingOptions.ts`，在 `t3_client::connection::session_permissions`
      补 17 个 `AUTH_SCOPE_OPTIONS`、`sessionGrantsScope` 与
      `sessionPermissionsUnavailableMessage` 纯逻辑；`t3_ui` 新增
      `environments/environments/session_permissions.rs`，List 行副标题增加
      `Permissions` 展开（按 `routeContext` 展示权限网格或不可用文案）。
      Pull request sharing 行从循环按钮改为 `rune_kit::Select`（Off / Read PRs /
      Read and act），禁用条件对齐 `pull_request_routing_connection_key(entry).is_none()`，
      写入按 `connectionKey` 持久化；按上游 `environments.length >= 2` 才渲染
      Pull request sharing 区块，行副标题改用 `environment_transport_label`。
      新增 `scripts/proof/environments_pr_routing.json` 与 `justfile` /
      `check_tree.py --environments-pr-routing` 断言，更新 `--environments` 覆盖
      Permissions 展开与 `<2` 环境隐藏 PR 区块。

- [x] Settings 数值控件对齐上游（2026-12-31）：逐项核对上游后确认三类控件各不
      相同——`interval_seconds_field` 对应 `IntervalSecondsField` /
      `NumberFieldGroup`（单个整体圆角框 `w-32` 128×30、− 左 / 数值居中 / + 右、
      暗色 `dark:bg-input/32`），`appearance_slider` 对应
      `AppearanceSettingsPanel` 的 `settings-slider`（左 `<output>` 48pt readout
      + 右 6pt 细轨进度滑块与 16pt thumb），字号对应 `TypographySettings` 的
      `Select`（`13 px` 下拉）。据此把 `primitives.rs` 的 `number_stepper` 替换为
      `appearance_slider`，4 处字号改为唯一构造器 `font_size_select`（`rune_kit::Select`
      + `AppState` 的 4 个 `SelectState`），`interval_seconds_field` 改为整体框；
      `settings_min_width.json` 的 4 次 `+` 点击改为选 `20 px` 选项，断言不变。

- [x] 线程详情卡内部样式对齐上游（2026-12-31）：按上游 `ThreadDetailsCard.tsx`
      （`dropdown-glass` + `rounded-2xl`）、`threadDetailsPanelStyles.ts`（`h-8` 32pt 行、
      `px-2.5` 10pt、`text-[13px] font-medium text-foreground/80`）、
      `ThreadDetailsSection.tsx`（`2xs` 11pt/500 `text-muted-foreground`）与
      `index.css`（`--glass-opacity: 80%`、`--glass-blur: 12px`），在
      `chat/thread_details_card.rs` 引入专属 `details_kit`：32pt 行高 / 8pt 行圆角、
      80% 玻璃填充 + 12pt 背景模糊、border/65 分区线、1pt border/65 卡片边框与
      16pt 卡片圆角；所有行标签、分区标题、显示项菜单统一走唯一构造器
      `details_label` / `details_section` / `details_divider`。`check_tree.py`
      的 `--thread-details-inline` 增补圆角、模糊、透明度、13pt/500 行文本、
      11pt/500 分区标题与 24pt 分区行高断言。

- [x] 主区域 Composer 卡片、主操作按钮与发送/跟进设置接线（2026-12-31）：
      按上游 `ComposerSurface.tsx`（`rounded-2xl` 玻璃卡片、深色 `surface-raised` /
      浅色 `card`）、`composerPlaceholder.ts`（`Ask anything. @ files, $ skills, / commands`）
      与 `ComposerPrimaryActions.tsx`（`h-8 w-8 rounded-full`、`bg-message-action`
      + 14pt 向上箭头、禁用态 `bg-foreground/12`），把中文占位与文字 `Send` 按钮替换为
      32pt 圆形箭头按钮（`center()` 双轴居中图标）；      输入框对齐上游 `composer-tiptap`
      的多行高度（`leading-relaxed` 1.625 → 22.75pt 行高、`min-h` = `2lh+8pt` 随字号变化、
      `max-h-52` 208pt、`whitespace-pre-wrap wrap-break-word`、`animate_edit_layout`），
      发送按钮在卡片右下角（`items_end()`）。**接线 `sendShortcut` 与 `followUpBehavior`**：在
      `t3_shared::chat_settings` 补 `composer_requires_modifier` /
      `enter_submission_intent` / `resolve_composer_dispatch_mode` 纯逻辑（对齐上游
      `composerShortcutContext.ts`、`composer-logic.ts`、`composerDispatch.ts`），
      `t3_ui::chat::composer::prompt_editor` 用 `on_key_preview` 与 `on_submit` 共用同一套
      Enter / `<mod>+Enter` 判定（修饰键取反 follow-up 行为），
      `t3_client::commands::send_user_message_with_dispatch` 按
      `queue` → `queue_after_active`、`steer` → `deliveryIntent: "steer"` 构造
      `message.dispatch`。当前以时间线 streaming 项近似运行态，Stop 按钮待活跃 run
      的 `runId` / `phase` 投影接入后再补。补 `check_tree.py` 的卡片圆角、32pt 圆形按钮、
      英文占位/无文字 Send 与可发送底色断言，以及 `t3_shared` / `t3_client` / `t3_ui`
      多项单测。

- [x] Appearance 对齐上游 `Color scheme` / `Themes` 双 `<h3>` 标题（2027-01-01）：
      上游 `AppearanceSettingsPanel.tsx:161` 为 `variant="plain" hideTitle` 的单个 section，
      内部 `ThemeSettings.tsx:881,890` 以两个并列的 16pt/600 `<h3>` 呈现 `Color scheme` 与
      `Themes`（对应 `settingsSearch.ts:379,387` 两个搜索项）。此前 Rust 侧误加外层
      `Colors & themes` 大标题并把两者降为 `settings_row` label（含多余 description/status），
      现移除大标题与两行 label，改为 `appearance-color-scheme-heading` 与
      `appearance-themes-heading` 两个 `SECTION_TITLE` 同级子标题；
      `color_scheme::section` 由 `themes::section` 组合。同步 `check_tree.py` 的标题断言与
      `docs/t3code/settings/appearance/components.md`。

- [x] 线程详情分层：`card.rs` / `panel.rd`（2027-01-01）：按上游 `ThreadDetailsCard.tsx` 与
      `ThreadDetailsPanel.tsx` 拆成容器与内容两层。`t3_shared::thread_details` 新增
      `ThreadDetailsDensity` 与 `resolve_card_density`（对齐 `threadDetailsCardLayout.ts`
      的 full/compact/essential 三档判定）并补单测；`chat/thread_details/card.rs` 负责
      密度计算、玻璃卡片/滚动、内联 `<aside>` 与 popover 双形态及 popover 高度
      `container.height - 52`；`chat/thread_details/panel.rd` 负责按密度注入区块、
      `Choose what to show` 菜单与持久化。`chat/mod.rs` 与 `thread_details/mod.rs`
      统一接线，`app.rs` / `chrome/titlebar.rs` 指向新模块。

- [x] 更正上一条：内容层文件名为 `chat/thread_details/panel.rs`（原占位 `panel.rd`
      已由并行会话改为 Rust 标准扩展名），`thread_details/mod.rs` 直接 `mod panel;`。

- [x] Composer 主操作按钮细节对齐 `ComposerPrimaryActions.tsx`（2027-01-01）：
      发送按钮 `aria-label` 改为上游 `submitLabel`（`t3_shared::chat_settings::submit_button_label`：
      空闲 `Submit message`、运行且 `steer` 为 `Steer message`、运行且 `queue` 为 `Queue message`）；
      可发送态补 `hover:bg-message-action-hover`（`--primary 90% + --background 10%` →
      `p.action.mix(p.bg, 0.10)`）与 `hover:scale-105`，禁用态保持 `bg-foreground/12` /
      `text-muted-foreground`、无 pointer 光标与按压处理器；补 `<mod>-click`（macOS `Cmd` /
      其他平台 `Ctrl`）通过 `on_press_with` 走 `alternate` 分派，翻转跟进行为。
      将 streaming 运行态判定抽为 `prompt_editor::composer_is_running` 供输入框与按钮共用。
      `app.rs` 运行时测试补 `submitLabel`、悬停填充与 `hover_scale` 断言；
      `check_tree.py` 补 a11y `Submit message` 断言；`t3_shared` 补 `submit_button_label` 单测。

- [x] Appearance → Interface 对齐上游 `ThreadDetailsItemsRow`（2027-01-01）：
      上游 `ThreadDetailsItemsRow.tsx` 的 `Thread details` 行落在 `chat_width` 之后，使用
      `Button variant="outline" size="sm" w-40` 的 `{enabled} of {total} on` + ChevronDown
      触发器（默认 `11 of 16 on`，`aria-label="Thread details: {enabled} of {total} on"`），
      描述为 `Choose what the thread details card shows. On the card, right-click for this list or drag an item to move it.`，
      非默认可见性/顺序时显示重置按钮。将 `chat/thread_details/panel.rs` 的
      `ThreadDetailsItemsMenuItems` 拆出共用的 `items_menu_rows` 与 `choose_items_action`，
      卡片右键菜单与 Settings 弹层共用同一份 16 项勾选/重置逻辑（Settings 菜单去掉标题行），
      `AppState::settings_thread_details_menu_open` 管理开关并在关闭设置时复位。
      新增 `scripts/proof/appearance_thread_details.json` 与 `justfile` 第 53 条 proof，
      `check_tree.py` 补触发器尺寸/文案、项数联动与重置按钮断言。

- [x] 将 `ThreadDetailsItemsMenuItems` 抽为独立模块 `chat/thread_details/items_menu.rs`
      （2027-01-01）：`items_menu_rows` / `choose_items_action` / `items_menu` 从
      `panel.rs` 迁入新模块，`mod.rs` 改为 re-export `items_menu`，`card.rs` 直接从
      `items_menu` 引入弹层构造器；`panel.rs` 只保留按 `density` 生成区块行，
      卡片与 Appearance 设置页共用同一份显示项菜单实现。

- [x] New Thread 居中与 Composer 底部控件行（2027-01-01）：按上游
      `ChatView.tsx` 的 `resolveDraftHeroState` / `before:basis-[max(0px,calc(50%-5rem))]`，
      空草稿线程时 `chat_view` 不再让 `content` 占据剩余高度，而是把 `draft_hero` 与
      `composer` 作为一组垂直居中（16pt 间距 + 64pt 底部余量抵消绝对定位标题高度），
      有消息时恢复 composer 贴底。按 `ChatComposer.tsx` 的
      `data-chat-composer-footer` 把 `composer-surface` 改为上下两行（提示词编辑器 +
      `composer-footer`）：左侧 `ComposerAttachButton`（paperclip、`Attach files`，
      `tx.open_files` 选文件后插入 `@path` 引用），右侧模型选择器
      `ComposerModelPicker`（从 `ServerConfig.settings.textGenerationModelSelection`
      显示当前模型名，弹层列出 `ProviderSnapshot` 中支持文本生成的模型，选择即发
      `server.updateSettings` 的 `textGenerationModelSelection` patch）+ 发送按钮。
      `t3_shared::chat_settings` 补 `composer_model_label` / `composer_model_options` 与单测；
      `check_tree.py --new-thread` 补欢迎标题与 composer 不重叠且垂直居中断言。
      `ComposerStashBadge` 仅在 `stashQueue.length > 0` 时出现，待 stash 队列投影后补。

- [x] 按上游 `ThreadDetailsPanel.tsx` / `ThreadDetailsBlocks.tsx` 重构线程详情内容
      （2027-01-01）：移除自造的 `Thread details` 标题、`Title`/`Activity`/`Status` 行与常驻
      `Choose what to show`；改为按 `THREAD_DETAILS_BLOCKS` 的 14 个 block 顺序与分组渲染，
      `t3_shared::thread_details::group_blocks` 对齐 `ThreadDetailsBlocks.tsx:61-67` 的
      group runs（workspace / versionControl 相邻同组合并，仅非空 unit 之间显示分隔线），
      并补单测。`Choose what to show` 只在所有区块都为空时显示；`environment` 区块改用上游
      `Run on` 标签、`workspace` 用 `Workspace` 标签，尚无数据投影的 `openIn` / `git` /
      `repositories` / `servers` / `automations` / `machineLoad` 留空隐藏而不造占位行。
      同步 `check_tree.py` 的 4 个 thread details proof 用例断言。

- [x] 线程详情行补上游 16pt 图标与下拉箭头，移除自造 `Model` 行（2027-01-01）：
      上游 `RunContextSelector`（`BranchToolbar.tsx:325-407`）的 `mode="machine"` /
      `mode="workspace"` 各是一行带 16pt 图标 + `ChevronDownIcon` 的选择控件，
      且 `ThreadDetailsPanel.tsx` 的 `environment` 块只渲染 `Run on <machine>`，
      不渲染模型。现 `detail_row` 统一带 `leading` 图标（server / folder / folder-git /
      git-branch / play / bolt 等）与可选尾部 chevron，`usage_row` 与空态
      `Choose what to show` 也补图标；文本内缩随之对齐上游 10+8+16+8=42pt，
      同步 `check_tree.py` 断言。

- [x] Typography 对齐上游双形态与 proof 断言口径（2027-01-01）：
      上游 `TypographySection`（`TypographySettings.tsx:355-385`）默认 `showAdvanced=false`
      渲染 `SimpleFontRows`（`Interface font` + `Monospace font`，描述
      `Code blocks, diffs, file previews, and the terminal.`），`t3code:typography-advanced`
      为真时渲染 `FontSettingsGroup` 四行。此前 Rust 侧固定四行且字号/字体族分离，
      现改为 `font_family_row` 唯一构造器（176pt 字体族输入 + 88pt 字号 `Select` +
      `SettingResetButton`）、按槽位与字号渲染预览、`WordWrapRow` 复位按钮与
      `AdvancedSettings` 折叠（`Separate fonts`）。同步修正 `check_tree.py`：
      Typography 文案断言采用上游简洁模式的 `Monospace font` 与
      `Code blocks, diffs, file previews, and the terminal.`；`send` 的
      `Submit message` a11y 断言改用 `settings_modes` 门控，避免模态 dialog 的
      a11y modal mask 裁剪背景会话造成误报（`settings_min_width.json` 下拉 key
      同步为 `typography-interface-font-size-*`）。

- [x] Composer voice 按钮与 Settings → Voice（2027-01-01）：
      核实最新 Rune（`5f6a44b`）已含 `rune::media` / `rune-media-av` 的 `AudioInputStream`
      与 `Recorder`（Linux 运行时 dlopen PulseAudio/PipeWire + ALSA fallback，macOS/Windows/Web
      各有后端），且 `rune-speech` 只做 TTS、浏览器端上游也只做 PCM 采集
      （`getUserMedia` + `AudioWorkletNode`），ASR 在 server/cloud
      （`/api/voice/transcribe`、Apple Speech、OpenRouter）。据此新增
      `t3_client::voice`：`GET /api/voice/status` 与 `POST /api/voice/transcribe`
      （`u32 LE (metadata_len | 0x80000000)` + options JSON + s16le PCM）及纯函数编码单测；
      `t3_ui::chat::composer::voice` 用 `AudioInputStream` 16 kHz mono `on_samples` 采集，
      headless 退回 `open_silent`，停止后后台线程上传、mpsc 回传结果，对齐
      `ComposerSpeechButton` 的 `Start voice input` / `Stop voice input` / `Transcribing…`
      / `ComposerSpeechNotice` 错误行，转写成功插入 composer；
      `t3_shared::prefs::VoicePrefs`（`UiPrefs.voice`）持久化识别选项并真实随请求上传。
      Settings → Voice（`settings/voice/{mod,transcription,read_aloud}.rs`）接入
      `SettingsNavSection::Voice`（Preferences 组），Transcription 显示真实
      `/api/voice/status` 并接线 Language / Translate to English / Silence filtering /
      Remove filler words；Read aloud 为显式占位（本客户端尚未启用 `rune/speech` TTS）。
      同步 `justfile` 与 `check_tree.py` 的 `composer_voice` / `settings_voice` proof。

- [x] Appearance Typography 剩余差距核查与文档落盘（2027-01-01）：
      对照上游 `TypographySettings.tsx:224-570`、`FontFamilyPicker.tsx` 与本地最新 Rune
      `5f6a44bebf` 核实前三项的真实缺口性质，纠正此前「rune 缺少输入钩子 / 字体平滑」的误判：
      (1) 输入 400ms 防抖、blur/Enter 提交、Escape 丢弃、可用性/等宽校验属于本客户端实现缺口，
      rune 已有 `El::max_len` / `on_focus_change` / `on_focus_lost` / `on_submit` / `chain_on_submit`；
      (2) 已安装字体枚举 Picker 确为上游（Local Font Access API）与 rune 双重缺口，
      当前自由文本输入对应上游降级路径；
      (3) macOS `FontSmoothing` 行为在 rune 已具备（`rune::FontSmoothing::On/Off`、
      `Tx::set_font_smoothing`、`El::font_smoothing`、`App::font_smoothing`），
      缺口在 `UiPrefs` 字段、设置行与偏好映射未接线。
      结果记入 `docs/t3code/settings/appearance/{components,todo}.md` §3.1 与待对齐清单。

- [x] Appearance Typography 字体枚举方案定案（2027-01-01）：
      调研 opencode 的两种做法：桌面端 Rune 只做 220pt 自由文本字段 + 内置预设匹配
      （`features/settings/src/types.rs:418-447`）与 `TerminalFontEdit` 草稿状态机
      （`pages/appearance.rs:38-183`），通过 `Tx::set_font_families` 交由 Rune 解析已安装字体；
      Web 站点用构建期 `fontkit` 脚本生成 `local-mono-fonts.json`，运行时合并
      `window.queryLocalFonts()` 的 `post.isFixedPitch` 检查。为对齐 t3code 的
      `FontFamilyPicker` Combobox 体验，决定在 `aa-stack` 新建 `aa_font_enum`
      包装社区 `fontdb 0.24.0`（已在 `aa-stack/Cargo.lock`，`load_system_fonts` +
      `FaceInfo::{families, monospaced}`），不依赖 rune 的 `#[doc(hidden)]`
      `rune_text_fonts::fonts::system_fonts`。结论写入
      `docs/t3code/settings/appearance/{components,todo}.md` §3.1。

- [x] Composer 底部控件顺序与模型选择器 provider 图标对齐（2027-01-01）：
      用户指出 voice 图标应在模型选择器右侧，且模型选择器应显示 agent 提供商图标。
      按上游 `ChatComposer.tsx:5661-5696`（`ComposerControls` 在前，
      `ComposerFooterPrimaryActions` 的 `speechControls` 在后）调整为
      `模型选择器 → voice → 发送按钮`；按 `ProviderModelPicker.tsx:549-590`
      在触发器内渲染 16pt 圆形 `ProviderInstanceIcon`（driver 品牌图标 + `accentColor`）。
      driver → 图标映射从 `settings::providers` 抽到唯一入口 `t3_ui::provider_icon`，
      两处复用；当前 provider 由乐观选中模型名反查 `instanceId`（不等 server 配置快照回传），
      未选中具体模型时与上游一致显示 `Automatic` 且无图标。
      新增 `composer_model_picker_select` proof 与底部顺序/provider 图标断言。

- [x] Appearance Typography 字体枚举 Picker 与草稿状态机（2027-01-01）：
      落地 `aa_font_enum` 的 `FontCatalog`（惰性在 `app::poll_font_picker` 扫描一次），
      新增 `settings/appearance/font_picker.rs` 的纯状态机 `FontDraft`（400ms 防抖、
      blur/Enter 立即提交、Escape 丢弃、generation 失效、可用性/等宽校验）及
      `resolve_default_family` / `picker_options`（上游 `DEFAULT_*_FONT_STACK` 默认项）。
      `typography.rs` 在枚举命中时以 `rune_kit::Combobox` 展示已安装字体族，
      用 `Family::try_intern` 按字体自身渲染并 `truncate()` 防长名字溢出，
      `requireMonospace` 置灰非等宽项；枚举不可用或自定义字体回退 `text_input`，
      以 `on_edit` / `on_submit` / `on_focus_change` / `on_key_preview` 接入草稿机，
      `Tx::wake_after_key` 驱动防抖提交。新增 4 个 `FontDraft` 纯逻辑单测与
      `appearance_font_picker` proof（打开 Combobox 校验默认项与真实已安装字体列表），
      同步更新 `check_tree.py` 与 `justfile` 的 Typography key 断言。

- [x] Thread details `Open in` 默认编辑器接入 `serverConfig.availableEditors`（2027-01-01）：
      上游 `editorPreferences.ts:65-74` 的 `usePreferredEditor` 在 `lastEditor` 不可用时
      取 `EDITORS` 顺序中第一个 `availableEditors` 命中的编辑器（本机 dev server 探测到
      `["vscode", "zed", "file-manager"]`，故显示 `Open in VS Code` + VS Code 图标）。
      补齐 `ServerConfig.available_editors` 反序列化、订阅 `discoveryDeltas: true`
      （上游 `rpc.ts:2609` 默认开启，否则延迟探测以整份 snapshot 重发）、
      `ConfigStreamEvent::DiscoveryUpdated` 与 `AppState::available_editors` 投影；
      `t3_shared::thread_details` 新增 `EDITOR_ORDER` / `resolve_preferred_editor` /
      `open_in_editor_label` 纯逻辑。新增契约、投影与纯逻辑单测，
      `check_tree.py --thread-details` 断言 `Open in VS Code` 文案。

- [x] 模型选择器独立模块与默认文案修正（2027-01-01）：
      核实上游 `ProviderModelPicker.tsx:268-277` 无选中模型时 Composer 触发器显示
      `Choose model`（`Automatic` 仅为 `providerSettingsForm` 空值占位），
      `t3_shared::chat_settings::composer_model_label` 改为 `Choose model` 并同步单测。
      将触发器、弹层、`active_provider` 解析及单测从 `chat/composer/footer.rs`
      迁至 `chat/provider_model_picker.rs`（`footer.rs` 仅装配行）。
      核实 dev server `~/.t3/dev/settings.json`：`providerInstances` 仅显式启用 `pi`，
      `codex` 与 `claudeAgent` 为内置默认 provider，未开启 `opencode`。

- [x] Appearance Typography 剩余项对齐（2027-01-01）：
      (1) macOS `FontSmoothing`：`UiPrefs::font_smoothing`（`DEFAULT_FONT_SMOOTHING = true`，
      兼容旧文件缺省）、`AppState` 字段、`typography-font-smoothing` 开关与 reset；
      macOS 启动 `App::font_smoothing`、运行时 `poll` 映射 `Tx::set_font_smoothing(On/Off)`。
      (2) 运行时消费与预览保真：`theme::kit` 的 `ty.mono` 与新增 `theme::code_font_style`
      应用已选字体族与 `font_size_code`；`chat::timeline` 用
      `MarkdownStyle::from_kit(&kit).code_block_font(...)` + `Markdown::wrap_code(s.word_wrap)`
      让字号和换行真正作用于代码块/内联代码；预览文本对齐上游 `PROMPT_PREVIEW_TEXT` /
      `DIFF_PREVIEW_PATCH` / `TERMINAL_PREVIEW_TRANSCRIPT`。
      (3) 搜索联动 Advanced：`typography::reveal_advanced_for_search` 对应上游
      `isAdvancedTypographyTarget` / `revealSettingsSearchTarget` 与 `AdvancedSettings::targetIds`。
      新增 `t3_shared` / `t3_ui` 单测，6 个 Appearance proof 全通过，文档同步更新。

- [x] 默认模型解析接入 `provider_model_picker`（2027-01-01）：
      核实上游 `defaultModelSelection` / `fallbackModelSelection` 与
      `resolveProjectDefaultProviderModelSelection`（`apps/web/src/providerInstances.ts:271`）、
      `seedDraftModelSelection.ts`：Composer 默认显示解析出的默认模型，
      无可用默认才显示 `Choose model`。新增 `t3_shared::chat_settings::composer_default_model_selection`
      （settings `defaultModelSelection` 优先，否则取首个 enabled+installed+ready 且有文本生成模型的
      provider 的首个模型）并接线到 `chat::provider_model_picker::resolved_model`；
      选择优先级为 乐观覆盖 → 显式 `textGenerationModelSelection` → 默认模型 → `Choose model`。
      同步 dev server `~/.t3/dev/settings.json` 启用 `opencode`（`~/.bun/bin/opencode`，
      `serverUrl: ""`）并恢复 `textGenerationModelSelection` 为 `pi / aimock/mock`；
      运行中 server 已通过 `server.updateSettings` 受理，provider 列表需重启 dev server 后刷新。

- [x] 桌面端连接目录加密存储对齐 t3code v0.1.18（2027-01-01）：
      上游 `DesktopConnectionCatalogStore.ts` 把 `connection-catalog.json` 写成
      `{"version":1,"encryptedCatalog":"<base64>"}`，明文 `ConnectionCatalogDocument`
      由 Electron `safeStorage` 加密；不可读/不可解密时备份为
      `connection-catalog.json.unreadable-<ms>` 并静默重建。
      新增 `apps/desktop/src/encrypted_catalog.rs`：Linux 通过 libsecret FFI 存取
      per-state-dir 的 AES-256-GCM 密钥（等价于 Electron safeStorage 的 Linux 后端），
      密文以 nonce+ciphertext 存于 `encryptedCatalog`；`apps/desktop/build.rs`
      用 pkg-config 探测 `libsecret-1` 并声明 `has_libsecret` cfg。
      `environments::load_catalog` / `save_catalog` 改走加密路径，
      不再把旧版明文 snake_case 残留的 decode 错误打到 stderr。
      新增加解密 round-trip、篡改检测与坏文件备份重建单测。

- [x] Appearance Typography 逐项复查对齐（2027-01-01）：
     按上游全部 Typography 源文件逐项修复 11 处差异。结构性：解耦 `Advanced` 折叠与
     `Separate fonts`（折叠态不持久化、Separate fonts 独立持久化）、三行开关去标题与
     Separate fonts 去 reset（`settings_row_inner` 支持空标题保留 `min-h-20`）、补全
     `Appearance` 搜索词。输入/Picker：`FontDraft::is_pending` 修正为 settled 后才标红、
     Escape 收窄拦截条件、Combobox 非等宽项改为可选中并弹行内 `role="alert"` 拒绝提示
     （`aa_font_enum` 同步支持逗号字体栈与 CSS 通用族）、默认项显示 `default` 徽标、
     输入框 placeholder/aria-label 对齐、Prompt 默认族跟随 Interface 字体。
     预览：简单模式 Prompt 预览改 14pt、四行模式不附预览、代码与终端预览拆成两张独立卡片。
     更新 `docs/t3code/settings/appearance/{components,todo}.md` §3.2。

- [x] 模型选择器弹层对齐上游双栏结构（2027-01-01）：
      用户指出点开的菜单与 t3code 明显不同。按 `ModelPickerContent.tsx:986-1190`、
      `ModelPickerSidebar.tsx:142-255`、`ModelListRow.tsx` 重做弹层：
      `popover::raised` + `popover::anchored(Placement::TopStart)`（360×346pt，`side: top / align: start`）
      + `Dismiss::non_modal` 标准 scrim；左侧 44pt provider 竖栏（Favorites + 分隔线 +
      各 provider 16pt 圆形图标按钮 + 选中项右侧 3×20pt 竖条指示），右侧
      `Search models...` 真实搜索框与模型行（provider 图标、模型名、选中勾、收藏星）。
      点击侧栏切换 provider 过滤，搜索框过滤模型，收藏星切换收藏状态；
      `AppState` 增加 `composer_model_picker_instance` / `composer_model_search` /
      `composer_model_favorites`。新增 `composer_model_picker_filter` proof 并增强
      `--composer-model-picker` 双栏/尺寸/搜索/指示器/收藏星断言。
      另：运行中 dev server 已把 `opencode` 与 `pi` 推送到 provider 快照，左栏已可见。

- [x] 桌面端连接目录加密存储对齐 t3code v0.1.18（2027-01-01）：
      上游 `DesktopConnectionCatalogStore.ts` 把 `connection-catalog.json` 写成
      `{"version":1,"encryptedCatalog":"<base64>"}`，明文 `ConnectionCatalogDocument`
      由 Electron `safeStorage` 加密；不可读/不可解密时备份为
      `connection-catalog.json.unreadable-<ms>` 并静默重建。
      新增 `apps/desktop/src/encrypted_catalog.rs`：Linux 通过 libsecret FFI 存取
      per-state-dir 的 AES-256-GCM 密钥（等价于 Electron safeStorage 的 Linux 后端），
      密文以 nonce+ciphertext 存于 `encryptedCatalog`；`apps/desktop/build.rs`
      用 pkg-config 探测 `libsecret-1` 并声明 `has_libsecret` cfg。
      `environments::load_catalog` / `save_catalog` 改走加密路径，
      不再把旧版明文 snake_case 残留的 decode 错误打到 stderr。
      新增加解密 round-trip、篡改检测与坏文件备份重建单测。

- [x] MessagesTimeline 文档纠偏与 `TimelineFollow` 状态机首层（2027-01-01）：
      修正 `docs/t3code/chat/messages_timeline/{components,todo}.md` 中
      `derive_timeline_rows` 排序/去重描述与 proof 范围的表述，明确 11 类
      `TurnItem` 与上游 8 种 `TimelineEntry` / 19 种 `MessagesTimelineRowContent`
      不是同一层。按 `timelineViewport.ts:299-361` 在 `t3_shared::timeline`
      新增 `TimelineFollow` / `TimelineFollowEvent` /
      `initial_timeline_follow` / `transition_timeline_follow` /
      `navigation_releases_follow` / `CHAT_TIMELINE_ANCHOR_OFFSET` 与单测；
      `AppState::timeline_follow` 由 `observe_timeline_scroll` 的
      `ScrollPos::source`（Direct/Momentum）驱动，`ScrollSpec.stick_bottom`
      仅在 Following 时开启，minimap 跳转释放跟随。

- [x] 模型选择器剩余细节对齐与收藏持久化（2027-01-01）：
      `UiPrefs.composer_model_favorites`（`(instanceId, model)` 列表）持久化收藏并
      `validated()` 去重去空；`AppState.composer_model_hover_row` 驱动收藏星 hover 显隐
      （Favorites 页恒亮，对齐 `ModelListRow.tsx:130-145`）。补齐左栏底部 `Add provider`
      按钮（跳转 Settings → Providers 并关闭弹层）、收藏模型优先排序
      （`sortProviderModelItems`）、不可用模型灰化与 `Unavailable` 标记、
      搜索空态 `No results`、侧栏与模型列的 `popover::fit_scroll` 16pt 滚动渐隐。
      新增 `composer_model_picker_add_provider` proof。
      仍未对齐项（依赖 server traits/effort/runtimeMode 契约，属显式未接线）：
      第三栏 `ComposerEffortColumn`、底部 `ComposerPickerFooter`、键盘上下导航、
      多实例 initials badge / ACP registry 图标。

- [x] MessagesTimeline：`toolCallVisibility` 接线与按线程滚动位置恢复（2027-01-01）：
      新增 `t3_shared::timeline::timeline_row_hidden_by_tool_call_visibility`
      （对齐 `work-log/presentation.ts:534-549`），`chat_view` 按
      `chat_prefs.tool_call_visibility` 过滤行；因 `TurnItem` 暂无工具生命周期状态，
      `hideSuccessful` 暂与 `hideAll` 同效，失败仍以独立 `Error` 行呈现。
      新增 `observe_timeline_run` / `remember_timeline_position` 纯逻辑与单测；
      `AppState::select_thread` 收敛 3 处切线程入口，保存旧线程滚动偏移与跟随态，
      切回时恢复 `TimelineFollow` 并通过 `timeline-restore-{thread_key}` 挂载点
      执行 `scroll_to_instant`。新增 `--timeline-tool-call-visibility` proof 用例。

- [x] 生产 server 线程列表闪现后消失修复（2027-01-01）：
      实测 `http://127.0.0.1:3773`（t3code 0.1.18）的 `subscribeShell` 在权威快照后
      紧跟一份 `resolvedRepositoryIdentityRoots` 元信息增量快照（同 `eventLogId` /
      `snapshotSequence`，仅部分 `projects`，`threads: []`）。上游
      `ShellStream.ts::enrichmentSnapshotItem` + `shellReducer.ts::mergeShellSnapshotProjects`
      只合并 `repositoryIdentity`，不替换线程列表与游标；我方此前忽略该标记，
      导致空快照把侧边栏清空，只剩 Working 里的活跃线程。
      `t3_contracts::ShellStreamItem::Snapshot` 新增
      `resolved_repository_identity_roots`，`cursor_sequence()` 对元信息快照返回 `None`；
      `ShellState::apply_snapshot_with_options` 只同步已解析 root 的 `repositoryIdentity`；
      `SupervisorState` 不为元信息快照更新游标/首线程。新增契约解码与 reducer 回归单测。
      另在 `t3_shared::thread_visibility` 对齐 `isListedThreadLineage` /
      `movedThreadCopyKeys` / `filterVisibleThreadListThreads`，过滤 subagent、
      sideChat、workflowStep、归档与已迁走副本，并接入 `refresh_shell_rows`。
      3773 实测 8s/12s/25s 稳定显示 17 条线程 + Working/Settled 货架。

- [x] 模型选择器第三栏 Effort 与选模型后保持展开（2027-01-01）：
      对齐 `ProviderModelPicker.tsx:329-338` `handleInstanceModelChange`：docked
      弹层点击模型后不关闭，继续留在弹层中选择第三栏 Effort/Options。
      `composer-model-picker-menu-content` 扩为 552×346pt（44pt provider 竖栏 +
      316pt 模型列 + 192pt `ComposerEffortColumn`），第三栏从当前选中模型的
      `capabilities.option_descriptors` 渲染 select/boolean 选项行并写回
      `server.updateSettings` 的 `textGenerationModelSelection.options`
      （`AppState.composer_model_options`）；无 descriptors 显示 `No effort levels`。
      触发器图标单独标记 `composer-trigger-provider-icon`，避免与弹层内
      `composer-provider-icon` 混淆。新增 `composer_model_picker_effort` proof
      与弹层保持展开、第三栏顺序的断言。
      仍未对齐项：底部 `ComposerPickerFooter`（Speed/Ultracode/Permissions）、
      键盘上下导航、多实例 initials badge / ACP registry 图标。

- [x] MessagesTimeline 两段派生与工作项折叠首层（2027-01-01）：
      `t3_contracts::{TurnItem, ProjectedTurnItem}` 补 `PartialEq`；
      `t3_shared::timeline` 新增 `TimelineEntry`（4 种服务端可见 kind）、
      `MessagesTimelineRowContent`（5 种）、`project_timeline_entries` /
      `derive_messages_timeline_rows` / `derive_grouped_timeline_rows`，
      `TimelineRowKind::WorkToggle` 与 `TimelineRow::work_group`。
      `chat_view` 改走 `derive_grouped_timeline_rows`：应用
      `toolCallVisibility` 过滤并把连续 `FileChange` / `CommandExecution`
      折叠为一个 `work-toggle` 开关行（默认折叠，显示 `hidden_count` 与摘要，
      点击展开子行）。`--timeline-demo` 断言同步为折叠后行序，新增
      `--timeline-work-toggle` proof。

- [x] 修复跨 provider 选模型串到 codex 的错误（2027-01-01）：
      用户反馈在 opencode 选模型后触发器自动变成 codex 的模型。根因是
      `composer-model-picker-menu-option-{idx}` 用可见/筛选/排序后的行下标，
      而 `choose_model(s, idx)` 反查未过滤的全量 `composer_model_options`，
      导致选非首个 provider 时下标落到 codex 首模型；且乐观选择仅存 label，
      同名模型会跨 provider 混淆。改为直接把模型行的 `(instanceId, model)`
      传入 `choose_model`，`AppState.composer_model_override` 改为
      `Option<(String, String)>`，`send_current_model_selection` 与 `effort_column`
      均按精确 `(instanceId, model)` 解析（对齐上游
      `ModelPickerContent.handleModelClick` → `onInstanceModelChange(instanceId, model)`）。
      新增 `composer_model_picker_opencode` proof 与 `resolve_override_label` 单测。

- [x] MessagesTimeline 用户消息附件 chip 与 steer 标签（2027-01-01）：
      `TurnItem::UserMessage` 补 `attachments: Vec<ChatAttachment>` 与
      `input_intent`，新增 `ChatAttachment`（image / file / other）与
      `TurnItem::user_message` 构造器；`t3_shared::timeline` 新增
      `format_attachment_size`、`lone_image_frame_size`、
      `attachment_chip_label`、`is_steer_intent`、`continues_steer` 与单测。
      `chat/timeline.rs` 渲染 Steer 标签及图片/文件/未知附件 chip。
      新增 `--scene timeline-attachments` + `--timeline-attachments` proof。

- [x] 生产线程会话加载慢/停在空草稿修复（2027-01-01）：
      点击 3773 上含 1049 条 `visibleTurnItems` 的大线程时，`subscribeThread` 的
      5 MB 快照里有 2 条 `notification` 带 `"title": null`；我方
      `TurnItem::Notification { title: String, body: String }` 解码失败，整份快照
      被当成 `ThreadStreamItem::Other` 丢弃，导致时间线长时间为空（直到后续增量
      或重试才出现）。按上游 `orchestrationV2.ts:1813` 改为 `summary` + 可选
      `detail` / `title` / `body`，`body()` 与 `markdown()` 同步兼容旧字段，
      新增 `title: null` 回归单测。3773 实测点击该线程 3s 即渲染完整会话。

- [x] MessagesTimeline 助手消息作者与复制行（2027-01-01）：
      `t3_shared::timeline::resolve_assistant_message_copy_state`（对齐
      `MessagesTimeline.logic.ts:837-851`）与单测；`chat/timeline.rs` 按上游
      `MessageAuthorHeading` 的 sr-only 语义提供 `T3 Code` a11y 名（无可见作者文字），
      流式时显示 `Streaming…`，终端非空回复追加 `assistant-meta` 复制按钮
      （`Copy` → `Copied` 1.5s，写入系统剪贴板）。新增
      `--timeline-assistant-meta` proof。

- [x] 线程订阅对齐上游同步语义（2027-01-01）：
      补齐 `t3_client` 与官方 `environmentThreads.ts` 的对外行为等价性：
      - `handle_chunk_values` 对 `subscribeThread` 解码失败不再静默落到 `Raw`，
        改为 `ClientEvent::ThreadDecodeFailed`，状态机按 `forceSnapshot` 清线程游标、
        中断旧订阅并重订完整快照，连续失败上限 3 次并通过 `ThreadSyncError` 展示状态；
      - 冷打开先 `GET /api/orchestration/threads/:threadId` 取 `HttpThreadSnapshot`
        并立即渲染 projection，再以快照 `(sequence, eventLogId)` 订阅 WS 增量
        （对齐 `ThreadSnapshotLoader`）；
      - `ClientEvent::Thread` 只接受当前 `thread_cursor_thread` 的事件，避免旧订阅迟到数据串台。
      新增冷打开与解码失败重订单测；`just e2e` 6 项通过，3773 实测点击大线程 3s 内
      渲染完整会话，快速切换线程无串台。

- [x] MessagesTimeline：`Working for` / `Worked for` 计时（2027-01-01）：
      用户指出 t3code 会显示这两个计时文案。按
      `TimelineWorkGroupRows.tsx:421`、`MessagesTimeline.logic.ts:1655-1666`
      与 `orchestrationTimingCopy.ts:22-47` 在 `t3_shared::timeline` 新增
      `format_whole_seconds_duration` / `working_for_label` /
      `worked_for_label` 与单测；`ProjectedTurnItem` / `TimelineRow` 补
      `created_at_ms`；流式助手行显示 `Working for Xs`，折叠工作项摘要附加
      `· Worked for Xs`。新增 `--scene timeline-timers` proof。

- [x] 模型选择器默认思考等级 / 触发器后缀 / 模型行次要文字（2027-01-01）：
      对齐上游 `getProviderOptionCurrentValue`（`packages/shared/src/model.ts:297-328`）：
      新增 `current_select_value` 按显式 `selection.options` → `descriptor.currentValue`
      → `options[].isDefault` 解析默认档位，第三栏选中勾也按该值显示。
      对齐 `describeComposerEffort` / `ProviderModelPicker.triggerSuffix`，触发器在模型名后
      以 muted 弱色显示当前推理强度（`composer-model-picker-effort-suffix`）。
      对齐 `ModelListRow.tsx:109-120`，模型行使用两列文本，附加 `sub_provider`
      （`p.secondary_label`）与 `notice`（`p.muted`）弱色次要文字。

- [x] MessagesTimeline：细粒度导航跟随与 24pt reveal inset（2027-01-01）：
      `t3_shared::timeline::apply_timeline_navigation` 组合
      `navigation_releases_follow` + `transition_timeline_follow` 并补单测；
      `observe_timeline_scroll` 按 `ScrollSource::Direct`/`Momentum` 与滚动方向
      映射 wheel/scroll，`on_key` 映射 KeyUp/KeyDown，minimap 跳转映射 command；
      时间线视口设置 `scroll_margin(CHAT_TIMELINE_ANCHOR_OFFSET)`（24pt），
      对齐 `TIMELINE_MINIMAP_TARGET_OFFSET` / `CHAT_TIMELINE_ANCHOR_OFFSET`。

- [x] 有界快照与历史分页对齐（2027-01-01）：
      按官方 `environmentThreads.ts:1930-1949`、`boundedThreadSnapshotHttp.ts`、
      `threadHistoryHttp.ts` 与 `orchestrationV2BoundedSnapshot.ts`，补齐
      `subscribeThread` 全部紧凑 wire opt-in（`acceptBoundedSnapshot`、
      `acceptDeferredWork`、`acceptDeferredTurns`、`acceptCompactTurnItems`、
      `acceptPrunedOffWindowMessages`、`acceptHistoryGap`，与已有的
      `acceptCompactIds`、`acceptDedupedBodies`、`acceptCompactItemBodies`、
      `acceptTextDeltas`、`requestCompletionMarker`）：
      - 冷打开改为 `GET /api/orchestration/threads/:threadId/bounded`（带完整
        compact/dedupe/bounded/defer 参数），3773 生产线程实测首屏体积
        609 KB → 275 KB；
      - `bounded_snapshot.rs` 实现 `boundedSnapshotProjection` 与
        `restoreHistoryPageBodies` 等价恢复：展开 `ids` ID 表后，从
        `visibleTurnItems` 恢复本地可见 `turnItems`、按 `messages`/`checkpoints`/
        `subagents` 记录恢复 `*Omitted` 正文；
      - `ThreadStreamItem::Snapshot` / `HttpThreadSnapshot` 携带
        `historyCursor` / `hasMoreHistory` / `latestLocalTurnOrdinal` /
        `historyGapCursor` / `turnItemsOmitLocalVisible`，`ThreadHistoryPage`
        实现 `GET /api/orchestration/threads/:threadId/history?cursor=...`，
        状态机持有 `history_cursor` 并在快照替换或线程切换时失效；
      - 时间线顶部提供 `Load earlier messages` 入口（`load_thread_history`），
        分页结果按 `position` 升序去重拼接到头部。
      新增有界快照恢复、history 分页正文恢复、生产紧凑快照解码与历史游标推进单测，
      `just check` 通过。
