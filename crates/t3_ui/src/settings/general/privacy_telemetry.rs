//! Settings → General → Privacy & telemetry（预留）。
//!
//! 对应上游 [SettingsPanels.tsx:1338](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:1338)
//! 的 `Privacy & telemetry` 段与 `TelemetrySettings`
//! （受 `managedPolicy` 约束的遥测开关）。
//!
//! 本客户端 `AppState` 尚未接入遥测与 managed policy，
//! 因此暂无可渲染/可持久化的设置项；接线时把对应段移入本模块并在 `mod.rs::view` 装配。
