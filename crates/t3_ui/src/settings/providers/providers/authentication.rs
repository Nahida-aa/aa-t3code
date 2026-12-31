//! t3code `ProviderAuthenticationSection` / 账号 row：
//! 读取 `provider.auth.subscribe` 实时状态与 server snapshot 的 `auth`，
//! 提供 Sign in / Cancel / Sign out 操作（`provider.auth.start|cancel|logout`）。

use rune::{El, Tx, col, row, text};
use t3_contracts::provider::ServerProvider;
use t3_contracts::provider_setup::ProviderAuthState;

use crate::app::AppState;
use crate::settings::primitives::{
    ROW_DESC, ROW_TITLE, action_button, selection_color, settings_group,
};
use crate::settings::providers::ProviderRow;
use crate::theme::{self, Palette};

fn is_signed_in(provider: &ServerProvider, auth: Option<&ProviderAuthState>) -> bool {
    provider.auth.status == "authenticated"
        || (provider.auth.status == "unknown"
            && auth.is_some_and(|state| state.phase == "succeeded"))
}

fn program_label(driver: &str) -> &'static str {
    match driver {
        "claudeAgent" => "Claude Code",
        "codex" => "Codex",
        "cursor" => "Grok Build",
        "opencode" => "OpenCode",
        "githubCopilot" => "GitHub Copilot",
        _ => "the provider",
    }
}

fn provider_display_name(provider: &ServerProvider) -> String {
    provider
        .display_name
        .clone()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| program_label(&provider.driver).to_owned())
}

/// 对齐 `providerAccountStatus` 的主要分支。
pub(super) fn account_status_description(
    provider: &ServerProvider,
    auth: Option<&ProviderAuthState>,
) -> String {
    if let Some(auth) = auth
        && auth.is_active()
    {
        if let Some(message) = auth.message.as_deref().filter(|m| !m.trim().is_empty()) {
            return message.to_owned();
        }
        return match auth.phase.as_str() {
            "starting" => "Starting sign-in…".into(),
            "waiting" => "Waiting for you to finish in your browser…".into(),
            "verifying" => "Checking your account…".into(),
            _ => "Signing in…".into(),
        };
    }
    if auth.is_some_and(|state| state.phase == "failed") {
        if let Some(message) = auth
            .and_then(|state| state.message.as_deref())
            .filter(|message| !message.trim().is_empty())
        {
            return message.to_owned();
        }
        return "Provider sign-in failed. Try again.".into();
    }
    if is_signed_in(provider, auth) {
        let mut text = "Signed in.".to_owned();
        if let Some(email) = provider
            .auth
            .email
            .as_deref()
            .filter(|email| !email.is_empty())
        {
            text.push_str(&format!(" {email}"));
        } else if let Some(label) = provider
            .auth
            .label
            .as_deref()
            .filter(|label| !label.is_empty())
        {
            text.push_str(&format!(" {label}"));
        }
        return text;
    }
    if !provider.enabled {
        return format!("Turn on {} to sign in.", provider_display_name(provider));
    }
    if provider
        .setup
        .as_ref()
        .is_some_and(|setup| !setup.can_authenticate)
    {
        return format!(
            "Sign in to {} outside T3 Code.",
            provider_display_name(provider)
        );
    }
    if !provider.installed {
        return format!("Install {} to sign in.", program_label(&provider.driver));
    }
    if provider.auth.status == "unknown" {
        return "T3 Code can't tell whether you're signed in.".into();
    }
    "Sign in to use it here.".into()
}

fn sign_out_blocked(provider: &ServerProvider) -> bool {
    provider.driver == "githubCopilot"
        && provider.auth.status == "authenticated"
        && provider.auth.can_logout == Some(false)
        && provider
            .setup
            .as_ref()
            .is_none_or(|setup| setup.can_authenticate)
}

fn request_provider_auth(
    s: &mut AppState,
    tag: &'static str,
    payload: serde_json::Value,
    status: &str,
) {
    let Some(handle) = &s.handle else {
        s.status = "未连接 server，无法操作 provider 账号".into();
        return;
    };
    handle.request_unary(tag, payload);
    s.status = status.to_owned();
}

