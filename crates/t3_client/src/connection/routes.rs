//! 连接路线模型与排序/去重/标签逻辑，对应 t3code
//! `packages/client-runtime/src/connection/routes.ts`。

use std::net::Ipv6Addr;
use std::str::FromStr;

use super::catalog::{ConnectionCatalogEntry, ConnectionProfile, ConnectionRoute};
use super::model::ConnectionTarget;
use crate::connection::catalog::DesktopSshEnvironmentTarget;

pub const RELAY_ROUTE_ID: &str = "relay";
pub const T3_CONNECT_NAME: &str = "T3 Connect";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConnectionRouteKind {
    Relay,
    Loopback,
    Lan,
    Tailnet,
    Vpn,
    Public,
    Ssh,
}

/// `directAddressKind` 的结果（地址分类）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectAddressKind {
    Loopback,
    Lan,
    Tailnet,
    Vpn,
    Public,
}

/// `connectionRouteId`：Primary → `"primary"`，Relay → `"relay"`，Bearer/Ssh → connectionId。
pub fn connection_route_id(target: &ConnectionTarget) -> String {
    match target {
        ConnectionTarget::PrimaryConnectionTarget { .. } => "primary".to_owned(),
        ConnectionTarget::RelayConnectionTarget { .. } => RELAY_ROUTE_ID.to_owned(),
        ConnectionTarget::BearerConnectionTarget { connection_id, .. }
        | ConnectionTarget::SshConnectionTarget { connection_id, .. } => connection_id.clone(),
    }
}

/// `connectionRoutes(entry)`：当前 target/profile 在前，其余为 alternate routes。
pub fn connection_routes(entry: &ConnectionCatalogEntry) -> Vec<ConnectionRoute> {
    let mut routes = Vec::with_capacity(1 + entry.alternate_routes.len());
    routes.push(ConnectionRoute {
        target: entry.target.clone(),
        profile: entry.profile.clone(),
    });
    routes.extend(entry.alternate_routes.iter().cloned());
    routes
}

/// `entryWithRoutes(entry, routes)`：首条作为当前 target/profile，其余归入 alternate。
/// 空 routes 返回 `None`（上游 throw）。
pub fn entry_with_routes(
    entry: &ConnectionCatalogEntry,
    routes: &[ConnectionRoute],
) -> Option<ConnectionCatalogEntry> {
    let (first, rest) = routes.split_first()?;
    let mut next = entry.clone();
    next.target = first.target.clone();
    next.profile = first.profile.clone();
    next.alternate_routes = rest.to_vec();
    Some(next)
}

/// `routeEntry(entry, route)`：收起为单 route 的 entry。
pub fn route_entry(
    entry: &ConnectionCatalogEntry,
    route: &ConnectionRoute,
) -> Option<ConnectionCatalogEntry> {
    entry_with_routes(entry, std::slice::from_ref(route))
}

/// `routesWithLabel(routes, label)`：所有 target 都已是该 label 时返回 `None`。
pub fn routes_with_label(routes: &[ConnectionRoute], label: &str) -> Option<Vec<ConnectionRoute>> {
    if routes.iter().all(|route| route.target.label() == label) {
        return None;
    }
    Some(
        routes
            .iter()
            .map(|route| {
                let mut target = route.target.clone();
                target.set_label(label);
                ConnectionRoute {
                    target,
                    profile: route.profile.clone(),
                }
            })
            .collect(),
    )
}

/// `entryWithLabel(entry, label)`：同步所有 route 的 label。
pub fn entry_with_label(entry: &ConnectionCatalogEntry, label: &str) -> ConnectionCatalogEntry {
    let routes = connection_routes(entry);
    match routes_with_label(&routes, label) {
        Some(routes) => entry_with_routes(entry, &routes).unwrap_or_else(|| entry.clone()),
        None => entry.clone(),
    }
}

/// `routeHttpBaseUrl(route)`：只有 Primary / Bearer 有 HTTP base。
pub fn route_http_base_url(route: &ConnectionRoute) -> Option<&str> {
    match &route.target {
        ConnectionTarget::PrimaryConnectionTarget { http_base_url, .. } => Some(http_base_url),
        ConnectionTarget::BearerConnectionTarget { .. } => route
            .profile
            .as_ref()
            .and_then(ConnectionProfile::http_base_url),
        ConnectionTarget::RelayConnectionTarget { .. }
        | ConnectionTarget::SshConnectionTarget { .. } => None,
    }
}

