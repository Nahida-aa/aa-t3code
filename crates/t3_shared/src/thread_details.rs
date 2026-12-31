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

    /// 上游 `rightPanelStore.ts:562-566`：`inlineOpen && !popoverOpen` 即默认态，不持久化覆写。
    pub fn is_default_override(self) -> bool {
        self == Self::DEFAULT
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

/// 上游 `packages/contracts/src/editor.ts` `EDITORS` 的优先顺序。
/// `usePreferredEditor` 在无本地偏好时取第一个可用的编辑器。
pub const EDITOR_ORDER: &[(&str, &str)] = &[
    ("cursor", "Cursor"),
    ("trae", "Trae"),
    ("kiro", "Kiro"),
    ("vscode", "VS Code"),
    ("vscode-insiders", "VS Code Insiders"),
    ("vscodium", "VSCodium"),
    ("zed", "Zed"),
    ("antigravity", "Antigravity"),
    ("idea", "IntelliJ IDEA"),
    ("aqua", "Aqua"),
    ("clion", "CLion"),
    ("datagrip", "DataGrip"),
    ("dataspell", "DataSpell"),
    ("goland", "GoLand"),
    ("phpstorm", "PhpStorm"),
    ("pycharm", "PyCharm"),
    ("rider", "Rider"),
    ("rubymine", "RubyMine"),
    ("rustrover", "RustRover"),
    ("webstorm", "WebStorm"),
    ("file-manager", "File Manager"),
    ("devin", "Devin"),
];

/// 上游 `editorPreferences.ts:65-74` 的 `usePreferredEditor` 纯逻辑：
/// 上次使用的编辑器若仍可用则沿用，否则取 `EDITOR_ORDER` 中第一个可用项。
pub fn resolve_preferred_editor(
    available: &[String],
    last_editor: Option<&str>,
) -> Option<(&'static str, &'static str)> {
    if let Some(last) = last_editor
        && let Some(entry) = EDITOR_ORDER.iter().find(|(id, _)| *id == last)
        && available.iter().any(|id| id == entry.0)
    {
        return Some(*entry);
    }
    EDITOR_ORDER
        .iter()
        .find(|(id, _)| available.iter().any(|available| available == *id))
        .copied()
}

/// 上游 `openInEditorMenuLabel` / `OpenInPicker.tsx:149-153` 的面板行文案。
pub fn open_in_editor_label(preferred: Option<(&str, &str)>) -> String {
    match preferred {
        Some((_, label)) => format!("Open in {label}"),
        None => "Open in editor".to_owned(),
    }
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

/// 上游 `ThreadDetailsBlocks.tsx:61-67`：相邻同组 block 合成一个 unit，
/// 独立 block（group = None）各自成为一个 unit。
pub fn group_blocks<'a>(shown: impl IntoIterator<Item = &'a str>) -> Vec<Vec<&'static str>> {
    let mut runs: Vec<Vec<&'static str>> = Vec::new();
    for id in shown {
        let Some((block, group)) = THREAD_DETAILS_BLOCKS.iter().find(|(block, _)| *block == id)
        else {
            continue;
        };
        if let Some(last) = runs.last_mut()
            && group.is_some()
            && THREAD_DETAILS_BLOCKS
                .iter()
                .find(|(candidate, _)| *candidate == last[0])
                .and_then(|(_, last_group)| *last_group)
                == *group
        {
            last.push(block);
        } else {
            runs.push(vec![block]);
        }
    }
    runs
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
#[derive(Clone, Debug, Default, PartialEq)]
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
    pub usage_limits: Vec<UsageLimitWindow>,
    pub context_window: Option<ContextWindowData>,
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
        // 用量窗口来自 provider 的 `usageLimits.windows`（对齐上游 `ServerProvider.usageLimits`）。
        let usage_limits = value
            .get("usageLimits")
            .and_then(|limits| limits.get("windows"))
            .and_then(|windows| windows.as_array())
            .map(|arr| arr.iter().filter_map(UsageLimitWindow::from_json).collect())
            .unwrap_or_default();
        let context_window = value
            .get("contextWindow")
            .and_then(ContextWindowData::from_json);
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
            usage_limits,
            context_window,
        }
    }
}

/// 对齐上游 `OrchestrationV2PlanStep`（`orchestrationV2.ts:1874`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskStep {
    pub id: String,
    pub text: String,
    pub status: TaskStepStatus,
    pub duration_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskStepStatus {
    Pending,
    Running,
    Completed,
}

impl TaskStepStatus {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "running" => Some(Self::Running),
            "completed" => Some(Self::Completed),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Running => "Running",
            Self::Completed => "Completed",
        }
    }
}

