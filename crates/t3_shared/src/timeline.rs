//! 时间线行派生（对齐 t3code `MessagesTimeline.logic.ts` 的最小核心）。
//!
//! 把运行时投影出的 `ProjectedTurnItem` 归一化为带稳定 id 与行类型的视图行：
//! - 行类型决定时间线行组件与样式（用户/助手消息、思考、计划、工具工作项、错误等）；
//! - 稳定 id 用于列表 key，避免流式条目重排导致整行重建；
//! - 连续用户消息标记 `grouped_with_previous/next`，供 UI 收紧行间距。

use std::collections::HashSet;

use t3_contracts::{ProjectedTurnItem, TurnItem};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimelineRowKind {
    UserMessage,
    AssistantMessage,
    Reasoning,
    ProposedPlan,
    TodoList,
    FileChange,
    CommandExecution,
    Notification,
    SystemNotice,
    Error,
    Other,
    /// 折叠后的一组连续工具调用（上游 `work-toggle`）。
    WorkToggle,
}

impl TimelineRowKind {
    pub fn from_item(item: &TurnItem) -> Self {
        match item {
            TurnItem::UserMessage { .. } => Self::UserMessage,
            TurnItem::AssistantMessage { .. } => Self::AssistantMessage,
            TurnItem::Reasoning { .. } => Self::Reasoning,
            TurnItem::ProposedPlan { .. } => Self::ProposedPlan,
            TurnItem::TodoList { .. } => Self::TodoList,
            TurnItem::FileChange { .. } => Self::FileChange,
            TurnItem::CommandExecution { .. } => Self::CommandExecution,
            TurnItem::Notification { .. } => Self::Notification,
            TurnItem::SystemNotice { .. } => Self::SystemNotice,
            TurnItem::Error { .. } => Self::Error,
            TurnItem::Other => Self::Other,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::UserMessage => "You",
            Self::AssistantMessage => "Assistant",
            Self::Reasoning => "Thought",
            Self::ProposedPlan => "Plan",
            Self::TodoList => "Todo",
            Self::FileChange => "File change",
            Self::CommandExecution => "Command",
            Self::Notification => "Notice",
            Self::SystemNotice => "System",
            Self::Error => "Error",
            Self::Other => "Item",
            Self::WorkToggle => "Work",
        }
    }

    /// 工具过程类行（思考/待办/文件变更/命令），后续可折叠为 work group。
    pub fn is_work(self) -> bool {
        matches!(
            self,
            Self::Reasoning | Self::TodoList | Self::FileChange | Self::CommandExecution
        )
    }

    pub fn is_message(self) -> bool {
        matches!(self, Self::UserMessage | Self::AssistantMessage)
    }
}

#[derive(Clone, Debug)]
pub struct TimelineRow {
    /// 稳定行 id（UI key 使用 `turn-item-{id}`）。
    pub id: String,
    pub position: u64,
    /// 上游 `WorkLogEntry.createdAt`（毫秒 Unix 时间）；用于 Working for / Worked for 计时。
    pub created_at_ms: Option<i64>,
    pub kind: TimelineRowKind,
    pub item: TurnItem,
    pub streaming: bool,
    pub grouped_with_previous: bool,
    pub grouped_with_next: bool,
    /// `WorkToggle` 行附带的折叠组内容（上游 `hiddenCount` / `summary` / 展开条目）。
    pub work_group: Option<WorkGroup>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorkGroup {
    pub group_id: String,
    pub hidden_count: usize,
    pub expanded: bool,
    pub summary: String,
    pub items: Vec<TurnItem>,
}

impl TimelineRow {
    pub fn label(&self) -> &'static str {
        self.kind.label()
    }

    pub fn markdown(&self) -> String {
        self.item.markdown()
    }

    /// 渲染层稳定 key：统一带 `turn-item-` 前缀，并去掉 source id 自带的同义前缀，
    /// 避免出现 `turn-item-turn-item:...`。
    pub fn dom_key(&self) -> String {
        let stripped = self
            .id
            .strip_prefix("turn-item:")
            .or_else(|| self.id.strip_prefix("turn-item-"))
            .unwrap_or(self.id.as_str());
        format!("turn-item-{stripped}")
    }
}

pub fn derive_timeline_rows(items: &[ProjectedTurnItem]) -> Vec<TimelineRow> {
    let mut seen = HashSet::new();
    let mut rows: Vec<TimelineRow> = items
        .iter()
        .enumerate()
        .map(|(idx, projected)| {
            let base = if projected.source_item_id.is_empty() {
                format!("{}-{idx}", projected.position)
            } else {
                projected.source_item_id.clone()
            };
            let mut id = base.clone();
            let mut suffix = 1;
            while !seen.insert(id.clone()) {
                id = format!("{base}-{suffix}");
                suffix += 1;
            }
            TimelineRow {
                id,
                position: projected.position,
                created_at_ms: projected.created_at_ms,
                kind: TimelineRowKind::from_item(&projected.item),
                streaming: is_streaming(&projected.item),
                item: projected.item.clone(),
                grouped_with_previous: false,
                grouped_with_next: false,
                work_group: None,
            }
        })
        .collect();

    for idx in 1..rows.len() {
        if rows[idx].kind == TimelineRowKind::UserMessage
            && rows[idx - 1].kind == TimelineRowKind::UserMessage
        {
            rows[idx].grouped_with_previous = true;
            rows[idx - 1].grouped_with_next = true;
        }
    }
    rows
}

/// 两段派生后的时间线行（对齐上游 `TimelineEntry → MessagesTimelineRow`）：
/// 先投影为 `TimelineEntry`，再按 `toolCallVisibility` 过滤并把连续工具调用
/// 折叠为 `WorkToggle`；`expanded_group_ids` 中的组会展开出子 `WorkToggle` 行
/// （同时保留折叠开关行，便于再次收起）。
pub fn derive_grouped_timeline_rows(
    items: &[ProjectedTurnItem],
    tool_call_visibility: &str,
    expanded_group_ids: &std::collections::HashSet<String>,
) -> Vec<TimelineRow> {
    let entries: Vec<TimelineEntry> = project_timeline_entries(items)
        .into_iter()
        .filter(|entry| {
            !matches!(entry, TimelineEntry::Work { item, .. }
            if timeline_row_hidden_by_tool_call_visibility(
                TimelineRowKind::from_item(item),
                tool_call_visibility,
            ))
        })
        .collect();
    let mut rows = Vec::new();
    let mut idx = 0;
    while idx < entries.len() {
        let entry = &entries[idx];
        let item = entry.item();
        let push_row = |kind: TimelineRowKind, row_item: TurnItem, suffix: &str| {
            let id = if suffix.is_empty() {
                entry.id().to_owned()
            } else {
                format!("{}-{suffix}", entry.id())
            };
            TimelineRow {
                id,
                position: items
                    .iter()
                    .find(|p| p.source_item_id == entry.id())
                    .map(|p| p.position)
                    .unwrap_or(idx as u64),
                created_at_ms: items
                    .iter()
                    .find(|p| p.source_item_id == entry.id())
                    .and_then(|p| p.created_at_ms),
                kind,
                item: row_item,
                streaming: is_streaming(entry.item()),
                grouped_with_previous: false,
                grouped_with_next: false,
                work_group: None,
            }
        };
        match entry {
            TimelineEntry::Message { .. } => {
                rows.push(push_row(TimelineRowKind::from_item(item), item.clone(), ""))
            }
            TimelineEntry::ProposedPlan { .. } => {
                rows.push(push_row(TimelineRowKind::ProposedPlan, item.clone(), ""))
            }
            TimelineEntry::Event { .. } => {
                rows.push(push_row(TimelineRowKind::from_item(item), item.clone(), ""))
            }
            TimelineEntry::Work { .. } => {
                if !matches!(
                    item,
                    TurnItem::FileChange { .. } | TurnItem::CommandExecution { .. }
                ) {
                    rows.push(push_row(TimelineRowKind::from_item(item), item.clone(), ""));
                    idx += 1;
                    continue;
                }
                let group_id = format!("work-toggle:{}", entry.id());
                let expanded = expanded_group_ids.contains(&group_id);
                let mut group = vec![item.clone()];
                let mut cursor = idx + 1;
                while cursor < entries.len()
                    && matches!(&entries[cursor], TimelineEntry::Work { item: next, .. }
                        if matches!(next, TurnItem::FileChange { .. } | TurnItem::CommandExecution { .. }))
                {
                    group.push(entries[cursor].item().clone());
                    cursor += 1;
                }
                let summary = work_group_summary(&group);
                let mut toggle = push_row(TimelineRowKind::WorkToggle, item.clone(), "");
                toggle.work_group = Some(WorkGroup {
                    group_id: group_id.clone(),
                    hidden_count: group.len(),
                    expanded,
                    summary,
                    items: group.clone(),
                });
                rows.push(toggle);
                if expanded {
                    for (i, grouped_item) in group.iter().enumerate() {
                        let mut child = push_row(
                            TimelineRowKind::from_item(grouped_item),
                            grouped_item.clone(),
                            &format!("expanded-{i}"),
                        );
                        child.item = grouped_item.clone();
                        rows.push(child);
                    }
                }
                idx = cursor;
                continue;
            }
        }
        idx += 1;
    }
    for i in 1..rows.len() {
        if rows[i].kind == TimelineRowKind::UserMessage
            && rows[i - 1].kind == TimelineRowKind::UserMessage
        {
            rows[i].grouped_with_previous = true;
            rows[i - 1].grouped_with_next = true;
        }
    }
    rows
}