fn route_hostname(route: &ConnectionRoute) -> Option<String> {
    let base = route_http_base_url(route)?;
    url::Url::parse(base)
        .ok()
        .and_then(|url| url.host_str().map(normalize_hostname))
}

fn normalize_hostname(host: &str) -> String {
    let host = host
        .to_ascii_lowercase()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_owned();
    host.trim_end_matches('.').to_owned()
}

fn parse_ipv4(host: &str) -> Option<[u8; 4]> {
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut out = [0u8; 4];
    for (idx, part) in parts.iter().enumerate() {
        if part.is_empty() || !part.chars().all(|ch| ch.is_ascii_digit()) {
            return None;
        }
        out[idx] = part
            .parse::<u16>()
            .ok()
            .and_then(|v| u8::try_from(v).ok())?;
    }
    Some(out)
}

pub fn is_local_loopback_host(host: &str) -> bool {
    let normalized = normalize_hostname(host);
    if normalized == "localhost" || normalized == "::1" {
        return true;
    }
    parse_ipv4(&normalized).is_some_and(|parts| parts[0] == 127)
}

pub fn is_tailnet_host(host: &str) -> bool {
    let normalized = normalize_hostname(host);
    if normalized.ends_with(".ts.net") {
        return true;
    }
    let Ok(ipv6) = Ipv6Addr::from_str(&normalized) else {
        return false;
    };
    let segments = ipv6.segments();
    segments[0] == 0xfd7a && segments[1] == 0x115c && segments[2] == 0xa1e0
}

pub fn is_shared_address_space_host(host: &str) -> bool {
    parse_ipv4(&normalize_hostname(host))
        .is_some_and(|parts| parts[0] == 100 && (64..=127).contains(&parts[1]))
}

fn is_private_ipv4(parts: [u8; 4]) -> bool {
    parts[0] == 0
        || parts[0] == 10
        || parts[0] == 127
        || (parts[0] == 100 && (64..=127).contains(&parts[1]))
        || (parts[0] == 172 && (16..=31).contains(&parts[1]))
        || (parts[0] == 192 && parts[1] == 168)
        || (parts[0] == 169 && parts[1] == 254)
        || (parts[0] == 198 && (18..=19).contains(&parts[1]))
}

pub fn is_private_network_host(host: &str) -> bool {
    let normalized = normalize_hostname(host);
    if normalized == "::"
        || is_local_loopback_host(&normalized)
        || normalized.ends_with(".localhost")
        || normalized.ends_with(".local")
        || normalized == "home.arpa"
        || normalized.ends_with(".home.arpa")
        || (!normalized.contains('.') && !normalized.contains(':'))
    {
        return true;
    }
    if normalized.ends_with(".ts.net") {
        return true;
    }
    if let Some(parts) = parse_ipv4(&normalized) {
        return is_private_ipv4(parts);
    }
    let Some(first) = normalized.split(':').next() else {
        return false;
    };
    if !normalized.contains(':')
        || first.is_empty()
        || !first.chars().all(|c| c.is_ascii_hexdigit())
    {
        return false;
    }
    let Ok(hextet) = u16::from_str_radix(first, 16) else {
        return false;
    };
    (hextet & 0xfe00) == 0xfc00 || (hextet & 0xffc0) == 0xfe80
}

/// `directAddressKind(hostname, tailscale)`。
pub fn direct_address_kind(hostname: &str, tailscale: bool) -> DirectAddressKind {
    if is_local_loopback_host(hostname) {
        return DirectAddressKind::Loopback;
    }
    if tailscale || is_tailnet_host(hostname) {
        return DirectAddressKind::Tailnet;
    }
    if is_shared_address_space_host(hostname) {
        return DirectAddressKind::Vpn;
    }
    if is_private_network_host(hostname) || normalize_hostname(hostname).ends_with(".lan") {
        DirectAddressKind::Lan
    } else {
        DirectAddressKind::Public
    }
}

