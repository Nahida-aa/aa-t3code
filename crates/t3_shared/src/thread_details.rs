//! 线程详情面板的纯逻辑与数据派生（对齐上游 `apps/web/src/components/chat/threadDetailsItems.ts`
//! 与 `ThreadDetailsPanel.tsx` / `ThreadDetailsPrRows.tsx` / `ThreadDetailsIssueRows.tsx`）。
//!
//! 不依赖 Rune：可见性/排序状态由 `UiPrefs` 持久化，数据行从 `OrchestrationV2AppThread`
//! 的 shell JSON 派生，桌面/web/CLI 共用同一套规则。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 对齐上游 `threadDetailsCardLayout.ts` 与 `chatCanvasLayout.ts` / `index.css` 的常量。
pub const THREAD_DETAILS_CARD_GAP: f32 = 12.0;
pub const DETAILS_CARD_CLEARANCE: f32 = 32.0;
pub const THREAD_DETAILS_PANEL_WIDTH: f32 = 280.0;
pub const MIN_CHAT_WIDTH: f32 = 640.0;
pub const MIN_CARD_HEIGHT: f32 = 160.0;
pub const CHAT_PADDING: f32 = 12.0;

/// 上游 `resolveThreadDetailsCardLayout` 的返回：内联卡片在聊天容器中的绝对位置。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadDetailsCardPlacement {
    pub x: f32,
    pub right: f32,
    pub width: f32,
    pub y: f32,
    pub height: f32,
}

/// 对齐上游 `resolveThreadDetailsCardLayout`：宽度不足时返回 `None`，切到 popover 模式。
pub fn resolve_thread_details_card_layout(
    container_width: f32,
    container_height: f32,
) -> Option<ThreadDetailsCardPlacement> {
    let gap = THREAD_DETAILS_CARD_GAP;
    let width = THREAD_DETAILS_PANEL_WIDTH;
    let padding = CHAT_PADDING;
    if container_width - width - gap - DETAILS_CARD_CLEARANCE - padding < MIN_CHAT_WIDTH {
        return None;
    }
    let y = gap;
    let height = container_height - y - gap;
    if height < MIN_CARD_HEIGHT {
        return None;
    }
    Some(ThreadDetailsCardPlacement {
        x: container_width - width - gap,
        right: gap,
        width,
        y,
        height,
    })
}

/// 上游 `rightPanelStore.ts` 的 `ThreadPanelVisibility`：默认内联打开、popover 关闭。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThreadPanelVisibility {
    pub inline_open: bool,
    pub popover_open: bool,
}

impl ThreadPanelVisibility {
    pub const DEFAULT: Self = Self {
        inline_open: true,
        popover_open: false,
    };

    pub fn for_mode(self, inline: bool) -> bool {
        if inline {
            self.inline_open
        } else {
            self.popover_open
        }
    }

    pub fn with_mode(self, inline: bool, open: bool) -> Self {
        if inline {
            Self {
                inline_open: open,
                ..self
            }
        } else {
            Self {
                popover_open: open,
                ..self
            }
        }
    }

    /// 上游 `ThreadDetailsCard.tsx:99-104`：从 popover 切回 inline 时把打开态迁移过去。
    pub fn migrate_to_inline(self) -> Self {
        if self.popover_open && !self.inline_open {
            Self {
                inline_open: true,
                popover_open: false,
            }
        } else {
            self
        }
    }
}

/// 对齐上游 `THREAD_DETAILS_ITEMS` 的 id 与默认可见性；id 已存进设置，永不重命名。
pub const THREAD_DETAILS_ITEMS: &[(&str, &str, bool)] = &[
    ("environment", "Environment", true),
    ("workspace", "Local checkout or worktree", true),
    ("openIn", "Open in editor", true),
    ("scripts", "Project scripts", true),
    ("branch", "Branch and pull request", true),
    ("gitActions", "Git actions", false),
    ("repositories", "Repositories", true),
    ("changes", "Changes", true),
    ("servers", "Servers", true),
    ("automations", "Automations", true),
    ("lineage", "Lineage", true),
    ("sideChats", "Side chats", true),
    ("tasks", "Agent tasks", false),
    ("usage", "Usage limits", false),
    ("context", "Context window", false),
    ("machineLoad", "Machine load", false),
];

