//! 多环境连接呈现与摘要投影，对齐 t3code
//! `packages/client-runtime/src/state/presentation.ts` 的
//! `createEnvironmentPresentationAtoms` / `createEnvironmentSummaryAtoms` 纯逻辑。
//!
//! 与上游一样，每个环境拥有独立的 `SupervisorConnectionState` 与 `serverConfig`，
//! 由目录条目派生 `EnvironmentPresentation`；`useEnvironments()` 读取按 pinned 优先
//! 排序的全部呈现，List 行与 Map 节点共用同一份状态来源。

use std::collections::HashMap;

use t3_contracts::ServerConfig;

use super::catalog::ConnectionCatalogEntry;
use super::model::ConnectionTarget;
use super::model::{SupervisorConnectionPhase, SupervisorConnectionState};
use super::presentation::{
    EnvironmentConnectionPhase, EnvironmentConnectionPresentation, connection_list_status,
    connection_status_title, present_connection_state,
};
use super::routes::{
    T3_CONNECT_NAME, connection_route_id, connection_route_label_text, connection_routes,
    has_relay_route,
};

/// 上游 `AVAILABLE_CONNECTION_STATE`：supervisor 尚未发布占位状态，enabled 环境显示为 connecting。
pub fn available_connection_state() -> SupervisorConnectionState {
    SupervisorConnectionState::available()
}

/// `EnvironmentPresentation`：一个目录条目的连接呈现、serverConfig 与拒绝路线。
#[derive(Clone, Debug, PartialEq)]
pub struct EnvironmentPresentation {
    pub entry: ConnectionCatalogEntry,
    pub connection: EnvironmentConnectionPresentation,
    pub server_config: Option<ServerConfig>,
    pub refused_route_ids: Vec<String>,
}

/// `createEnvironmentPresentationAtoms` 中 `presentationAtom` 的核心投影。
///
/// 上游：`unsupportedReason` 优先；其次是 `state === AVAILABLE_CONNECTION_STATE && entry.enabled`
/// 的 `connecting` 占位；否则 `presentConnectionState(state)`。
pub fn present_environment(
    entry: ConnectionCatalogEntry,
    state: &SupervisorConnectionState,
    server_config: Option<ServerConfig>,
) -> EnvironmentPresentation {
    let connection = if let Some(reason) = &entry.unsupported_reason {
        EnvironmentConnectionPresentation {
            phase: EnvironmentConnectionPhase::Unsupported,
            error: Some(reason.clone()),
            trace_id: None,
            awaiting_approval: false,
            sign_in_missing: false,
        }
    } else if *state == available_connection_state() && entry.enabled {
        EnvironmentConnectionPresentation::available()
            .with_phase(EnvironmentConnectionPhase::Connecting)
    } else {
        present_connection_state(state)
    };
    EnvironmentPresentation {
        entry,
        connection,
        server_config,
        refused_route_ids: state.refused_route_ids.clone(),
    }
}

impl EnvironmentConnectionPresentation {
    fn with_phase(mut self, phase: EnvironmentConnectionPhase) -> Self {
        self.phase = phase;
        self
    }
}

/// `orderPinnedEnvironmentsFirst`：pinned 在前，其余保持目录相对顺序（稳定排序）。
pub fn ordered_environment_ids(
    ids: &[String],
    entries: &HashMap<String, ConnectionCatalogEntry>,
) -> Vec<String> {
    let mut ordered = ids.to_vec();
    ordered.sort_by_key(|id| std::cmp::Reverse(entries.get(id).is_some_and(|entry| entry.pinned)));
    ordered
}

/// `projectEnvironmentPresentation`：web 层附加的 `displayUrl` / `relayManaged` / `pinned`。
#[derive(Clone, Debug, PartialEq)]
pub struct EnvironmentPresentationView {
    pub environment_id: String,
    pub label: String,
    pub display_url: Option<String>,
    pub relay_managed: bool,
    pub pinned: bool,
    pub presentation: EnvironmentPresentation,
}

pub fn project_environment_presentation(
    environment_id: String,
    presentation: EnvironmentPresentation,
) -> EnvironmentPresentationView {
    EnvironmentPresentationView {
        label: presentation.entry.target.label().to_owned(),
        display_url: super::presentation::connection_catalog_display_url(&presentation.entry),
        relay_managed: has_relay_route(&presentation.entry),
        pinned: presentation.entry.pinned,
        environment_id,
        presentation,
    }
}

/// `EnvironmentConnectionSummary`（`createEnvironmentSummaryAtoms` 的输出）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvironmentConnectionSummary {
    pub environment_id: String,
    pub environment_label: String,
    pub display_url: String,
    pub is_relay_managed: bool,
    pub is_enabled: bool,
    pub is_pinned: bool,
    pub connection_state: EnvironmentConnectionPhase,
    pub connection_error: Option<String>,
    pub connection_error_trace_id: Option<String>,
    pub is_expected_offline: bool,
    pub awaiting_approval: bool,
}

