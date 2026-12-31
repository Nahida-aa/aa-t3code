//! 连接目标、失败原因与 supervisor 状态模型，对应 t3code
//! `packages/client-runtime/src/connection/model.ts`。

use serde::{Deserialize, Serialize};

/// 连接目标（`ConnectionTarget`）：Primary / Bearer / Relay / Ssh。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum ConnectionTarget {
    PrimaryConnectionTarget {
        environment_id: String,
        label: String,
        http_base_url: String,
        ws_base_url: String,
    },
    BearerConnectionTarget {
        environment_id: String,
        label: String,
        connection_id: String,
    },
    RelayConnectionTarget {
        environment_id: String,
        label: String,
    },
    SshConnectionTarget {
        environment_id: String,
        label: String,
        connection_id: String,
    },
}

impl ConnectionTarget {
    pub fn primary(
        environment_id: impl Into<String>,
        label: impl Into<String>,
        http_base_url: impl Into<String>,
        ws_base_url: impl Into<String>,
    ) -> Self {
        Self::PrimaryConnectionTarget {
            environment_id: environment_id.into(),
            label: label.into(),
            http_base_url: http_base_url.into(),
            ws_base_url: ws_base_url.into(),
        }
    }

    pub fn bearer(
        environment_id: impl Into<String>,
        label: impl Into<String>,
        connection_id: impl Into<String>,
    ) -> Self {
        Self::BearerConnectionTarget {
            environment_id: environment_id.into(),
            label: label.into(),
            connection_id: connection_id.into(),
        }
    }

    pub fn relay(environment_id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::RelayConnectionTarget {
            environment_id: environment_id.into(),
            label: label.into(),
        }
    }

    pub fn ssh(
        environment_id: impl Into<String>,
        label: impl Into<String>,
        connection_id: impl Into<String>,
    ) -> Self {
        Self::SshConnectionTarget {
            environment_id: environment_id.into(),
            label: label.into(),
            connection_id: connection_id.into(),
        }
    }

    pub fn environment_id(&self) -> &str {
        match self {
            Self::PrimaryConnectionTarget { environment_id, .. }
            | Self::BearerConnectionTarget { environment_id, .. }
            | Self::RelayConnectionTarget { environment_id, .. }
            | Self::SshConnectionTarget { environment_id, .. } => environment_id,
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Self::PrimaryConnectionTarget { label, .. }
            | Self::BearerConnectionTarget { label, .. }
            | Self::RelayConnectionTarget { label, .. }
            | Self::SshConnectionTarget { label, .. } => label,
        }
    }

    pub fn set_label(&mut self, next: impl Into<String>) {
        let next = next.into();
        match self {
            Self::PrimaryConnectionTarget { label, .. }
            | Self::BearerConnectionTarget { label, .. }
            | Self::RelayConnectionTarget { label, .. }
            | Self::SshConnectionTarget { label, .. } => *label = next,
        }
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.set_label(label);
        self
    }

    /// Bearer / Ssh 的 `connectionId`；Primary / Relay 为 `None`。
    pub fn connection_id(&self) -> Option<&str> {
        match self {
            Self::BearerConnectionTarget { connection_id, .. }
            | Self::SshConnectionTarget { connection_id, .. } => Some(connection_id),
            Self::PrimaryConnectionTarget { .. } | Self::RelayConnectionTarget { .. } => None,
        }
    }

    pub fn is_primary(&self) -> bool {
        matches!(self, Self::PrimaryConnectionTarget { .. })
    }

    pub fn is_relay(&self) -> bool {
        matches!(self, Self::RelayConnectionTarget { .. })
    }

    pub fn is_bearer(&self) -> bool {
        matches!(self, Self::BearerConnectionTarget { .. })
    }

