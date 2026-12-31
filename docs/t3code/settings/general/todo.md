# Settings → General 对齐清单

对照基准：[components.md](components.md) 与上游
[SettingsPanels.tsx:887](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:887)。
当前实现：`crates/t3_ui/src/settings/general/`。

## 已完成

- [x] 模块拆分：`sidebar` / `display` / `notifications` / `confirmations` / `privacy_telemetry` + `mod.rs` 装配。
- [x] Sidebar 宽度、布局快捷按钮、折叠状态。
- [x] Display 用量条方向、Language、Time format（`rune_kit::Select` + 根 layer overlay）。

## 待对齐

- [ ] **Notifications 段**：上游 `NotificationSettings` + `notificationsOnlyWhenNeeded` /
      `inAppNotificationsEnabled` / `hostRequestNotificationsEnabled`（Electron）；需先接入
      `ClientSettings` 通知字段与通知行为。
- [ ] **Confirmations 段**：`confirmThreadUnpin` / `confirmThreadArchive` /
      `confirmThreadDelete`；需先实现线程 unpin/archive/delete 与二次确认流程。
- [ ] **Privacy & telemetry 段**：`TelemetrySettings` + `managedPolicy`；本客户端无遥测与策略系统。
- [ ] **Sidebar 高级项**：`SidebarNavigationSettings`、项目分组/排序、Working section、`BoringSidebarRow`。
- [x] **Display 各行 `SettingResetButton`**：`resetAction` 与默认值复位（通用机制见 [reset-button.md](../reset-button.md)）。
