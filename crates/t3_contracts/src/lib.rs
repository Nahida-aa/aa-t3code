//! t3code server 契约的 serde 类型（第一版最小启动闭环）。
//!
//! 全部对照 `/home/aa/repos/ade_ls/learn_ls/t3code/packages/contracts/src/` 手写。
//! 仅声明客户端消费的字段，未知字段一律忽略以兼容 server 演进。

#![forbid(unsafe_code)]

pub mod background_activity;
pub mod environment;
pub mod managed_policy;
pub mod model;
pub mod provider;
pub mod provider_setup;
pub mod secret_reference;
pub mod server_settings;
pub mod settings;
pub mod terminal;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// `ExecutionEnvironmentDescriptor`（environment.ts:295）。
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionEnvironmentDescriptor {
    pub environment_id: String,
    pub label: String,
    #[serde(default)]
    pub platform: Value,
    pub server_version: String,
    #[serde(default)]
    pub orchestration_protocol_version: Option<i64>,
    #[serde(default)]
    pub always_on: Option<bool>,
    #[serde(default)]
    pub capabilities: Value,
}

/// `ServerConfig`（server.ts:1216）中客户端启动所需字段。
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerConfig {
    pub environment: ExecutionEnvironmentDescriptor,
    #[serde(default)]
    pub auth: Option<Value>,
    pub cwd: String,
    /// 上游 `server.ts:1238` 的 `availableEditors`：server 启动时探测到的本机编辑器列表。
    #[serde(default)]
    pub available_editors: Vec<String>,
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
    #[serde(default)]
    pub managed_policy: Option<Value>,
}