/// `connectionRouteKind(route)`。
pub fn connection_route_kind(route: &ConnectionRoute) -> ConnectionRouteKind {
    match &route.target {
        ConnectionTarget::RelayConnectionTarget { .. } => ConnectionRouteKind::Relay,
        ConnectionTarget::SshConnectionTarget { .. } => ConnectionRouteKind::Ssh,
        ConnectionTarget::PrimaryConnectionTarget { .. }
        | ConnectionTarget::BearerConnectionTarget { .. } => {
            let Some(hostname) = route_hostname(route) else {
                return ConnectionRouteKind::Public;
            };
            let tailscale = matches!(
                &route.profile,
                Some(ConnectionProfile::BearerConnectionProfile {
                    network: Some(super::catalog::BearerNetwork::Tailscale),
                    ..
                })
            );
            match direct_address_kind(&hostname, tailscale) {
                DirectAddressKind::Loopback => ConnectionRouteKind::Loopback,
                DirectAddressKind::Lan => ConnectionRouteKind::Lan,
                DirectAddressKind::Tailnet => ConnectionRouteKind::Tailnet,
                DirectAddressKind::Vpn => ConnectionRouteKind::Vpn,
                DirectAddressKind::Public => ConnectionRouteKind::Public,
            }
        }
    }
}

/// `routeKeepsItsHost(route)`：HTTPS 或 loopback 地址在换网后仍指向同一台机器。
pub fn route_keeps_its_host(route: &ConnectionRoute) -> bool {
    if route_http_base_url(route).is_some_and(|url| url.starts_with("https:")) {
        return true;
    }
    connection_route_kind(route) == ConnectionRouteKind::Loopback
}

pub fn is_nearby_address(http_base_url: &str) -> bool {
    url::Url::parse(http_base_url)
        .ok()
        .and_then(|url| url.host_str().map(normalize_hostname))
        .is_some_and(|host| {
            matches!(
                direct_address_kind(&host, false),
                DirectAddressKind::Loopback | DirectAddressKind::Lan
            )
        })
}

fn route_kind_rank(kind: ConnectionRouteKind) -> u8 {
    match kind {
        ConnectionRouteKind::Loopback => 0,
        ConnectionRouteKind::Lan => 1,
        ConnectionRouteKind::Tailnet | ConnectionRouteKind::Vpn => 2,
        ConnectionRouteKind::Public => 3,
        ConnectionRouteKind::Ssh => 4,
        ConnectionRouteKind::Relay => 5,
    }
}

/// `insertRoute(routes, route, { aheadOfSameKind })`。
pub fn insert_route(
    routes: &[ConnectionRoute],
    route: ConnectionRoute,
    ahead_of_same_kind: bool,
) -> Vec<ConnectionRoute> {
    let kind = connection_route_kind(&route);
    let rank = route_kind_rank(kind);
    let index = routes.iter().position(|existing| {
        let existing_kind = connection_route_kind(existing);
        route_kind_rank(existing_kind) > rank || (ahead_of_same_kind && existing_kind == kind)
    });
    let mut out = routes.to_vec();
    match index {
        Some(index) => out.insert(index, route),
        None => out.push(route),
    }
    out
}

/// `upsertRoute(routes, route)`：同 id 替换；否则按同 kind 优先插到前面。
pub fn upsert_route(routes: &[ConnectionRoute], route: ConnectionRoute) -> Vec<ConnectionRoute> {
    let id = connection_route_id(&route.target);
    if routes
        .iter()
        .any(|existing| connection_route_id(&existing.target) == id)
    {
        return routes
            .iter()
            .map(|existing| {
                if connection_route_id(&existing.target) == id {
                    route.clone()
                } else {
                    existing.clone()
                }
            })
            .collect();
    }
    insert_route(routes, route, true)
}

/// `upsertRouteOnAddress(routes, route)`：同 id 或同地址时替换原 route（保持位置），
/// 否则按 `insert_route` 的 kind 顺序插入。
pub fn upsert_route_on_address(
    routes: &[ConnectionRoute],
    route: ConnectionRoute,
) -> Vec<ConnectionRoute> {
    let id = connection_route_id(&route.target);
    if let Some(pos) = routes
        .iter()
        .position(|existing| connection_route_id(&existing.target) == id)
    {
        let mut out = routes.to_vec();
        out[pos] = route;
        return out;
    }
    if let Some(pos) = routes.iter().position(|existing| {
        find_route_to_same_address(std::slice::from_ref(existing), &route).is_some()
    }) {
        let mut out = routes.to_vec();
        out[pos] = ConnectionRoute::new(
            route.target.with_label(out[pos].target.label()),
            route.profile,
        );
        return out;
    }
    insert_route(routes, route, true)
}