/// `isExpectedOffline`：常不在场的机器在 connecting / 非审批 reconnecting 时属正常离线。
pub fn is_expected_offline(presentation: &EnvironmentPresentation) -> bool {
    presentation
        .server_config
        .as_ref()
        .and_then(|config| config.environment.always_on)
        == Some(false)
        && (presentation.connection.phase == EnvironmentConnectionPhase::Connecting
            || (presentation.connection.phase == EnvironmentConnectionPhase::Reconnecting
                && !presentation.connection.awaiting_approval))
}

pub fn project_environment_connection_summary(
    environment_id: String,
    presentation: &EnvironmentPresentation,
) -> EnvironmentConnectionSummary {
    EnvironmentConnectionSummary {
        environment_label: presentation.entry.target.label().to_owned(),
        display_url: super::presentation::connection_catalog_display_url(&presentation.entry)
            .unwrap_or_default(),
        is_relay_managed: has_relay_route(&presentation.entry),
        is_enabled: presentation.entry.enabled,
        is_pinned: presentation.entry.pinned,
        connection_state: presentation.connection.phase,
        connection_error: presentation.connection.error.clone(),
        connection_error_trace_id: presentation.connection.trace_id.clone(),
        is_expected_offline: is_expected_offline(presentation),
        awaiting_approval: presentation.connection.awaiting_approval,
        environment_id,
    }
}

/// `useEnvironments()` 的等价投影：按 pinned 优先顺序返回全部目录环境的呈现。
pub fn environment_presentations(
    ordered_ids: &[String],
    entries: &HashMap<String, ConnectionCatalogEntry>,
    states: &HashMap<String, SupervisorConnectionState>,
    configs: &HashMap<String, ServerConfig>,
) -> Vec<EnvironmentPresentationView> {
    ordered_environment_ids(ordered_ids, entries)
        .into_iter()
        .filter_map(|id| {
            let entry = entries.get(&id)?.clone();
            let state = states
                .get(&id)
                .cloned()
                .unwrap_or_else(available_connection_state);
            let presentation = present_environment(entry, &state, configs.get(&id).cloned());
            Some(project_environment_presentation(id, presentation))
        })
        .collect()
}

/// `environmentSummaries.environmentsAtom` 与 `connectedEnvironmentIdsAtom` 的等价投影。
pub fn environment_connection_summaries(
    presentations: &[EnvironmentPresentationView],
) -> (Vec<EnvironmentConnectionSummary>, Vec<String>) {
    let summaries: Vec<_> = presentations
        .iter()
        .map(|view| {
            project_environment_connection_summary(view.environment_id.clone(), &view.presentation)
        })
        .collect();
    let connected = summaries
        .iter()
        .filter(|summary| summary.connection_state == EnvironmentConnectionPhase::Connected)
        .map(|summary| summary.environment_id.clone())
        .collect();
    (summaries, connected)
}

/// 列表行状态文案的唯一入口：优先使用上游 `connectionListStatus`，disabled 时保持 `Off`。
pub fn list_status_text(presentation: &EnvironmentPresentation, enabled: bool) -> String {
    connection_list_status(&presentation.connection, enabled)
}

/// 详情/诊断的标题文案，对齐上游 `connectionStatusTitle`。
pub fn status_title_text(presentation: &EnvironmentPresentation) -> String {
    connection_status_title(&presentation.connection)
}

/// 方便从 `SupervisorConnectionState` 判断是否已连接。
pub fn is_connected(state: &SupervisorConnectionState) -> bool {
    state.phase == SupervisorConnectionPhase::Connected
}

/// `savedBackendStatus` 的语气（对齐上游 `tone: "muted" | "error"`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavedBackendStatusTone {
    Muted,
    Error,
}

