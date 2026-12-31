//! 多环境 supervisor 状态池，对齐上游 `EnvironmentSupervisor` / `EnvironmentRegistry`：
//! 每个已保存且启用的环境各自维持一份 `SupervisorConnectionState` 与后台连接；
//! UI 通过事件接收端读取状态与 `ServerConfig`，不直接操作 socket。
//!
//! 当前可拨号的环境类型是带 `BearerConnectionProfile` + `ConnectionCredential` 的
//! Bearer 环境（Remote link 配对所得，对应上游 `bootstrapRemoteBearerSession`）；
//! Relay / SSH 无本地传输实现时保持 `available` 占位，由 `present_environment` 投影。

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use t3_contracts::{ConfigStreamEvent, ServerConfig};

use crate::auth::mint_ws_ticket;
use crate::connection::ConnectionError;
use crate::connection::catalog::{ConnectionCredential, ConnectionProfile};
use crate::connection::model::{
    ConnectionAttemptError, ConnectionAttemptStage, ConnectionBlockedError,
    ConnectionBlockedReason, ConnectionFailureCause, ConnectionTransientError,
    ConnectionTransientReason, NetworkStatus, SupervisorConnectionPhase, SupervisorConnectionState,
};
use crate::connection::transport::{ClientEvent, Connection, Cursor, RpcState};
use crate::platform::storage_document::ConnectionCatalogDocument;
use crate::supervisor::backoff_for;

/// 上游 `retryDelayMs` 的确定性下界（无 jitter，避免测试与 UI 抖动）：
/// `ceiling / 2`，ceiling = min(300s, 1s * 2^(failureCount+1))，与 `backoff_for` 对齐。
pub fn retry_delay(failure_count: usize) -> Duration {
    backoff_for(failure_count)
}

/// 从 URL / 认证错误构造上游 `ConnectionAttemptError` 的本地等价。
fn classify_error(message: &str) -> ConnectionAttemptError {
    let lower = message.to_ascii_lowercase();
    if lower.contains("401") || lower.contains("403") || lower.contains("换票失败") {
        ConnectionAttemptError::Blocked(ConnectionBlockedError {
            reason: ConnectionBlockedReason::Authentication,
            detail: message.to_owned(),
            trace_id: None,
            hop: None,
            via: None,
            failure_cause: Some(ConnectionFailureCause::SignInMissing),
            http_status: None,
            server_update_required: None,
        })
    } else if lower.contains("unsupported") || lower.contains("protocol") {
        ConnectionAttemptError::Blocked(ConnectionBlockedError {
            reason: ConnectionBlockedReason::Unsupported,
            detail: message.to_owned(),
            trace_id: None,
            hop: None,
            via: None,
            failure_cause: None,
            http_status: None,
            server_update_required: None,
        })
    } else {
        ConnectionAttemptError::Transient(ConnectionTransientError {
            reason: ConnectionTransientReason::Transport,
            detail: message.to_owned(),
            trace_id: None,
            verification_code: None,
            hop: None,
            via: None,
            failure_cause: Some(ConnectionFailureCause::EndpointUnavailable),
            http_status: None,
        })
    }
}

/// 纯状态机：一次连接尝试或从一次失败到下一次退避的状态转移。
pub struct EnvironmentSupervisorMachine {
    pub environment_id: String,
    pub state: SupervisorConnectionState,
    pub generation: u64,
}

impl EnvironmentSupervisorMachine {
    pub fn new(environment_id: impl Into<String>) -> Self {
        Self {
            environment_id: environment_id.into(),
            state: SupervisorConnectionState::available(),
            generation: 0,
        }
    }

    /// 目录启用/禁用或凭据变化：generation 递增，使上一代后台线程的结果失效。
    pub fn set_desired(&mut self, desired: bool, network: NetworkStatus) -> bool {
        let mut next = self.state.clone();
        next.desired = desired;
        next.network = network;
        if !desired {
            next.phase = SupervisorConnectionPhase::Available;
            next.stage = None;
            next.attempt = 0;
            next.last_failure = None;
            next.retry_at = None;
            next.refused_route_ids.clear();
        }
        let changed = next != self.state;
        if changed {
            self.generation += 1;
            next.generation = self.generation;
            self.state = next;
        }
        changed
    }

    pub fn on_connecting(&mut self, stage: ConnectionAttemptStage) {
        let mut next = self.state.clone();
        next.phase = SupervisorConnectionPhase::Connecting;
        next.stage = Some(stage);
        let changed = next != self.state;
        if changed {
            self.generation += 1;
            next.generation = self.generation;
            self.state = next;
        }
    }

