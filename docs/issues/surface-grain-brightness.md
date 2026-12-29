# 未解决：surface-grain 亮度低于 t3code 桌面端 Electron

## 现象

默认 `T3 Code` 深色主题下，侧边栏空白区与主画布底色同为 `#000000`，视觉层次来自 `--surface-grain` 噪点提亮。

- t3code 桌面端 Electron 实测（spectacle 截屏）：侧边栏空白区 `(9~14, 9~14, 9~14)`，众数 11、12，均值约 11；主画布纯空白区 `(0,0,0)`。
- 我们的 Rune 客户端（`tmp/proof/head.png`，同两层纹理）：侧边栏 `(4,6,8)`，均值 6.24；主画布 `(0,0,0)`。

侧边栏确实与主画布不同色，但提亮幅度约为桌面端的一半，肉眼对比时偏暗。

## 已确认的事实

- 上游 SVG 定义在 `/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/index.css:2034`：
  `<feTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='4' stitchTiles='stitch'/>`
  + `<rect width='100%' height='100%' filter='url(#n)' opacity='0.035'/>`，`256px 256px` 平铺。
- 上游侧边栏叠两层 grain：`body { background-image: var(--surface-grain) }`（`index.css:2046`）
  与 `bg-sidebar surface-grain`（`apps/web/src/components/ui/sidebar.tsx:352`）。
- `[data-app-sidebar]` 的 `@variant dark` 把 `--card: #000; --sidebar: var(--card)`，
  因此侧边栏底色确实是 `#000000`，不是 `#111111`。
- Rune 的 SVG 渲染器不支持 `feTurbulence`（`crates/rune-image/src/` 无实现），
  所以用同引擎 Electron 把上游 SVG data URL 离线烘焙为 256×256 灰度纹理，
  存于 `crates/t3_ui/src/surface_grain_data.bin`（分布 `0~8`、众数 3、均值 3.15、边界无缝），
  并在 `crates/t3_ui/src/sidebar/mod.rs` 叠 `surface_grain::LAYERS = 2` 层 `El::pixels_tile`。
- 单层烘焙纹理均值 3.15，两层叠加得到 6.24，与 Rune 实测吻合；
  启用/禁用 GPU 对烘焙结果无显著影响（3.28 vs 3.13）。

## 未解之处

桌面端 Electron 实测均值约 11，比「两层上游 SVG 烘焙纹理」（6.24）高出约一档。
可能来源：Electron DOM 合成中 `feTurbulence` 的 RGBA 全通道参与混合、窗口 chrome 层或
`body` 背景的额外合成，但尚未定位到具体原因。

## 处理原则

- 不再引入手写噪声近似或强度校准系数（此前 `OPACITY = 0.085` 属于估算，已移除）。
- 保持与上游 SVG 纹理和结构一致；定位到确切原因后再按事实源修正。
- 复现/对比以桌面端 Electron 截屏为准，不要用 headless Chromium 预览判断（见
  `docs/t3code/browser-inspection.md`）。