/// `ServerConfigStreamEvent`（server.ts:1652）的最小子集。
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ConfigStreamEvent {
    Snapshot {
        version: u32,
        config: Box<ServerConfig>,
    },
    CompactSnapshot {
        version: u32,
        config: Value,
    },
    SnapshotUnchanged {
        version: u32,
    },
    /// 上游 `ServerConfigStreamDiscoveryUpdatedEvent`：延迟完成的编辑器/端点探测增量。
    DiscoveryUpdated {
        version: u32,
        payload: Value,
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
    Snapshot {
        snapshot: ShellSnapshot,
        /// 上游 `resolvedRepositoryIdentityRoots`：标记此快照仅为仓库身份元信息增量，
        /// 不替换线程列表、sequence 或项目结构（ShellStream.ts::enrichmentSnapshotItem）。
        #[serde(default)]
        resolved_repository_identity_roots: Option<Vec<String>>,
    },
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

impl ShellStreamItem {
    /// 推进入 shell 游标的 sequence：快照用 `snapshotSequence`，delta/cursor 用自身 `sequence`。
    pub fn cursor_sequence(&self) -> Option<u64> {
        match self {
            Self::Snapshot {
                snapshot,
                resolved_repository_identity_roots,
            } if resolved_repository_identity_roots.is_none() => {
                (snapshot.snapshot_sequence > 0).then_some(snapshot.snapshot_sequence)
            }
            // 元信息增量快照不改变 sequence。
            Self::Snapshot { .. } => None,
            Self::Cursor { sequence } => Some(*sequence),
            Self::Synchronized {
                through_sequence, ..
            } => *through_sequence,
            Self::ProjectUpdated { sequence, .. }
            | Self::ProjectRemoved { sequence, .. }
            | Self::ThreadUpdated { sequence, .. }
            | Self::ThreadPatched { sequence, .. }
            | Self::ThreadRemoved { sequence, .. } => Some(*sequence),
            Self::SnapshotRequired | Self::Other => None,
        }
    }
}

/// `OrchestrationV2ShellSnapshot`：项目与线程列表。
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellSnapshot {
    /// 游标二元组的一半；与 `sequence` 成对持久化，数据库恢复后不能单用 sequence。
    #[serde(default)]
    pub event_log_id: Option<String>,
    /// 快照对应的 shell sequence；小于等于它的增量视为过期。
    #[serde(default)]
    pub snapshot_sequence: u64,
    #[serde(default)]
    pub projects: Vec<Value>,
    #[serde(default)]
    pub threads: Vec<Value>,
    #[serde(default)]
    pub archived_threads: Vec<Value>,
}

/// `GET /api/orchestration/shell` 的两种响应（environmentHttp.ts:752）。
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum HttpShellSnapshotResponse {
    Resumable {
        resumable: bool,
    },
    Snapshot {
        #[serde(default)]
        event_log_id: Option<String>,
        #[serde(default)]
        projects: Vec<Value>,
        #[serde(default)]
        threads: Vec<Value>,
        #[serde(default)]
        archived_threads: Vec<Value>,
        #[serde(default)]
        project_identities: Option<String>,
    },
}

/// `OrchestrationV2ThreadStreamItem`（orchestrationV2.ts:5076）的最小子集。
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all_fields = "camelCase")]
pub enum ThreadStreamItem {
    #[serde(rename = "snapshot")]
    Snapshot {
        #[serde(default)]
        snapshot_sequence: u64,
        #[serde(default)]
        projection: ThreadProjection,
        /// 有界快照的历史游标；`has_more_history` 为 true 时通过 history 分页向左加载。
        #[serde(default)]
        history_cursor: Option<String>,
        #[serde(default)]
        has_more_history: bool,
        #[serde(default)]
        latest_local_turn_ordinal: Option<u64>,
        #[serde(default)]
        history_gap_cursor: Option<String>,
        /// `acceptCompactTurnItems` 时 `projection.turnItems` 省略了可见行的前 N 项，
        /// 客户端解码前须从 `projection.visibleTurnItems` 恢复。
        #[serde(default)]
        turn_items_omit_local_visible: bool,
    },
    #[serde(rename = "synchronized")]
    Synchronized {
        #[serde(default)]
        event_log_id: Option<String>,
    },
    #[serde(rename = "event")]
    Event {
        #[serde(default)]
        sequence: u64,
        #[serde(default)]
        event: Value,
    },
    /// `OrchestrationV2ThreadStreamItem` 的 `text-delta`（orchestrationV2.ts:5018）。
    /// 当前 server 的真实字段是 `target` / `id` / `offset` / `chunk` / `done`；
    /// `message` 与 `plan` 目标还会带 `mirrorItemId` 指向镜像的 turn item。
    #[serde(rename = "text-delta")]
    TextDelta {
        #[serde(default)]
        sequence: u64,
        #[serde(default)]
        target: String,
        #[serde(default)]
        id: String,
        #[serde(default)]
        mirror_item_id: Option<String>,
        #[serde(default)]
        offset: usize,
        #[serde(default)]
        chunk: String,
        #[serde(default)]
        done: Option<bool>,
    },
    #[serde(rename = "cursor")]
    Cursor { sequence: u64 },
    #[serde(rename = "snapshot-required")]
    SnapshotRequired,
    #[serde(other)]
    Other,
}

impl ThreadStreamItem {
    /// 当前线程流游标推进值：快照用 `snapshotSequence`，事件/文本增量/cursor 用自身 `sequence`。
    pub fn cursor_sequence(&self) -> Option<u64> {
        match self {
            Self::Snapshot {
                snapshot_sequence, ..
            } => (*snapshot_sequence > 0).then_some(*snapshot_sequence),
            Self::Event { sequence, .. }
            | Self::TextDelta { sequence, .. }
            | Self::Cursor { sequence } => (*sequence > 0).then_some(*sequence),
            Self::Synchronized { .. } | Self::SnapshotRequired | Self::Other => None,
        }
    }
}

/// `GET /api/orchestration/threads/:threadId` 的响应（environmentHttp.ts:762，
/// `OrchestrationV2ThreadDetailSnapshot`）。冷打开先 HTTP 取快照，再 WS 增量恢复。
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpThreadSnapshot {
    #[serde(default)]
    pub snapshot_sequence: u64,
    #[serde(default)]
    pub event_log_id: Option<String>,
    #[serde(default)]
    pub projection: ThreadProjection,
    #[serde(default)]
    pub history_cursor: Option<String>,
    #[serde(default)]
    pub has_more_history: bool,
    #[serde(default)]
    pub latest_local_turn_ordinal: Option<u64>,
    #[serde(default)]
    pub history_gap_cursor: Option<String>,
    #[serde(default)]
    pub turn_items_omit_local_visible: bool,
}

