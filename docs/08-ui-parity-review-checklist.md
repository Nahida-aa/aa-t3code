# UI 对齐评审清单（从实际返工中提炼）

用于 review 任何涉及 `apps/t3code` UI 的改动。每条都对应本仓库真实踩过的坑，
不是泛泛的最佳实践。评审时逐条对照 diff 与 `just prove` 结果。

## 1. 同一概念只能有一份实现

一个视觉元素（项目图标、面板切换按钮、窗口按钮、连接状态）无论出现在多少个位置，
必须调用同一个构造器，不允许「这里写一份、那里再写一份」。

| 概念 | 唯一入口 | 使用点 |
| --- | --- | --- |
| 项目图标 | `project_tile_named` / `project_tile_for` | Projects 按钮、Projects 菜单、侧边栏线程行 |
| 面板切换按钮 | `sidebar_icon_button` | `sidebar-toggle`、`sidebar-expand`、`right-panel-toggle` |
| 窗口三按钮 | `caption_buttons`（内部 `window_buttons::caption_buttons`） | sidebar header、titlebar、右面板 header |

**踩坑记录**：项目图标先改成 `project_tile`，但线程行仍是早期占位符 `◆`；
用户指出后才发现两处没同步。两侧面板切换按钮也因分别手写，出现 28×28 与 22×22 不一致。

**评审动作**：新增/修改任何 UI 元素时，先 `grep` 同类元素的所有出现位置；
若出现第二份构造代码，先抽公共函数再改样式。

## 2. 图标直接从上游 SVG 导入，不手写近似

- t3code 图标来自 `lucide-react v0.564.0` 的 `__iconNode`（`apps/web` 同款），
  导出到 `apps/t3code/assets/icons/*.svg`，由 `icons.rs` 用 `include_str!` 加载。
- aacode 图标来自 `aa-stack/assets/icons`，颜色替换为 `currentColor`。
- Rune `Icon.body` 是**裸 SVG 片段**，不含 `<svg>` 根元素，所以根元素上的
  `fill="none" stroke="currentColor" stroke-width="2" ...` 不会生效；
  每个 lucide 片段必须自带 `<g fill="none" stroke="currentColor" stroke-width="2" ...>`。

**踩坑记录**：手绘 `ListFilter` 用了「三个圆点 + 三条等长线」，与上游
`M2 5h20 / M6 12h12 / M9 19h6` 完全不同；导出 SVG 后又剥掉 `<svg>` 包装却没补 `<g>`，
导致搜索、New Thread、Projects 图标全部变成实心块。

**评审动作**：任何新增图标先确认上游 SVG 路径，并检查片段是否带描边属性；
`icons.rs` 单测已覆盖 lucide 片段的描边属性。

## 3. 先读上游源码核实，不靠猜

对齐目标固定为 `t3code v0.1.18` 与 `aacode` / `aa-stack`。涉及「应该是什么样」的争议时，
直接读对应源码文件并在 `docs/07-official-client-development.md` 留出处。

已核实的关键事实（别再重推）：
- Projects 菜单 `baseKeys` 顺序：`Add project` → `All projects` → 各项目；
  `All projects` 用 `FolderIcon`，无筛选时触发按钮用 `ListFilterIcon`。
- 侧边栏最小宽度：`max(13rem, 13 × fontSizeInterface, ceil(brandWidth))`，
  `fontSizeInterface` 12–20，默认 16。
- 设置模态遮罩：`#0a0a0a` 64% + `backdrop-filter: blur(4px)`；
  `rune_kit::Dialog` 默认 scrim 无模糊，需用 `headless::Dialog` 自定义 scrim。
- aacode 标题栏右槽顺序：状态文字 → 右面板切换 → 右侧窗口按钮；
  右面板展开时 `hide_right_controls`，切换按钮和右侧窗口按钮移入右面板 header。
- aacode 窗口按钮默认无背景，hover/press 才出现圆形色块；
  Rune `own_frame` 自带按钮硬编码 `ROUND_ALPHA = 0.1`，故用 `controls(false)` 自绘。

## 4. 位置/布局按参考实现的组件结构，而不只是图标形状

**踩坑记录**：右面板切换按钮一开始只换了图标，仍固定放在标题栏最右，
未参考 aacode 的「右槽 + 展开后移入右面板 header + 隐藏右侧窗口按钮」结构。

**评审动作**：改按钮/面板位置时，同时对照参考实现的容器层级与条件显隐逻辑。

## 5. 改一处时同步检查所有依赖它的地方

视图文案、key、尺寸、顺序的改动会波及：
- `scripts/check_tree.py` 的结构断言（例如移除「已连接」后，
  `--interacted` / `--new-thread` 的断言要改为检查时间线与草稿状态）；
- `scripts/proof/*.json` 的点击目标（例如菜单前两项顺序变化后，
  项目行 key 改为 `projects-menu-project-{idx}` 以免受固定项影响）；
- `docs/07-official-client-development.md` 的对齐记录。

**评审动作**：`git diff` 中每删/改一个 key 或文案，全局 `grep` 确认脚本与断言同步更新。

## 6. 验证门槛

提交前必须全部通过：
- `just check`：fmt + clippy `-D warnings` + 单测
- `just e2e`：真实 server 集成测试（需 `just dev-server` 常开）
- `just prove`：19 段 `--tree` 结构断言（warnings=0）+ `--snap` 外观证据

`just prove` 已覆盖的关键回归：
窗口按钮静止填充透明、折叠侧边栏后三键不消失、`backdropBlur=4`、Labs 与登录入口、
Projects 菜单前两项顺序、右面板展开后切换按钮在 header 内、连接/同步状态文案不出现。

结构断言之外，至少看一次 `--snap` 截图：实心图标、按钮消失、错位等视觉问题
在 `--tree` 的 rect/fill 中不一定能看出来。

## 7. dev server 偶发空快照

`just prove` 偶尔第一段报 `线程列表为空 / 时间线为空`，是本地 dev server 尚未稳定，
不是代码回归；重跑 `just prove` 即可。不要为绕过它放宽断言。
