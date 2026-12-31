//! 环境连接呈现与文案，对应 t3code
//! `packages/client-runtime/src/connection/presentation.ts`。

use super::catalog::{ConnectionCatalogEntry, ConnectionProfile};
use super::model::{
    ConnectionAttemptError, ConnectionFailureCause, ConnectionTarget, SupervisorConnectionPhase,
    SupervisorConnectionState,
};
use super::routes::{connection_route_id, connection_routes, route_http_base_url};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvironmentConnectionPhase {
    Available,
    Offline,
    Connecting,
    Reconnecting,
    Connected,
    Error,
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvironmentConnectionPresentation {
    pub phase: EnvironmentConnectionPhase,
    pub error: Option<String>,
    pub trace_id: Option<String>,
    pub awaiting_approval: bool,
    pub sign_in_missing: bool,
}

impl EnvironmentConnectionPresentation {
    pub fn available() -> Self {
        Self {
            phase: EnvironmentConnectionPhase::Available,
            error: None,
            trace_id: None,
            awaiting_approval: false,
            sign_in_missing: false,
        }
    }
}

fn failure_fields(
    failure: Option<&ConnectionAttemptError>,
) -> (Option<String>, Option<String>, bool) {
    let Some(failure) = failure else {
        return (None, None, false);
    };
    let sign_in_missing = failure.failure_cause() == Some(ConnectionFailureCause::SignInMissing);
    (
        Some(failure.message().to_owned()),
        failure.trace_id().map(str::to_owned),
        sign_in_missing,
    )
}

/// `presentConnectionState(state)`。
pub fn present_connection_state(
    state: &SupervisorConnectionState,
) -> EnvironmentConnectionPresentation {
    if matches!(
        state.phase,
        SupervisorConnectionPhase::Connecting | SupervisorConnectionPhase::Backoff
    ) && state
        .last_failure
        .as_ref()
        .is_some_and(ConnectionAttemptError::reason_is_approval_pending)
    {
        let (error, trace_id, sign_in_missing) = failure_fields(state.last_failure.as_ref());
        return EnvironmentConnectionPresentation {
            phase: EnvironmentConnectionPhase::Reconnecting,
            error,
            trace_id,
            awaiting_approval: true,
            sign_in_missing,
        };
    }
    match state.phase {
        SupervisorConnectionPhase::Available => EnvironmentConnectionPresentation {
            phase: EnvironmentConnectionPhase::Available,
            error: None,
            trace_id: None,
            awaiting_approval: false,
            sign_in_missing: false,
        },
        SupervisorConnectionPhase::Offline => EnvironmentConnectionPresentation {
            phase: EnvironmentConnectionPhase::Offline,
            error: None,
            trace_id: None,
            awaiting_approval: false,
            sign_in_missing: false,
        },
        SupervisorConnectionPhase::Connecting => {
            let (error, trace_id, sign_in_missing) = failure_fields(state.last_failure.as_ref());
            EnvironmentConnectionPresentation {
                phase: if state.attempt <= 1 && state.last_failure.is_none() {
                    EnvironmentConnectionPhase::Connecting
                } else {
                    EnvironmentConnectionPhase::Reconnecting
                },
                error,
                trace_id,
                awaiting_approval: false,
                sign_in_missing,
            }
        }
        SupervisorConnectionPhase::Connected => EnvironmentConnectionPresentation {
            phase: EnvironmentConnectionPhase::Connected,
            error: None,
            trace_id: None,
            awaiting_approval: false,
            sign_in_missing: false,
        },
        SupervisorConnectionPhase::Backoff => {
            let (error, trace_id, sign_in_missing) = failure_fields(state.last_failure.as_ref());
            EnvironmentConnectionPresentation {
                phase: EnvironmentConnectionPhase::Reconnecting,
                error,
                trace_id,
                awaiting_approval: false,
                sign_in_missing,
            }
        }
        SupervisorConnectionPhase::Blocked => {
            let (error, trace_id, sign_in_missing) = failure_fields(state.last_failure.as_ref());
            EnvironmentConnectionPresentation {
                phase: if state
                    .last_failure
                    .as_ref()
                    .is_some_and(ConnectionAttemptError::reason_is_unsupported)
                {
                    EnvironmentConnectionPhase::Unsupported
                } else {
                    EnvironmentConnectionPhase::Error
                },
                error,
                trace_id,
                awaiting_approval: false,
                sign_in_missing,
            }
        }
    }
}

pub fn connection_status_text(connection: &EnvironmentConnectionPresentation) -> String {
    match connection.phase {
        EnvironmentConnectionPhase::Available => "Available".to_owned(),
        EnvironmentConnectionPhase::Offline => "Offline".to_owned(),
        EnvironmentConnectionPhase::Connecting => "Connecting...".to_owned(),
        EnvironmentConnectionPhase::Reconnecting => {
            if connection.awaiting_approval {
                connection
                    .error
                    .clone()
                    .unwrap_or_else(|| "Waiting for approval on the host".to_owned())
            } else if let Some(error) = &connection.error {
                format!("Failed to connect. Reconnecting... Reason: {error}")
            } else {
                "Reconnecting...".to_owned()
            }
        }
        EnvironmentConnectionPhase::Connected => "Connected".to_owned(),
        EnvironmentConnectionPhase::Unsupported => "Client not supported".to_owned(),
        EnvironmentConnectionPhase::Error => match &connection.error {
            Some(error) => format!("Connection failed. Reason: {error}"),
            None => "Connection failed".to_owned(),
        },
    }
}

pub fn connection_status_title(connection: &EnvironmentConnectionPresentation) -> String {
    if connection.awaiting_approval {
        return "Waiting for approval".to_owned();
    }
    if connection.phase == EnvironmentConnectionPhase::Reconnecting && connection.error.is_some() {
        return "Failed to connect. Reconnecting...".to_owned();
    }
    let mut without_error = connection.clone();
    without_error.error = None;
    connection_status_text(&without_error)
}

/// 列表里的一行状态（`connectionListStatus`）。
pub fn connection_list_status(
    connection: &EnvironmentConnectionPresentation,
    enabled: bool,
) -> String {
    if !enabled && connection.phase != EnvironmentConnectionPhase::Unsupported {
        return "Off".to_owned();
    }
    if connection.error.is_some() && !connection.awaiting_approval {
        if matches!(
            connection.phase,
            EnvironmentConnectionPhase::Connecting | EnvironmentConnectionPhase::Reconnecting
        ) {
            return "Can't connect · trying again".to_owned();
        }
        if connection.phase == EnvironmentConnectionPhase::Error {
            return "Can't connect".to_owned();
        }
    }
    connection_status_title(&EnvironmentConnectionPresentation {
        phase: connection.phase,
        error: None,
        trace_id: None,
        awaiting_approval: connection.awaiting_approval,
        sign_in_missing: false,
    })
}

/// `environmentMcpUrl({ entry, relayHttpBaseUrl, connectedTarget })`。
pub fn environment_mcp_url(
    entry: &ConnectionCatalogEntry,
    relay_http_base_url: Option<&str>,
    connected_target: Option<&ConnectionTarget>,
) -> Option<String> {
    if let Some(relay) = relay_http_base_url
        && let Some(url) = mcp_url_from_base(relay)
    {
        return Some(url);
    }
    let routes = connection_routes(entry);
    let connected_id = connected_target.map(connection_route_id);
    let connected = connected_id.as_deref().and_then(|id| {
        routes
            .iter()
            .find(|route| connection_route_id(&route.target) == id)
    });
    let ordered: Vec<_> = match connected {
        Some(route) => std::iter::once(route)
            .chain(routes.iter().filter(|candidate| *candidate != route))
            .collect(),
        None => routes.iter().collect(),
    };
    for route in ordered {
        if let Some(base) = route_http_base_url(route)
            && let Some(url) = mcp_url_from_base(base)
        {
            return Some(url);
        }
    }
    None
}

/// `localEnvironmentMcpUrl`：agents 只经 https 或 loopback 登录。
pub fn local_environment_mcp_url(entry: &ConnectionCatalogEntry) -> Option<String> {
    let url = environment_mcp_url(entry, None, None)?;
    let parsed = url::Url::parse(&url).ok()?;
    let host = parsed.host_str().unwrap_or_default();
    if parsed.scheme() == "https" || super::routes::is_local_loopback_host(host) {
        Some(url)
    } else {
        None
    }
}

fn mcp_url_from_base(http_base_url: &str) -> Option<String> {
    let mut url = url::Url::parse(http_base_url).ok()?;
    url.set_path("/mcp");
    url.set_query(None);
    url.set_fragment(None);
    Some(url.to_string())
}

/// `connectionCatalogDisplayUrl(entry)`。
pub fn connection_catalog_display_url(entry: &ConnectionCatalogEntry) -> Option<String> {
    match &entry.target {
        ConnectionTarget::PrimaryConnectionTarget { http_base_url, .. } => {
            Some(http_base_url.clone())
        }
        ConnectionTarget::RelayConnectionTarget { .. } => None,
        ConnectionTarget::BearerConnectionTarget { .. } => match &entry.profile {
            Some(ConnectionProfile::BearerConnectionProfile { http_base_url, .. }) => {
                Some(http_base_url.clone())
            }
            _ => None,
        },
        ConnectionTarget::SshConnectionTarget { .. } => match &entry.profile {
            Some(ConnectionProfile::SshConnectionProfile { target, .. }) => Some(format!(
                "{}@{}",
                target.username.clone().unwrap_or_default(),
                target.hostname
            )),
            _ => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::model::{
        ConnectionAttemptError, ConnectionBlockedError, ConnectionBlockedReason,
        ConnectionTransientError, ConnectionTransientReason,
    };

    fn state(phase: SupervisorConnectionPhase) -> SupervisorConnectionState {
        SupervisorConnectionState {
            phase,
            ..SupervisorConnectionState::available()
        }
    }

    #[test]
    fn presentation_maps_phases_and_approval_pending() {
        assert_eq!(
            present_connection_state(&state(SupervisorConnectionPhase::Available)).phase,
            EnvironmentConnectionPhase::Available
        );
        assert_eq!(
            present_connection_state(&state(SupervisorConnectionPhase::Offline)).phase,
            EnvironmentConnectionPhase::Offline
        );
        assert_eq!(
            present_connection_state(&state(SupervisorConnectionPhase::Connected)).phase,
            EnvironmentConnectionPhase::Connected
        );

        let mut connecting = state(SupervisorConnectionPhase::Connecting);
        connecting.attempt = 1;
        assert_eq!(
            present_connection_state(&connecting).phase,
            EnvironmentConnectionPhase::Connecting
        );
        connecting.attempt = 2;
        assert_eq!(
            present_connection_state(&connecting).phase,
            EnvironmentConnectionPhase::Reconnecting
        );

        let mut approval = state(SupervisorConnectionPhase::Backoff);
        approval.last_failure = Some(ConnectionAttemptError::Transient(
            ConnectionTransientError {
                reason: ConnectionTransientReason::ApprovalPending,
                detail: "Approve code ABCD".into(),
                trace_id: Some("trace-1".into()),
                verification_code: None,
                hop: None,
                via: None,
                failure_cause: None,
                http_status: None,
            },
        ));
        let presentation = present_connection_state(&approval);
        assert_eq!(presentation.phase, EnvironmentConnectionPhase::Reconnecting);
        assert!(presentation.awaiting_approval);
        assert_eq!(presentation.trace_id.as_deref(), Some("trace-1"));
        assert_eq!(connection_status_text(&presentation), "Approve code ABCD");
        assert_eq!(
            connection_status_title(&presentation),
            "Waiting for approval"
        );
        assert_eq!(
            connection_list_status(&presentation, true),
            "Waiting for approval"
        );

        let mut blocked = state(SupervisorConnectionPhase::Blocked);
        blocked.last_failure = Some(ConnectionAttemptError::Blocked(ConnectionBlockedError {
            reason: ConnectionBlockedReason::Unsupported,
            detail: "Client not supported".into(),
            trace_id: None,
            hop: None,
            via: None,
            failure_cause: None,
            http_status: None,
            server_update_required: None,
        }));
        assert_eq!(
            present_connection_state(&blocked).phase,
            EnvironmentConnectionPhase::Unsupported
        );

        let mut sign_in = state(SupervisorConnectionPhase::Blocked);
        sign_in.last_failure = Some(ConnectionAttemptError::Blocked(ConnectionBlockedError {
            reason: ConnectionBlockedReason::Authentication,
            detail: "Sign in again".into(),
            trace_id: None,
            hop: None,
            via: None,
            failure_cause: Some(ConnectionFailureCause::SignInMissing),
            http_status: None,
            server_update_required: None,
        }));
        let presentation = present_connection_state(&sign_in);
        assert_eq!(presentation.phase, EnvironmentConnectionPhase::Error);
        assert!(presentation.sign_in_missing);
        assert_eq!(
            connection_status_text(&presentation),
            "Connection failed. Reason: Sign in again"
        );
        assert_eq!(connection_list_status(&presentation, true), "Can't connect");
        assert_eq!(connection_list_status(&presentation, false), "Off");
    }

    #[test]
    fn mcp_url_prefers_relay_then_connected_route_and_requires_safe_local_host() {
        let entry = ConnectionCatalogEntry::new(
            ConnectionTarget::primary(
                "env-1",
                "Local",
                "http://127.0.0.1:13773",
                "ws://127.0.0.1:13773",
            ),
            None,
            true,
        );
        assert_eq!(
            environment_mcp_url(&entry, Some("https://relay.example"), None).as_deref(),
            Some("https://relay.example/mcp")
        );
        assert_eq!(
            local_environment_mcp_url(&entry).as_deref(),
            Some("http://127.0.0.1:13773/mcp")
        );
        let lan = ConnectionCatalogEntry::new(
            ConnectionTarget::primary(
                "env-1",
                "Local",
                "http://192.168.1.4:13773",
                "ws://192.168.1.4:13773",
            ),
            None,
            true,
        );
        assert_eq!(local_environment_mcp_url(&lan), None);
    }

    #[test]
    fn display_url_matches_target_kind() {
        let relay =
            ConnectionCatalogEntry::new(ConnectionTarget::relay("env-1", "Cloud"), None, true);
        assert_eq!(connection_catalog_display_url(&relay), None);
        let bearer = ConnectionCatalogEntry::new(
            ConnectionTarget::bearer("env-1", "Remote", "conn-1"),
            Some(ConnectionProfile::bearer(
                "conn-1",
                "env-1",
                "Remote",
                "https://remote.example",
                "wss://remote.example",
            )),
            true,
        );
        assert_eq!(
            connection_catalog_display_url(&bearer).as_deref(),
            Some("https://remote.example")
        );
    }
}