/// 上游 `resolveThreadDetailsVisibility` 的纯模型：仅存储与默认不同的选择。
pub type ThreadDetailsItemVisibility = BTreeMap<String, bool>;

/// 对齐上游 `THREAD_DETAILS_BLOCKS` 的默认顺序与分组。
pub const THREAD_DETAILS_BLOCKS: &[(&str, Option<&str>)] = &[
    ("environment", Some("workspace")),
    ("workspace", Some("workspace")),
    ("openIn", Some("workspace")),
    ("scripts", Some("workspace")),
    ("branch", Some("versionControl")),
    ("git", Some("versionControl")),
    ("repositories", Some("versionControl")),
    ("servers", None),
    ("automations", None),
    ("relationships", None),
    ("tasks", None),
    ("usage", None),
    ("context", None),
    ("machineLoad", None),
];

pub fn default_visibility(id: &str) -> bool {
    THREAD_DETAILS_ITEMS
        .iter()
        .find(|(key, _, _)| *key == id)
        .map(|(_, _, visible)| *visible)
        .unwrap_or(false)
}

pub fn is_visible(items: &ThreadDetailsItemVisibility, id: &str) -> bool {
    items
        .get(id)
        .copied()
        .unwrap_or_else(|| default_visibility(id))
}

/// 上游 `setThreadDetailsItem`：写回时只保留与默认不同的项，避免默认变更被旧设置冻结。
pub fn set_item_visibility(items: &mut ThreadDetailsItemVisibility, id: &str, visible: bool) {
    if visible == default_visibility(id) {
        items.remove(id);
    } else {
        items.insert(id.to_owned(), visible);
    }
}

pub fn is_default_visibility(items: &ThreadDetailsItemVisibility) -> bool {
    THREAD_DETAILS_ITEMS
        .iter()
        .all(|(id, _, default)| items.get(*id).copied().unwrap_or(*default) == *default)
}

/// 对齐上游 `resolveThreadDetailsOrder`：保存的顺序在前，新增块插在默认前驱之后。
pub fn resolve_order(saved: &[String]) -> Vec<&'static str> {
    let mut order: Vec<&'static str> = Vec::new();
    for id in saved {
        if let Some((block, _)) = THREAD_DETAILS_BLOCKS
            .iter()
            .find(|(block, _)| *block == id.as_str())
            && !order.contains(block)
        {
            order.push(block);
        }
    }
    for (index, (id, _)) in THREAD_DETAILS_BLOCKS.iter().enumerate() {
        if order.contains(id) {
            continue;
        }
        let insert_at = index
            .checked_sub(1)
            .and_then(|prev| {
                order
                    .iter()
                    .position(|b| *b == THREAD_DETAILS_BLOCKS[prev].0)
            })
            .map(|pos| pos + 1)
            .unwrap_or(0);
        order.insert(insert_at, id);
    }
    order
}

pub fn is_default_order(saved: &[String]) -> bool {
    saved.is_empty()
        || saved.len() == THREAD_DETAILS_BLOCKS.len()
            && saved
                .iter()
                .zip(THREAD_DETAILS_BLOCKS.iter())
                .all(|(saved, (id, _))| saved == id)
}

