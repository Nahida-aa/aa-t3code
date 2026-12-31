# Settings → Appearance 对齐清单

对照基准：[components.md](components.md) 与上游
[AppearanceSettingsPanel.tsx:96](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/AppearanceSettingsPanel.tsx:96)。
当前实现：`crates/t3_ui/src/settings/appearance/`。

## 已完成

- [x] 模块拆分：`color_scheme` / `themes` / `interface` / `typography` + `mod.rs` 装配。
- [x] Appearance mode 三格、内置主题卡片、Contrast / Glass / 面板宽度 / Chat width。
- [x] Typography 对齐 `SimpleFontRows` / `FontSettingsGroup` 双形态、字体族+字号合并行、
      字体预览、`SettingResetButton`、Word wrap / Separate fonts 与 `Advanced` 折叠。

## 待对齐

- [ ] **自定义主题**：`ThemeLibrary` 的主题导入、编辑、删除与 `themeHalves` 分段配色。
- [ ] **面板动画时长**：`panelAnimationDurationMs` 滑块。
- [ ] **环境标识模式**：`environmentIdentificationMode` 与 Dev/Nightly 侧边栏 artwork。
- [ ] **滑块控件**：上游 Contrast / Glass / panelAnimationDuration 使用带进度填充的
      range slider；当前为 `number_stepper`。
- [x] **各行 `SettingResetButton`**：`resetAction` 与默认值复位（通用机制见 [reset-button.md](../reset-button.md)）；已接入 Interface 5 行与 Typography 字体行。
