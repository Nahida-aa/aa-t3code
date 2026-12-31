# Settings → Appearance 页面组件细节

对照基准：本机 t3code 源码
[AppearanceSettingsPanel.tsx:96](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/AppearanceSettingsPanel.tsx:96)
与 [TypographySettings.tsx:375](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/TypographySettings.tsx:375)。
以下均为源码事实。

## 0. 模块划分

实现在 `crates/t3_ui/src/settings/appearance/`，`mod.rs::view` 装配三段：

| 模块 | 内容 | 上游对应 |
| --- | --- | --- |
| `themes.rs` | `hideTitle` 段装配 + `Themes` `<h3>` + 内置主题卡片 | `AppearanceSettingsPanel.tsx:161`、`ThemeSettings.tsx:890` |
| `color_scheme.rs` | `Color scheme` `<h3>` + Appearance mode 三格（System / Light / Dark） | `ThemeSettings.tsx:721,881` |
| `interface.rs` | Contrast / Glass opacity / Shared panel width / Right panel width / Chat width | `AppearanceSettingsPanel.tsx:179` |
| `typography.rs` | `SimpleFontRows`（2 行）/`FontSettingsGroup`（4 行）+ 预览 + Reset + Advanced 折叠 | `TypographySettings.tsx:375` |

上游 `appearance` section 为 `variant="plain" hideTitle`（无外层大标题），
`ThemeLibrary` 内部以两个并列 `<h3>`（`text-base font-semibold`，16pt/600）呈现
`Color scheme` 与 `Themes`；`color_scheme::section` 由 `themes::section` 组合，避免 `mod.rs` 直接拼装行。
`FontFamilySlot` 与 `font_family_row` 是 Typography 字体族输入行（字体族输入 + 字号下拉 + Reset）的唯一构造器（见 `docs/08` §1）。

## 1. Color scheme + Themes（`color_scheme.rs` + `themes.rs`）

- `appearance-color-scheme-heading`：`Color scheme` 16pt/600 子标题（`min-h-28 px-16`）。
- `appearance-themes-heading`：`Themes` 16pt/600 子标题（`min-h-32 px-16 pt-20`）。
- `appearance-mode-tiles`：三格等宽卡片，间距 12pt；
  - System 预览混排 Light/Dark 色板 `[a0,a1,b0,b1,a2,b2]`；
  - 显式 Light/Dark 预览展示所选模式自身色板 `[c0,c1,c2,c0,c1,c2]`，不随解析结果变化；
  - 选中态 `p.action` 边框 + `p.accent_surface` 底色，切换时 `tx.set_color_scheme(theme::color_scheme(*mode))`。
- `appearance-theme-cards`：`ThemeId::ALL` 内置主题卡片，选中项带 `CHECK` 图标；
  预览色由 `theme::preview_colors(id, resolved_appearance)` 派生。
- 上游还有 `ThemeLibrary` 的自定义主题导入/编辑与 `themeHalves`，本客户端未实现。

## 2. Interface（`interface.rs`）

- `appearance-contrast-row` / `appearance-glass-row`：步长为 5 的百分比 stepper，范围来自 `theme::MIN/MAX_*`。
- `appearance-shared-panel-row`：开关控制是否所有线程共享右面板宽度。
- `appearance-right-panel-width`：`− 16pt` / `+ 16pt`，clamp `180..=480`（与 `chrome::right_panel::resize_handle` 一致）。
- `appearance-chat-width-row`：Comfortable / Wide / Full 三态循环。
- 另外两行只读展示最小侧边栏宽度（`t3_shared::sidebar_width::resolve_sidebar_minimum_width`）与 `p.divider.hex()`。

## 3. Typography（`typography.rs`）

对照上游 `TypographySection`（`TypographySettings.tsx:355-385`）：默认 `showAdvanced=false`
渲染 `SimpleFontRows`（`Interface font` + `Monospace font` 两行），`t3code:typography-advanced`
为真时渲染 `FontSettingsGroup`（Interface / Prompt / Code / Terminal 四行）；末尾是 `WordWrapRow` 与
`AdvancedSettings` 折叠（`Separate fonts`；`FontSmoothing` 仅 macOS 有，本客户端未实现）。

- `font_family_row` 唯一构造：每行左侧 176pt 字体族 `text_input`（`max_len=200`、占位 `System default`、
  按 `theme::FontSlot` 应用槽位字体），右侧 88pt `rune_kit::Select` 字号下拉（`min..=max` 整数、`{px} px`），
  值偏离默认时显示 `SettingResetButton` 并同时复位字体族与字号。
  - 字号上下限对齐 `packages/contracts/src/settings.ts:189-219`：Interface 12..=20（默认 16）、
    Prompt 12..=20（14）、Code 10..=18（13）、Terminal 8..=20（12）。
- 预览：Interface 行下按 `interface_font_size` 渲染 sans 示例；Prompt 行下按对应字号/槽位渲染；
  Monospace / Code 行下渲染代码预览；简单模式另外渲染 Terminal 预览（遵循
  `resolveTerminalFontPreference` / `resolveTerminalFontSizePreference` 的非高级回退）。
- `typography-word-wrap`：`Switch` + `SettingResetButton`（默认 `true`）。
- `typography-advanced`：复用 `advanced_settings_row`（`min-h-40`、12pt chevron），展开后显示
  `typography-separate-fonts` 开关；开关与折叠态同值，关闭时回到 `SimpleFontRows`。