    pub fn on_connected(&mut self) {
        let mut next = self.state.clone();
        next.phase = SupervisorConnectionPhase::Connected;
        next.stage = None;
        next.attempt = 0;
        next.last_failure = None;
        next.retry_at = None;
        let changed = next != self.state;
        if changed {
            self.generation += 1;
            next.generation = self.generation;
            self.state = next;
        }
    }

    /// 对齐上游 `backoff` / `blocked`：可重试瞬时错误进入 backoff，认证/不支持进入 blocked。
    pub fn on_failure(&mut self, error: ConnectionAttemptError, now_ms: i64) {
        let mut next = self.state.clone();
        next.attempt = next.attempt.saturating_add(1);
        next.last_failure = Some(error.clone());
        let blocked = matches!(
            error,
            ConnectionAttemptError::Blocked(_)
                | ConnectionAttemptError::Transient(ConnectionTransientError {
                    reason: ConnectionTransientReason::ApprovalPending,
                    ..
                })
        );
        if blocked {
            next.phase = SupervisorConnectionPhase::Blocked;
            next.stage = None;
            next.retry_at = None;
        } else {
            next.phase = SupervisorConnectionPhase::Backoff;
            next.stage = None;
            next.retry_at =
                Some(now_ms + retry_delay((next.attempt - 1) as usize).as_millis() as i64);
        }
        let changed = next != self.state;
        if changed {
            self.generation += 1;
            next.generation = self.generation;
            self.state = next;
        }
    }

    pub fn retry_now(&mut self) {
        self.state.phase = SupervisorConnectionPhase::Connecting;
        self.state.stage = Some(ConnectionAttemptStage::Preparing);
        self.state.retry_at = None;
    }
}

/// 后台 supervisor 向 UI 发布的事件。
#[derive(Clone, Debug)]
pub enum EnvironmentPoolEvent {
    State {
        environment_id: String,
        state: SupervisorConnectionState,
    },
    Config {
        environment_id: String,
        config: Box<ServerConfig>,
    },
}

/// 一个可拨号环境的连接描述（Bearer profile + credential）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DialableEnvironment {
    pub environment_id: String,
    pub http_base_url: String,
    pub ws_base_url: String,
    pub credential: String,
}

/// 从目录派生当前可拨号的 Bearer 环境集合；无凭据/非 Bearer 返回 `None`。
pub fn dialable_environment(
    document: &ConnectionCatalogDocument,
    environment_id: &str,
) -> Option<DialableEnvironment> {
    let entry = document.entry_for(environment_id)?;
    if !entry.enabled || entry.unsupported_reason.is_some() {
        return None;
    }
    let connection_id = entry.target.connection_id()?;
    let profile = document.profile_for(connection_id)?;
    let credential = document.credential_for(connection_id)?;
    let (
        ConnectionProfile::BearerConnectionProfile {
            http_base_url,
            ws_base_url,
            ..
        },
        ConnectionCredential::BearerConnectionCredential { token },
    ) = (profile, &credential.credential)
    else {
        return None;
    };
    Some(DialableEnvironment {
        environment_id: environment_id.to_owned(),
        http_base_url: http_base_url.clone(),
        ws_base_url: ws_base_url.clone(),
        credential: token.clone(),
    })
}

/// 启动/停止某个环境的后台 supervisor 线程。
#[derive(Clone, Debug)]
pub struct EnvironmentPoolHandle {
    control: Sender<PoolControl>,
}

#[derive(Clone, Debug)]
enum PoolControl {
    Sync(Vec<DialableEnvironment>),
    RetryNow(String),
    Shutdown,
}

impl EnvironmentPoolHandle {
    pub fn sync(&self, targets: Vec<DialableEnvironment>) {
        let _ = self.control.send(PoolControl::Sync(targets));
    }

    pub fn retry_now(&self, environment_id: &str) {
        let _ = self
            .control
            .send(PoolControl::RetryNow(environment_id.to_owned()));
    }

    pub fn shutdown(&self) {
        let _ = self.control.send(PoolControl::Shutdown);
    }
}

/// 启动多环境连接池，返回 UI 事件接收端与控制句柄。
pub fn spawn_pool() -> (Receiver<EnvironmentPoolEvent>, EnvironmentPoolHandle) {
    let (events_tx, events_rx) = channel();
    let (control_tx, control_rx) = channel();
    std::thread::spawn(move || run_pool(events_tx, control_rx));
    (
        events_rx,
        EnvironmentPoolHandle {
            control: control_tx,
        },
    )
}

