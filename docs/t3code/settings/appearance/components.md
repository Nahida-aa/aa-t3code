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
`AdvancedSettings` 折叠（`Separate fonts`；`FontSmoothing` 仅 macOS 有，详见 §3.1）。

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

### 3.1 与上游的行为差距（对照 rune `5f6a44bebf` 核实）

上游 `FontFamilySettingsRow`（`TypographySettings.tsx:388-570`）的草稿/提交状态机与
`FontFamilyPicker` 枚举控件已由 `font_picker.rs` + `aa_font_enum` 落地，详见下方完成情况与剩余差距：

1. **[已实现] 输入防抖 / blur / Enter / Escape / 可用性校验**：
   - `FontDraft`（`font_picker.rs`）实现 `maxLength=200`、400ms 防抖（草稿记录墙钟 due，
     `poll_font_picker` 用 `Tx::wake_after_key` 武装）、blur / Enter 立即 `flush`、
     Escape 丢弃且不关闭设置页、外部值变更递增 generation 使过期定时器失效、
     `aria-invalid` / 危险边框标记不可用或非等宽字体并拒绝提交。
   - rune `5f6a44bebf` 的钩子：`El::max_len`、`El::on_submit`、`El::on_focus_change`、
     `El::on_key_preview`（Escape）。
2. **[已实现] 已安装字体枚举 Picker（`aa_font_enum` + rune-kit `Combobox`）**：
   - 上游：`FontFamilyPicker.tsx:27` 通过浏览器 Local Font Access API
     (`window.queryLocalFonts` / `navigator.permissions.query({ name: "local-fonts" })`)
     枚举本机字体，用虚拟列表 Combobox 展示，每项以自身字体渲染，`requireMonospace` 时
     拒绝非等宽字体并弹 toast；枚举不可用时回退到 `Input`。
   - 参考实现 opencode：桌面端（Rune）**不做枚举**，只提供 220pt 自由文本字段 +
     内置预设匹配（`font_index` / `custom_name`，`features/settings/src/types.rs:418-447`）和
     `Tx::set_font_families`，靠 Rune 自身按 family 名解析已安装字体；Terminal 字段另有
     `TerminalFontEdit::{Synced,Pending}` 草稿状态机（`pages/appearance.rs:38-183`），
     Enter / blur / 离开页面时提交。Web 站点则用构建期脚本
     `services/site/script/local-mono-fonts.ts`（`fontkit` 读 `post.isFixedPitch`）
     生成静态清单，运行时再合并 `window.queryLocalFonts()`。
     这套方案比上游 Combobox 轻，但缺少「浏览已安装字体」的体验。
   - 决策：为对齐 t3code 的 Combobox 体验，在 `aa-stack` 新建 `aa_font_enum`（基于已在
     `aa-stack/Cargo.lock` 中的社区 crate `fontdb 0.24.0`：`Database::load_system_fonts()` +
     `FaceInfo { families, monospaced }`，见 `fontdb-0.24.0/src/lib.rs:813-853`），
     提供跨平台字体族枚举、可用性判断与等宽判断；rune 的 `rune-text-fonts` 虽有
     `installed_families()` / `present_families()` / `is_monospace_family(FamilyId)`，
     但整个 `fonts` 模块为 `#[doc(hidden)]` 且未从 `rune` 顶层再导出，不作依赖。
     `wasm32` 下返回空列表，等同上游 Local Font Access 不可用的降级路径。
   - 当前接线：`poll_font_picker` 惰性发现 `FontCatalog` 一次；枚举成功且已保存值属于目录时，
     `family_combobox` 用 `rune_kit::Combobox` 展示默认项 + 已安装字体族，
     每项用 `Family::try_intern` 按自身字体渲染、`requireMonospace` 非等宽项 disabled；
     枚举不可用或当前为自定义字体时回退 `family_text_input` 并做可用性/等宽校验。
3. **[已实现] macOS `FontSmoothing` 行**：
   - 上游 `FontSmoothingRow`（`TypographySettings.tsx:224-248`）仅 macOS 显示，描述为
     `Use thinner grayscale text smoothing instead of the macOS default.`，默认 `fontSmoothing=true`，
     带独立 `SettingResetButton`（`Reset font smoothing to default`）。
   - 接线：`UiPrefs::font_smoothing`（`DEFAULT_FONT_SMOOTHING = true`，`#[serde(default)]` 兼容旧文件）、
     `AppState::font_smoothing` / `applied_font_smoothing`、`typography-font-smoothing` 开关与 reset；
     macOS 启动时 `App::font_smoothing`，运行时 `poll` 里 `Tx::set_font_smoothing`
     （`On` / `Off`，均为 rune 跨平台的轮廓算术，非 CoreText 私有调用）。
4. **[已实现] 预览保真度与运行时消费**：
   - 预览文本对齐上游 `SettingsFontPreviews.tsx` 的 `PROMPT_PREVIEW_TEXT`、
     `DIFF_PREVIEW_PATCH`（按 `+/-/@@` 着色）与 `TERMINAL_PREVIEW_TRANSCRIPT`（去 ANSI 可见文本）。
   - `theme::kit` 的 `ty.mono` 读取 `ACTIVE_FONTS.code`，`theme::code_font_style` 把 `font_size_code`
     与字体族应用到代码块；`chat::timeline` 用 `MarkdownStyle::from_kit(&kit).code_block_font(...)`
     + `Markdown::wrap_code(s.word_wrap)` 让 `font_size_code` / `word_wrap` 真正生效。
   - Composer 已消费 `font_size_prompt` 与 `FontSlot::Prompt`；`font_size_terminal` 作用于终端预览。
   - 终端实际输出视图尚未落地（当前仅 Settings 预览），故终端字号未作用于真正的终端模拟器。
