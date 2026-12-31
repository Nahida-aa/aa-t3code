# Settings → Appearance 对齐清单

对照基准：[components.md](components.md) 与上游
[AppearanceSettingsPanel.tsx:96](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/AppearanceSettingsPanel.tsx:96)。
当前实现：`crates/t3_ui/src/settings/appearance/`。

## 已完成

- [x] 模块拆分：`color_scheme` / `themes` / `interface` / `typography` + `mod.rs` 装配。
- [x] Appearance mode 三格、内置主题卡片、Contrast / Glass / 面板宽度 / Chat width。
- [x] Typography 对齐 `SimpleFontRows` / `FontSettingsGroup` 双形态、字体族+字号合并行、
      字体预览、`SettingResetButton`、Word wrap / Separate fonts 与 `Advanced` 折叠。
- [x] 核实 rune `5f6a44bebf` 对 Typography 剩余项的能力支持（详见 [components.md](components.md) §3.1）：
      输入事件钩子与 `FontSmoothing` 均具备；仅已安装字体枚举 API 缺失。

## 待对齐

- [x] **Typography 输入草稿状态机**：`font_picker::FontDraft` + `app::poll_font_picker` 实现
      400ms 防抖、blur/Enter 立即提交、Escape 丢弃且不关闭设置页、外部值变更 generation 失效、
      不可用/非等宽字体的 `aria-invalid` 与拒绝提交，附纯逻辑单测。
- [x] **Typography 已安装字体枚举 Picker**：`aa-stack` 的 `aa_font_enum`（包装 `fontdb 0.24.0`）
      提供 `FontCatalog`（`discover` / `from_families` / `is_available` / `is_monospace` / `search`）；
      `t3_ui` 用 `rune_kit::Combobox` 展示默认项 + 已安装字体族（每项按自身字体渲染、
      `requireMonospace` 非等宽 disabled），自定义值或枚举不可用时回退自由文本输入。
- [x] **Typography macOS FontSmoothing 行**：`UiPrefs::font_smoothing`（默认 true）、
      `typography-font-smoothing` 开关与 reset；macOS 启动 `App::font_smoothing` 与运行时
      `poll` → `Tx::set_font_smoothing`（`On` / `Off`）。
- [x] **Typography 运行时消费与预览保真**：`font_size_code` / `word_wrap` 经
      `theme::code_font_style`、`MarkdownStyle::code_block_font` 与 `Markdown::wrap_code`
      作用于聊天代码块/内联代码；预览文案对齐 `PROMPT_PREVIEW_TEXT` / `DIFF_PREVIEW_PATCH` /
      `TERMINAL_PREVIEW_TRANSCRIPT`。真正的终端模拟视图未落地，`font_size_terminal` 目前仅用于设置预览。
- [x] **Typography 搜索联动 Advanced 折叠**：`typography::reveal_advanced_for_search`
      命中 Prompt / Terminal / Separate fonts / Font smoothing 时展开折叠并持久化
      `typography_advanced_open` / `separate_fonts`（当前搜索仅按 section 过滤，无逐条设置滚动跳转）。
- [ ] **自定义主题**：`ThemeLibrary` 的主题导入、编辑、删除与 `themeHalves` 分段配色。
- [ ] **面板动画时长**：`panelAnimationDurationMs` 滑块。
- [ ] **环境标识模式**：`environmentIdentificationMode` 与 Dev/Nightly 侧边栏 artwork。
- [ ] **滑块控件**：上游 Contrast / Glass / panelAnimationDuration 使用带进度填充的
      range slider；当前为 `number_stepper`。
- [x] **各行 `SettingResetButton`**：`resetAction` 与默认值复位（通用机制见 [reset-button.md](../reset-button.md)）；已接入 Interface 5 行与 Typography 字体行。

### Typography 逐项复查差异（详见 [components.md](components.md) §3.2）

- [x] **A1 解耦 Advanced 折叠与 Separate fonts**：`Advanced` 标题仅切换折叠态
      （与上游一致不持久化折叠态）；`Separate fonts` 独立开关并持久化，不再关闭 Advanced 折叠。
- [x] **A2 三行开关去标题**：`settings_row_inner` 支持空标题保留 `min-h-20` 行高；
     Word wrap / Separate fonts / Font smoothing 仅显示描述，移除 Separate fonts 多余的 reset。
- [x] **A3 补全 Appearance 搜索词**：含 typography / font / family / size / monospace /
     prompt / code / terminal / word wrap / separate / smoothing / grayscale 等。
- [x] **B4 `aria-invalid` 改为 `FontDraft::is_pending`（settled 且草稿被拒）**，打字中不标红。
- [x] **B5 Escape 仅在草稿与已保存值不同（或未 settle 且文本不同）时拦截**。
- [x] **B6 Combobox 非等宽项允许选择**：`on_choose` 校验并拒绝，显示行内 `role="alert"`
     提示（`"X" isn't monospace` + 保留原值说明），替代 disabled；`aa_font_enum` 支持逗号字体栈与 CSS 通用族。
- [x] **B7 Combobox 默认项显示 `default` 徽标**（`render_option` 在默认项右侧渲染）。
- [x] **B8 字体输入框 placeholder 用 `default_family`、`aria-label` 用 `${title} family`**。
- [x] **B9 Prompt 行 `defaultFamily` 跟随当前 Interface 字体**。
- [x] **C10 简单模式 Prompt 预览字号改 14pt（`--text-sm`）；四行模式不附预览**。
- [x] **C11 代码与终端预览为两张独立卡片**；终端预览按简单模式取 code 字体与字号。

**D. 平台差异 / 可接受简化**：`aa_font_enum` 直接扫描系统字体（无浏览器 Local Font Access 授权流程）；
无 IME `isComposing` 守卫与 `spellCheck=false`；真正的终端模拟视图尚未落地。