/// 时间线左侧轮次导航条的一个条目（一个用户消息/轮次）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineMinimapItem {
    /// 用户消息行的稳定 key（与 `TimelineRow::dom_key()` 一致）。
    pub id: String,
    /// 在 `TimelineRow` 列表中的索引，用于跳转。
    pub row_index: usize,
    pub user_text: String,
    /// 该轮最后一个非空助手回复的文本，供悬停/无障碍预览。
    pub assistant_text: Option<String>,
}

/// 对齐 t3code `deriveTimelineMinimapItems`：
/// 只为用户消息行生成导航标记，并收集该轮最后一个非空助手回复。
pub fn derive_timeline_minimap_items(rows: &[TimelineRow]) -> Vec<TimelineMinimapItem> {
    let mut items = Vec::new();
    for (row_index, row) in rows.iter().enumerate() {
        if row.kind != TimelineRowKind::UserMessage {
            continue;
        }
        let user_text = match &row.item {
            TurnItem::UserMessage { text, .. } => text.clone(),
            _ => String::new(),
        };
        let mut assistant_text = None;
        for next in rows.iter().skip(row_index + 1) {
            if next.kind == TimelineRowKind::UserMessage {
                break;
            }
            if next.kind == TimelineRowKind::AssistantMessage
                && let TurnItem::AssistantMessage { text, .. } = &next.item
                && !text.trim().is_empty()
            {
                assistant_text = Some(text.clone());
            }
        }
        items.push(TimelineMinimapItem {
            id: row.dom_key(),
            row_index,
            user_text,
            assistant_text,
        });
    }
    items
}

/// t3code `TIMELINE_MINIMAP_ITEM_SPACING`：相邻导航标记间距 8pt。
pub const TIMELINE_MINIMAP_ITEM_SPACING: f32 = 8.0;
/// t3code `TIMELINE_MINIMAP_TARGET_OFFSET`：跳转目标行留出导航箭头的余量。
pub const TIMELINE_MINIMAP_TARGET_OFFSET: f32 = 24.0;
/// t3code `TIMELINE_MINIMAP_MIN_MARK_SPACING`：合并 strip 时的最小中心间距 5pt。
pub const TIMELINE_MINIMAP_MIN_MARK_SPACING: f32 = 5.0;
/// 上游 `max(4rem, calc(100% - 14.75rem))` 的 4rem 下界（64pt）。
pub const TIMELINE_MINIMAP_MIN_RAIL_HEIGHT: f32 = 64.0;
/// 上游 `calc(100% - 14.75rem)` 的视口保留量（236pt）。
pub const TIMELINE_MINIMAP_VIEWPORT_RESERVE: f32 = 236.0;

/// 对齐 t3code `resolveTimelineMinimapHeightStyle`：`max(1, (n-1)*8)`，
/// 并按 `max(64, timeline_viewport_h - 236)` 限制上限（上游 `max(4rem, calc(100% - 14.75rem))`）。
pub fn timeline_minimap_rail_height(item_count: usize, timeline_viewport_h: f32) -> f32 {
    if item_count == 0 {
        return 0.0;
    }
    let natural = ((item_count - 1) as f32) * TIMELINE_MINIMAP_ITEM_SPACING;
    let max_height = (timeline_viewport_h - TIMELINE_MINIMAP_VIEWPORT_RESERVE)
        .max(TIMELINE_MINIMAP_MIN_RAIL_HEIGHT);
    natural.clamp(1.0, max_height)
}

/// 对齐 t3code `resolveTimelineMinimapTopPercent`：返回标记在 rail 内的顶部偏移（0..=rail_height）。
pub fn timeline_minimap_mark_top(index: usize, item_count: usize, rail_height: f32) -> f32 {
    if item_count <= 1 {
        return 0.0;
    }
    let clamped = index.min(item_count - 1) as f32;
    clamped / (item_count - 1) as f32 * rail_height
}

/// 对齐 t3code `resolveTimelineMinimapMarkCount`：rail 高度不足时按 5pt 最小间距合并相邻项。
pub fn timeline_minimap_mark_count(item_count: usize, rail_height: f32) -> usize {
    if rail_height <= 0.0 {
        return item_count;
    }
    let capacity = (rail_height / TIMELINE_MINIMAP_MIN_MARK_SPACING).floor() as usize + 1;
    item_count.min(capacity.max(2))
}

/// 对齐 t3code `resolveTimelineMinimapMarkIndex`：长会话每条 strip 对应最近的项索引。
pub fn timeline_minimap_mark_index(
    item_index: usize,
    item_count: usize,
    mark_count: usize,
) -> usize {
    if mark_count >= item_count || item_count <= 1 {
        return item_index;
    }
    ((item_index as f32 / (item_count - 1) as f32) * (mark_count - 1) as f32).round() as usize
}

/// 对齐 t3code `resolveTimelineMinimapCurrentIndex`：从可见行范围二分找第一个可见轮次；
/// 若可见范围在两个轮次起点之间，取前一个轮次。
pub fn timeline_minimap_current_index(
    visible_start: usize,
    visible_end: usize,
    row_indices: &[usize],
) -> Option<usize> {
    let low = row_indices.partition_point(|&row| row < visible_start);
    if low < row_indices.len() && row_indices[low] <= visible_end {
        Some(low)
    } else if low > 0 {
        Some(low - 1)
    } else {
        None
    }
}

/// t3code `TimelineMinimap.tsx` 的 `w-6`（24pt 基础条宽）。
pub const TIMELINE_MINIMAP_STRIP_WIDTH: f32 = 24.0;

/// 未悬停时 `activeIndex = null` → `activeDistance = null`，所有条落到
/// `scale-x-[0.333]`（上游 `TimelineMinimap.tsx:370-376`），即 7.992pt 最小宽度。
pub const TIMELINE_MINIMAP_IDLE_STRIP_WIDTH: f32 =
    TIMELINE_MINIMAP_STRIP_WIDTH * TIMELINE_MINIMAP_STRIP_SCALE_FAR;

const TIMELINE_MINIMAP_STRIP_SCALE_FAR: f32 = 0.333;

/// 对齐 `TimelineMinimap.tsx:376-384` 的 fisheye 宽度比例：
/// 激活条 1.0，相邻 0.667，次相邻 0.417，其余 0.333。
fn timeline_minimap_strip_scale(active_distance: usize) -> f32 {
    match active_distance {
        0 => 1.0,
        1 => 0.667,
        2 => 0.417,
        _ => TIMELINE_MINIMAP_STRIP_SCALE_FAR,
    }
}

