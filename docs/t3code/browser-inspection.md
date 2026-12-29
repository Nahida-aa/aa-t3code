# 在浏览器里检查运行中的 t3code 前端

用于核对真实 t3code UI 的计算样式、DOM 结构与截图，不靠推算。

## 1. 找到本地服务

桌面版 server 监听 `http://127.0.0.1:3773`（用 `ss -lntp | grep 3773` 确认）。
直接打开会得到配对页 `/pair`，需要一次性配对 token。

## 2. 生成一次性配对 token

上游 CLI 是 `t3 auth pairing create`，在这里对应 server 的 `bin.mjs`：

```sh
# 从 asar 提取 apps/server/dist 和 node_modules/undici 到仓库 tmp/t3bin
# base-dir 是 /home/aa/.t3（从 server 进程打开的 statev2.sqlite 路径可知）
node <repo>/tmp/t3bin/bin.mjs auth pairing create --base-dir /home/aa/.t3 --json
```

返回 JSON 中的 `credential`（如 `WC6MZFYU9S3P`）即一次性配对码，约 10 分钟有效、用掉即废。

提取 asar 时的两个坑：
- 头部偏移：4 字节 pickle size，再 4 字节 JSON 长度，数据起始 = `4 + pickle_size + 4 + json_len` 向上对齐到 4 字节（本机为 `969004`），不是 `969001`。
- `bin.mjs` 依赖 `node_modules/undici` 和同目录 `rolldown-runtime-*.mjs`，全部从 asar 里按同样偏移提取即可。

## 3. 配对与实测

用 T3 Code 的 preview 工具：
1. `preview_open` → `http://127.0.0.1:3773`（`open: true`）
2. `preview_act` 在 `textbox "Pairing token"` 填入 `credential`，点 `Continue`
3. `preview_snapshot`（`includeImage: true, save: true`）拿截图与 `screenshotPath`
4. `preview_evaluate` 读 `getComputedStyle`、DOM 属性与根 CSS 变量

用完记得 `t3_preview_close` 关掉标签页；提取到 `tmp/t3bin` 的产物在 gitignore 目录内，可随时删除。

## 4. 已实测事实（默认 T3 Code 深色，2026-12-29）

- `html.class = "dark"`，`data-theme-id` 为空，`--app-theme-*` 为空（默认主题是 `STANDARD_THEME_CARDS[0]` 的 `T3 Code`，`id: "default"`，不是 `--app-theme-*` 定义的主题）。
- 根级变量：`--background: #000`，`--sidebar: var(--card)` = `color-mix(in srgb, oklch(14.5% 0 none) 97%, #fff)` ≈ `#111111`。
- 但侧边栏容器 `[data-app-sidebar]` 的 `@variant dark` 作用域把 `--card: #000; --sidebar: var(--card)`，因此 `[data-sidebar=sidebar]`（`bg-sidebar surface-grain`）实际 `backgroundColor` 是 **`rgb(0, 0, 0)`**；主区域 `[data-slot=sidebar-inset]`（`bg-background surface-grain`）同样是 `rgb(0, 0, 0)`。
- 两者都叠同一张 `--surface-grain`（`256px 256px`，`feTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='4' stitchTiles='stitch'` + `rect opacity='0.035'`）。把该 SVG 渲染到 256×256 canvas 实测 65536 个像素全为 `rgba(0,0,0,9)`（即均匀 `rgba(0,0,0,0.035)` 黑色遮罩，而非可见噪点）。
- 截图空白区域采样：侧边栏与主画布均为 `(3~4, 3~4, 3~4)`，两侧底色一致；视觉上的层次来自侧边栏行 hover/selected、输入框、边框与 1px 分割线。

设置页主题卡片顺序：`STANDARD_THEME_CARDS[0]` = `T3 Code`（`id: "default"`，对应 system/light/dark 无 `data-theme-id`），第二张是 `BUILT_IN_THEMES[0]` = `t3-chat`（`T3 Chat`）。

## 5. 浏览器 ≠ 桌面端的主题

主题偏好存在各客户端自己的 `localStorage`（`t3code:theme-halves:v1`，见 `apps/web/src/hooks/useTheme.ts` 与 `themePalette.ts`），**桌面端和 preview 浏览器不共享**。preview 浏览器 profile 的 `localStorage` 为空，所以走默认 `T3 Code` 卡片（两侧同色 `#000000`）；桌面端的偏好在 `/home/aa/.config/t3code-v2/Local Storage/leveldb/`，其中存在自定义主题（如 `ovx-theme-*` / `Catppuccin Mocha`），因此桌面端选了非默认主题时侧边栏与主画布会不同色。对比 UI 前先在两端 `Settings → Appearance` 对齐所选主题卡片。