/// `findRouteToSameAddress(routes, route)`：Bearer 以去掉尾斜杠的 httpBaseUrl 比较；
/// SSH 以 target key 比较。
pub fn find_route_to_same_address<'a>(
    routes: &'a [ConnectionRoute],
    route: &ConnectionRoute,
) -> Option<&'a ConnectionRoute> {
    let key = route_address_key(route)?;
    routes
        .iter()
        .find(|existing| route_address_key(existing) == Some(key.clone()))
}

fn route_address_key(route: &ConnectionRoute) -> Option<String> {
    match route.profile.as_ref()? {
        ConnectionProfile::BearerConnectionProfile { http_base_url, .. } => {
            Some(format!("bearer:{}", http_base_url.trim_end_matches('/')))
        }
        ConnectionProfile::SshConnectionProfile { target, .. } => {
            Some(format!("ssh:{}", ssh_target_key(target)))
        }
    }
}

/// `addressLabelText(kind, httpBaseUrl)`。
pub fn address_label_text(kind: DirectAddressKind, http_base_url: Option<&str>) -> String {
    match kind {
        DirectAddressKind::Loopback => "This device".to_owned(),
        DirectAddressKind::Lan => "LAN".to_owned(),
        DirectAddressKind::Tailnet => {
            if http_base_url.is_some_and(|url| url.starts_with("https:")) {
                "Tailscale HTTPS".to_owned()
            } else {
                "Tailscale".to_owned()
            }
        }
        DirectAddressKind::Vpn => "VPN".to_owned(),
        DirectAddressKind::Public => http_base_url
            .and_then(|base| url::Url::parse(base).ok())
            .and_then(|parsed| parsed.host_str().map(str::to_owned))
            .unwrap_or_else(|| "Remote link".to_owned()),
    }
}

/// `connectionRouteLabelText(route)`。
pub fn connection_route_label_text(route: &ConnectionRoute) -> String {
    match connection_route_kind(route) {
        ConnectionRouteKind::Relay => T3_CONNECT_NAME.to_owned(),
        ConnectionRouteKind::Ssh => match &route.profile {
            Some(ConnectionProfile::SshConnectionProfile { target, .. }) => {
                let prefix = target
                    .username
                    .as_deref()
                    .filter(|username| !username.is_empty())
                    .map(|username| format!("{username}@"))
                    .unwrap_or_default();
                format!("SSH {prefix}{}", target.hostname)
            }
            _ => "SSH".to_owned(),
        },
        kind => {
            let direct = match kind {
                ConnectionRouteKind::Loopback => DirectAddressKind::Loopback,
                ConnectionRouteKind::Lan => DirectAddressKind::Lan,
                ConnectionRouteKind::Tailnet => DirectAddressKind::Tailnet,
                ConnectionRouteKind::Vpn => DirectAddressKind::Vpn,
                ConnectionRouteKind::Public => DirectAddressKind::Public,
                ConnectionRouteKind::Relay | ConnectionRouteKind::Ssh => unreachable!(),
            };
            address_label_text(direct, route_http_base_url(route))
        }
    }
}

/// `connectionRouteAddress(route)`：SSH 为 alias，其余为 HTTP base。
pub fn connection_route_address(route: &ConnectionRoute) -> Option<String> {
    match &route.target {
        ConnectionTarget::SshConnectionTarget { .. } => {
            route.profile.as_ref().and_then(|profile| {
                if let ConnectionProfile::SshConnectionProfile { target, .. } = profile {
                    Some(target.alias.clone())
                } else {
                    None
                }
            })
        }
        _ => route_http_base_url(route).map(str::to_owned),
    }
}

pub fn has_saved_bearer_route(entry: &ConnectionCatalogEntry) -> bool {
    connection_routes(entry)
        .iter()
        .any(|route| !is_learned(route) && route.target.is_bearer())
}

pub fn has_relay_route(entry: &ConnectionCatalogEntry) -> bool {
    entry.target.is_relay()
        || entry
            .alternate_routes
            .iter()
            .any(|route| route.target.is_relay())
}