struct Worker {
    control: Sender<WorkerControl>,
    generation: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum WorkerControl {
    RetryNow,
    Stop,
}

fn run_pool(events_tx: Sender<EnvironmentPoolEvent>, control_rx: Receiver<PoolControl>) {
    let mut workers: HashMap<String, Worker> = HashMap::new();
    while let Ok(control) = control_rx.recv() {
        match control {
            PoolControl::Sync(targets) => {
                let desired: HashMap<String, DialableEnvironment> = targets
                    .into_iter()
                    .map(|target| (target.environment_id.clone(), target))
                    .collect();
                // 停止已移除、已禁用或配置变化的环境。
                workers.retain(|id, worker| {
                    let keep = desired.get(id).is_some_and(|target| {
                        // 凭据/URL 变化需重建 worker；这里用 generation 递增强制重启。
                        worker.generation == target_fingerprint(target)
                    });
                    if !keep {
                        let _ = worker.control.send(WorkerControl::Stop);
                    }
                    keep
                });
                for (id, target) in desired {
                    let fingerprint = target_fingerprint(&target);
                    if workers.contains_key(&id) {
                        continue;
                    }
                    let (worker_tx, worker_rx) = channel();
                    let events_tx = events_tx.clone();
                    let target = target.clone();
                    std::thread::spawn(move || {
                        run_environment(target, events_tx, worker_rx);
                    });
                    workers.insert(
                        id,
                        Worker {
                            control: worker_tx,
                            generation: fingerprint,
                        },
                    );
                }
            }
            PoolControl::RetryNow(id) => {
                if let Some(worker) = workers.get(&id) {
                    let _ = worker.control.send(WorkerControl::RetryNow);
                }
            }
            PoolControl::Shutdown => {
                for worker in workers.values() {
                    let _ = worker.control.send(WorkerControl::Stop);
                }
                return;
            }
        }
    }
}

fn target_fingerprint(target: &DialableEnvironment) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    target.http_base_url.hash(&mut hasher);
    target.ws_base_url.hash(&mut hasher);
    target.credential.hash(&mut hasher);
    hasher.finish()
}

fn run_environment(
    target: DialableEnvironment,
    events_tx: Sender<EnvironmentPoolEvent>,
    control_rx: Receiver<WorkerControl>,
) {
    let mut machine = EnvironmentSupervisorMachine::new(&target.environment_id);
    let mut attempt = 0usize;
    let mut retry_at: Option<Instant> = None;
    loop {
        while let Ok(control) = control_rx.try_recv() {
            match control {
                WorkerControl::Stop => return,
                WorkerControl::RetryNow => retry_at = None,
            }
        }
        if let Some(at) = retry_at
            && Instant::now() < at
        {
            std::thread::sleep(Duration::from_millis(100).min(at - Instant::now()));
            continue;
        }
        machine.on_connecting(ConnectionAttemptStage::Preparing);
        let _ = events_tx.send(EnvironmentPoolEvent::State {
            environment_id: target.environment_id.clone(),
            state: machine.state.clone(),
        });
        match connect_once(&target) {
            Ok(mut conn) => {
                attempt = 0;
                machine.on_connected();
                let _ = events_tx.send(EnvironmentPoolEvent::State {
                    environment_id: target.environment_id.clone(),
                    state: machine.state.clone(),
                });
                let mut stall_since = Instant::now();
                loop {
                    if control_rx.try_recv() == Ok(WorkerControl::Stop) {
                        return;
                    }
                    match conn.next_event_with_timeout(Some(Duration::from_millis(100))) {
                        Ok(Some(event)) => {
                            stall_since = Instant::now();
                            match event {
                                ClientEvent::Config(ConfigStreamEvent::Snapshot {
                                    config, ..
                                }) => {
                                    let _ = events_tx.send(EnvironmentPoolEvent::Config {
                                        environment_id: target.environment_id.clone(),
                                        config,
                                    });
                                }
                                ClientEvent::State(RpcState::Failed(_)) => {
                                    let _ = events_tx.send(EnvironmentPoolEvent::State {
                                        environment_id: target.environment_id.clone(),
                                        state: machine.state.clone(),
                                    });
                                    break;
                                }
                                ClientEvent::State(RpcState::Disconnected) => break,
                                _ => {}
                            }
                        }
                        Ok(None) => {
                            if stall_since.elapsed() > Duration::from_secs(30) {
                                break;
                            }
                        }
                        Err(e @ ConnectionError::Io(_)) | Err(e @ ConnectionError::Protocol(_)) => {
                            let failure = classify_error(&e.to_string());
                            machine.on_failure(failure, now_ms());
                            let _ = events_tx.send(EnvironmentPoolEvent::State {
                                environment_id: target.environment_id.clone(),
                                state: machine.state.clone(),
                            });
                            break;
                        }
                        Err(e) => {
                            let failure = classify_error(&e.to_string());
                            machine.on_failure(failure, now_ms());
                            let _ = events_tx.send(EnvironmentPoolEvent::State {
                                environment_id: target.environment_id.clone(),
                                state: machine.state.clone(),
                            });
                            break;
                        }
                    }
                }
                if machine.state.phase == SupervisorConnectionPhase::Blocked {
                    return;
                }
                retry_at = Some(Instant::now() + retry_delay(attempt));
                attempt += 1;
            }
            Err(message) => {
                let failure = classify_error(&message);
                machine.on_failure(failure, now_ms());
                let _ = events_tx.send(EnvironmentPoolEvent::State {
                    environment_id: target.environment_id.clone(),
                    state: machine.state.clone(),
                });
                if machine.state.phase == SupervisorConnectionPhase::Blocked {
                    return;
                }
                retry_at = Some(Instant::now() + retry_delay(attempt));
                attempt += 1;
            }
        }
    }
}

