//! t3code server 契约的 serde 类型（第一版最小启动闭环）。
//!
//! 全部对照 `/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/` 手写。
//! 仅声明客户端消费的字段，未知字段一律忽略以兼容 server 演进。

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// `ExecutionEnvironmentDescriptor`（environment.ts:295）。
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionEnvironmentDescriptor {
    pub environment_id: String,
    pub label: String,
    pub platform: String,
    pub server_version: String,
    #[serde(default)]
    pub orchestration_protocol_version: Option<i64>,
    #[serde(default)]
    pub always_on: Option<bool>,
    #[serde(default)]
    pub capabilities: Value,
}

/// `ServerConfig`（server.ts:1216）中客户端启动所需字段。
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerConfig {
    pub environment: ExecutionEnvironmentDescriptor,
    #[serde(default)]
    pub auth: Option<Value>,
    pub cwd: String,
    #[serde(default)]
    pub hostname: Option<String>,
    #[serde(default)]
    pub home_directory: Option<String>,
    #[serde(default)]
    pub providers: Option<Value>,
    #[serde(default)]
    pub settings: Option<Value>,
    #[serde(default)]
    pub feature_flags: Option<Value>,
}

/// `ServerConfigStreamEvent`（server.ts:1652）的最小子集。
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ConfigStreamEvent {
    Snapshot {
        version: u32,
        config: ServerConfig,
    },
    CompactSnapshot {
        version: u32,
        config: Value,
    },
    SnapshotUnchanged {
        version: u32,
    },
    #[serde(other)]
    Other,
}

/// `OrchestrationV2ShellStreamItem`（orchestrationV2.ts:3229）的最小子集。
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all_fields = "camelCase")]
pub enum ShellStreamItem {
    #[serde(rename = "synchronized")]
    Synchronized {
        #[serde(default)]
        event_log_id: Option<String>,
        #[serde(default)]
        through_sequence: Option<u64>,
    },
    #[serde(rename = "snapshot-required")]
    SnapshotRequired,
    #[serde(rename = "cursor")]
    Cursor { sequence: u64 },
    #[serde(rename = "snapshot")]
    Snapshot { snapshot: ShellSnapshot },
    #[serde(rename = "project.updated")]
    ProjectUpdated { sequence: u64, project: Value },
    #[serde(rename = "project.removed")]
    ProjectRemoved { sequence: u64, project_id: String },
    #[serde(rename = "thread.updated")]
    ThreadUpdated {
        sequence: u64,
        location: String,
        thread: Value,
    },
    #[serde(rename = "thread.patched")]
    ThreadPatched {
        sequence: u64,
        location: String,
        thread_id: String,
        patch: Value,
    },
    #[serde(rename = "thread.removed")]
    ThreadRemoved {
        sequence: u64,
        location: String,
        thread_id: String,
        #[serde(default)]
        deleted: Option<bool>,
    },
    #[serde(other)]
    Other,
}

/// `OrchestrationV2ShellSnapshot`：项目与线程列表。
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellSnapshot {
    #[serde(default)]
    pub projects: Vec<Value>,
    #[serde(default)]
    pub threads: Vec<Value>,
    #[serde(default)]
    pub archived_threads: Vec<Value>,
}

/// `dispatchCommand` 输入（orchestrationV2.ts）。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchCommandInput {
    pub command_id: String,
    pub command: Value,
}

/// `dispatchCommand` 返回。
#[derive(Clone, Debug, Deserialize)]
pub struct DispatchCommandResult {
    pub sequence: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_snapshot_parses() {
        let json = serde_json::json!({
            "version": 1,
            "type": "snapshot",
            "config": {
                "environment": {
                    "environmentId": "env-1",
                    "label": "local",
                    "platform": "linux",
                    "serverVersion": "1.0.0",
                    "orchestrationProtocolVersion": 2
                },
                "cwd": "/home/aa",
                "unknownFutureField": 42
            }
        });
        let event: ConfigStreamEvent = serde_json::from_value(json).unwrap();
        match event {
            ConfigStreamEvent::Snapshot { config, .. } => {
                assert_eq!(config.environment.environment_id, "env-1");
                assert_eq!(config.cwd, "/home/aa");
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn shell_snapshot_and_delta_parse() {
        let snap: ShellStreamItem = serde_json::from_value(serde_json::json!({
            "kind": "snapshot",
            "snapshot": { "projects": [{"id": "p1"}], "threads": [] }
        }))
        .unwrap();
        assert!(
            matches!(snap, ShellStreamItem::Snapshot { snapshot } if snapshot.projects.len() == 1)
        );

        let removed: ShellStreamItem = serde_json::from_value(serde_json::json!({
            "kind": "thread.removed",
            "sequence": 7,
            "location": "active",
            "threadId": "t1",
            "deleted": true
        }))
        .unwrap();
        assert!(matches!(
            removed,
            ShellStreamItem::ThreadRemoved {
                deleted: Some(true),
                ..
            }
        ));
    }
}
