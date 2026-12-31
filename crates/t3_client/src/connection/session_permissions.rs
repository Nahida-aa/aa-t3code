//! 会话权限选项与判定，对齐 t3code
//! `packages/shared/src/authScopeOptions.ts`、`packages/contracts/src/auth.ts`
//! 与 `packages/client-runtime/src/pullRequestRoutingOptions.ts` 的纯逻辑。

use serde::Deserialize;

use super::catalog::ConnectionCatalogEntry;
use super::presentation::connection_catalog_display_url;

/// `AUTH_SCOPE_OPTIONS`：与上游完全一致的 17 个 scope 顺序与文案。
pub const AUTH_SCOPE_OPTIONS: &[(&str, &str, &str)] = &[
    (
        "orchestration:read",
        "View environment",
        "Read threads, status, checkpoints, and configuration.",
    ),
    (
        "orchestration:operate",
        "Operate tasks",
        "Start, update, and stop tasks.",
    ),
    (
        "settings:write",
        "Change environment settings",
        "Edit environment preferences and keybindings.",
    ),
    (
        "providers:manage",
        "Manage providers",
        "Configure, install, sign in to, and update providers and usage sources.",
    ),
    (
        "environment:maintain",
        "Maintain environment",
        "Update the server and control environment processes.",
    ),
    (
        "preview:operate",
        "Control previews",
        "Open browser previews and host browser automation.",
    ),
    (
        "diagnostics:read",
        "View diagnostics and usage",
        "Read process diagnostics, resource history, and usage totals.",
    ),
    (
        "terminal:read",
        "View terminals",
        "Read existing terminal output and status.",
    ),
    (
        "terminal:operate",
        "Use terminals",
        "Create terminals and send input to running shells.",
    ),
    (
        "source-control:write",
        "Change source control",
        "Commit, push, manage branches and repositories, and change pull requests.",
    ),
    (
        "filesystem:read",
        "Read files",
        "Browse host files, search workspaces, and inspect local changes.",
    ),
    (
        "filesystem:write",
        "Write files",
        "Edit workspace files and save plans to disk.",
    ),
    (
        "access:read",
        "View access",
        "Inspect pairing links and authorized clients.",
    ),
    (
        "access:write",
        "Manage access",
        "Issue and revoke credentials for other clients.",
    ),
    (
        "relay:read",
        "View relay",
        "Inspect managed relay connectivity.",
    ),
    (
        "relay:write",
        "Manage relay",
        "Update relay preferences or unlink T3 Connect.",
    ),
    (
        "relay:configure",
        "Configure relay (admin)",
        "Set up or replace T3 Connect, including its trusted pairing credential issuer.",
    ),
];

/// `legacyParents`（`contracts/auth.ts:103`）：旧 server 的粗粒度 scope 回退表。
const LEGACY_PARENTS: &[(&str, &str)] = &[
    ("filesystem:read", "orchestration:read"),
    ("diagnostics:read", "orchestration:read"),
    ("settings:write", "orchestration:operate"),
    ("providers:manage", "orchestration:operate"),
    ("environment:maintain", "orchestration:operate"),
    ("preview:operate", "orchestration:operate"),
    ("source-control:write", "orchestration:operate"),
    ("filesystem:write", "orchestration:operate"),
    ("terminal:read", "terminal:operate"),
];

/// `SessionGrantInput`（`contracts/auth.ts:126`）：从 `ServerConfig.auth` 解析。
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionGrantInput {
    #[serde(default)]
    pub authenticated: bool,
    #[serde(default)]
    pub scopes: Option<Vec<String>>,
    #[serde(default)]
    pub permissions: Option<Vec<String>>,
    #[serde(default)]
    pub auth: Option<SessionGrantServerUpdateScope>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionGrantServerUpdateScope {
    #[serde(default)]
    pub server_update_scope: Option<String>,
}

/// `sessionGrantsScope`（`contracts/auth.ts:133`）。
pub fn session_grants_scope(session: &SessionGrantInput, scope: &str) -> bool {
    if !session.authenticated {
        return false;
    }
    if let Some(permissions) = &session.permissions {
        return permissions.iter().any(|item| item == scope);
    }
    if session
        .scopes
        .as_ref()
        .is_some_and(|s| s.iter().any(|item| item == scope))
    {
        return true;
    }
    if session
        .auth
        .as_ref()
        .is_some_and(|auth| auth.server_update_scope.is_some())
    {
        return false;
    }
    let parent = LEGACY_PARENTS
        .iter()
        .find(|(child, _)| *child == scope)
        .map(|(_, parent)| *parent);
    parent.is_some_and(|parent| {
        session
            .scopes
            .as_ref()
            .is_some_and(|s| s.iter().any(|item| item == parent))
    })
}

/// `sessionPermissionsUnavailableMessage`（`authScopeOptions.ts:107`）。
pub fn session_permissions_unavailable_message(
    connected: bool,
    failed: bool,
    rejected: bool,
) -> &'static str {
    if !connected {
        "Connect to this environment to view this session’s permissions."
    } else if rejected {
        "This environment did not accept your session. Reconnect to try again."
    } else if failed {
        "Could not verify your permissions. Retrying automatically."
    } else {
        "Checking permissions…"
    }
}

/// `SessionPermissions` 的展示状态：单个环境的一行权限，或一条不可用说明。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionPermissionsView {
    Unavailable(String),
    Granted {
        route_context: bool,
        rows: Vec<(&'static str, bool)>,
    },
}