/// `SavedEnvironmentRows.tsx:100` 的 `savedBackendStatus`：List 行状态文案与错误语气。
pub fn saved_backend_status(
    presentation: &EnvironmentPresentation,
) -> (String, SavedBackendStatusTone) {
    use SavedBackendStatusTone::{Error, Muted};

    if !presentation.entry.enabled
        && presentation.connection.phase != EnvironmentConnectionPhase::Unsupported
    {
        return ("Off".to_owned(), Muted);
    }
    let connection = &presentation.connection;
    let error = connection.error.as_deref();
    match connection.phase {
        EnvironmentConnectionPhase::Connected => ("Connected".to_owned(), Muted),
        EnvironmentConnectionPhase::Connecting => ("Connecting".to_owned(), Muted),
        EnvironmentConnectionPhase::Reconnecting => {
            if connection.awaiting_approval {
                (error.unwrap_or("Waiting for approval").to_owned(), Muted)
            } else {
                (
                    match error {
                        Some(error) => format!("Reconnecting: {error}"),
                        None => "Reconnecting".to_owned(),
                    },
                    Error,
                )
            }
        }
        EnvironmentConnectionPhase::Unsupported => ("Client not supported".to_owned(), Muted),
        EnvironmentConnectionPhase::Error => (
            match error {
                Some(error) => format!("Connection failed: {error}"),
                None => "Connection failed".to_owned(),
            },
            Error,
        ),
        EnvironmentConnectionPhase::Offline => ("Offline".to_owned(), Muted),
        EnvironmentConnectionPhase::Available => ("Not connected".to_owned(), Muted),
    }
}