5. **[已实现] 搜索联动 Advanced 折叠**：
   - `typography::is_advanced_typography_query` / `is_advanced_settings_query` /
     `reveal_advanced_for_search` 对应上游 `isAdvancedTypographyTarget` / `revealSettingsSearchTarget`
     与 `AdvancedSettings::targetIds`：命中 Prompt / Terminal 字体时打开并持久化 `typography_advanced_open`
     与 `separate_fonts`；命中 Separate fonts / Font smoothing 时仅展开 Advanced 折叠。
   - 当前搜索框只按 section 过滤导航（尚无逐条设置结果的页面内滚动跳转），因此联动在输入搜索词时触发。

### 3.2 逐项复查剩余差异（对照上游全部 Typography 源文件）

上游基准：`TypographySettings.tsx`、`FontFamilyPicker.tsx`、`SettingsFontPreviews.tsx`、
`settingsLayout.tsx`、`settingsSearch.ts`、`appearanceFonts.ts`。以下按影响排序；
A/B/C 共 11 项现已全部按对应实现修复（B6 的 toast 以行内 `role="alert"` 呈现，
折叠态按上游不持久化），D 为平台差异与可接受简化。

**A. 结构性偏差（优先修）**

1. `Advanced` 折叠与 `Separate fonts` 被错误耦合（`typography.rs` `advanced_settings_row`）：
   上游两者独立——展开 `Advanced` 只露出未勾选的 `Separate fonts` + `FontSmoothingRow`，
   必须拨 `Separate fonts` 才切四行；关闭 `Separate fonts` 只回两行，不关闭 Advanced 折叠。
   当前点击 `Advanced` 标题直接置 `separate_fonts = true`，关闭 `Separate fonts` 又折叠 Advanced；
   且该 `on_press` 未调用 `persist_ui`，通过标题开启的 `separate_fonts` 不会持久化。
2. 三个开关行多出标题与多余 reset：`WordWrapRow` / `SeparateFontsRow` / `FontSmoothingRow`
   上游均不传 `title`（`<h3>` 留空 `min-h-5`），仅显示描述；`SeparateFontsRow` 无 `resetAction`，
   `WordWrapRow` / `FontSmoothingRow` 才有 reset。当前三行都显示标题，且 Separate fonts 多一个 reset。
3. `settings/mod.rs` 的 `Appearance` 搜索词缺全部 Typography 关键词
   （`typography font family size monospace prompt code terminal word wrap grayscale smoothing`），
   搜 `prompt font` / `monospace` / `font smoothing` 显示 `No settings found`，
   导致已实现的 `reveal_advanced_for_search` 无法经由搜索结果触达 Appearance。

**B. 输入与 Picker 行为差异**

4. `aria-invalid` 触发时机：上游 `aria-invalid = draftPending`（`draftSettled && draftTrimmed !== trimmed`），
   仅在 400ms 提交被拒后标红；当前打字过程中即把未完成的字体名判为 invalid 并标红。
5. Escape 吞掉范围：上游仅在 `draftTrimmed !== trimmed || (!draftSettled && draft !== value)` 时拦截；
   当前只要 `pending_for.is_some()` 就拦截，草稿等于已保存值时也会阻止 Escape 关闭设置页。
6. Combobox 非等宽项：上游列出全部字体，选中非等宽时弹 toast
   （`"X" isn't monospace` / `Code and terminal need a fixed-width font, so the current font was kept.`）
   并保留原值；当前直接 `disabled(true)` 置灰，无 toast 且无法聚焦。
7. Combobox 默认项缺 `default` 徽标：上游 `renderItem` 在默认项右侧显示 `default` 小字 + 选中勾；
   当前 `render_option` 只渲染字体名。
8. 字体输入框细节：上游 `placeholder={defaultFamily}`、`aria-label="${title} family"`；
   当前写死 `System default` / `System monospace` 且 label 为 `spec.title`。
   上游 `cssFontFamilies` 支持逗号分隔字体栈，当前 `FontCatalog::is_available` 仅整串匹配。
9. Prompt 行的 `defaultFamily` 应为 `settings.fontFamilySans.trim() || sans`；
   当前恒用系统 sans 默认标签，忽略 Interface 自定义字体。

**C. 预览细节**

10. 简单模式 Prompt 预览字号：上游 `--font-size-prompt` 在 non-advanced 下为 `var(--text-sm)` = 14pt；
    当前用了 `s.interface_font_size`（默认 16pt）。另上游四行 `FontSettingsGroup` 不带预览，
    仅两行 `SimpleFontRows` 带；当前四行模式仍逐行附预览。
11. 预览容器：上游 `CodeFontPreview` / `TerminalFontPreview` 是两张独立卡片，当前合并进一个 `preview_box`。

**D. 平台差异 / 可接受简化**

- 枚举来源：上游浏览器 Local Font Access API（需用户手势授权），本端 `aa_font_enum` 直接 `fontdb` 扫描，无权限流程。
- 无 IME `isComposing` / `keyCode === 229` 守卫，无 `spellCheck=false` / `autoComplete=off`（Rune `text_input` 未暴露）。
- 真正的终端模拟视图未落地，`font_size_terminal` / `font_family_terminal` 目前只作用于设置预览与 `ACTIVE_FONTS.terminal`。