fn connect_once(target: &DialableEnvironment) -> Result<Connection, String> {
    let creds = mint_ws_ticket(&target.http_base_url, &target.credential)
        .map_err(|e| format!("换票失败: {e}"))?;
    let url = format!(
        "{}&wsTicket={}",
        t3_protocol::ws_url(&target.ws_base_url, false, 1),
        creds.ws_ticket
    );
    let mut conn = Connection::connect(&url).map_err(|e| e.to_string())?;
    conn.start_subscriptions(&Cursor::default())
        .map_err(|e| e.to_string())?;
    Ok(conn)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn machine_transitions_follow_upstream_backoff_and_blocked_states() {
        let mut machine = EnvironmentSupervisorMachine::new("env-1");
        assert_eq!(machine.state.phase, SupervisorConnectionPhase::Available);
        assert!(machine.set_desired(true, NetworkStatus::Online));
        assert_eq!(machine.generation, 1);
        machine.on_connecting(ConnectionAttemptStage::Preparing);
        assert_eq!(machine.state.phase, SupervisorConnectionPhase::Connecting);

        machine.on_failure(
            ConnectionAttemptError::Transient(ConnectionTransientError {
                reason: ConnectionTransientReason::Transport,
                detail: "connection refused".into(),
                trace_id: None,
                verification_code: None,
                hop: None,
                via: None,
                failure_cause: None,
                http_status: None,
            }),
            1000,
        );
        assert_eq!(machine.state.phase, SupervisorConnectionPhase::Backoff);
        assert_eq!(machine.state.retry_at, Some(1000 + 1000));
        assert_eq!(machine.state.attempt, 1);

        machine.on_connected();
        assert_eq!(machine.state.phase, SupervisorConnectionPhase::Connected);
        assert_eq!(machine.state.retry_at, None);
        assert!(machine.state.last_failure.is_none());

        machine.on_failure(
            ConnectionAttemptError::Blocked(ConnectionBlockedError {
                reason: ConnectionBlockedReason::Authentication,
                detail: "sign in again".into(),
                trace_id: None,
                hop: None,
                via: None,
                failure_cause: Some(ConnectionFailureCause::SignInMissing),
                http_status: None,
                server_update_required: None,
            }),
            2000,
        );
        assert_eq!(machine.state.phase, SupervisorConnectionPhase::Blocked);
        assert!(machine.state.retry_at.is_none());

        assert!(machine.set_desired(false, NetworkStatus::Online));
        assert_eq!(machine.state.phase, SupervisorConnectionPhase::Available);
        assert!(!machine.set_desired(false, NetworkStatus::Online));
    }

    #[test]
    fn dialable_environment_requires_enabled_bearer_profile_and_credential() {
        let mut doc = ConnectionCatalogDocument::default();
        let registration = crate::onboarding::PairingResult {
            environment_id: "env-1".into(),
            label: "Remote".into(),
            http_base_url: "https://remote.example".into(),
            ws_base_url: "wss://remote.example/".into(),
            token: "tok".into(),
        }
        .registration();
        doc.register_connection(&registration);
        let dialable = dialable_environment(&doc, "env-1").unwrap();
        assert_eq!(dialable.environment_id, "env-1");
        assert_eq!(dialable.http_base_url, "https://remote.example");
        assert_eq!(dialable.credential, "tok");

        doc.set_enabled("env-1", false);
        assert!(dialable_environment(&doc, "env-1").is_none());

        doc.set_enabled("env-1", true);
        let mut relay = ConnectionCatalogDocument::default();
        relay
            .targets
            .push(crate::connection::model::ConnectionTarget::relay(
                "env-r", "Cloud",
            ));
        assert!(dialable_environment(&relay, "env-r").is_none());
    }

    #[test]
    fn retry_delay_clamps_at_300s() {
        assert_eq!(retry_delay(0), Duration::from_secs(1));
        assert_eq!(retry_delay(99), Duration::from_secs(300));
    }
}
