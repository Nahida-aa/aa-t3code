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

- [ ] **Typography 输入草稿状态机**：400ms 防抖、blur/Enter 立即提交、Escape 丢弃且不关闭设置页、
      外部值变更 generation 失效、不可用/非等宽字体的 `aria-invalid` 与拒绝提交
      （rune 已有 `max_len` / `on_focus_change` / `on_focus_lost` / `on_submit` / `chain_on_submit`）。
- [ ] **Typography 已安装字体枚举 Picker**：在 `aa-stack` 新建 `aa_font_enum`（包装 `fontdb 0.24.0`
      的 `load_system_fonts` / `FaceInfo::{families, monospaced}`），提供 `installed_font_families`、
      `is_font_family_available`、`is_monospace_family`；`wasm32` 降级为空列表。
      再在 `t3_ui::settings::appearance::typography` 接入 Combobox（按字体自身渲染、
      `requireMonospace` 拒绝并提示、默认项标记），保留自由文本输入作为枚举失败时的回退。
      参考 opencode 桌面端仅自由文本 + `Tx::set_font_families` 的轻量做法；本项目选完整对齐上游。
- [ ] **Typography macOS FontSmoothing 行**：`UiPrefs` 增加 `font_smoothing`（默认 true）、
      接入 `advanced_settings_row` 显示 `FontSmoothing` 开关与 reset，映射到
      `Tx::set_font_smoothing` / `App::font_smoothing`（rune 已支持 `FontSmoothing::On/Off`）。
- [ ] **Typography 运行时消费**：`font_size_code` / `font_size_terminal` / `word_wrap` 在代码、终端、
      文件预览中的实际生效；预览文案与上游逐字保真。
- [ ] **Typography 搜索跳转自动展开 Advanced**：命中 Prompt / Terminal 字体、Separate fonts、
      Font smoothing 时展开折叠并持久化 `t3code:typography-advanced`。
- [ ] **自定义主题**：`ThemeLibrary` 的主题导入、编辑、删除与 `themeHalves` 分段配色。
- [ ] **面板动画时长**：`panelAnimationDurationMs` 滑块。
- [ ] **环境标识模式**：`environmentIdentificationMode` 与 Dev/Nightly 侧边栏 artwork。
- [ ] **滑块控件**：上游 Contrast / Glass / panelAnimationDuration 使用带进度填充的
      range slider；当前为 `number_stepper`。
- [x] **各行 `SettingResetButton`**：`resetAction` 与默认值复位（通用机制见 [reset-button.md](../reset-button.md)）；已接入 Interface 5 行与 Typography 字体行。
