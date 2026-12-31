//! 远程环境配对（onboarding），对应 t3code
//! `packages/client-runtime/src/connection/onboarding.ts` 的
//! `preparePairingRegistration` / `bootstrapRemoteBearerSession`。
//!
//! 当前实现 host + pairing code 的 bearer 配对：
//! `GET /.well-known/t3/environment` 取 descriptor，再 `POST /oauth/token`
//! 用 `environment-bootstrap` grant 兑换 access token。纯客户端逻辑，不依赖 Rune。

const DESCRIPTOR_PATH: &str = "/.well-known/t3/environment";
const TOKEN_PATH: &str = "/oauth/token";
const CLIENT_LABEL: &str = "aa-t3code";

/// 配对结果：descriptor 与 bearer token，对齐 `preparePairingRegistration`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairingResult {
    pub environment_id: String,
    pub label: String,
    pub http_base_url: String,
    pub ws_base_url: String,
    pub token: String,
}

/// `deriveWsBaseUrl`：http→ws、https→wss，保留 origin 与根路径。
pub fn derive_ws_base_url(http_base_url: &str) -> String {
    match url::Url::parse(http_base_url) {
        Ok(mut url) => {
            let scheme = if url.scheme() == "https" { "wss" } else { "ws" };
            if url.set_scheme(scheme).is_ok() {
                url.set_path("/");
                url.set_query(None);
                url.set_fragment(None);
            }
            url.to_string()
        }
        Err(_) => http_base_url.to_owned(),
    }
}

/// 上游 `bearerConnectionId(environmentId, httpBaseUrl)`：`bearer:{env}:{origin}`。
pub fn remote_bearer_connection_id(environment_id: &str, http_base_url: &str) -> String {
    let origin = url::Url::parse(http_base_url)
        .ok()
        .map(|url| url.origin().ascii_serialization())
        .unwrap_or_else(|| http_base_url.trim_end_matches('/').to_owned());
    format!("bearer:{environment_id}:{origin}")
}

impl PairingResult {
    /// 对齐 `preparePairingRegistration` 的 `BearerConnectionRegistration`
    /// （当前仅 bearer token 兑换路径）。
    pub fn registration(&self) -> crate::connection::catalog::ConnectionRegistration {
        use crate::connection::catalog::{
            ConnectionCredential, ConnectionProfile, ConnectionRegistration,
        };
        use crate::connection::model::ConnectionTarget;
        let connection_id = remote_bearer_connection_id(&self.environment_id, &self.http_base_url);
        ConnectionRegistration::BearerConnectionRegistration {
            target: ConnectionTarget::bearer(
                self.environment_id.clone(),
                self.label.clone(),
                connection_id.clone(),
            ),
            profile: ConnectionProfile::bearer(
                connection_id,
                self.environment_id.clone(),
                self.label.clone(),
                self.http_base_url.clone(),
                self.ws_base_url.clone(),
            ),
            credential: ConnectionCredential::bearer(self.token.clone()),
        }
    }
}

/// host 支持完整 URL 或裸主机名（默认 `https://`），统一去掉尾部 `/`。
fn normalize_base_url(host: &str) -> Result<String, String> {
    let host = host.trim();
    if host.is_empty() {
        return Err("Host and pairing code are required.".to_owned());
    }
    let base = if host.starts_with("http://") || host.starts_with("https://") {
        host.trim_end_matches('/').to_owned()
    } else {
        format!("https://{}", host.trim_end_matches('/'))
    };
    Ok(base)
}

fn descriptor_url(base: &str) -> String {
    format!("{base}{DESCRIPTOR_PATH}")
}

fn token_url(base: &str) -> String {
    format!("{base}{TOKEN_PATH}")
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn percent_decode_form(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            b'%' if index + 2 < bytes.len() => {
                if let (Some(high), Some(low)) =
                    (hex_value(bytes[index + 1]), hex_value(bytes[index + 2]))
                {
                    out.push(high * 16 + low);
                    index += 3;
                } else {
                    out.push(bytes[index]);
                    index += 1;
                }
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query_pairs(input: &str) -> Vec<(String, String)> {
    input
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((key, value)) => (percent_decode_form(key), percent_decode_form(value)),
            None => (percent_decode_form(pair), String::new()),
        })
        .collect()
}

fn query_param<'a>(pairs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.trim())
        .filter(|value| !value.is_empty())
}