/// `EnvironmentRow.tsx:30` 的 `environmentTransportLabel`：List 行副标题的 transport 段。
pub fn environment_transport_label(
    presentation: &EnvironmentPresentation,
    active_target: Option<&ConnectionTarget>,
) -> String {
    let entry = &presentation.entry;
    if entry.target.is_primary() {
        return "This machine".to_owned();
    }
    let routes = connection_routes(entry);
    if routes.len() > 1 {
        let active = active_target.and_then(|target| {
            let id = connection_route_id(target);
            routes
                .iter()
                .find(|route| connection_route_id(&route.target) == id)
        });
        return match active {
            Some(route) => format!("via {}", connection_route_label_text(route)),
            None => connection_route_label_text(&routes[0]),
        };
    }
    if has_relay_route(entry) {
        return T3_CONNECT_NAME.to_owned();
    }
    super::presentation::connection_catalog_display_url(entry)
        .unwrap_or_else(|| "Remote link".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    use crate::connection::model::{ConnectionAttemptError, ConnectionTarget};
    use crate::platform::storage_document::ConnectionCatalogDocument;

    #[test]
    fn enabled_entry_without_supervisor_state_starts_connecting() {
        let mut doc = ConnectionCatalogDocument::default();
        doc.register_connection(
            &crate::onboarding::PairingResult {
                environment_id: "env-1".into(),
                label: "Remote".into(),
                http_base_url: "https://remote.example".into(),
                ws_base_url: "wss://remote.example/".into(),
                token: "tok".into(),
            }
            .registration(),
        );
        let entry = doc.entry_for("env-1").unwrap();
        let presentation = present_environment(entry, &available_connection_state(), None);
        assert_eq!(
            presentation.connection.phase,
            EnvironmentConnectionPhase::Connecting
        );
        assert_eq!(list_status_text(&presentation, true), "Connecting...");
    }

    #[test]
    fn unsupported_reason_wins_over_supervisor_state() {
        let mut entry = ConnectionCatalogEntry::new(
            ConnectionTarget::bearer("env-1", "Remote", "conn-1"),
            None,
            true,
        );
        entry.unsupported_reason = Some("Client not supported".into());
        let state = SupervisorConnectionState {
            phase: SupervisorConnectionPhase::Connected,
            ..SupervisorConnectionState::available()
        };
        let presentation = present_environment(entry, &state, None);
        assert_eq!(
            presentation.connection.phase,
            EnvironmentConnectionPhase::Unsupported
        );
        assert_eq!(
            presentation.connection.error.as_deref(),
            Some("Client not supported")
        );
        assert_eq!(
            list_status_text(&presentation, false),
            "Client not supported"
        );
    }

    #[test]
    fn presentations_and_summaries_follow_pinned_order_and_connected_filter() {
        let mut doc = ConnectionCatalogDocument::default();
        for (id, label) in [("env-a", "A"), ("env-b", "B"), ("env-c", "C")] {
            doc.register_connection(
                &crate::onboarding::PairingResult {
                    environment_id: id.into(),
                    label: label.into(),
                    http_base_url: format!("https://{label}.example"),
                    ws_base_url: format!("wss://{label}.example/"),
                    token: "tok".into(),
                }
                .registration(),
            );
        }
        doc.set_pinned("env-c", true);
        let entries: HashMap<String, ConnectionCatalogEntry> = doc
            .entries()
            .into_iter()
            .map(|entry| (entry.target.environment_id().to_owned(), entry))
            .collect();
        let mut states = HashMap::new();
        states.insert(
            "env-c".into(),
            SupervisorConnectionState {
                phase: SupervisorConnectionPhase::Connected,
                ..SupervisorConnectionState::available()
            },
        );
        states.insert(
            "env-b".into(),
            SupervisorConnectionState {
                phase: SupervisorConnectionPhase::Blocked,
                ..SupervisorConnectionState::available()
            },
        );
        let ordered_ids = vec!["env-a".into(), "env-b".into(), "env-c".into()];
        let presentations =
            environment_presentations(&ordered_ids, &entries, &states, &HashMap::new());
        assert_eq!(
            presentations
                .iter()
                .map(|p| p.environment_id.as_str())
                .collect::<Vec<_>>(),
            vec!["env-c", "env-a", "env-b"]
        );
        let (summaries, connected) = environment_connection_summaries(&presentations);
        assert_eq!(summaries.len(), 3);
        assert_eq!(connected, vec!["env-c"]);
        assert_eq!(
            summaries[0].connection_state,
            EnvironmentConnectionPhase::Connected
        );
        assert!(summaries[0].is_pinned);
        assert_eq!(
            summaries[1].connection_state,
            EnvironmentConnectionPhase::Connecting
        );
        assert!(!summaries[1].is_expected_offline);
    }

    #[test]
    fn expected_offline_suppresses_connecting_only_when_always_on_false() {
        let entry = ConnectionCatalogEntry::new(
            ConnectionTarget::bearer("env-1", "Remote", "conn-1"),
            None,
            true,
        );
        let presentation = present_environment(entry, &available_connection_state(), None);
        assert!(!is_expected_offline(&presentation));
        let config: ServerConfig = serde_json::from_value(serde_json::json!({
            "environment": {
                "environmentId": "env-1",
                "label": "Remote",
                "serverVersion": "1",
                "platform": {"machine": "server"},
                "alwaysOn": false
            },
            "cwd": "/"
        }))
        .unwrap();
        let presentation = present_environment(
            ConnectionCatalogEntry::new(
                ConnectionTarget::bearer("env-1", "Remote", "conn-1"),
                None,
                true,
            ),
            &available_connection_state(),
            Some(config),
        );
        assert!(is_expected_offline(&presentation));
        assert_eq!(status_title_text(&presentation), "Connecting...");
    }

    #[test]
    fn saved_backend_status_and_transport_label_match_upstream() {
        let entry = ConnectionCatalogEntry::new(
            ConnectionTarget::bearer("env-1", "Remote", "conn-1"),
            Some(crate::connection::catalog::ConnectionProfile::bearer(
                "conn-1",
                "env-1",
                "Remote",
                "https://remote.example",
                "wss://remote.example",
            )),
            true,
        );
        let presentation = present_environment(entry.clone(), &available_connection_state(), None);
        assert_eq!(
            saved_backend_status(&presentation),
            ("Connecting".to_owned(), SavedBackendStatusTone::Muted)
        );
        assert_eq!(
            environment_transport_label(&presentation, None),
            "https://remote.example"
        );

        let mut off = entry.clone();
        off.enabled = false;
        let presentation = present_environment(off, &available_connection_state(), None);
        assert_eq!(
            saved_backend_status(&presentation),
            ("Off".to_owned(), SavedBackendStatusTone::Muted)
        );

        let state = SupervisorConnectionState {
            phase: SupervisorConnectionPhase::Blocked,
            last_failure: Some(ConnectionAttemptError::Blocked(
                crate::connection::model::ConnectionBlockedError {
                    reason: crate::connection::model::ConnectionBlockedReason::Authentication,
                    detail: "sign in again".into(),
                    trace_id: None,
                    hop: None,
                    via: None,
                    failure_cause: None,
                    http_status: None,
                    server_update_required: None,
                },
            )),
            ..SupervisorConnectionState::available()
        };
        let presentation = present_environment(entry.clone(), &state, None);
        assert_eq!(
            saved_backend_status(&presentation),
            (
                "Connection failed: sign in again".to_owned(),
                SavedBackendStatusTone::Error
            )
        );

        // 多 route 时以连接中的 route 显示 `via <label>`；primary 恒为 `This machine`。
        let mut multi = entry.clone();
        multi
            .alternate_routes
            .push(crate::connection::catalog::ConnectionRoute::new(
                ConnectionTarget::relay("env-1", "Remote"),
                None,
            ));
        let presentation = present_environment(multi, &available_connection_state(), None);
        assert_eq!(
            environment_transport_label(&presentation, None),
            "remote.example"
        );
        assert_eq!(
            environment_transport_label(
                &presentation,
                Some(&ConnectionTarget::relay("env-1", "Remote"))
            ),
            "via T3 Connect"
        );
        let primary = present_environment(
            ConnectionCatalogEntry::new(
                ConnectionTarget::primary(
                    "env-1",
                    "Local",
                    "http://127.0.0.1:13773",
                    "ws://127.0.0.1:13773",
                ),
                None,
                true,
            ),
            &available_connection_state(),
            None,
        );
        assert_eq!(environment_transport_label(&primary, None), "This machine");
    }
}