/// 对齐上游 `formatDuration`（`packages/shared/src/orchestrationTimingCopy.ts:30`）。
pub fn format_duration(duration_ms: u64) -> String {
    if duration_ms < 1_000 {
        return format!("{}ms", duration_ms.max(1));
    }
    if duration_ms < 10_000 {
        let tenths = (duration_ms as f64 / 100.0).round() / 10.0;
        return format!("{}s", tenths);
    }
    let total_seconds = (duration_ms as f64 / 1_000.0).round() as u64;
    if total_seconds < 60 {
        return format!("{total_seconds}s");
    }
    let hours = total_seconds / 3_600;
    let minutes = (total_seconds % 3_600) / 60;
    let seconds = total_seconds % 60;
    if hours == 0 {
        format!("{minutes}m {seconds}s")
    } else if minutes > 0 {
        format!("{hours}h {minutes}m {seconds}s")
    } else if seconds > 0 {
        format!("{hours}h {seconds}s")
    } else {
        format!("{hours}h")
    }
}

/// 最后一个 `todo_list` turn item 的步骤；对齐上游 `findLatestTaskList` 的「取最新列表」。
pub fn latest_task_steps(items: &[t3_contracts::TurnItem]) -> Vec<TaskStep> {
    for item in items.iter().rev() {
        if let t3_contracts::TurnItem::TodoList { steps } = item {
            let parsed: Vec<TaskStep> = steps
                .iter()
                .filter_map(|value| {
                    let id = json_str(value, "id")?;
                    let text = json_str(value, "text")?;
                    let status =
                        json_str(value, "status").and_then(|s| TaskStepStatus::parse(&s))?;
                    let duration_ms = json_u64(value, "durationMs");
                    Some(TaskStep {
                        id,
                        text,
                        status,
                        duration_ms,
                    })
                })
                .collect();
            if !parsed.is_empty() {
                return parsed;
            }
        }
    }
    Vec::new()
}

/// 对齐 `ThreadDetailsTasks`：当前步骤取首个 running，否则首个 pending；全部完成返回 `None`。
pub fn current_task_step(steps: &[TaskStep]) -> Option<&TaskStep> {
    steps
        .iter()
        .find(|step| step.status == TaskStepStatus::Running)
        .or_else(|| {
            steps
                .iter()
                .find(|step| step.status == TaskStepStatus::Pending)
        })
}

/// 对齐 `ThreadDetailsUsage` 的 `limitTone`：剩余 <=10% 为 error，<=20% 为 warning。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageTone {
    Error,
    Warning,
}

pub fn limit_tone(left_percent: i64, ahead: bool) -> Option<UsageTone> {
    if left_percent <= 10 {
        Some(UsageTone::Error)
    } else if left_percent <= 20 || ahead {
        Some(UsageTone::Warning)
    } else {
        None
    }
}

pub fn context_tone(used_percent: i64) -> Option<UsageTone> {
    if used_percent >= 90 {
        Some(UsageTone::Error)
    } else if used_percent >= 80 {
        Some(UsageTone::Warning)
    } else {
        None
    }
}

/// 对齐上游 `usageLimitDisplayPercent(remaining, showUsed)`。
pub fn usage_limit_display_percent(remaining: i64, show_used: bool) -> i64 {
    if show_used {
        100 - remaining
    } else {
        remaining
    }
}

/// 对齐上游 `remainingPercent(window)`：`round(100 - clamp(usedPercent, 0, 100))`。
pub fn usage_limit_remaining_percent(used_percent: i64) -> i64 {
    100 - used_percent.clamp(0, 100)
}

/// 一条用量窗口读数（对齐上游 `ServerProviderUsageWindow` 的显示子集）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageLimitWindow {
    pub label: String,
    pub used_percent: i64,
    pub resets_at: Option<String>,
}

impl UsageLimitWindow {
    pub fn from_json(value: &serde_json::Value) -> Option<Self> {
        let label = json_str(value, "label")?;
        let used_percent = value.get("usedPercent")?.as_f64()?.round() as i64;
        Some(Self {
            label,
            used_percent,
            resets_at: json_str(value, "resetsAt"),
        })
    }

    pub fn remaining_percent(&self) -> i64 {
        usage_limit_remaining_percent(self.used_percent)
    }
}

/// 对齐 `ThreadDetailsContext` / `ContextWindowSnapshot` 的展示计算。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ContextWindowData {
    pub used_tokens: u64,
    pub max_tokens: Option<u64>,
    pub used_percentage: Option<f64>,
    pub auto_compact_threshold: Option<u64>,
}