/// 对齐 `TimelineMinimap.tsx:376-384` 的 fisheye 宽度：
/// 激活条 24pt，相邻 16pt（0.667），次相邻 10pt（0.417），其余 8pt（0.333）。
pub fn timeline_minimap_strip_width(active_distance: usize) -> f32 {
    TIMELINE_MINIMAP_STRIP_WIDTH * timeline_minimap_strip_scale(active_distance)
}

/// 上游底色为离散两档：`data-[in-view=false]` 用 `muted/60`（激活条）或 `muted/25`（其余），
/// `data-in-view="true"` 再叠加 `foreground/55` 前景高亮。
pub fn timeline_minimap_strip_alpha(active_distance: usize, in_view: bool) -> f32 {
    let base: f32 = if active_distance == 0 { 0.60 } else { 0.25 };
    base.max(if in_view { 0.55 } else { 0.0 })
}

/// 对齐 t3code `isTimelineMinimapTurnVisible`：轮次从用户行起至下一个用户行前，
/// 只要与 `[visible_start, visible_end]` 有交集就处于视口内（窗口坐标，单位 pt）。
pub fn timeline_minimap_turn_in_view(
    turn_top: f32,
    next_turn_top: Option<f32>,
    visible_start: f32,
    visible_end: f32,
) -> bool {
    turn_top <= visible_end && next_turn_top.is_none_or(|next| next > visible_start)
}

/// 预览气泡正文的纯文本化：去常见 Markdown markup、折叠空白、截断到上游的 1500 字符上限。
/// 对齐上游 `timelineMinimapItems.ts` 的 `markdownMinimapPreview` / `markdownPlainText`
/// 常见情形（强调、行内代码、链接目标、标题/引用前缀、围栏标记）；完整 HAST/chip 还原
/// 需 Markdown 解析器，暂未接入。
pub fn timeline_minimap_preview_text(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut in_fence = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        let line = trimmed
            .trim_start_matches(['>', '#', '-', '*'])
            .trim_start();
        if in_fence {
            out.push_str(line);
        } else {
            out.push_str(&strip_inline_markdown(line));
        }
        out.push(' ');
    }
    let compact: String = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.is_empty() {
        None
    } else {
        Some(compact.chars().take(1500).collect())
    }
}