/// `GET /api/orchestration/threads/:threadId/history?cursor=...` 的响应
/// （`OrchestrationV2ThreadHistoryPage`，orchestrationV2.ts:5015）。
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadHistoryPage {
    #[serde(default)]
    pub snapshot_sequence: u64,
    #[serde(default)]
    pub items: Vec<ProjectedTurnItem>,
    #[serde(default)]
    pub next_cursor: Option<String>,
    #[serde(default)]
    pub has_more_history: bool,
    #[serde(default)]
    pub subagents: Vec<Value>,
    #[serde(default)]
    pub messages: Vec<Value>,
}

/// `OrchestrationV2ThreadProjection` 中时间线渲染所需部分。
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadProjection {
    #[serde(default)]
    pub thread: Value,
    #[serde(default)]
    pub visible_turn_items: Vec<ProjectedTurnItem>,
    /// `compactTurnItems` 时前 N 个可见行对应的 `turnItems` 被省略，须按
    /// `boundedSnapshotProjection` 从 `visibleTurnItems` 恢复（顺序与 identity 对齐）。
    #[serde(default)]
    pub turn_items: Vec<Value>,
}

/// `OrchestrationV2ProjectedTurnItem`（orchestrationV2.ts:2588）。
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectedTurnItem {
    #[serde(default)]
    pub position: u64,
    #[serde(default)]
    pub visibility: String,
    #[serde(default)]
    pub source_item_id: String,
    /// 上游 `WorkLogEntry.createdAt`（毫秒 Unix 时间，UI 计时用；缺失时不显示计时）。
    #[serde(default)]
    pub created_at_ms: Option<i64>,
    #[serde(default)]
    pub item: TurnItem,
}

/// 上游 `ChatAttachment`（chatAttachment.ts:237）的 UI 相关子集。
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ChatAttachment {
    Image {
        #[serde(default)]
        id: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        mime_type: String,
        #[serde(default)]
        size_bytes: u64,
    },
    File {
        #[serde(default)]
        id: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        mime_type: String,
        #[serde(default)]
        size_bytes: u64,
    },
    /// 未来服务端新增的附件类型以不可变行呈现，不丢弃。
    #[serde(other)]
    Other,
}

/// `OrchestrationV2TurnItem` 的 UI 相关子集（orchestrationV2.ts:2284）。
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub enum TurnItem {
    #[serde(rename = "user_message")]
    UserMessage {
        #[serde(default)]
        text: String,
        /// 上游 `OrchestrationV2UserMessage.attachments`（`ChatAttachment`）。
        #[serde(default)]
        attachments: Vec<ChatAttachment>,
        /// 上游 `inputIntent`（`"steer"` 时用 steer 标签替代普通发送者标签）。
        #[serde(default)]
        input_intent: Option<String>,
    },
    #[serde(rename = "assistant_message")]
    AssistantMessage {
        #[serde(default)]
        message_id: String,
        #[serde(default)]
        text: String,
        #[serde(default)]
        streaming: bool,
    },
    #[serde(rename = "reasoning")]
    Reasoning {
        #[serde(default)]
        text: String,
        #[serde(default)]
        streaming: bool,
    },
    #[serde(rename = "proposed_plan")]
    ProposedPlan {
        #[serde(default)]
        plan_id: String,
        #[serde(default)]
        markdown: String,
        #[serde(default)]
        streaming: bool,
    },
    #[serde(rename = "todo_list")]
    TodoList {
        #[serde(default)]
        steps: Vec<Value>,
    },
    #[serde(rename = "file_change")]
    FileChange {
        #[serde(default)]
        file_name: String,
        #[serde(default)]
        additions: Option<u64>,
        #[serde(default)]
        deletions: Option<u64>,
        #[serde(default)]
        diff_str: Option<String>,
    },
    #[serde(rename = "command_execution")]
    CommandExecution {
        #[serde(default)]
        input: String,
    },
    #[serde(rename = "notification")]
    Notification {
        /// 上游 `OrchestrationV2Notification.summary`（orchestrationV2.ts:1817）。
        #[serde(default)]
        summary: String,
        #[serde(default)]
        detail: Option<String>,
        /// 旧版 `title`/`body` 字段（生产 server 会带 `title: null`）。
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        body: Option<String>,
    },
    #[serde(rename = "system_notice")]
    SystemNotice {
        #[serde(default)]
        message: String,
        #[serde(default)]
        level: String,
    },
    #[serde(rename = "error")]
    Error {
        #[serde(default)]
        title: String,
        #[serde(default)]
        message: String,
        #[serde(default)]
        failure: Value,
    },
    #[serde(other)]
    #[default]
    Other,
}