/// 从 learned connectionId（`learned:<env>:<origin>@<credential>`）中取出借用凭据 id。
pub fn credential_connection_id(connection_id: &str) -> &str {
    if connection_id.starts_with("learned:")
        && let Some(at) = connection_id.find('@')
    {
        return &connection_id[at + 1..];
    }
    connection_id
}

pub fn is_learned(route: &ConnectionRoute) -> bool {
    route
        .profile
        .as_ref()
        .is_some_and(ConnectionProfile::is_learned)
}

pub fn is_relay_learned_route(route: &ConnectionRoute) -> bool {
    matches!(
        &route.profile,
        Some(ConnectionProfile::BearerConnectionProfile {
            learned: true,
            authorization: Some(super::catalog::BearerAuthorization::T3Connect),
            ..
        })
    )
}

pub fn typed_address_route(entry: &ConnectionCatalogEntry) -> Option<ConnectionRoute> {
    connection_routes(entry)
        .into_iter()
        .find(|route| route.target.is_bearer() && !is_learned(route))
}

/// `canEditRouteAddress(entry, routeId)`。
pub fn can_edit_route_address(entry: &ConnectionCatalogEntry, route_id: &str) -> bool {
    let Some(typed) = typed_address_route(entry) else {
        return false;
    };
    !has_relay_route(entry) && connection_route_id(&typed.target) == route_id
}

pub fn signs_in_through_connect(route: Option<&ConnectionRoute>) -> bool {
    route.is_some_and(|route| route.target.is_relay() || is_relay_learned_route(route))
}

pub fn is_paired_over_connect(route: &ConnectionRoute) -> bool {
    matches!(
        &route.profile,
        Some(ConnectionProfile::BearerConnectionProfile {
            paired_over: Some(super::catalog::BearerPairedOver::T3Connect),
            ..
        })
    )
}

/// `routesAfterRemoving(routes, removedId)`：删除 route 及其借用的 learned route。
pub fn routes_after_removing(routes: &[ConnectionRoute], removed_id: &str) -> Vec<ConnectionRoute> {
    let Some(removed) = routes
        .iter()
        .find(|route| connection_route_id(&route.target) == removed_id)
    else {
        return routes.to_vec();
    };
    routes
        .iter()
        .filter(|route| {
            if *route == removed {
                return false;
            }
            if !is_learned(route) {
                return true;
            }
            if is_relay_learned_route(route) {
                return !removed.target.is_relay();
            }
            credential_connection_id(&connection_route_id(&route.target)) != removed_id
        })
        .cloned()
        .collect()
}

/// `routesAfterSignOut(routes)`：登出清理 Connect / 经 Connect 配对的 route。
pub fn routes_after_sign_out(routes: &[ConnectionRoute]) -> Vec<ConnectionRoute> {
    let mut remaining = routes.to_vec();
    let removable: Vec<String> = routes
        .iter()
        .filter(|route| route.target.is_relay() || is_paired_over_connect(route))
        .map(|route| connection_route_id(&route.target))
        .collect();
    for id in removable {
        remaining = routes_after_removing(&remaining, &id);
    }
    remaining
}

pub fn can_remove_route(routes: &[ConnectionRoute], route: &ConnectionRoute) -> bool {
    !is_learned(route)
        && !routes_after_removing(routes, &connection_route_id(&route.target)).is_empty()
}

/// `removedWithRelay(entry)`：登出后是否整个环境都被移除。
pub fn removed_with_relay(entry: &ConnectionCatalogEntry) -> bool {
    routes_after_sign_out(&connection_routes(entry)).is_empty()
}

/// `pendingRouteOrder(pending, savedIds)`：拖拽顺序仍有效时返回它。
pub fn pending_route_order(
    pending: Option<&[String]>,
    saved_ids: &[String],
) -> Option<Vec<String>> {
    let pending = pending?;
    if pending.len() != saved_ids.len() {
        return None;
    }
    if !pending.iter().all(|id| saved_ids.contains(id)) {
        return None;
    }
    if pending
        .iter()
        .zip(saved_ids.iter())
        .all(|(pending, saved)| pending == saved)
    {
        return None;
    }
    Some(pending.to_vec())
}