fn strip_inline_markdown(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < chars.len() {
        // 链接/图片 `[label](target)` → `label`（图片 alt 同理）。
        if chars[i] == '!' && chars.get(i + 1) == Some(&'[') {
            i += 1;
        }
        if chars[i] == '[' {
            let link = (i + 1..chars.len())
                .find(|&j| chars[j] == ']')
                .filter(|&close| chars.get(close + 1) == Some(&'('))
                .and_then(|close| {
                    (close + 2..chars.len())
                        .find(|&j| chars[j] == ')')
                        .map(|end| (close, end))
                });
            if let Some((close, end)) = link {
                out.extend(&chars[i + 1..close]);
                i = end + 1;
                continue;
            }
        }
        // 行内代码 `` `code` `` → `code`；强调 `**text**` / `__text__` / `*text*` → `text`。
        let marker = matches!(chars[i], '`' | '*' | '_').then_some(chars[i]);
        if let Some(m) = marker {
            let width = usize::from(chars.get(i + 1) == Some(&m)) + 1;
            let close_start = i + width;
            let close = (close_start..chars.len())
                .find(|&j| chars[j] == m && (width == 1 || chars.get(j + 1) == Some(&m)));
            if let Some(end) = close {
                out.extend(&chars[close_start..end]);
                i = end + width;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// 对齐 `session-logic.ts:112` 的 `TimelineEntry` 8 种 kind（从投影 turn item
/// 出发的中间层；本客户端服务端仅提供 `ProjectedTurnItem`，故不含
/// `html-render` / `home-widget` / `sent-message` / `mcp-app` 等本地资源输入）。
#[derive(Clone, Debug, PartialEq)]
pub enum TimelineEntry {
    Message { id: String, item: TurnItem },
    ProposedPlan { id: String, item: TurnItem },
    Work { id: String, item: TurnItem },
    Event { id: String, item: TurnItem },
}

impl TimelineEntry {
    pub fn id(&self) -> &str {
        match self {
            Self::Message { id, .. }
            | Self::ProposedPlan { id, .. }
            | Self::Work { id, .. }
            | Self::Event { id, .. } => id,
        }
    }

    pub fn item(&self) -> &TurnItem {
        match self {
            Self::Message { item, .. }
            | Self::ProposedPlan { item, .. }
            | Self::Work { item, .. }
            | Self::Event { item, .. } => item,
        }
    }
}

/// 对齐 `session-logic.ts` 的 `visibleTurnItems → TimelineEntry` 投影。
pub fn project_timeline_entries(items: &[ProjectedTurnItem]) -> Vec<TimelineEntry> {
    items
        .iter()
        .enumerate()
        .map(|(idx, projected)| {
            let id = if projected.source_item_id.is_empty() {
                format!("{}-{idx}", projected.position)
            } else {
                projected.source_item_id.clone()
            };
            match &projected.item {
                TurnItem::UserMessage { .. } | TurnItem::AssistantMessage { .. } => {
                    TimelineEntry::Message {
                        id,
                        item: projected.item.clone(),
                    }
                }
                TurnItem::ProposedPlan { .. } => TimelineEntry::ProposedPlan {
                    id,
                    item: projected.item.clone(),
                },
                TurnItem::Reasoning { .. }
                | TurnItem::TodoList { .. }
                | TurnItem::FileChange { .. }
                | TurnItem::CommandExecution { .. }
                | TurnItem::Notification { .. } => TimelineEntry::Work {
                    id,
                    item: projected.item.clone(),
                },
                TurnItem::SystemNotice { .. } | TurnItem::Error { .. } | TurnItem::Other => {
                    TimelineEntry::Event {
                        id,
                        item: projected.item.clone(),
                    }
                }
            }
        })
        .collect()
}

/// 对齐 `MessagesTimeline.logic.ts:614` 的 `MessagesTimelineRowContent` 核心子集。
#[derive(Clone, Debug, PartialEq)]
pub enum MessagesTimelineRowContent {
    Message {
        id: String,
        item: TurnItem,
    },
    ProposedPlan {
        id: String,
        item: TurnItem,
    },
    /// 单条或展开后的工作项（上游 `work`）。
    Work {
        id: String,
        item: TurnItem,
        continues_work_log: bool,
    },
    /// 连续工具调用折叠后的开关行（上游 `work-toggle`）。
    WorkToggle {
        id: String,
        group_id: String,
        hidden_count: usize,
        expanded: bool,
        summary: String,
        items: Vec<TurnItem>,
    },
    Event {
        id: String,
        item: TurnItem,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct MessagesTimelineRow {
    pub content: MessagesTimelineRowContent,
    pub continues_work_log: bool,
}

impl MessagesTimelineRow {
    pub fn id(&self) -> &str {
        match &self.content {
            MessagesTimelineRowContent::Message { id, .. }
            | MessagesTimelineRowContent::ProposedPlan { id, .. }
            | MessagesTimelineRowContent::Work { id, .. }
            | MessagesTimelineRowContent::WorkToggle { id, .. }
            | MessagesTimelineRowContent::Event { id, .. } => id,
        }
    }

    pub fn dom_key(&self) -> String {
        let stripped = self
            .id()
            .strip_prefix("turn-item:")
            .or_else(|| self.id().strip_prefix("turn-item-"))
            .unwrap_or(self.id());
        format!("turn-item-{stripped}")
    }

    pub fn kind_label(&self) -> &'static str {
        match &self.content {
            MessagesTimelineRowContent::Message { item, .. } => match item {
                TurnItem::UserMessage { .. } => "You",
                TurnItem::AssistantMessage { .. } => "Assistant",
                _ => "Message",
            },
            MessagesTimelineRowContent::ProposedPlan { .. } => "Plan",
            MessagesTimelineRowContent::Work { .. }
            | MessagesTimelineRowContent::WorkToggle { .. } => "Work",
            MessagesTimelineRowContent::Event { item, .. } => {
                TimelineRowKind::from_item(item).label()
            }
        }
    }
}

/// 折叠连续工具工作项（对齐 `MessagesTimeline.logic.ts:2686-2819` 的分组核心）：
/// - 单条可折叠工具调用 → `work-toggle`（`hidden_count = 1`），默认折叠；
/// - 连续多条同组工具调用 → 一个 `work-toggle`（`hidden_count = N`），默认折叠；
/// - `Reasoning` / `TodoList` / `Notification` / `Error` / `SystemNotice` → 独立 `work` / `event` 行；
/// - `expanded_group_ids` 中的组额外展开为逐条 `work` 行。
pub fn derive_messages_timeline_rows(
    entries: &[TimelineEntry],
    expanded_group_ids: &std::collections::HashSet<String>,
) -> Vec<MessagesTimelineRow> {
    let mut rows = Vec::new();
    let mut idx = 0;
    while idx < entries.len() {
        let entry = &entries[idx];
        let item = entry.item();
        match entry {
            TimelineEntry::Message { .. } => rows.push(MessagesTimelineRow {
                content: MessagesTimelineRowContent::Message {
                    id: entry.id().to_owned(),
                    item: item.clone(),
                },
                continues_work_log: false,
            }),
            TimelineEntry::ProposedPlan { .. } => rows.push(MessagesTimelineRow {
                content: MessagesTimelineRowContent::ProposedPlan {
                    id: entry.id().to_owned(),
                    item: item.clone(),
                },
                continues_work_log: false,
            }),
            TimelineEntry::Event { .. } => rows.push(MessagesTimelineRow {
                content: MessagesTimelineRowContent::Event {
                    id: entry.id().to_owned(),
                    item: item.clone(),
                },
                continues_work_log: false,
            }),
            TimelineEntry::Work { .. } => {
                if !matches!(
                    item,
                    TurnItem::FileChange { .. } | TurnItem::CommandExecution { .. }
                ) {
                    rows.push(MessagesTimelineRow {
                        content: MessagesTimelineRowContent::Work {
                            id: entry.id().to_owned(),
                            item: item.clone(),
                            continues_work_log: false,
                        },
                        continues_work_log: false,
                    });
                    idx += 1;
                    continue;
                }
                let group_id = format!("work-toggle:{}", entry.id());
                let expanded = expanded_group_ids.contains(&group_id);
                let mut group = vec![item.clone()];
                let mut cursor = idx + 1;
                while cursor < entries.len()
                    && matches!(&entries[cursor], TimelineEntry::Work { item: next, .. }
                        if matches!(next, TurnItem::FileChange { .. } | TurnItem::CommandExecution { .. }))
                {
                    group.push(entries[cursor].item().clone());
                    cursor += 1;
                }
                let summary = work_group_summary(&group);
                rows.push(MessagesTimelineRow {
                    content: MessagesTimelineRowContent::WorkToggle {
                        id: group_id.clone(),
                        group_id,
                        hidden_count: group.len(),
                        expanded,
                        summary,
                        items: group.clone(),
                    },
                    continues_work_log: false,
                });
                if expanded {
                    for (i, grouped_item) in group.iter().enumerate() {
                        rows.push(MessagesTimelineRow {
                            content: MessagesTimelineRowContent::Work {
                                id: format!("{}-{i}", entry.id()),
                                item: grouped_item.clone(),
                                continues_work_log: true,
                            },
                            continues_work_log: true,
                        });
                    }
                }
                idx = cursor;
                continue;
            }
        }
        idx += 1;
    }
    rows
}

fn work_group_summary(items: &[TurnItem]) -> String {
    if items.len() == 1 {
        return match &items[0] {
            TurnItem::FileChange { file_name, .. } if !file_name.is_empty() => {
                format!("File change · {file_name}")
            }
            TurnItem::CommandExecution { input } => {
                let first = input.lines().next().unwrap_or("").trim();
                if first.is_empty() {
                    "Command".to_owned()
                } else {
                    format!("Command · {}", first.chars().take(72).collect::<String>())
                }
            }
            _ => "Work".to_owned(),
        };
    }
    let files = items
        .iter()
        .filter(|item| matches!(item, TurnItem::FileChange { .. }))
        .count();
    let commands = items
        .iter()
        .filter(|item| matches!(item, TurnItem::CommandExecution { .. }))
        .count();
    match (files, commands) {
        (n, 0) => format!("{n} file changes"),
        (0, n) => format!("{n} commands"),
        (f, c) => format!("{f} file changes · {c} commands"),
    }
}

/// 对齐 `state/attachments.ts:262-290` 的 `formatAttachmentSize`：
/// 0 显示 `0 bytes`，<1024 KB 向上取整显示 `N KB`，否则 1 位小数 `N.N MB`。
pub fn format_attachment_size(size_bytes: u64) -> String {
    if size_bytes == 0 {
        return "0 bytes".to_owned();
    }
    let kilobytes = size_bytes.div_ceil(1024);
    if kilobytes < 1024 {
        format!("{kilobytes} KB")
    } else {
        let tenths = (kilobytes * 10 + 512) / 1024;
        format!("{}.{} MB", tenths / 10, tenths % 10)
    }
}

/// 上游 `TimelineUserMessageRow.logic.ts:19-32` 的 `LONE_IMAGE_MAX_HEIGHT_PX` /
/// `LONE_IMAGE_MIN_SIDE_PX` / `loneImageFrameSize`。
pub const LONE_IMAGE_MAX_HEIGHT_PX: f32 = 192.0;
pub const LONE_IMAGE_MIN_SIDE_PX: f32 = 24.0;

pub fn lone_image_frame_size(natural: (f32, f32)) -> (f32, f32) {
    let (natural_w, natural_h) = natural;
    if natural_w <= 0.0 || natural_h <= 0.0 {
        return (0.0, 0.0);
    }
    let height = natural_h.min(LONE_IMAGE_MAX_HEIGHT_PX);
    let width = ((height * natural_w) / natural_h).max(LONE_IMAGE_MIN_SIDE_PX.min(natural_w));
    (width, height)
}

/// 对齐 `packages/client-runtime/src/userMessage.ts:210-228`。
pub fn is_steer_intent(intent: Option<&str>) -> bool {
    matches!(intent, Some("steer" | "promoted_queued_to_steer"))
}

pub fn continues_steer(previous_intent: Option<&str>, current_intent: Option<&str>) -> bool {
    is_steer_intent(current_intent) && is_steer_intent(previous_intent)
}

/// 附件 chip 文案：图片显示 `name · size`，文件同样显示 `name · size`，
/// 未知类型显示 `name`；空名回落到 mime 类型或 "Attachment"。
pub fn attachment_chip_label(attachment: &t3_contracts::ChatAttachment) -> String {
    use t3_contracts::ChatAttachment;
    match attachment {
        ChatAttachment::Image {
            name,
            mime_type,
            size_bytes,
            ..
        }
        | ChatAttachment::File {
            name,
            mime_type,
            size_bytes,
            ..
        } => {
            let label = if name.is_empty() {
                if mime_type.is_empty() {
                    "Attachment"
                } else {
                    mime_type.as_str()
                }
            } else {
                name.as_str()
            };
            format!("{label} · {}", format_attachment_size(*size_bytes))
        }
        ChatAttachment::Other => "Attachment".to_owned(),
    }
}

/// 对齐 `@t3tools/shared/orchestrationTimingCopy.ts:22-47` 的
/// `formatWholeSecondsDuration` / `formatDuration`。
pub fn format_whole_seconds_duration(duration_ms: i64) -> String {
    let total_seconds = if duration_ms > 0 {
        duration_ms / 1_000
    } else {
        0
    };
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
    } else {
        format!("{hours}h {seconds}s")
    }
}

/// 对齐 `TimelineWorkGroupRows.tsx:421` 的 `Working for <WorkingTimer />`。
pub fn working_for_label(created_at_ms: Option<i64>, now_ms: i64) -> String {
    match created_at_ms {
        Some(started) => format!(
            "Working for {}",
            format_whole_seconds_duration(now_ms.saturating_sub(started))
        ),
        None => "Working…".to_owned(),
    }
}

/// 对齐 `MessagesTimeline.logic.ts:1655-1666` 的 `Worked for` / `You stopped after` 折叠标签。
pub fn worked_for_label(created_at_ms: Option<i64>, ended_at_ms: i64, stopped: bool) -> String {
    if let Some(started) = created_at_ms {
        let duration = format_whole_seconds_duration(ended_at_ms.saturating_sub(started));
        if stopped {
            format!("You stopped after {duration}")
        } else {
            format!("Worked for {duration}")
        }
    } else if stopped {
        "You stopped this response".to_owned()
    } else {
        "Worked".to_owned()
    }
}

/// 对齐 `MessagesTimeline.logic.ts:837-851` 的 `resolveAssistantMessageCopyState`。
pub fn resolve_assistant_message_copy_state(
    text: &str,
    show_copy_button: bool,
    streaming: bool,
) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    (show_copy_button && !streaming).then(|| text.to_owned())
}

/// 对齐 `work-log/presentation.ts:534-549` 的 `HIDEABLE_TOOL_CALL_ITEM_TYPES`
/// 与 `workEntryHiddenByToolCallVisibility`。
/// 上游还按 `toolLifecycleStatus` 与 `workEntryDisplayIndicatesToolFailure`
/// 判定 `hideSuccessful`；本客户端 `TurnItem` 尚未携带工具生命周期状态，
/// 故 `hideSuccessful` 一并隐藏可隐藏工具调用类行，失败独立成 `Error` 行。
pub fn timeline_row_hidden_by_tool_call_visibility(
    kind: TimelineRowKind,
    visibility: &str,
) -> bool {
    let hideable = matches!(
        kind,
        TimelineRowKind::FileChange | TimelineRowKind::CommandExecution
    );
    if !hideable {
        return false;
    }
    matches!(visibility, "hideAll" | "hideSuccessful" | "zen")
}

/// 对齐 t3code `timelineViewport.ts:299-319` 的 `TimelineNavigation` 来源。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineNavigationSource {
    WheelUp,
    WheelDown,
    KeyUp,
    KeyDown,
    Pointer { on_scrollbar: bool },
    Touch,
    Scroll,
    Command { releases_follow: bool },
}

/// 对齐 `timelineViewport.ts:327-341` 的 `TimelineFollow`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimelineFollow {
    #[default]
    Following,
    Released {
        at_end: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineFollowEvent {
    Navigated,
    FollowEnd,
    ReachedEnd,
    LeftEnd,
}

pub const fn initial_timeline_follow(follow_end: bool) -> TimelineFollow {
    if follow_end {
        TimelineFollow::Following
    } else {
        TimelineFollow::Released { at_end: false }
    }
}

/// 对齐 `timelineViewport.ts:343-361` 的 `transitionTimelineFollow`。
pub fn transition_timeline_follow(
    state: TimelineFollow,
    event: TimelineFollowEvent,
) -> TimelineFollow {
    use TimelineFollowEvent as E;
    match event {
        E::Navigated => match state {
            TimelineFollow::Following => TimelineFollow::Released { at_end: true },
            TimelineFollow::Released { .. } => state,
        },
        E::FollowEnd => TimelineFollow::Following,
        E::ReachedEnd => match state {
            TimelineFollow::Released { at_end: false } => TimelineFollow::Following,
            _ => state,
        },
        E::LeftEnd => match state {
            TimelineFollow::Released { at_end: true } => TimelineFollow::Released { at_end: false },
            _ => state,
        },
    }
}

/// 对齐 `timelineViewport.ts:299-319` 的 `navigationReleasesFollow`。
/// `content_scrolls_up` / `away_from_end` 由宿主根据当前滚动位置传入。
pub fn navigation_releases_follow(
    source: TimelineNavigationSource,
    content_scrolls_up: bool,
    away_from_end: bool,
) -> bool {
    use TimelineNavigationSource as S;
    match source {
        S::WheelUp => content_scrolls_up,
        S::WheelDown => false,
        S::KeyUp => content_scrolls_up,
        S::KeyDown => away_from_end,
        S::Pointer { on_scrollbar } => {
            if on_scrollbar {
                content_scrolls_up
            } else {
                away_from_end
            }
        }
        S::Touch => away_from_end,
        S::Scroll => true,
        S::Command { releases_follow } => releases_follow,
    }
}

/// t3code `timelineScrollAnchoring.ts:38`：对齐标题栏渐隐高度的新轮次锚定余量。
pub const CHAT_TIMELINE_ANCHOR_OFFSET: f32 = 24.0;

/// 把一次导航输入应用到跟随状态：先按来源判定是否释放跟随，
/// 再依是否位于末端带执行 `reachedEnd` / `leftEnd` 转移（对齐上游
/// `navigationReleasesFollow` + `transitionTimelineFollow` 的组合）。
pub fn apply_timeline_navigation(
    state: TimelineFollow,
    source: TimelineNavigationSource,
    content_scrolls_up: bool,
    away_from_end: bool,
    at_end: bool,
) -> TimelineFollow {
    let releases = navigation_releases_follow(source, content_scrolls_up, away_from_end);
    let event = if matches!(state, TimelineFollow::Released { at_end: true }) && !at_end {
        // 已释放但仍在末端带内，用户继续离开末端带 → leftEnd 解除等待重新武装。
        TimelineFollowEvent::LeftEnd
    } else if releases {
        TimelineFollowEvent::Navigated
    } else if at_end {
        TimelineFollowEvent::ReachedEnd
    } else {
        TimelineFollowEvent::LeftEnd
    };
    transition_timeline_follow(state, event)
}

/// 对齐 `timelineScrollAnchoring.ts:4-8` 的 `TimelineRunObservation`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimelineRunObservation {
    pub thread_key: Option<String>,
    pub hydrated: bool,
    pub run_id: Option<String>,
}

/// 对齐 `timelineScrollAnchoring.ts:10-35` 的 `observeTimelineRun`：
/// 同一已 hydrate 线程开始新 run 时返回新消息 id 作为锚点。
pub fn observe_timeline_run(
    previous: Option<&TimelineRunObservation>,
    input: TimelineRunObservation,
    queued: bool,
    message_id: Option<String>,
) -> (TimelineRunObservation, Option<String>) {
    let observation = TimelineRunObservation {
        thread_key: input.thread_key.clone(),
        hydrated: input.hydrated,
        run_id: if queued { None } else { input.run_id.clone() },
    };
    let Some(prev) = previous else {
        return (observation, None);
    };
    if prev.thread_key != input.thread_key || !prev.hydrated {
        return (observation, None);
    }
    if !input.hydrated
        || input.run_id.is_none()
        || queued
        || prev.run_id == input.run_id
        || message_id.is_none()
    {
        return (prev.clone(), None);
    }
    (observation, message_id)
}

/// 对齐 `timelineScrollAnchoring.ts:94-108` 的 `RememberedTimelinePosition`
/// （不含折叠 disclosure 快照部分）。
#[derive(Clone, Debug, PartialEq)]
pub struct RememberedTimelinePosition {
    pub row_id: String,
    pub offset_within_row: f32,
    pub scroll_offset: f32,
    pub at_end: bool,
}

/// 按 threadKey 记住时间线滚动位置，上限 100 项（对齐上游 `rememberTimelinePosition`）。
pub fn remember_timeline_position(
    positions: &mut std::collections::HashMap<String, RememberedTimelinePosition>,
    thread_key: String,
    mut position: RememberedTimelinePosition,
    live_follow_enabled: bool,
) {
    position.at_end = live_follow_enabled || position.at_end;
    positions.insert(thread_key, position);
    if positions.len() > 100
        && let Some(oldest) = positions.keys().next().cloned()
    {
        positions.remove(&oldest);
    }
}

fn is_streaming(item: &TurnItem) -> bool {
    matches!(
        item,
        TurnItem::AssistantMessage {
            streaming: true,
            ..
        } | TurnItem::Reasoning {
            streaming: true,
            ..
        } | TurnItem::ProposedPlan {
            streaming: true,
            ..
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn projected(id: &str, position: u64, item: TurnItem) -> ProjectedTurnItem {
        ProjectedTurnItem {
            position,
            visibility: "local".into(),
            source_item_id: id.into(),
            created_at_ms: None,
            item,
        }
    }

    #[test]
    fn classifies_every_turn_item_kind_and_label() {
        let items = vec![
            projected("u", 0, TurnItem::user_message("hi")),
            projected(
                "a",
                1,
                TurnItem::AssistantMessage {
                    message_id: "m".into(),
                    text: "hello".into(),
                    streaming: true,
                },
            ),
            projected(
                "r",
                2,
                TurnItem::Reasoning {
                    text: "thinking".into(),
                    streaming: false,
                },
            ),
            projected(
                "p",
                3,
                TurnItem::ProposedPlan {
                    plan_id: "plan".into(),
                    markdown: "- step".into(),
                    streaming: false,
                },
            ),
            projected("t", 4, TurnItem::TodoList { steps: vec![] }),
            projected(
                "f",
                5,
                TurnItem::FileChange {
                    file_name: "a.rs".into(),
                    additions: Some(1),
                    deletions: Some(0),
                    diff_str: None,
                },
            ),
            projected(
                "c",
                6,
                TurnItem::CommandExecution {
                    input: "cargo test".into(),
                },
            ),
            projected(
                "n",
                7,
                TurnItem::Notification {
                    summary: "S".into(),
                    detail: Some("B".into()),
                    title: Some("T".into()),
                    body: None,
                },
            ),
            projected(
                "s",
                8,
                TurnItem::SystemNotice {
                    message: "sys".into(),
                    level: "info".into(),
                },
            ),
            projected(
                "e",
                9,
                TurnItem::Error {
                    title: "Err".into(),
                    message: "broken".into(),
                    failure: serde_json::Value::Null,
                },
            ),
            projected("o", 10, TurnItem::Other),
        ];
        let rows = derive_timeline_rows(&items);
        let kinds: Vec<_> = rows.iter().map(|r| r.kind).collect();
        assert_eq!(
            kinds,
            vec![
                TimelineRowKind::UserMessage,
                TimelineRowKind::AssistantMessage,
                TimelineRowKind::Reasoning,
                TimelineRowKind::ProposedPlan,
                TimelineRowKind::TodoList,
                TimelineRowKind::FileChange,
                TimelineRowKind::CommandExecution,
                TimelineRowKind::Notification,
                TimelineRowKind::SystemNotice,
                TimelineRowKind::Error,
                TimelineRowKind::Other,
            ]
        );
        assert_eq!(rows[0].label(), "You");
        assert_eq!(rows[1].label(), "Assistant");
        assert!(rows[2].kind.is_work());
        assert!(rows[0].kind.is_message());
        assert!(rows[1].streaming);
        assert!(!rows[2].streaming);
    }

    #[test]
    fn keeps_stable_ids_and_dedupes_missing_or_duplicate_source_ids() {
        let items = vec![
            projected("same", 0, TurnItem::user_message("a")),
            projected("", 4, TurnItem::user_message("b")),
            projected("same", 2, TurnItem::user_message("c")),
        ];
        let rows = derive_timeline_rows(&items);
        assert_eq!(rows[0].id, "same");
        assert_eq!(rows[0].dom_key(), "turn-item-same");
        assert_eq!(rows[1].id, "4-1");
        assert_eq!(rows[2].id, "same-1");
    }

    #[test]
    fn dom_key_strips_duplicate_turn_item_prefix() {
        let items = vec![
            projected("turn-item:message:abc", 0, TurnItem::user_message("a")),
            projected("turn-item-demo", 1, TurnItem::user_message("b")),
        ];
        let rows = derive_timeline_rows(&items);
        assert_eq!(rows[0].dom_key(), "turn-item-message:abc");
        assert_eq!(rows[1].dom_key(), "turn-item-demo");
    }

    #[test]
    fn marks_consecutive_user_messages_as_grouped() {
        let items = vec![
            projected("u1", 0, TurnItem::user_message("a")),
            projected("u2", 1, TurnItem::user_message("b")),
            projected(
                "a",
                2,
                TurnItem::AssistantMessage {
                    message_id: "m".into(),
                    text: "ok".into(),
                    streaming: false,
                },
            ),
            projected("u3", 3, TurnItem::user_message("c")),
        ];
        let rows = derive_timeline_rows(&items);
        assert!(rows[0].grouped_with_next);
        assert!(rows[1].grouped_with_previous);
        assert!(!rows[1].grouped_with_next);
        assert!(!rows[3].grouped_with_previous);
    }

    #[test]
    fn minimap_marks_only_user_turns_and_tracks_final_assistant_reply() {
        let items = vec![
            projected("u1", 0, TurnItem::user_message("first")),
            projected(
                "a1",
                1,
                TurnItem::AssistantMessage {
                    message_id: "m1".into(),
                    text: "draft".into(),
                    streaming: false,
                },
            ),
            projected(
                "a2",
                2,
                TurnItem::AssistantMessage {
                    message_id: "m2".into(),
                    text: "final".into(),
                    streaming: false,
                },
            ),
            projected("u2", 3, TurnItem::user_message("second")),
        ];
        let rows = derive_timeline_rows(&items);
        let marks = derive_timeline_minimap_items(&rows);
        assert_eq!(marks.len(), 2);
        assert_eq!(marks[0].id, "turn-item-u1");
        assert_eq!(marks[0].row_index, 0);
        assert_eq!(marks[0].user_text, "first");
        assert_eq!(marks[0].assistant_text.as_deref(), Some("final"));
        assert_eq!(marks[1].row_index, 3);
        assert_eq!(marks[1].assistant_text, None);
    }

    #[test]
    fn minimap_rail_height_and_mark_positions_follow_spacing() {
        let viewport_h = 1000.0;
        assert_eq!(timeline_minimap_rail_height(0, viewport_h), 0.0);
        assert_eq!(timeline_minimap_rail_height(1, viewport_h), 1.0);
        assert_eq!(timeline_minimap_rail_height(2, viewport_h), 8.0);
        assert_eq!(timeline_minimap_rail_height(10, viewport_h), 72.0);
        // 上游动态上限 max(64, timeline_h - 236)。
        assert_eq!(timeline_minimap_rail_height(100, viewport_h), 764.0);
        assert_eq!(timeline_minimap_rail_height(100, 200.0), 64.0);
        assert_eq!(timeline_minimap_mark_top(0, 1, 1.0), 0.0);
        assert_eq!(timeline_minimap_mark_top(0, 3, 16.0), 0.0);
        assert_eq!(timeline_minimap_mark_top(1, 3, 16.0), 8.0);
        assert_eq!(timeline_minimap_mark_top(2, 3, 16.0), 16.0);
    }

    #[test]
    fn minimap_merges_marks_when_rail_is_short() {
        assert_eq!(timeline_minimap_mark_count(40, 0.0), 40);
        assert_eq!(timeline_minimap_mark_count(40, 64.0), 13);
        assert_eq!(timeline_minimap_mark_count(2, 64.0), 2);
        assert_eq!(timeline_minimap_mark_index(0, 40, 14), 0);
        assert_eq!(timeline_minimap_mark_index(39, 40, 14), 13);
        assert_eq!(timeline_minimap_mark_index(20, 40, 40), 20);
    }

    #[test]
    fn minimap_current_index_from_visible_range() {
        let rows = [0, 4, 9, 15];
        assert_eq!(timeline_minimap_current_index(0, 3, &rows), Some(0));
        assert_eq!(timeline_minimap_current_index(5, 8, &rows), Some(1));
        assert_eq!(timeline_minimap_current_index(10, 14, &rows), Some(2));
        assert_eq!(timeline_minimap_current_index(16, 20, &rows), Some(3));
        assert_eq!(timeline_minimap_current_index(0, 0, &[]), None);
    }

    #[test]
    fn minimap_strip_width_narrows_with_distance_from_active() {
        let widths: Vec<f32> = (0..5).map(timeline_minimap_strip_width).collect();
        for (actual, expected) in widths.iter().zip([24.0, 16.008, 10.008, 7.992, 7.992]) {
            assert!((actual - expected).abs() < 0.001, "{actual} vs {expected}");
        }
    }

    #[test]
    fn minimap_strip_alpha_uses_discrete_tiers_and_in_view_overlay() {
        assert!((timeline_minimap_strip_alpha(0, false) - 0.60).abs() < 0.001);
        assert!((timeline_minimap_strip_alpha(1, false) - 0.25).abs() < 0.001);
        assert!((timeline_minimap_strip_alpha(3, false) - 0.25).abs() < 0.001);
        assert!((timeline_minimap_strip_alpha(0, true) - 0.60).abs() < 0.001);
        assert!((timeline_minimap_strip_alpha(1, true) - 0.55).abs() < 0.001);
        assert!(timeline_minimap_strip_alpha(1, true) > timeline_minimap_strip_alpha(1, false));
    }

    #[test]
    fn minimap_idle_strip_width_is_minimum_scale() {
        assert!((TIMELINE_MINIMAP_IDLE_STRIP_WIDTH - 7.992).abs() < 0.001);
        assert!(
            (TIMELINE_MINIMAP_IDLE_STRIP_WIDTH - timeline_minimap_strip_width(3)).abs() < 0.001
        );
    }

    #[test]
    fn working_and_worked_for_labels_match_upstream() {
        assert_eq!(format_whole_seconds_duration(0), "0s");
        assert_eq!(format_whole_seconds_duration(30_400), "30s");
        assert_eq!(format_whole_seconds_duration(61_000), "1m 1s");
        assert_eq!(format_whole_seconds_duration(3_661_000), "1h 1m 1s");
        assert_eq!(working_for_label(Some(1000), 31_000), "Working for 30s");
        assert_eq!(working_for_label(None, 31_000), "Working…");
        assert_eq!(
            worked_for_label(Some(1000), 31_000, false),
            "Worked for 30s"
        );
        assert_eq!(
            worked_for_label(Some(1000), 8_000, true),
            "You stopped after 7s"
        );
        assert_eq!(worked_for_label(None, 31_000, false), "Worked");
    }

    #[test]
    fn assistant_copy_state_matches_upstream_conditions() {
        assert_eq!(
            resolve_assistant_message_copy_state("hello", true, false).as_deref(),
            Some("hello")
        );
        assert_eq!(
            resolve_assistant_message_copy_state("  \n ", true, false),
            None
        );
        assert_eq!(
            resolve_assistant_message_copy_state("hello", false, false),
            None
        );
        assert_eq!(
            resolve_assistant_message_copy_state("hello", true, true),
            None
        );
    }

    #[test]
    fn attachment_size_and_lone_image_frame_match_upstream() {
        assert_eq!(format_attachment_size(0), "0 bytes");
        assert_eq!(format_attachment_size(1), "1 KB");
        assert_eq!(format_attachment_size(1024), "1 KB");
        assert_eq!(format_attachment_size(1025), "2 KB");
        assert_eq!(format_attachment_size(1024 * 1024), "1.0 MB");
        assert_eq!(format_attachment_size(1536 * 1024), "1.5 MB");
        assert_eq!(lone_image_frame_size((600.0, 400.0)), (288.0, 192.0));
        assert_eq!(lone_image_frame_size((10.0, 200.0)), (10.0, 192.0));
        assert_eq!(lone_image_frame_size((100.0, 40.0)), (100.0, 40.0));
    }

    #[test]
    fn attachment_chips_and_steer_intents() {
        use t3_contracts::ChatAttachment;
        let img = ChatAttachment::Image {
            id: "i".into(),
            name: "shot.png".into(),
            mime_type: "image/png".into(),
            size_bytes: 2048,
        };
        assert_eq!(attachment_chip_label(&img), "shot.png · 2 KB");
        assert_eq!(attachment_chip_label(&ChatAttachment::Other), "Attachment");
        assert!(is_steer_intent(Some("steer")));
        assert!(is_steer_intent(Some("promoted_queued_to_steer")));
        assert!(continues_steer(Some("steer"), Some("steer")));
        assert!(!continues_steer(Some("send"), Some("steer")));
    }

    #[test]
    fn project_timeline_entries_produces_eight_input_kinds_subset() {
        let items = vec![
            projected("u", 0, TurnItem::user_message("hi")),
            projected(
                "p",
                1,
                TurnItem::ProposedPlan {
                    plan_id: "p1".into(),
                    markdown: "- step".into(),
                    streaming: false,
                },
            ),
            projected(
                "f",
                2,
                TurnItem::FileChange {
                    file_name: "a.rs".into(),
                    additions: Some(1),
                    deletions: Some(0),
                    diff_str: None,
                },
            ),
            projected(
                "e",
                3,
                TurnItem::Error {
                    title: "Err".into(),
                    message: "broken".into(),
                    failure: serde_json::Value::Null,
                },
            ),
        ];
        let entries = project_timeline_entries(&items);
        assert_eq!(entries.len(), 4);
        assert!(matches!(entries[0], TimelineEntry::Message { .. }));
        assert!(matches!(entries[1], TimelineEntry::ProposedPlan { .. }));
        assert!(matches!(entries[2], TimelineEntry::Work { .. }));
        assert!(matches!(entries[3], TimelineEntry::Event { .. }));
        assert_eq!(
            entries.iter().map(TimelineEntry::id).collect::<Vec<_>>(),
            vec!["u", "p", "f", "e"]
        );
    }

    #[test]
    fn derives_work_toggle_for_consecutive_tool_calls_and_expands_on_demand() {
        let entries = project_timeline_entries(&[
            projected("u", 0, TurnItem::user_message("hi")),
            projected(
                "f1",
                1,
                TurnItem::FileChange {
                    file_name: "a.rs".into(),
                    additions: Some(1),
                    deletions: Some(0),
                    diff_str: None,
                },
            ),
            projected(
                "c1",
                2,
                TurnItem::CommandExecution {
                    input: "cargo test".into(),
                },
            ),
            projected("t", 3, TurnItem::TodoList { steps: vec![] }),
            projected(
                "a",
                4,
                TurnItem::AssistantMessage {
                    message_id: "m".into(),
                    text: "done".into(),
                    streaming: false,
                },
            ),
        ]);
        let collapsed = derive_messages_timeline_rows(&entries, &std::collections::HashSet::new());
        assert_eq!(collapsed.len(), 4);
        match &collapsed[1].content {
            MessagesTimelineRowContent::WorkToggle {
                hidden_count,
                summary,
                expanded,
                ..
            } => {
                assert_eq!(*hidden_count, 2);
                assert!(!expanded);
                assert_eq!(summary, "1 file changes · 1 commands");
            }
            other => panic!("expected work-toggle, got {other:?}"),
        }
        assert!(matches!(
            collapsed[2].content,
            MessagesTimelineRowContent::Work { .. }
        ));

        let mut expanded_ids = std::collections::HashSet::new();
        expanded_ids.insert("work-toggle:f1".to_owned());
        let expanded = derive_messages_timeline_rows(&entries, &expanded_ids);
        assert_eq!(expanded.len(), 6);
        assert!(matches!(
            expanded[2].content,
            MessagesTimelineRowContent::Work {
                continues_work_log: true,
                ..
            }
        ));
        assert!(expanded[2].continues_work_log);
    }

    #[test]
    fn tool_call_visibility_filters_only_hideable_rows() {
        use TimelineRowKind as K;
        let cases = ["showAll", "hideSuccessful", "hideAll", "zen", "unknown"];
        for visibility in cases {
            let expected = !matches!(visibility, "showAll" | "unknown");
            assert!(!timeline_row_hidden_by_tool_call_visibility(
                K::UserMessage,
                visibility
            ));
            assert!(!timeline_row_hidden_by_tool_call_visibility(
                K::AssistantMessage,
                visibility
            ));
            assert!(!timeline_row_hidden_by_tool_call_visibility(
                K::Reasoning,
                visibility
            ));
            assert!(!timeline_row_hidden_by_tool_call_visibility(
                K::Error,
                visibility
            ));
            assert_eq!(
                timeline_row_hidden_by_tool_call_visibility(K::FileChange, visibility),
                expected
            );
            assert_eq!(
                timeline_row_hidden_by_tool_call_visibility(K::CommandExecution, visibility),
                expected
            );
        }
    }

    #[test]
    fn follow_transitions_match_upstream_state_machine() {
        use TimelineFollow as F;
        use TimelineFollowEvent as E;

        assert_eq!(initial_timeline_follow(true), F::Following);
        assert_eq!(
            initial_timeline_follow(false),
            F::Released { at_end: false }
        );
        assert_eq!(
            transition_timeline_follow(F::Following, E::Navigated),
            F::Released { at_end: true }
        );
        assert_eq!(
            transition_timeline_follow(F::Released { at_end: true }, E::Navigated),
            F::Released { at_end: true }
        );
        assert_eq!(
            transition_timeline_follow(F::Released { at_end: false }, E::FollowEnd),
            F::Following
        );
        assert_eq!(
            transition_timeline_follow(F::Released { at_end: false }, E::ReachedEnd),
            F::Following
        );
        // 仍在 end band 内时保持 released，避免 scroll key 重新武装跟随。
        assert_eq!(
            transition_timeline_follow(F::Released { at_end: true }, E::ReachedEnd),
            F::Released { at_end: true }
        );
        assert_eq!(
            transition_timeline_follow(F::Released { at_end: true }, E::LeftEnd),
            F::Released { at_end: false }
        );
        // 流式 chunk 导致的单帧 leftEnd 不应释放 following。
        assert_eq!(
            transition_timeline_follow(F::Following, E::LeftEnd),
            F::Following
        );
    }

    #[test]
    fn navigation_releases_follow_matches_upstream_sources() {
        use TimelineNavigationSource as S;

        assert!(navigation_releases_follow(S::WheelUp, true, false));
        assert!(!navigation_releases_follow(S::WheelUp, false, true));
        assert!(!navigation_releases_follow(S::WheelDown, false, true));
        assert!(navigation_releases_follow(S::KeyUp, true, false));
        assert!(navigation_releases_follow(S::KeyDown, false, true));
        assert!(navigation_releases_follow(
            S::Pointer {
                on_scrollbar: false
            },
            false,
            true
        ));
        assert!(!navigation_releases_follow(
            S::Pointer {
                on_scrollbar: false
            },
            true,
            false
        ));
        assert!(navigation_releases_follow(
            S::Pointer { on_scrollbar: true },
            true,
            false
        ));
        assert!(navigation_releases_follow(S::Touch, false, true));
        assert!(navigation_releases_follow(S::Scroll, false, false));
        assert!(navigation_releases_follow(
            S::Command {
                releases_follow: true
            },
            false,
            false
        ));
        assert!(!navigation_releases_follow(
            S::Command {
                releases_follow: false
            },
            true,
            true
        ));
    }

    #[test]
    fn apply_timeline_navigation_releases_and_rearms_follow() {
        use TimelineFollow as F;
        use TimelineNavigationSource as S;

        // 向上滚轮（内容确实还能上滚）释放跟随（上游 navigated → Released{at_end:true}）。
        let released = apply_timeline_navigation(F::Following, S::WheelUp, true, true, false);
        assert_eq!(released, F::Released { at_end: true });
        // 向下滚轮在末端不释放。
        assert_eq!(
            apply_timeline_navigation(F::Following, S::WheelDown, false, false, true),
            F::Following
        );
        // 刚释放时 at_end 仍为 true，立刻滚到末端不会重新武装（需先 leftEnd）。
        assert_eq!(
            apply_timeline_navigation(released, S::WheelDown, false, false, true),
            F::Released { at_end: true }
        );
        // 释放后继续离开末端带（leftEnd），再滚回末端即重新武装。
        let left_end = apply_timeline_navigation(released, S::WheelUp, true, true, false);
        assert_eq!(left_end, F::Released { at_end: false });
        assert_eq!(
            apply_timeline_navigation(left_end, S::WheelDown, false, false, true),
            F::Following
        );
        // 命令可显式不释放跟随（如锚定新轮次）。
        assert_eq!(
            apply_timeline_navigation(
                F::Following,
                S::Command {
                    releases_follow: false
                },
                false,
                true,
                false
            ),
            F::Following
        );
    }

    #[test]
    fn observe_timeline_run_anchors_only_new_run_on_same_hydrated_thread() {
        let prev = TimelineRunObservation {
            thread_key: Some("t1".into()),
            hydrated: true,
            run_id: Some("r1".into()),
        };
        let (_, anchor) = observe_timeline_run(
            Some(&prev),
            TimelineRunObservation {
                thread_key: Some("t1".into()),
                hydrated: true,
                run_id: Some("r2".into()),
            },
            false,
            Some("m2".into()),
        );
        assert_eq!(anchor.as_deref(), Some("m2"));

        // 同一 run 不重复锚定。
        let (_, anchor) = observe_timeline_run(
            Some(&prev),
            TimelineRunObservation {
                thread_key: Some("t1".into()),
                hydrated: true,
                run_id: Some("r1".into()),
            },
            false,
            Some("m2".into()),
        );
        assert_eq!(anchor, None);

        // 排队中不锚定；切线程不锚定。
        let (obs, anchor) = observe_timeline_run(
            Some(&prev),
            TimelineRunObservation {
                thread_key: Some("t1".into()),
                hydrated: true,
                run_id: Some("r2".into()),
            },
            true,
            Some("m2".into()),
        );
        assert_eq!(anchor, None);
        assert_eq!(obs.run_id.as_deref(), Some("r1"));
        let (_, anchor) = observe_timeline_run(
            Some(&prev),
            TimelineRunObservation {
                thread_key: Some("t2".into()),
                hydrated: true,
                run_id: Some("r2".into()),
            },
            false,
            Some("m2".into()),
        );
        assert_eq!(anchor, None);
    }

    #[test]
    fn remember_timeline_position_caps_at_100_and_honors_live_follow() {
        let mut positions = std::collections::HashMap::new();
        for i in 0..101 {
            remember_timeline_position(
                &mut positions,
                format!("t{i}"),
                RememberedTimelinePosition {
                    row_id: "u1".into(),
                    offset_within_row: 4.0,
                    scroll_offset: 120.0,
                    at_end: false,
                },
                i == 100,
            );
        }
        assert_eq!(positions.len(), 100);
        assert!(positions.values().any(|pos| pos.at_end));
        assert!(positions.values().any(|pos| !pos.at_end));
        // 再次写入同一 key 时 live_follow_enabled 仍会强制 at_end = true。
        remember_timeline_position(
            &mut positions,
            "t50".into(),
            RememberedTimelinePosition {
                row_id: "u1".into(),
                offset_within_row: 0.0,
                scroll_offset: 10.0,
                at_end: false,
            },
            true,
        );
        assert!(positions["t50"].at_end);
    }

    #[test]
    fn minimap_preview_text_strips_markdown_and_folds_whitespace() {
        assert_eq!(
            timeline_minimap_preview_text("  hello\n\n  world  ").as_deref(),
            Some("hello world")
        );
        assert_eq!(
            timeline_minimap_preview_text("先看 **timeline** 的行分类，再补测试。").as_deref(),
            Some("先看 timeline 的行分类，再补测试。")
        );
        assert_eq!(
            timeline_minimap_preview_text("见 [docs](https://example.com) 与 `cargo check`")
                .as_deref(),
            Some("见 docs 与 cargo check")
        );
        assert_eq!(
            timeline_minimap_preview_text("# Title\n> *quoted*").as_deref(),
            Some("Title quoted")
        );
        assert_eq!(timeline_minimap_preview_text(" \n\t "), None);
    }
}