impl TurnItem {
    pub fn user_message(text: impl Into<String>) -> Self {
        Self::UserMessage {
            text: text.into(),
            attachments: Vec::new(),
            input_intent: None,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::UserMessage { .. } => "USER",
            Self::AssistantMessage { .. } => "ASSISTANT",
            Self::Reasoning { .. } => "REASONING",
            Self::ProposedPlan { .. } => "PLAN",
            Self::TodoList { .. } => "TODO",
            Self::FileChange { .. } => "FILE CHANGE",
            Self::CommandExecution { .. } => "COMMAND",
            Self::Notification { .. } => "NOTICE",
            Self::SystemNotice { .. } => "SYSTEM",
            Self::Error { .. } => "ERROR",
            Self::Other => "ITEM",
        }
    }

    pub fn body(&self) -> &str {
        match self {
            Self::UserMessage { text, .. }
            | Self::AssistantMessage { text, .. }
            | Self::Reasoning { text, .. }
            | Self::ProposedPlan { markdown: text, .. } => text.as_str(),
            Self::FileChange { file_name, .. } => file_name.as_str(),
            Self::CommandExecution { input } => input.as_str(),
            Self::Notification { detail, body, .. } => {
                detail.as_deref().or(body.as_deref()).unwrap_or("")
            }
            Self::SystemNotice { message: body, .. } => body.as_str(),
            Self::Error {
                title,
                message,
                failure,
            } => {
                let detail = failure
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if !detail.is_empty() {
                    detail
                } else if !message.is_empty() {
                    message.as_str()
                } else {
                    title.as_str()
                }
            }
            Self::TodoList { .. } | Self::Other => "",
        }
    }

    /// 实时流事件里未知/空类型不进入时间线，避免出现空白卡片。
    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Other)
    }

    pub fn stop_streaming(&mut self) {
        match self {
            Self::AssistantMessage { streaming, .. }
            | Self::Reasoning { streaming, .. }
            | Self::ProposedPlan { streaming, .. } => *streaming = false,
            _ => {}
        }
    }

    /// 把时间线条目渲染成 markdown，供 `rune_kit::Markdown` 显示。
    /// `FileChange` 用 diff fence 让 `rune-kit` 复用其 diff 高亮。
    pub fn markdown(&self) -> String {
        match self {
            Self::UserMessage { text, .. } | Self::AssistantMessage { text, .. } => text.clone(),
            Self::ProposedPlan { markdown: text, .. } => text.clone(),
            Self::Reasoning { text, .. } if !text.trim().is_empty() => {
                format!("> {}\n", text.trim().replace('\n', "\n> "))
            }
            Self::Reasoning { .. } => String::new(),
            Self::TodoList { steps } => steps
                .iter()
                .filter_map(|s| {
                    let text = s.get("text").and_then(|v| v.as_str())?;
                    let done = s
                        .get("completed")
                        .or_else(|| s.get("done"))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    Some(format!("- [{}] {text}", if done { "x" } else { " " }))
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Self::FileChange {
                file_name,
                additions,
                deletions,
                diff_str,
            } => {
                let mut out = format!("**{}**", file_name);
                if additions.is_some() || deletions.is_some() {
                    out.push_str(&format!(
                        " (+{} / -{})",
                        additions.unwrap_or(0),
                        deletions.unwrap_or(0)
                    ));
                }
                if let Some(diff) = diff_str.as_deref().filter(|d| !d.trim().is_empty()) {
                    out.push_str(&format!("\n\n```diff\n{diff}\n```"));
                }
                out
            }
            Self::CommandExecution { input } => {
                if input.trim().is_empty() {
                    String::new()
                } else {
                    format!("```sh\n{input}\n```")
                }
            }
            Self::Notification {
                summary,
                detail,
                title,
                body,
            } => {
                let heading = title
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| (!summary.trim().is_empty()).then_some(summary.as_str()));
                let text = detail
                    .as_deref()
                    .or(body.as_deref())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("");
                match heading {
                    Some(heading) if !text.is_empty() => {
                        format!("**{heading}**\n\n{text}")
                    }
                    Some(heading) => format!("**{heading}**"),
                    None => text.to_owned(),
                }
            }
            Self::SystemNotice { message, .. } => message.clone(),
            Self::Error {
                title,
                message,
                failure,
            } => {
                let detail = failure
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or(message.as_str());
                match (title.trim().is_empty(), detail.trim().is_empty()) {
                    (false, false) => format!("**{title}**\n\n{detail}"),
                    (false, true) => format!("**{title}**"),
                    (true, false) => detail.to_owned(),
                    (true, true) => String::new(),
                }
            }
            Self::Other => String::new(),
        }
    }
}