pub fn ssh_target_key(target: &DesktopSshEnvironmentTarget) -> String {
    // 与上游 `JSON.stringify([alias, hostname, username, port])` 对齐。
    serde_json::to_string(&serde_json::json!([
        target.alias,
        target.hostname,
        target.username,
        target.port
    ]))
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::catalog::{BearerAuthorization, BearerNetwork, ConnectionCredential};

    fn bearer_route(conn: &str, http: &str, ws: &str) -> ConnectionRoute {
        ConnectionRoute::new(
            ConnectionTarget::bearer("env-1", "Remote", conn),
            Some(ConnectionProfile::bearer(conn, "env-1", "Remote", http, ws)),
        )
    }

    #[test]
    fn route_ids_and_kinds_follow_target_and_host() {
        let primary = ConnectionRoute::without_profile(ConnectionTarget::primary(
            "env-1",
            "Local",
            "http://127.0.0.1:13773",
            "ws://127.0.0.1:13773",
        ));
        assert_eq!(connection_route_id(&primary.target), "primary");
        assert_eq!(
            connection_route_kind(&primary),
            ConnectionRouteKind::Loopback
        );
        assert_eq!(connection_route_label_text(&primary), "This device");

        let lan = ConnectionRoute::without_profile(ConnectionTarget::primary(
            "env-1",
            "Local",
            "http://192.168.1.20:13773",
            "ws://192.168.1.20:13773",
        ));
        assert_eq!(connection_route_kind(&lan), ConnectionRouteKind::Lan);
        assert_eq!(connection_route_label_text(&lan), "LAN");

        let tailnet = bearer_route("conn-1", "https://box.tail1234.ts.net", "wss://box");
        assert_eq!(
            connection_route_kind(&tailnet),
            ConnectionRouteKind::Tailnet
        );
        assert_eq!(connection_route_label_text(&tailnet), "Tailscale HTTPS");

        let vpn = bearer_route("conn-vpn", "https://100.64.0.2", "wss://100.64.0.2");
        assert_eq!(connection_route_kind(&vpn), ConnectionRouteKind::Vpn);
        assert_eq!(connection_route_label_text(&vpn), "VPN");

        let public = bearer_route(
            "conn-pub",
            "https://remote.example.com",
            "wss://remote.example.com",
        );
        assert_eq!(connection_route_kind(&public), ConnectionRouteKind::Public);
        assert_eq!(connection_route_label_text(&public), "remote.example.com");

        let relay = ConnectionRoute::without_profile(ConnectionTarget::relay("env-1", "Remote"));
        assert_eq!(connection_route_id(&relay.target), "relay");
        assert_eq!(connection_route_kind(&relay), ConnectionRouteKind::Relay);
        assert_eq!(connection_route_label_text(&relay), "T3 Connect");
        assert_eq!(route_http_base_url(&relay), None);

        let ssh = ConnectionRoute::new(
            ConnectionTarget::ssh("env-1", "Remote", "ssh-1"),
            Some(ConnectionProfile::ssh(
                "env-1",
                "ssh-1",
                "Remote",
                DesktopSshEnvironmentTarget {
                    alias: "box".into(),
                    hostname: "box.example".into(),
                    username: Some("aa".into()),
                    port: Some(2222),
                },
            )),
        );
        assert_eq!(connection_route_id(&ssh.target), "ssh-1");
        assert_eq!(connection_route_kind(&ssh), ConnectionRouteKind::Ssh);
        assert_eq!(connection_route_label_text(&ssh), "SSH aa@box.example");
        assert_eq!(connection_route_address(&ssh).as_deref(), Some("box"));
    }

    #[test]
    fn route_insert_orders_by_kind_and_upsert_replaces_same_id() {
        let relay = ConnectionRoute::without_profile(ConnectionTarget::relay("env-1", "Remote"));
        let public = bearer_route(
            "pub",
            "https://remote.example.com",
            "wss://remote.example.com",
        );
        let loopback = bearer_route("lo", "http://127.0.0.1:13773", "ws://127.0.0.1:13773");
        let lan = bearer_route("lan", "http://192.168.1.4:13773", "ws://192.168.1.4:13773");

        let routes = insert_route(&[], relay, false);
        let routes = insert_route(&routes, public, false);
        let routes = insert_route(&routes, loopback, false);
        let routes = insert_route(&routes, lan, false);
        let ids: Vec<String> = routes
            .iter()
            .map(|route| connection_route_id(&route.target))
            .collect();
        assert_eq!(ids, vec!["lo", "lan", "pub", "relay"]);

        let fresh_loopback = bearer_route("lo2", "http://localhost:13773", "ws://localhost:13773");
        let routes = upsert_route(&routes, fresh_loopback);
        let ids: Vec<String> = routes
            .iter()
            .map(|route| connection_route_id(&route.target))
            .collect();
        assert_eq!(ids, vec!["lo2", "lo", "lan", "pub", "relay"]);

        let replacement = bearer_route("lan", "http://192.168.1.5:13773", "ws://192.168.1.5:13773");
        let routes = upsert_route(&routes, replacement);
        assert_eq!(routes.len(), 5);
        let lan = routes
            .iter()
            .find(|route| connection_route_id(&route.target) == "lan")
            .unwrap();
        assert_eq!(route_http_base_url(lan), Some("http://192.168.1.5:13773"));
    }

    #[test]
    fn same_address_detection_trims_trailing_slashes_and_matches_ssh_key() {
        let saved = bearer_route("a", "https://host.example/", "wss://host.example");
        let incoming = bearer_route("b", "https://host.example", "wss://host.example");
        assert!(find_route_to_same_address(std::slice::from_ref(&saved), &incoming).is_some());

        let target = DesktopSshEnvironmentTarget {
            alias: "box".into(),
            hostname: "box.example".into(),
            username: Some("aa".into()),
            port: Some(22),
        };
        let ssh_a = ConnectionRoute::new(
            ConnectionTarget::ssh("env", "Box", "ssh-a"),
            Some(ConnectionProfile::ssh(
                "env",
                "ssh-a",
                "Box",
                target.clone(),
            )),
        );
        let ssh_b = ConnectionRoute::new(
            ConnectionTarget::ssh("env", "Box", "ssh-b"),
            Some(ConnectionProfile::ssh("env", "ssh-b", "Box", target)),
        );
        assert!(find_route_to_same_address(std::slice::from_ref(&ssh_a), &ssh_b).is_some());
    }

    #[test]
    fn removing_routes_drops_borrowed_learned_routes() {
        let paired = bearer_route("paired", "https://paired.example", "wss://paired.example");
        let learned = ConnectionRoute::new(
            ConnectionTarget::bearer("env-1", "Remote", "learned:env-1:https://lan@paired"),
            Some(
                ConnectionProfile::bearer(
                    "learned:env-1:https://lan@paired",
                    "env-1",
                    "Remote",
                    "https://lan.example",
                    "wss://lan.example",
                )
                .with_learned(true),
            ),
        );
        let relay_learned = ConnectionRoute::new(
            ConnectionTarget::bearer("env-1", "Remote", "learned:env-1:https://relay"),
            Some(ConnectionProfile::BearerConnectionProfile {
                connection_id: "learned:env-1:https://relay".into(),
                environment_id: "env-1".into(),
                label: "Remote".into(),
                http_base_url: "https://relay.example".into(),
                ws_base_url: "wss://relay.example".into(),
                learned: true,
                authorization: Some(BearerAuthorization::T3Connect),
                network: Some(BearerNetwork::Tailscale),
                paired_over: None,
            }),
        );
        let routes = vec![paired.clone(), learned.clone(), relay_learned.clone()];
        let after = routes_after_removing(&routes, "paired");
        assert_eq!(after.len(), 1);
        assert_eq!(
            connection_route_id(&after[0].target),
            "learned:env-1:https://relay"
        );
        assert!(!can_remove_route(&routes, &learned));
        assert!(can_remove_route(&routes, &paired));

        let relay = ConnectionRoute::without_profile(ConnectionTarget::relay("env-1", "Remote"));
        let after_relay = routes_after_removing(&[relay, relay_learned], "relay");
        assert!(after_relay.is_empty());
    }

    #[test]
    fn upsert_route_on_address_replaces_in_place_and_inserts_new_by_kind() {
        let lan = bearer_route("lan", "http://192.168.1.4:13773", "ws://192.168.1.4:13773");
        let public = bearer_route(
            "pub",
            "https://remote.example.com",
            "wss://remote.example.com",
        );
        let routes = insert_route(
            &insert_route(&[], lan.clone(), false),
            public.clone(),
            false,
        );

        // 同地址（尾斜杠归一）替换原路线，保留位置。
        let refreshed = bearer_route(
            "new-pub",
            "https://remote.example.com/",
            "wss://remote.example.com",
        );
        let updated = upsert_route_on_address(&routes, refreshed.clone());
        assert_eq!(updated.len(), 2);
        assert_eq!(connection_route_id(&updated[1].target), "new-pub");
        assert_eq!(updated[0], lan);

        // 同 id 替换。
        let replaced = bearer_route("lan", "http://192.168.1.9:13773", "ws://192.168.1.9:13773");
        let updated = upsert_route_on_address(&updated, replaced.clone());
        assert_eq!(updated[0], replaced);

        // 新地址按 kind 排序插入（loopback 在 lan 之前）。
        let loopback = bearer_route("lo", "http://127.0.0.1:13773", "ws://127.0.0.1:13773");
        let updated = upsert_route_on_address(&updated, loopback);
        assert_eq!(
            updated
                .iter()
                .map(|route| connection_route_id(&route.target))
                .collect::<Vec<_>>(),
            vec!["lo", "lan", "new-pub"]
        );
    }

    #[test]
    fn labels_update_every_route_and_pending_order_is_stale_when_set_changes() {
        let entry = ConnectionCatalogEntry::new(
            ConnectionTarget::bearer("env-1", "Old", "conn-1"),
            Some(ConnectionProfile::bearer(
                "conn-1",
                "env-1",
                "Old",
                "http://127.0.0.1:1",
                "ws://127.0.0.1:1",
            )),
            true,
        );
        let entry = entry_with_routes(
            &entry,
            &[
                ConnectionRoute::new(entry.target.clone(), entry.profile.clone()),
                bearer_route("conn-2", "http://192.168.1.2:1", "ws://192.168.1.2:1"),
            ],
        )
        .unwrap();
        let relabeled = entry_with_label(&entry, "New");
        assert_eq!(relabeled.target.label(), "New");
        assert_eq!(relabeled.alternate_routes[0].target.label(), "New");
        assert_eq!(connection_routes(&relabeled).len(), 2);

        assert_eq!(
            pending_route_order(Some(&["a".into(), "b".into()]), &["a".into(), "b".into()]),
            None
        );
        assert_eq!(
            pending_route_order(Some(&["b".into(), "a".into()]), &["a".into(), "b".into()]),
            Some(vec!["b".to_owned(), "a".to_owned()])
        );
        assert_eq!(
            pending_route_order(Some(&["b".into(), "c".into()]), &["a".into(), "b".into()]),
            None
        );
    }

    #[test]
    fn host_classification_handles_loopback_tailnet_vpn_and_lan() {
        assert!(is_local_loopback_host("localhost"));
        assert!(is_local_loopback_host("127.1.2.3"));
        assert!(is_local_loopback_host("[::1]"));
        assert!(is_tailnet_host("box.tail123.ts.net"));
        assert!(is_tailnet_host("fd7a:115c:a1e0::1"));
        assert!(is_shared_address_space_host("100.100.1.2"));
        assert_eq!(
            direct_address_kind("router.lan", false),
            DirectAddressKind::Lan
        );
        assert!(is_private_network_host("10.0.0.5"));
        assert!(is_private_network_host("fd12::1"));
        assert!(!is_private_network_host("remote.example.com"));

        let tailscale_profile = ConnectionRoute::new(
            ConnectionTarget::bearer("env-1", "Remote", "conn-1"),
            Some(ConnectionProfile::BearerConnectionProfile {
                connection_id: "conn-1".into(),
                environment_id: "env-1".into(),
                label: "Remote".into(),
                http_base_url: "http://100.64.0.1".into(),
                ws_base_url: "ws://100.64.0.1".into(),
                learned: false,
                authorization: None,
                network: Some(BearerNetwork::Tailscale),
                paired_over: None,
            }),
        );
        assert_eq!(
            connection_route_kind(&tailscale_profile),
            ConnectionRouteKind::Tailnet
        );
        let _ = ConnectionCredential::bearer("unused");
    }
}