fn json_str(value: &serde_json::Value, key: &str) -> Option<String> {
    let s = value.get(key)?.as_str()?.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

fn json_u64(value: &serde_json::Value, key: &str) -> Option<u64> {
    value.get(key)?.as_u64()
}

/// 从 `OrchestrationV2AppThread` 的 shell JSON 派生线程详情面板所需数据。
/// 缺失字段（旧 server / 尚未关联）一律为 `None`，面板只渲染有真实数据的行。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadDetailsData {
    pub provider_instance_id: Option<String>,
    pub model: Option<String>,
    pub branch: Option<String>,
    pub worktree_path: Option<String>,
    pub linked_pull_request: Option<LinkedPullRequest>,
    pub pull_requests: Vec<LinkedPullRequest>,
    pub issues: Vec<LinkedIssue>,
    pub lineage_relationship: Option<String>,
    pub launched_from: Option<String>,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedPullRequest {
    pub number: u64,
    pub repository: String,
    pub title: Option<String>,
    pub state: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedIssue {
    pub display_key: String,
    pub title: String,
    pub tracker: Option<String>,
    pub scope: Option<String>,
}

fn parse_pr(value: &serde_json::Value) -> Option<LinkedPullRequest> {
    let number = json_u64(value, "number")?;
    let repository = json_str(value, "repository").unwrap_or_default();
    let snapshot = value.get("snapshot");
    Some(LinkedPullRequest {
        number,
        repository,
        title: snapshot.and_then(|s| json_str(s, "title")),
        state: snapshot.and_then(|s| json_str(s, "state")),
    })
}

fn parse_issue(value: &serde_json::Value) -> Option<LinkedIssue> {
    Some(LinkedIssue {
        display_key: json_str(value, "displayKey")?,
        title: json_str(value, "title").unwrap_or_default(),
        tracker: json_str(value, "tracker"),
        scope: json_str(value, "scope"),
    })
}

fn parse_model_selection(value: Option<&serde_json::Value>) -> Option<String> {
    let value = value?;
    if let Some(s) = value.as_str() {
        return Some(s.to_owned());
    }
    // `ModelSelection` 在上游是 union：字符串或 `{ provider, model, ... }` 结构。
    json_str(value, "model")
        .or_else(|| json_str(value, "slug"))
        .or_else(|| json_str(value, "id"))
}

impl ThreadDetailsData {
    pub fn from_thread_shell(value: &serde_json::Value) -> Self {
        let pull_requests = value
            .get("pullRequests")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(parse_pr).collect())
            .unwrap_or_default();
        let issues = value
            .get("issues")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(parse_issue).collect())
            .unwrap_or_default();
        let tags = value
            .get("tags")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|tag| {
                        tag.as_str()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_owned)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let lineage_relationship = value
            .get("lineage")
            .and_then(|l| json_str(l, "relationshipToParent"));
        let launched_from = value.get("launchedFrom").and_then(|l| {
            json_str(l, "threadId")
                .or_else(|| json_str(l, "providerThreadId"))
                .or_else(|| json_str(l, "nodeId"))
        });
        Self {
            provider_instance_id: json_str(value, "providerInstanceId"),
            model: parse_model_selection(value.get("modelSelection")),
            branch: json_str(value, "branch"),
            worktree_path: json_str(value, "worktreePath"),
            linked_pull_request: value.get("linkedPullRequest").and_then(parse_pr),
            pull_requests,
            issues,
            lineage_relationship,
            launched_from,
            tags,
        }
    }
}

/// 线程详情项可见性/顺序的持久化模型（并入 `UiPrefs`）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThreadDetailsPrefs {
    pub items: ThreadDetailsItemVisibility,
    pub order: Vec<String>,
    /// 每个线程的详情面板可见性（对齐上游 `threadPanelVisibilityByThreadKey`）。
    pub panel_visibility: BTreeMap<String, ThreadPanelVisibility>,
}

