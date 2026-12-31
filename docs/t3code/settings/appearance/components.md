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
| `typography.rs` | 四个字体族输入 + 四个尺寸 + Word wrap + Separate fonts | `TypographySettings.tsx:375` |

上游 `appearance` section 为 `variant="plain" hideTitle`（无外层大标题），
`ThemeLibrary` 内部以两个并列 `<h3>`（`text-base font-semibold`，16pt/600）呈现
`Color scheme` 与 `Themes`；`color_scheme::section` 由 `themes::section` 组合，避免 `mod.rs` 直接拼装行。
`FontFamilySlot` 与 `font_family_row` 是 Typography 四行字体族输入的唯一构造器（见 `docs/08` §1）。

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

- `font_family_row` 共享构造：`Interface` / `Monospace` / `Prompt` / `Terminal` 四行，
  Prompt/Terminal 的输入字体按 `theme::FontSlot` 跟随对应槽位；编辑即时写回 `AppState` 并 `persist_ui`。
- 四个尺寸 stepper：`typography-interface-size`（`set_interface_font_size`）、
  `typography-prompt-size`、`typography-code-size`、`typography-terminal-size`。
- `typography-word-wrap`、`typography-separate-fonts`：开关即时持久化。