impl ContextWindowData {
    pub fn from_json(value: &serde_json::Value) -> Option<Self> {
        let used_tokens = json_u64(value, "usedTokens")?;
        let max_tokens = json_u64(value, "maxTokens").filter(|n| *n > 0);
        let used_percentage = value
            .get("usedPercentage")
            .and_then(|v| v.as_f64())
            .map(|p| p.clamp(0.0, 100.0));
        let auto_compact_threshold = json_u64(value, "autoCompactThreshold");
        Some(Self {
            used_tokens,
            max_tokens,
            used_percentage,
            auto_compact_threshold,
        })
    }

    /// 上下文条填充百分比；无 `usedPercentage` 时按 `usedTokens / maxTokens` 计算。
    pub fn used_percent(&self) -> Option<i64> {
        if let Some(p) = self.used_percentage {
            return Some(p.round().clamp(0.0, 100.0) as i64);
        }
        let max = self.max_tokens?;
        if max == 0 {
            return None;
        }
        Some((((self.used_tokens as f64 / max as f64) * 100.0).round() as i64).clamp(0, 100))
    }

    /// 自动压缩刻度在条上的百分比位置；`autoCompactThreshold` 超过 `maxTokens` 时不画。
    pub fn compact_tick_percent(&self) -> Option<i64> {
        let threshold = self.auto_compact_threshold?;
        let max = self.max_tokens?;
        if threshold == 0 || threshold >= max {
            return None;
        }
        Some(((threshold as f64 / max as f64) * 100.0).round() as i64)
    }
}

/// 对齐 `formatContextWindowTokens`（`apps/web/src/lib/contextWindow.ts`）。
pub fn format_context_tokens(tokens: u64) -> String {
    if tokens < 1_000 {
        return tokens.to_string();
    }
    if tokens < 1_000_000 {
        let k = tokens as f64 / 1_000.0;
        let rounded = (k * 10.0).round() / 10.0;
        return if rounded == rounded.trunc() {
            format!("{}k", rounded as u64)
        } else {
            format!("{rounded}k")
        };
    }
    let m = tokens as f64 / 1_000_000.0;
    let rounded = (m * 10.0).round() / 10.0;
    if rounded == rounded.trunc() {
        format!("{}m", rounded as u64)
    } else {
        format!("{rounded}m")
    }
}

/// 对齐 `UsageRow` 的 3px 细条渲染参数（含最小 6px 可见宽度与 compact tick）。
pub struct UsageBar {
    pub fill_percent: Option<i64>,
    pub tone: Option<UsageTone>,
    pub tick_percent: Option<i64>,
}

/// 上游 `ThreadDetailsCard` 的三档密度：`full` / `compact` / `essential`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThreadDetailsDensity {
    #[default]
    Full,
    Compact,
    Essential,
}

