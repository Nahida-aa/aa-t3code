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
    pub token: String,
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
    Ok(PairingResult {
        environment_id,
        label,
        http_base_url,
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
}