/// `OrchestrationV2SubscribeShellInput`（orchestrationV2.ts:4751）。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscribeShellInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_log_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after_sequence: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub http_snapshot_fallback: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_completion_marker: Option<bool>,
}

/// `OrchestrationV2SubscribeThreadInput`（orchestrationV2.ts:4902）。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscribeThreadInput {
    pub thread_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_log_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after_sequence: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept_text_deltas: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_completion_marker: Option<bool>,
    /// 紧凑 id 表：server 把 `id`/`*Id`/`*Ids` 替换为 `ids` 数组下标，客户端展开。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept_compact_ids: Option<bool>,
    /// 去重正文：server 清空与记录重复的 turn item 正文并加 `*Omitted`，客户端按记录恢复。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept_deduped_bodies: Option<bool>,
    /// 紧凑正文：已结束的 reasoning 只发送预览、checkpoint 省略文件，细节视图按需拉取。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept_compact_item_bodies: Option<bool>,
    /// 有界快照：server 仅发送时间线尾部窗口，客户端通过 history 分页按需向前加载。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept_bounded_snapshot: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept_deferred_work: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept_deferred_turns: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept_compact_turn_items: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept_pruned_off_window_messages: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept_history_gap: Option<bool>,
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
            matches!(snap, ShellStreamItem::Snapshot { snapshot, resolved_repository_identity_roots: None } if snapshot.projects.len() == 1)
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

    #[test]
    fn subscribe_inputs_and_http_snapshot_parse() {
        let input = SubscribeShellInput {
            event_log_id: Some("log-1".into()),
            after_sequence: Some(42),
            http_snapshot_fallback: Some(true),
            request_completion_marker: Some(true),
        };
        let value = serde_json::to_value(&input).unwrap();
        assert_eq!(value["afterSequence"], 42);
        assert_eq!(value["requestCompletionMarker"], true);
        assert_eq!(value["httpSnapshotFallback"], true);

        let resumable: HttpShellSnapshotResponse =
            serde_json::from_value(serde_json::json!({"resumable": true})).unwrap();
        assert!(matches!(
            resumable,
            HttpShellSnapshotResponse::Resumable { .. }
        ));

        let snap: HttpShellSnapshotResponse = serde_json::from_value(serde_json::json!({
            "eventLogId": "log-1",
            "projects": [{"id": "p1"}],
            "threads": []
        }))
        .unwrap();
        assert!(matches!(snap, HttpShellSnapshotResponse::Snapshot { .. }));
    }

    #[test]
    fn thread_snapshot_projection_parses() {
        let item: ThreadStreamItem = serde_json::from_value(serde_json::json!({
            "kind": "snapshot",
            "snapshotSequence": 3,
            "projection": {
                "thread": { "id": "t1", "title": "Demo" },
                "visibleTurnItems": [
                    {
                        "position": 0,
                        "visibility": "local",
                        "sourceThreadId": "t1",
                        "sourceItemId": "i1",
                        "item": { "type": "user_message", "text": "hello" }
                    },
                    {
                        "position": 1,
                        "visibility": "local",
                        "sourceThreadId": "t1",
                        "sourceItemId": "i2",
                        "item": { "type": "file_change", "fileName": "src/main.rs", "additions": 3 }
                    }
                ]
            }
        }))
        .unwrap();
        let ThreadStreamItem::Snapshot { projection, .. } = item else {
            panic!("expected snapshot");
        };
        assert_eq!(projection.visible_turn_items.len(), 2);
        assert_eq!(projection.visible_turn_items[0].item.label(), "USER");
        assert_eq!(projection.visible_turn_items[0].item.body(), "hello");
        assert_eq!(projection.visible_turn_items[1].item.label(), "FILE CHANGE");
        assert_eq!(projection.visible_turn_items[1].item.body(), "src/main.rs");
    }

    #[test]
    fn notification_turn_item_with_null_title_decodes() {
        let item: ThreadStreamItem = serde_json::from_value(serde_json::json!({
            "kind": "snapshot",
            "snapshotSequence": 123,
            "projection": {
                "visibleTurnItems": [{
                    "position": 1,
                    "visibility": "visible",
                    "sourceItemId": "n1",
                    "item": {
                        "type": "notification",
                        "title": null,
                        "summary": "Command finished",
                        "detail": "cargo check",
                        "outcome": "completed",
                        "source": {"kind": "background_command"}
                    }
                }]
            }
        }))
        .unwrap();
        let ThreadStreamItem::Snapshot { projection, .. } = item else {
            panic!("expected snapshot");
        };
        assert_eq!(projection.visible_turn_items.len(), 1);
        assert_eq!(projection.visible_turn_items[0].item.body(), "cargo check");
        assert!(
            projection.visible_turn_items[0]
                .item
                .markdown()
                .contains("Command finished")
        );
    }

    #[test]
    fn turn_item_markdown_renders_diff_and_rich_cards() {
        let diff: TurnItem = serde_json::from_value(serde_json::json!({
            "type": "file_change",
            "fileName": "src/main.rs",
            "additions": 2,
            "deletions": 1,
            "diffStr": "+let x = 1;\n-old"
        }))
        .unwrap();
        let md = diff.markdown();
        assert!(md.contains("**src/main.rs** (+2 / -1)"));
        assert!(md.contains("```diff\n+let x = 1;\n-old\n```"));

        let todo: TurnItem = serde_json::from_value(serde_json::json!({
            "type": "todo_list",
            "steps": [
                {"text": "done", "completed": true},
                {"text": "pending", "completed": false}
            ]
        }))
        .unwrap();
        assert_eq!(todo.markdown(), "- [x] done\n- [ ] pending");

        let cmd: TurnItem = serde_json::from_value(
            serde_json::json!({"type": "command_execution", "input": "cargo test"}),
        )
        .unwrap();
        assert_eq!(cmd.markdown(), "```sh\ncargo test\n```");

        let reasoning: TurnItem = serde_json::from_value(serde_json::json!({
            "type": "reasoning",
            "text": "line1\nline2"
        }))
        .unwrap();
        assert_eq!(reasoning.markdown(), "> line1\n> line2\n");

        let notice: TurnItem = serde_json::from_value(serde_json::json!({
            "type": "system_notice",
            "message": "context compacted",
            "level": "info"
        }))
        .unwrap();
        assert_eq!(notice.label(), "SYSTEM");
        assert_eq!(notice.markdown(), "context compacted");
        assert!(notice.is_known());

        let error: TurnItem = serde_json::from_value(serde_json::json!({
            "type": "error",
            "title": "Provider failed",
            "failure": { "message": "rate limited" }
        }))
        .unwrap();
        assert_eq!(error.label(), "ERROR");
        assert_eq!(error.body(), "rate limited");
        assert_eq!(error.markdown(), "**Provider failed**\n\nrate limited");
        assert!(error.is_known());
        assert!(!TurnItem::Other.is_known());
    }

    #[test]
    fn shell_snapshot_sequence_and_text_delta_wire_fields_parse() {
        let snap: ShellStreamItem = serde_json::from_value(serde_json::json!({
            "kind": "snapshot",
            "snapshot": {
                "eventLogId": "log-1",
                "snapshotSequence": 355,
                "projects": [],
                "threads": [],
                "archivedThreads": []
            }
        }))
        .unwrap();
        assert_eq!(snap.cursor_sequence(), Some(355));
        let ShellStreamItem::Snapshot {
            snapshot,
            resolved_repository_identity_roots: None,
        } = snap
        else {
            panic!("expected snapshot");
        };
        assert_eq!(snapshot.snapshot_sequence, 355);

        let enrichment: ShellStreamItem = serde_json::from_value(serde_json::json!({
            "kind": "snapshot",
            "snapshot": {
                "eventLogId": "log-1",
                "snapshotSequence": 355,
                "projects": [],
                "threads": [],
                "archivedThreads": []
            },
            "resolvedRepositoryIdentityRoots": ["/repo/alpha"]
        }))
        .unwrap();
        assert_eq!(enrichment.cursor_sequence(), None);
        let ShellStreamItem::Snapshot {
            resolved_repository_identity_roots: Some(roots),
            ..
        } = enrichment
        else {
            panic!("expected enrichment snapshot");
        };
        assert_eq!(roots, vec!["/repo/alpha"]);

        let delta: ThreadStreamItem = serde_json::from_value(serde_json::json!({
            "kind": "text-delta",
            "sequence": 356,
            "target": "message",
            "id": "msg-1",
            "mirrorItemId": "item-1",
            "offset": 12,
            "chunk": " more",
            "done": true
        }))
        .unwrap();
        match delta {
            ThreadStreamItem::TextDelta {
                target,
                id,
                mirror_item_id,
                offset,
                chunk,
                done,
                ..
            } => {
                assert_eq!(target, "message");
                assert_eq!(id, "msg-1");
                assert_eq!(mirror_item_id.as_deref(), Some("item-1"));
                assert_eq!(offset, 12);
                assert_eq!(chunk, " more");
                assert_eq!(done, Some(true));
            }
            other => panic!("unexpected: {other:?}"),
        }

        let patched: ShellStreamItem = serde_json::from_value(serde_json::json!({
            "kind": "thread.patched",
            "sequence": 357,
            "location": "active",
            "threadId": "t1",
            "patch": { "status": "failed" }
        }))
        .unwrap();
        assert_eq!(patched.cursor_sequence(), Some(357));
        assert_eq!(ShellStreamItem::SnapshotRequired.cursor_sequence(), None);
    }

    #[test]
    fn server_config_decodes_available_editors() {
        let config: ServerConfig = serde_json::from_value(serde_json::json!({
            "environment": {
                "environmentId": "local",
                "label": "Local",
                "serverVersion": "0.1.18",
                "platform": { "os": "linux", "arch": "x64" }
            },
            "cwd": "/repo",
            "availableEditors": ["cursor", "vscode", "file-manager"]
        }))
        .unwrap();
        assert_eq!(
            config.available_editors,
            ["cursor", "vscode", "file-manager"]
        );

        let minimal: ServerConfig = serde_json::from_value(serde_json::json!({
            "environment": {
                "environmentId": "local",
                "label": "Local",
                "serverVersion": "0.1.18",
                "platform": { "os": "linux", "arch": "x64" }
            },
            "cwd": "/repo"
        }))
        .unwrap();
        assert!(minimal.available_editors.is_empty());
    }

    #[test]
    fn config_stream_decodes_discovery_updated_editors() {
        let event: ConfigStreamEvent = serde_json::from_value(serde_json::json!({
            "version": 1,
            "type": "discoveryUpdated",
            "payload": { "availableEditors": ["vscode", "file-manager"] }
        }))
        .unwrap();
        match event {
            ConfigStreamEvent::DiscoveryUpdated { version, payload } => {
                assert_eq!(version, 1);
                assert_eq!(
                    payload["availableEditors"],
                    serde_json::json!(["vscode", "file-manager"])
                );
            }
            other => panic!("unexpected: {other:?}"),
        }
    }
}