    pub fn is_ssh(&self) -> bool {
        matches!(self, Self::SshConnectionTarget { .. })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NetworkStatus {
    #[default]
    Unknown,
    Offline,
    Online,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConnectionTransientReason {
    Network,
    Timeout,
    Transport,
    EndpointUnavailable,
    RelayUnavailable,
    RemoteUnavailable,
    SessionPending,
    ApprovalPending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectionBlockedReason {
    Authentication,
    Configuration,
    Permission,
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectionHop {
    Device,
    Relay,
    Tunnel,
    Server,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectionFailureVia {
    Relay,
    Direct,
}

/// 失败原因（`ConnectionFailureCause`）：relay 端点失败 + 客户端可命名的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionFailureCause {
    #[serde(rename = "clock_skew")]
    ClockSkew,
    #[serde(rename = "session_expired")]
    SessionExpired,
    #[serde(rename = "session_revoked")]
    SessionRevoked,
    #[serde(rename = "missing_credential")]
    MissingCredential,
    #[serde(rename = "dpop_proof_rejected")]
    DpopProofRejected,
    #[serde(rename = "not_linked")]
    NotLinked,
    #[serde(rename = "relay_error")]
    RelayError,
    #[serde(rename = "server_error")]
    ServerError,
    #[serde(rename = "tunnel_pending")]
    TunnelPending,
    #[serde(rename = "tunnel_not_enabled")]
    TunnelNotEnabled,
    #[serde(rename = "approval_pending")]
    ApprovalPending,
    #[serde(rename = "sign_in_missing")]
    SignInMissing,
    #[serde(rename = "endpoint_unavailable")]
    EndpointUnavailable,
    #[serde(rename = "relay_unavailable")]
    RelayUnavailable,
    #[serde(rename = "remote_unavailable")]
    RemoteUnavailable,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionTransientError {
    pub reason: ConnectionTransientReason,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hop: Option<ConnectionHop>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<ConnectionFailureVia>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_cause: Option<ConnectionFailureCause>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
}

impl ConnectionTransientError {
    pub fn message(&self) -> &str {
        &self.detail
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionBlockedError {
    pub reason: ConnectionBlockedReason,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hop: Option<ConnectionHop>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<ConnectionFailureVia>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_cause: Option<ConnectionFailureCause>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_update_required: Option<bool>,
}

impl ConnectionBlockedError {
    pub fn message(&self) -> &str {
        &self.detail
    }

    pub fn is_unsupported(&self) -> bool {
        self.reason == ConnectionBlockedReason::Unsupported
    }
}

pub const DPOP_ACCESS_TOKEN_REFRESH_SKEW_MS: i64 = 60_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnectionAttemptError {
    Transient(ConnectionTransientError),
    Blocked(ConnectionBlockedError),
}

impl ConnectionAttemptError {
    pub fn message(&self) -> &str {
        match self {
            Self::Transient(error) => error.message(),
            Self::Blocked(error) => error.message(),
        }
    }

    pub fn trace_id(&self) -> Option<&str> {
        match self {
            Self::Transient(error) => error.trace_id.as_deref(),
            Self::Blocked(error) => error.trace_id.as_deref(),
        }
    }

    pub fn failure_cause(&self) -> Option<ConnectionFailureCause> {
        match self {
            Self::Transient(error) => error.failure_cause,
            Self::Blocked(error) => error.failure_cause,
        }
    }

    pub fn reason_is_approval_pending(&self) -> bool {
        matches!(
            self,
            Self::Transient(ConnectionTransientError {
                reason: ConnectionTransientReason::ApprovalPending,
                ..
            })
        )
    }

    pub fn reason_is_unsupported(&self) -> bool {
        matches!(
            self,
            Self::Blocked(ConnectionBlockedError {
                reason: ConnectionBlockedReason::Unsupported,
                ..
            })
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupervisorConnectionPhase {
    Available,
    Offline,
    Connecting,
    Backoff,
    Connected,
    Blocked,
}

/// `ConnectionProjectionPhase`：supervisor 状态到投影订阅状态的粗粒度映射。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionProjectionPhase {
    Disconnected,
    Synchronizing,
    Ready,
}

/// `connectionProjectionPhase(state)`。
pub const fn connection_projection_phase(
    state: &SupervisorConnectionState,
) -> ConnectionProjectionPhase {
    match state.phase {
        SupervisorConnectionPhase::Connecting => ConnectionProjectionPhase::Synchronizing,
        SupervisorConnectionPhase::Connected => ConnectionProjectionPhase::Ready,
        SupervisorConnectionPhase::Available
        | SupervisorConnectionPhase::Offline
        | SupervisorConnectionPhase::Backoff
        | SupervisorConnectionPhase::Blocked => ConnectionProjectionPhase::Disconnected,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionAttemptStage {
    Preparing,
    Opening,
    Synchronizing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupervisorConnectionState {
    pub desired: bool,
    pub network: NetworkStatus,
    pub phase: SupervisorConnectionPhase,
    pub stage: Option<ConnectionAttemptStage>,
    pub attempt: u32,
    pub generation: u64,
    pub last_failure: Option<ConnectionAttemptError>,
    pub retry_at: Option<i64>,
    /// 已连接时：host 在途中拒绝本设备凭据的已保存 route id。
    pub refused_route_ids: Vec<String>,
    pub confirmed_resumes: Option<u32>,
}

impl Default for SupervisorConnectionState {
    fn default() -> Self {
        Self {
            desired: false,
            network: NetworkStatus::Unknown,
            phase: SupervisorConnectionPhase::Available,
            stage: None,
            attempt: 0,
            generation: 0,
            last_failure: None,
            retry_at: None,
            refused_route_ids: Vec::new(),
            confirmed_resumes: None,
        }
    }
}

impl SupervisorConnectionState {
    pub fn available() -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_phase_matches_upstream_supervisor_mapping() {
        for phase in [
            SupervisorConnectionPhase::Available,
            SupervisorConnectionPhase::Offline,
            SupervisorConnectionPhase::Backoff,
            SupervisorConnectionPhase::Blocked,
        ] {
            assert_eq!(
                connection_projection_phase(&SupervisorConnectionState {
                    phase,
                    ..SupervisorConnectionState::available()
                }),
                ConnectionProjectionPhase::Disconnected
            );
        }
        assert_eq!(
            connection_projection_phase(&SupervisorConnectionState {
                phase: SupervisorConnectionPhase::Connecting,
                ..SupervisorConnectionState::available()
            }),
            ConnectionProjectionPhase::Synchronizing
        );
        assert_eq!(
            connection_projection_phase(&SupervisorConnectionState {
                phase: SupervisorConnectionPhase::Connected,
                ..SupervisorConnectionState::available()
            }),
            ConnectionProjectionPhase::Ready
        );
    }

    #[test]
    fn target_serde_matches_upstream_tagged_wire_shape() {
        let target = ConnectionTarget::bearer("env-1", "Remote", "bearer-1");
        let value = serde_json::to_value(&target).unwrap();
        assert_eq!(value["_tag"], "BearerConnectionTarget");
        assert_eq!(value["environmentId"], "env-1");
        assert_eq!(value["connectionId"], "bearer-1");
        let parsed: ConnectionTarget = serde_json::from_value(value).unwrap();
        assert_eq!(parsed, target);

        let relay: ConnectionTarget = serde_json::from_value(serde_json::json!({
            "_tag": "RelayConnectionTarget",
            "environmentId": "env-2",
            "label": "Cloud"
        }))
        .unwrap();
        assert_eq!(relay.environment_id(), "env-2");
        assert_eq!(relay.label(), "Cloud");
        assert_eq!(relay.connection_id(), None);
        assert!(relay.is_relay());
    }

    #[test]
    fn failure_serde_uses_upstream_reason_strings() {
        let blocked: ConnectionBlockedError = serde_json::from_value(serde_json::json!({
            "reason": "unsupported",
            "detail": "Client not supported"
        }))
        .unwrap();
        assert!(blocked.is_unsupported());
        let transient: ConnectionTransientError = serde_json::from_value(serde_json::json!({
            "reason": "approval-pending",
            "detail": "Waiting for approval",
            "traceId": "trace-1",
            "failureCause": "sign_in_missing"
        }))
        .unwrap();
        assert_eq!(transient.trace_id.as_deref(), Some("trace-1"));
        assert_eq!(
            transient.failure_cause,
            Some(ConnectionFailureCause::SignInMissing)
        );
        let error = ConnectionAttemptError::Transient(transient);
        assert!(error.reason_is_approval_pending());
        assert_eq!(error.message(), "Waiting for approval");
    }
}
