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
- 两者都叠同一张 `--surface-grain`（`256px 256px`，`feTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='4' stitchTiles='stitch'` + `rect opacity='0.035'`；见 `index.css:2033-2050`，注释称 "subtle brightening"）。
- **浏览器 preview（headless Chromium）与桌面端 Electron 对这张 SVG 的渲染不同**：
  - headless Chromium：把 SVG 用 `new Image()` + `drawImage` 渲染到 canvas，65536 像素全为 `rgba(0,0,0,9)`；主界面截图里侧边栏与主画布空白区均为 `(3~4, 3~4, 3~4)`，看不出差异。
  - 桌面端 Electron（spectacle 截屏实测）：侧边栏纯空白区是 `(9~14, 9~14, 9~14)` 的噪点分布（众数 11、12），主画布纯空白区是 `(0,0,0)`——侧边栏确实比主区域浅一档，来自 `surface-grain` 的真实 `feTurbulence` 提亮；主区域的 grain 被不透明 `bg-background` 子层盖住。上游注释也明确 grain 的作用是让浮在 body 之上的表面不因丢失 grain 而显得突兀。

设置页主题卡片顺序：`STANDARD_THEME_CARDS[0]` = `T3 Code`（`id: "default"`，对应 system/light/dark 无 `data-theme-id`），第二张是 `BUILT_IN_THEMES[0]` = `t3-chat`（`T3 Chat`）。

## 5. 浏览器 ≠ 桌面端的主题

主题偏好存在各客户端自己的 `localStorage`（`t3code:theme-halves:v1`，见 `apps/web/src/hooks/useTheme.ts` 与 `themePalette.ts`），**桌面端和 preview 浏览器不共享**；桌面端的偏好在 `/home/aa/.config/t3code-v2/Local Storage/leveldb/`（存在自定义主题如 `ovx-theme-*` / `Catppuccin Mocha`，但用户已切回 `T3 Code`）。

两端都选 `T3 Code` 时，侧边栏仍可能不同色：差别不在主题，而在 **`surface-grain` 的渲染**（见 §4）。桌面端 Electron 渲染出可见噪点提亮（侧边栏 ≈ `9~14`，主画布 `0`），headless 浏览器预览几乎不提亮（两侧 `3~4`）。因此对比 t3code 视觉时应以桌面端截屏为准，不要以 headless 浏览器截屏为准。

我们的实现见 `crates/t3_ui/src/surface_grain.rs` 与 `sidebar/mod.rs`：Rune 的 SVG 渲染器不支持 `feTurbulence`，因此直接用同引擎 Electron 把上游 `index.css:2034` 的 SVG data URL 离线渲染为 256×256 灰度纹理（`surface_grain_data.bin`，分布 `0~8`、众数 3、均值 3.15、`stitchTiles` 无缝）并嵌入；按上游 `body` + `bg-sidebar surface-grain` 在侧边栏叠两层 `El::pixels_tile`，主画布保持纯色。不再使用手写 Perlin 近似或强度校准系数。两层纹理实测均值 6.24 仍低于桌面端 Electron
实测均值约 11，该亮度差异作为未解决问题记于
[docs/issues/surface-grain-brightness.md](../issues/surface-grain-brightness.md)。