fn has_uri_scheme(input: &str) -> bool {
    let Some((scheme, _)) = input.split_once("://") else {
        return false;
    };
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphabetic()
        && chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'))
}

/// URL origin：去掉 userinfo、路径、query/hash，主机小写并省略默认端口。
fn normalized_origin(scheme: &str, authority: &str) -> String {
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let (host, port) = if let Some(rest) = host_port.strip_prefix('[') {
        match rest.split_once(']') {
            Some((host, tail)) => (
                format!("[{host}]"),
                tail.strip_prefix(':').map(str::to_owned),
            ),
            None => (host_port.to_owned(), None),
        }
    } else {
        match host_port.rsplit_once(':') {
            Some((host, port)) if port.chars().all(|ch| ch.is_ascii_digit()) => {
                (host.to_owned(), Some(port.to_owned()))
            }
            _ => (host_port.to_owned(), None),
        }
    };
    let scheme = scheme.to_ascii_lowercase();
    let host = host.to_ascii_lowercase();
    let port = port.filter(|port| {
        !port.is_empty()
            && !((scheme == "http" && port == "80") || (scheme == "https" && port == "443"))
    });
    match port {
        Some(port) => format!("{scheme}://{host}:{port}"),
        None => format!("{scheme}://{host}"),
    }
}

/// `ConnectionsSettings.logic.ts:parsePairingUrlFields`：从完整配对 URL（query 或 hash 的
/// `token`，或 hosted 配对链接的 `host` + `token`）解析 host 与 pairing code。
/// 返回 `None` 表示输入不是带 token 的配对 URL。
pub fn parse_pairing_url_fields(input: &str) -> Option<(String, String)> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let normalized = if trimmed.starts_with("//") {
        format!("https:{trimmed}")
    } else if has_uri_scheme(trimmed) {
        trimmed.to_owned()
    } else {
        format!("https://{trimmed}")
    };
    let (scheme, after_scheme) = normalized.split_once("://")?;
    let authority_end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..authority_end];
    if authority.is_empty() {
        return None;
    }
    let rest = &after_scheme[authority_end..];
    let (without_hash, hash) = match rest.split_once('#') {
        Some((before, hash)) => (before, Some(hash)),
        None => (rest, None),
    };
    let search = without_hash.split_once('?').map_or("", |(_, query)| query);
    let search_pairs = query_pairs(search);
    let hash_pairs = hash.map(query_pairs).unwrap_or_default();
    let token =
        query_param(&hash_pairs, "token").or_else(|| query_param(&search_pairs, "token"))?;
    if let Some(host) = query_param(&search_pairs, "host") {
        return Some((host.to_owned(), token.to_owned()));
    }
    Some((normalized_origin(scheme, authority), token.to_owned()))
}

/// `ConnectionsSettings.logic.ts:parseRemotePairingFields`：host 里粘贴完整配对 URL 时
/// 直接采用 URL 解析出的 host 与 token；否则校验必填并返回裁剪后的字段。
pub fn parse_remote_pairing_fields(
    host: &str,
    pairing_code: &str,
) -> Result<(String, String), String> {
    if let Some(parsed) = parse_pairing_url_fields(host) {
        return Ok(parsed);
    }
    let host = host.trim();
    let pairing_code = pairing_code.trim();
    if host.is_empty() {
        return Err("Enter a backend host.".to_owned());
    }
    if pairing_code.is_empty() {
        return Err("Enter a pairing code.".to_owned());
    }
    Ok((host.to_owned(), pairing_code.to_owned()))
}

fn token_exchange_body(pairing_code: &str) -> String {
    [
        (
            "grant_type",
            "urn:ietf:params:oauth:grant-type:token-exchange",
        ),
        ("subject_token", pairing_code),
        (
            "subject_token_type",
            "urn:t3:params:oauth:token-type:environment-bootstrap",
        ),
        (
            "requested_token_type",
            "urn:ietf:params:oauth:token-type:access_token",
        ),
        ("client_label", CLIENT_LABEL),
    ]
    .iter()
    .map(|(key, value)| format!("{key}={}", percent_encode(value)))
    .collect::<Vec<_>>()
    .join("&")
}