pub(crate) fn view(
    s: &AppState,
    item: &ProviderRow,
    provider: Option<&ServerProvider>,
    p: Palette,
) -> El {
    let auth = s.provider_auth_states.get(&item.instance_id);
    let signed_in = provider.is_some_and(|provider| is_signed_in(provider, auth));
    let active = auth.is_some_and(ProviderAuthState::is_active);
    let description = provider
        .map(|provider| account_status_description(provider, auth))
        .unwrap_or_else(|| item.headline.clone());

    let mut controls = row().gap(8.0).items_center();
    let instance_id = item.instance_id.clone();
    if active {
        if let Some(flow_id) = auth.and_then(|state| state.flow_id.clone()) {
            let cancel_section = item.instance_id.clone();
            controls = controls.child(action_button(
                "provider-account-cancel",
                "Cancel",
                p,
                move |s: &mut AppState, _: &mut Tx| {
                    request_provider_auth(
                        s,
                        t3_client::commands::CANCEL_PROVIDER_AUTH,
                        serde_json::json!({
                            "instanceId": cancel_section,
                            "flowId": flow_id,
                        }),
                        "正在取消登录…",
                    );
                },
            ));
        }
    } else if signed_in {
        if !provider.is_some_and(sign_out_blocked) {
            controls = controls.child(action_button(
                "provider-account-sign-out",
                "Sign out",
                p,
                move |s: &mut AppState, _: &mut Tx| {
                    request_provider_auth(
                        s,
                        t3_client::commands::LOGOUT_PROVIDER_AUTH,
                        serde_json::json!({ "instanceId": instance_id }),
                        "正在退出登录…",
                    );
                },
            ));
        }
    } else if let Some(provider) = provider
        && provider.enabled
        && provider.installed
        && provider
            .setup
            .as_ref()
            .is_none_or(|setup| setup.can_authenticate)
    {
        controls = controls.child(action_button(
            "provider-account-sign-in",
            "Sign in",
            p,
            move |s: &mut AppState, _: &mut Tx| {
                request_provider_auth(
                    s,
                    t3_client::commands::START_PROVIDER_AUTH,
                    serde_json::json!({ "instanceId": instance_id }),
                    "正在启动登录…",
                );
            },
        ));
    }

    let row_el = row()
        .key("provider-account-row")
        .w_full()
        .px(16.0)
        .py(9.0)
        .gap(16.0)
        .items_center()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text("Account")
                        .font(theme::ui_font(ROW_TITLE, false))
                        .color(p.fg)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                )
                .child(
                    text(description)
                        .key("provider-account-description")
                        .font(theme::ui_font(ROW_DESC, false))
                        .color(p.muted)
                        .wrap()
                        .selectable(true)
                        .selection_color(selection_color(p)),
                ),
        )
        .child(controls);
    col()
        .key("provider-account-section")
        .w_full()
        .gap(10.0)
        .child(settings_group(
            "provider-account-group",
            vec![row_el],
            &crate::theme::kit(&p),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use t3_contracts::provider::ServerProviderAuth;
    use t3_contracts::provider_setup::ServerProviderSetup;

    fn provider(driver: &str) -> ServerProvider {
        ServerProvider {
            instance_id: driver.into(),
            driver: driver.into(),
            display_name: Some("Codex".into()),
            enabled: true,
            installed: true,
            auth: ServerProviderAuth {
                status: "unauthenticated".into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn signed_in_account_shows_status_email_or_label() {
        let mut p = provider("codex");
        p.auth.status = "authenticated".into();
        p.auth.email = Some("dev@example.test".into());
        assert_eq!(
            account_status_description(&p, None),
            "Signed in. dev@example.test"
        );
        p.auth.email = None;
        p.auth.label = Some("ChatGPT Pro".into());
        assert_eq!(
            account_status_description(&p, None),
            "Signed in. ChatGPT Pro"
        );

        let mut unknown = provider("opencode");
        unknown.auth.status = "unknown".into();
        let auth = ProviderAuthState {
            phase: "succeeded".into(),
            ..Default::default()
        };
        assert!(is_signed_in(&unknown, Some(&auth)));
    }

    #[test]
    fn active_and_failed_auth_states_drive_description() {
        let p = provider("codex");
        let waiting = ProviderAuthState {
            phase: "waiting".into(),
            ..Default::default()
        };
        assert_eq!(
            account_status_description(&p, Some(&waiting)),
            "Waiting for you to finish in your browser…"
        );
        let failed = ProviderAuthState {
            phase: "failed".into(),
            message: Some("sign in failed".into()),
            ..Default::default()
        };
        assert_eq!(
            account_status_description(&p, Some(&failed)),
            "sign in failed"
        );
    }

    #[test]
    fn unavailable_states_explain_next_step() {
        let mut disabled = provider("codex");
        disabled.enabled = false;
        assert_eq!(
            account_status_description(&disabled, None),
            "Turn on Codex to sign in."
        );
        let mut uninstalled = provider("claudeAgent");
        uninstalled.installed = false;
        assert_eq!(
            account_status_description(&uninstalled, None),
            "Install Claude Code to sign in."
        );
        let mut external = provider("opencode");
        external.setup = Some(ServerProviderSetup {
            can_authenticate: false,
            ..Default::default()
        });
        assert_eq!(
            account_status_description(&external, None),
            "Sign in to Codex outside T3 Code."
        );
        let unknown = {
            let mut p = provider("codex");
            p.auth.status = "unknown".into();
            p
        };
        assert_eq!(
            account_status_description(&unknown, None),
            "T3 Code can't tell whether you're signed in."
        );
        assert_eq!(
            account_status_description(&provider("codex"), None),
            "Sign in to use it here."
        );
    }

    #[test]
    fn copilot_inherited_login_cannot_sign_out_here() {
        let mut copilot = provider("githubCopilot");
        copilot.auth.status = "authenticated".into();
        copilot.auth.can_logout = Some(false);
        assert!(sign_out_blocked(&copilot));
        copilot.auth.can_logout = Some(true);
        assert!(!sign_out_blocked(&copilot));
    }
}
