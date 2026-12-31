//! Settings → General → Confirmations（预留）。
//!
//! 对应上游 [SettingsPanels.tsx:1072](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:1072)
//! 的 `Confirmations` 段：`confirmThreadUnpin`、`confirmThreadArchive`、
//! `confirmThreadDelete` 等二次确认开关。
//!
//! 本客户端 `AppState` 尚未接入这些字段，且线程操作尚未实现对应确认流程，
//! 因此暂无可渲染/可持久化的设置项；接线时把对应段移入本模块并在 `mod.rs::view` 装配。