fn parse_environment_descriptor(
    raw: &str,
    fallback_label: &str,
) -> Result<(String, String), String> {
    let json: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("Invalid environment descriptor: {e}"))?;
    let environment_id = json
        .get("environmentId")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "Environment descriptor missing environmentId.".to_owned())?
        .to_owned();
    let label = json
        .get("label")
        .and_then(serde_json::Value::as_str)
        .unwrap_or(fallback_label)
        .to_owned();
    Ok((environment_id, label))
}

fn parse_access_token(raw: &str) -> Result<String, String> {
    let json: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("Invalid token response: {e}"))?;
    json.get("access_token")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "Token response missing access_token.".to_owned())
}

/// 对齐 `resolveRemotePairingTarget` + `fetchRemoteEnvironmentDescriptor` +
/// `bootstrapRemoteBearerSession`：host 可以是 URL 或裸主机名（默认 https）。
pub fn pair_remote_host(host: &str, pairing_code: &str) -> Result<PairingResult, String> {
    let code = pairing_code.trim();
    if code.is_empty() {
        return Err("Host and pairing code are required.".to_owned());
    }
    let http_base_url = normalize_base_url(host)?;
    let descriptor_raw = ureq::get(&descriptor_url(&http_base_url))
        .call()
        .map_err(|e| format!("Could not reach {}: {e}", host.trim()))?
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Invalid environment descriptor: {e}"))?;
    let (environment_id, label) = parse_environment_descriptor(&descriptor_raw, host.trim())?;

    let token_raw = ureq::post(&token_url(&http_base_url))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(token_exchange_body(code))
        .map_err(|e| format!("Pairing code rejected: {e}"))?
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Invalid token response: {e}"))?;
    let token = parse_access_token(&token_raw)?;
    let ws_base_url = derive_ws_base_url(&http_base_url);
    Ok(PairingResult {
        environment_id,
        label,
        http_base_url,
        ws_base_url,
        token,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_code_is_percent_encoded() {
        assert_eq!(percent_encode("A B+C&d"), "A%20B%2BC%26d");
    }

    #[test]
    fn base_url_normalizes_url_and_bare_host() {
        assert_eq!(
            normalize_base_url("https://host.example/").unwrap(),
            "https://host.example"
        );
        assert_eq!(
            normalize_base_url("http://127.0.0.1:13773").unwrap(),
            "http://127.0.0.1:13773"
        );
        assert_eq!(
            normalize_base_url(" host.example/ ").unwrap(),
            "https://host.example"
        );
        assert_eq!(
            normalize_base_url("").unwrap_err(),
            "Host and pairing code are required."
        );
    }

    #[test]
    fn token_exchange_body_carries_encoded_code_and_grants() {
        let body = token_exchange_body("A B+C");
        assert_eq!(
            body,
            "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Atoken-exchange\
&subject_token=A%20B%2BC\
&subject_token_type=urn%3At3%3Aparams%3Aoauth%3Atoken-type%3Aenvironment-bootstrap\
&requested_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Aaccess_token\
&client_label=aa-t3code"
        );
        assert!(!body.chars().any(char::is_whitespace));
    }

    #[test]
    fn descriptor_parser_reads_id_and_label_with_host_fallback() {
        let (id, label) =
            parse_environment_descriptor(r#"{"environmentId":"env-1","label":"garuda"}"#, "host")
                .unwrap();
        assert_eq!((id.as_str(), label.as_str()), ("env-1", "garuda"));
        let (id, label) =
            parse_environment_descriptor(r#"{"environmentId":"env-1"}"#, "host").unwrap();
        assert_eq!((id.as_str(), label.as_str()), ("env-1", "host"));
        assert_eq!(
            parse_environment_descriptor(r#"{"label":"x"}"#, "host").unwrap_err(),
            "Environment descriptor missing environmentId."
        );
        assert!(
            parse_environment_descriptor("not json", "host")
                .unwrap_err()
                .starts_with("Invalid environment descriptor:")
        );
    }

    #[test]
    fn access_token_parser_requires_field() {
        assert_eq!(
            parse_access_token(r#"{"access_token":"tok"}"#).unwrap(),
            "tok"
        );
        assert_eq!(
            parse_access_token("{}").unwrap_err(),
            "Token response missing access_token."
        );
        assert!(
            parse_access_token("nope")
                .unwrap_err()
                .starts_with("Invalid token response:")
        );
    }

    #[test]
    fn endpoint_urls_join_base_paths() {
        assert_eq!(
            descriptor_url("https://host.example"),
            "https://host.example/.well-known/t3/environment"
        );
        assert_eq!(
            token_url("https://host.example"),
            "https://host.example/oauth/token"
        );
    }

    #[test]
    fn pairing_url_fields_match_upstream_search_hash_and_hosted_rules() {
        assert_eq!(
            parse_pairing_url_fields("https://host.example/settings?token=abc"),
            Some(("https://host.example".to_owned(), "abc".to_owned()))
        );
        // hash token 优先于 search token。
        assert_eq!(
            parse_pairing_url_fields("host.example:443/pair?token=search#token=hash"),
            Some(("https://host.example".to_owned(), "hash".to_owned()))
        );
        assert_eq!(
            parse_pairing_url_fields("http://User@Host.Example:80/path?token=A%20B"),
            Some(("http://host.example".to_owned(), "A B".to_owned()))
        );
        assert_eq!(
            parse_pairing_url_fields(
                "https://app.t3.example/pair?host=https://remote.example&token=code"
            ),
            Some(("https://remote.example".to_owned(), "code".to_owned()))
        );
        assert_eq!(parse_pairing_url_fields("host.example"), None);
        assert_eq!(
            parse_pairing_url_fields("https://host.example/?token="),
            None
        );
        assert_eq!(parse_pairing_url_fields("  "), None);
    }

    #[test]
    fn remote_pairing_fields_prefer_pasted_url_and_validate_required_fields() {
        assert_eq!(
            parse_remote_pairing_fields("https://host.example/?token=abc", ""),
            Ok(("https://host.example".to_owned(), "abc".to_owned()))
        );
        assert_eq!(
            parse_remote_pairing_fields("  host.example  ", "  code  "),
            Ok(("host.example".to_owned(), "code".to_owned()))
        );
        assert_eq!(
            parse_remote_pairing_fields("", "code").unwrap_err(),
            "Enter a backend host."
        );
        assert_eq!(
            parse_remote_pairing_fields("host.example", "  ").unwrap_err(),
            "Enter a pairing code."
        );
    }

    #[test]
    fn pairing_result_builds_bearer_registration_with_ws_derivation() {
        assert_eq!(
            derive_ws_base_url("https://remote.example"),
            "wss://remote.example/"
        );
        assert_eq!(
            derive_ws_base_url("http://192.168.1.5:13773/"),
            "ws://192.168.1.5:13773/"
        );
        assert_eq!(
            remote_bearer_connection_id("env-1", "https://remote.example/"),
            "bearer:env-1:https://remote.example"
        );

        let result = PairingResult {
            environment_id: "env-1".into(),
            label: "Remote".into(),
            http_base_url: "https://remote.example".into(),
            ws_base_url: derive_ws_base_url("https://remote.example"),
            token: "tok".into(),
        };
        let registration = result.registration();
        match registration {
            crate::connection::catalog::ConnectionRegistration::BearerConnectionRegistration {
                target,
                profile,
                credential,
            } => {
                assert_eq!(
                    target,
                    crate::connection::model::ConnectionTarget::bearer(
                        "env-1",
                        "Remote",
                        "bearer:env-1:https://remote.example"
                    )
                );
                assert_eq!(
                    profile.connection_id(),
                    "bearer:env-1:https://remote.example"
                );
                assert_eq!(profile.environment_id(), "env-1");
                assert_eq!(
                    credential,
                    crate::connection::catalog::ConnectionCredential::bearer("tok")
                );
            }
            other => panic!("unexpected registration: {other:?}"),
        }
    }
}