impl ThreadDetailsPrefs {
    pub fn validated(self) -> Self {
        Self {
            items: self
                .items
                .into_iter()
                .filter(|(id, _)| THREAD_DETAILS_ITEMS.iter().any(|(key, _, _)| key == id))
                .collect(),
            order: self
                .order
                .into_iter()
                .filter(|id| THREAD_DETAILS_BLOCKS.iter().any(|(block, _)| block == id))
                .collect(),
            panel_visibility: self.panel_visibility,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_layout_auto_fits_only_when_chat_lane_has_minimum_width() {
        // 280 + 12 + 32 + 12 + 640 = 976
        assert!(resolve_thread_details_card_layout(976.0, 700.0).is_some());
        assert!(resolve_thread_details_card_layout(975.0, 700.0).is_none());
        assert!(resolve_thread_details_card_layout(1200.0, 172.0).is_none());
        let placement = resolve_thread_details_card_layout(1200.0, 700.0).unwrap();
        assert_eq!(placement.x, 908.0);
        assert_eq!(placement.right, 12.0);
        assert_eq!(placement.width, 280.0);
        assert_eq!(placement.y, 12.0);
        assert_eq!(placement.height, 676.0);
    }

    #[test]
    fn panel_visibility_defaults_to_inline_open_and_migrates_on_mode_switch() {
        let v = ThreadPanelVisibility::DEFAULT;
        assert!(v.for_mode(true));
        assert!(!v.for_mode(false));
        let popover = v.with_mode(true, false).with_mode(false, true);
        assert_eq!(popover.migrate_to_inline(), ThreadPanelVisibility::DEFAULT);
        let closed = v.with_mode(true, false);
        assert_eq!(closed.migrate_to_inline(), closed);
    }

    #[test]
    fn defaults_match_upstream_thread_details_items() {
        assert_eq!(THREAD_DETAILS_ITEMS.len(), 16);
        assert!(is_visible(&BTreeMap::new(), "environment"));
        assert!(is_visible(&BTreeMap::new(), "branch"));
        assert!(!is_visible(&BTreeMap::new(), "usage"));
        assert!(!is_visible(&BTreeMap::new(), "gitActions"));
    }

    #[test]
    fn set_visibility_only_stores_deviations() {
        let mut items = ThreadDetailsItemVisibility::new();
        set_item_visibility(&mut items, "usage", true);
        assert_eq!(items.get("usage"), Some(&true));
        assert!(!is_default_visibility(&items));
        set_item_visibility(&mut items, "usage", false);
        assert!(items.is_empty());
        assert!(is_default_visibility(&items));
    }

    #[test]
    fn resolve_order_inserts_missing_blocks_after_default_predecessor() {
        let saved = vec!["environment".to_owned(), "usage".to_owned()];
        let order = resolve_order(&saved);
        assert_eq!(order.len(), THREAD_DETAILS_BLOCKS.len());
        assert_eq!(order[0], "environment");
        assert_eq!(
            order,
            vec![
                "environment",
                "workspace",
                "openIn",
                "scripts",
                "branch",
                "git",
                "repositories",
                "servers",
                "automations",
                "relationships",
                "tasks",
                "usage",
                "context",
                "machineLoad",
            ]
        );
        assert!(is_default_order(&[]));
        assert!(!is_default_order(&saved));
    }

    #[test]
    fn extract_real_thread_shell_fields() {
        let raw = serde_json::json!({
            "providerInstanceId": "pi:aimock",
            "modelSelection": { "model": "aimock/mock" },
            "branch": "feat/details",
            "worktreePath": "/home/aa/garuda/feat-details",
            "linkedPullRequest": { "number": 42, "repository": "owner/repo" },
            "pullRequests": [{
                "host": "github.com", "repository": "owner/repo", "number": 42,
                "snapshot": { "state": "open", "title": "Add details" }
            }],
            "issues": [{
                "displayKey": "ENG-7", "title": "Fix panel", "tracker": "linear", "scope": "team"
            }],
            "lineage": { "relationshipToParent": "subagent" },
            "launchedFrom": { "threadId": "thread:parent" },
            "tags": ["ui", "  "]
        });
        let data = ThreadDetailsData::from_thread_shell(&raw);
        assert_eq!(data.provider_instance_id.as_deref(), Some("pi:aimock"));
        assert_eq!(data.model.as_deref(), Some("aimock/mock"));
        assert_eq!(data.branch.as_deref(), Some("feat/details"));
        assert_eq!(
            data.worktree_path.as_deref(),
            Some("/home/aa/garuda/feat-details")
        );
        assert_eq!(
            data.linked_pull_request.as_ref().map(|p| p.number),
            Some(42)
        );
        assert_eq!(data.pull_requests.len(), 1);
        assert_eq!(data.pull_requests[0].title.as_deref(), Some("Add details"));
        assert_eq!(data.issues[0].display_key, "ENG-7");
        assert_eq!(data.lineage_relationship.as_deref(), Some("subagent"));
        assert_eq!(data.launched_from.as_deref(), Some("thread:parent"));
        assert_eq!(data.tags, vec!["ui"]);
    }
}