/// 对齐上游 `threadDetailsCardLayout.ts:6-13` 的 `resolveThreadDetailsCardDensity`。
pub fn resolve_card_density(height: f32, content_heights: (f32, f32)) -> ThreadDetailsDensity {
    let (full, compact) = content_heights;
    if full == 0.0 || full <= height {
        ThreadDetailsDensity::Full
    } else if compact == 0.0 || compact <= height {
        ThreadDetailsDensity::Compact
    } else {
        ThreadDetailsDensity::Essential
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
    fn card_density_follows_upstream_measurement_thresholds() {
        assert_eq!(
            resolve_card_density(400.0, (0.0, 0.0)),
            ThreadDetailsDensity::Full
        );
        assert_eq!(
            resolve_card_density(400.0, (400.0, 200.0)),
            ThreadDetailsDensity::Full
        );
        assert_eq!(
            resolve_card_density(400.0, (401.0, 200.0)),
            ThreadDetailsDensity::Compact
        );
        assert_eq!(
            resolve_card_density(400.0, (401.0, 400.0)),
            ThreadDetailsDensity::Compact
        );
        assert_eq!(
            resolve_card_density(400.0, (401.0, 401.0)),
            ThreadDetailsDensity::Essential
        );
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

    #[test]
    fn latest_task_steps_parse_and_pick_current() {
        let steps = serde_json::json!([
            { "id": "1", "text": "Inspect", "status": "completed", "durationMs": 1500 },
            { "id": "2", "text": "Patch", "status": "running" },
            { "id": "3", "text": "Verify", "status": "pending" }
        ]);
        let items: Vec<t3_contracts::TurnItem> = serde_json::from_value(serde_json::json!([
            { "type": "todo_list", "steps": [] },
            { "type": "todo_list", "steps": steps }
        ]))
        .unwrap();
        let parsed = latest_task_steps(&items);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].duration_ms, Some(1500));
        assert_eq!(
            current_task_step(&parsed).map(|s| s.text.as_str()),
            Some("Patch")
        );
        let done = vec![TaskStep {
            id: "1".into(),
            text: "Inspect".into(),
            status: TaskStepStatus::Completed,
            duration_ms: None,
        }];
        assert!(current_task_step(&done).is_none());
    }

    #[test]
    fn duration_and_context_formatting_match_upstream() {
        assert_eq!(format_duration(0), "1ms");
        assert_eq!(format_duration(450), "450ms");
        assert_eq!(format_duration(1_200), "1.2s");
        assert_eq!(format_duration(59_500), "1m 0s");
        assert_eq!(format_duration(61_000), "1m 1s");
        assert_eq!(format_duration(3_661_000), "1h 1m 1s");
        assert_eq!(format_context_tokens(999), "999");
        assert_eq!(format_context_tokens(1_500), "1.5k");
        assert_eq!(format_context_tokens(2_000), "2k");
        assert_eq!(format_context_tokens(1_200_000), "1.2m");
    }

    #[test]
    fn usage_and_context_tones_match_upstream() {
        assert_eq!(limit_tone(10, false), Some(UsageTone::Error));
        assert_eq!(limit_tone(20, false), Some(UsageTone::Warning));
        assert_eq!(limit_tone(50, true), Some(UsageTone::Warning));
        assert_eq!(limit_tone(50, false), None);
        assert_eq!(
            usage_limit_display_percent(usage_limit_remaining_percent(70), true),
            70
        );
        assert_eq!(
            usage_limit_display_percent(usage_limit_remaining_percent(70), false),
            30
        );
        assert_eq!(context_tone(80), Some(UsageTone::Warning));
        assert_eq!(context_tone(90), Some(UsageTone::Error));
        assert_eq!(context_tone(79), None);
        let ctx = ContextWindowData {
            used_tokens: 8_000,
            max_tokens: Some(10_000),
            used_percentage: None,
            auto_compact_threshold: Some(8_000),
        };
        assert_eq!(ctx.used_percent(), Some(80));
        assert_eq!(ctx.compact_tick_percent(), Some(80));
    }

    #[test]
    fn extract_usage_windows_and_context_from_provider_shell() {
        let raw = serde_json::json!({
            "usageLimits": {
                "windows": [
                    { "label": "5h", "usedPercent": 42, "resetsAt": "2026-12-31T15:00:00Z" },
                    { "label": "Weekly", "usedPercent": 85 }
                ]
            },
            "contextWindow": {
                "usedTokens": 12500,
                "maxTokens": 20000,
                "autoCompactThreshold": 16000
            }
        });
        let data = ThreadDetailsData::from_thread_shell(&raw);
        assert_eq!(data.usage_limits.len(), 2);
        assert_eq!(data.usage_limits[0].remaining_percent(), 58);
        assert_eq!(
            data.usage_limits[0].resets_at.as_deref(),
            Some("2026-12-31T15:00:00Z")
        );
        let ctx = data.context_window.unwrap();
        assert_eq!(ctx.used_percent(), Some(63));
        assert_eq!(ctx.compact_tick_percent(), Some(80));
    }

    #[test]
    fn group_blocks_merges_adjacent_group_members_only() {
        let all: Vec<&str> = THREAD_DETAILS_BLOCKS.iter().map(|(id, _)| *id).collect();
        assert_eq!(
            group_blocks(all),
            vec![
                vec!["environment", "workspace", "openIn", "scripts"],
                vec!["branch", "git", "repositories"],
                vec!["servers"],
                vec!["automations"],
                vec!["relationships"],
                vec!["tasks"],
                vec!["usage"],
                vec!["context"],
                vec!["machineLoad"],
            ]
        );
        // 拖动后同一分组被拆开时各自成为独立 unit，不会跨越中间块合并。
        assert_eq!(
            group_blocks(["environment", "servers", "workspace"]),
            vec![vec!["environment"], vec!["servers"], vec!["workspace"]]
        );
    }

    #[test]
    fn preferred_editor_follows_upstream_availability_and_last_editor() {
        assert_eq!(resolve_preferred_editor(&[], None), None);
        assert_eq!(open_in_editor_label(None), "Open in editor");
        assert_eq!(
            resolve_preferred_editor(&["zed".into(), "vscode".into()], None),
            Some(("vscode", "VS Code"))
        );
        assert_eq!(
            resolve_preferred_editor(&["zed".into(), "vscode".into()], Some("zed")),
            Some(("zed", "Zed"))
        );
        // 上次使用的编辑器不可用时回退到顺序中第一个可用项。
        assert_eq!(
            resolve_preferred_editor(&["cursor".into()], Some("zed")),
            Some(("cursor", "Cursor"))
        );
        assert_eq!(
            open_in_editor_label(Some(("vscode", "VS Code"))),
            "Open in VS Code"
        );
    }
}