impl SessionPermissionsView {
    pub fn from_session(
        session: Option<&SessionGrantInput>,
        connected: bool,
        failed: bool,
        route_context: bool,
    ) -> Self {
        let Some(session) = session else {
            return Self::Unavailable(
                session_permissions_unavailable_message(connected, failed, false).to_owned(),
            );
        };
        if !connected || failed {
            return Self::Unavailable(
                session_permissions_unavailable_message(connected, failed, false).to_owned(),
            );
        }
        if !session.authenticated {
            return Self::Unavailable(
                session_permissions_unavailable_message(true, false, true).to_owned(),
            );
        }
        Self::Granted {
            route_context,
            rows: AUTH_SCOPE_OPTIONS
                .iter()
                .map(|(scope, title, _)| (*title, session_grants_scope(session, scope)))
                .collect(),
        }
    }
}

/// `routingEnvironmentLabel`（`pullRequestRoutingOptions.ts:36`）：重名时附加地址或 T3 Connect 尾号。
pub fn routing_environment_label(
    entry: &ConnectionCatalogEntry,
    entries: &[ConnectionCatalogEntry],
) -> String {
    let environment_id = entry.target.environment_id();
    let label = entry.target.label();
    let shared = entries.iter().any(|other| {
        other.target.label() == label && other.target.environment_id() != environment_id
    });
    if !shared {
        return label.to_owned();
    }
    let suffix = connection_catalog_display_url(entry).unwrap_or_else(|| {
        let tail = environment_id.len().saturating_sub(4);
        format!("T3 Connect {}", &environment_id[tail..])
    });
    format!("{label} · {suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::catalog::ConnectionCatalogEntry;
    use crate::connection::model::ConnectionTarget;

    #[test]
    fn scope_options_match_upstream_order_and_count() {
        assert_eq!(AUTH_SCOPE_OPTIONS.len(), 17);
        assert_eq!(AUTH_SCOPE_OPTIONS[0].0, "orchestration:read");
        assert_eq!(AUTH_SCOPE_OPTIONS[16].0, "relay:configure");
        assert_eq!(AUTH_SCOPE_OPTIONS[9].1, "Change source control");
    }

    #[test]
    fn session_grants_scope_prefers_permissions_then_legacy_parents() {
        let session: SessionGrantInput = serde_json::from_value(serde_json::json!({
            "authenticated": true,
            "scopes": ["orchestration:operate"]
        }))
        .unwrap();
        assert!(session_grants_scope(&session, "orchestration:operate"));
        assert!(session_grants_scope(&session, "source-control:write"));
        assert!(!session_grants_scope(&session, "relay:write"));

        let explicit: SessionGrantInput = serde_json::from_value(serde_json::json!({
            "authenticated": true,
            "scopes": ["orchestration:operate"],
            "permissions": ["orchestration:read"]
        }))
        .unwrap();
        assert!(!session_grants_scope(&explicit, "source-control:write"));
        assert!(session_grants_scope(&explicit, "orchestration:read"));

        let with_server_update: SessionGrantInput = serde_json::from_value(serde_json::json!({
            "authenticated": true,
            "scopes": ["orchestration:operate"],
            "auth": {"serverUpdateScope": "environment:maintain"}
        }))
        .unwrap();
        assert!(!session_grants_scope(
            &with_server_update,
            "source-control:write"
        ));

        let unauthenticated = SessionGrantInput::default();
        assert!(!session_grants_scope(
            &unauthenticated,
            "orchestration:read"
        ));
    }

    #[test]
    fn unavailable_messages_follow_upstream_precedence() {
        assert_eq!(
            session_permissions_unavailable_message(false, true, true),
            "Connect to this environment to view this session’s permissions."
        );
        assert_eq!(
            session_permissions_unavailable_message(true, false, true),
            "This environment did not accept your session. Reconnect to try again."
        );
        assert_eq!(
            session_permissions_unavailable_message(true, true, false),
            "Could not verify your permissions. Retrying automatically."
        );
        assert_eq!(
            session_permissions_unavailable_message(true, false, false),
            "Checking permissions…"
        );

        let session: SessionGrantInput = serde_json::from_value(serde_json::json!({
            "authenticated": false
        }))
        .unwrap();
        assert_eq!(
            SessionPermissionsView::from_session(Some(&session), true, false, true),
            SessionPermissionsView::Unavailable(
                "This environment did not accept your session. Reconnect to try again.".into()
            )
        );
    }

    #[test]
    fn routing_label_disambiguates_duplicate_names() {
        let a = ConnectionCatalogEntry::new(
            ConnectionTarget::bearer("env-aaaa", "Box", "conn-a"),
            Some(crate::connection::catalog::ConnectionProfile::bearer(
                "conn-a",
                "env-aaaa",
                "Box",
                "https://a.example",
                "wss://a.example",
            )),
            true,
        );
        let b = ConnectionCatalogEntry::new(ConnectionTarget::relay("env-bbbb", "Box"), None, true);
        let entries = vec![a.clone(), b.clone()];
        assert_eq!(
            routing_environment_label(&a, &entries),
            "Box · https://a.example"
        );
        assert_eq!(
            routing_environment_label(&b, &entries),
            "Box · T3 Connect bbbb"
        );
        assert_eq!(
            routing_environment_label(&a, std::slice::from_ref(&a)),
            "Box"
        );
    }
}
