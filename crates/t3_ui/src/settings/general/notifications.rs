//! Settings → General → Notifications（预留）。
//!
//! 对应上游 [SettingsPanels.tsx:903](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:903)
//! 的 `Notifications` 段：`NotificationSettings`、
//! `notificationsOnlyWhenNeeded`、`inAppNotificationsEnabled`、
//! `hostRequestNotificationsEnabled`（Electron）。
//!
//! 本客户端 `AppState` 尚未接入 `ClientSettings` 的通知字段，
//! 因此暂无可渲染/可持久化的设置项；接线时把对应段移入本模块并在 `mod.rs::view` 装配。
