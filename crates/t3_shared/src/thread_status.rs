//! 线程状态派生（t3code `threadStatus.ts` / `threadSettled.ts` / `threadSort.ts` /
//! `models.ts` / `SidebarThreadRow.tsx` 的纯逻辑）。
//!
//! 上游 `presentThreadShell` + `shellRuntime` 把原始 shell 投影成带 `latestRun` /
//! `runtime` 的摘要；那一步依赖 JSON 壳层，在 `t3_client::sidebar` 完成。
//! 这里只处理跨客户端共享的纯模型与判定：请求/连接/运行状态优先级、未读完成、
//! 失败已读、活动时间、运行时长、snooze 唤醒、状态徽标展示与行变淡规则。

use crate::timestamp::parse_iso_ms;

/// `OrchestrationV2RunStatus`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunStatus {
    Preparing,
    Queued,
    Starting,
    Running,
    Waiting,
    Completed,
    Interrupted,
    Failed,
    Cancelled,
    RolledBack,
}

impl RunStatus {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "preparing" => Self::Preparing,
            "queued" => Self::Queued,
            "starting" => Self::Starting,
            "running" => Self::Running,
            "waiting" => Self::Waiting,
            "completed" => Self::Completed,
            "interrupted" => Self::Interrupted,
            "failed" => Self::Failed,
            "cancelled" => Self::Cancelled,
            "rolled_back" => Self::RolledBack,
            _ => return None,
        })
    }

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Interrupted | Self::Failed | Self::Cancelled | Self::RolledBack
        )
    }

    pub fn is_active(self) -> bool {
        matches!(
            self,
            Self::Preparing | Self::Queued | Self::Starting | Self::Running | Self::Waiting
        )
    }
}

/// `OrchestrationV2ShellThreadStatus` 与 `ThreadRuntimeSummary["status"]`：`idle` 或运行态/终态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadStatusValue {
    Idle,
    Run(RunStatus),
}

impl ThreadStatusValue {
    pub fn parse(value: &str) -> Option<Self> {
        if value == "idle" {
            Some(Self::Idle)
        } else {
            RunStatus::parse(value).map(Self::Run)
        }
    }
}

/// `OrchestrationV2PendingBackgroundTask["kind"]`；未知/缺失按上游 fallback 视为 `background_task`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BackgroundTaskKind {
    Command,
    Monitor,
    Subagent,
    #[default]
    BackgroundTask,
}

impl BackgroundTaskKind {
    pub fn parse(value: &str) -> Self {
        match value {
            "command" => Self::Command,
            "monitor" => Self::Monitor,
            "subagent" => Self::Subagent,
            _ => Self::BackgroundTask,
        }
    }

    fn holds_completion(self) -> bool {
        matches!(self, Self::Subagent | Self::BackgroundTask)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PendingBackgroundTask {
    pub kind: BackgroundTaskKind,
    pub awaited: bool,
    pub needs_user_action: bool,
    pub needs_user_action_at: Option<String>,
}

/// `backgroundWorkHoldsCompletion`。
pub fn background_work_holds_completion(tasks: &[PendingBackgroundTask]) -> bool {
    tasks
        .iter()
        .any(|task| task.awaited || task.kind.holds_completion())
}

/// `backgroundWorkNeedsUserAction`。
pub fn background_work_needs_user_action(tasks: &[PendingBackgroundTask]) -> bool {
    tasks.iter().any(|task| task.needs_user_action)
}

/// `ThreadRunSummary`（`presentThreadShell` 的输出）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatestRun {
    pub run_id: String,
    pub status: RunStatus,
    pub requested_at: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
}

/// `ThreadRuntimeSummary`（`shellRuntime` 的输出）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Runtime {
    pub status: ThreadStatusValue,
    pub active_run_id: Option<String>,
    /// `None` = 字段缺失（`undefined`）；`Some(None)` = 显式 `null`；`Some(Some(ts))` = 时间戳。
    pub activity_started_at: Option<Option<String>>,
    pub last_error_class: Option<String>,
    pub updated_at: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeRequestKind {
    UserInput,
    AuthRefresh,
    Other,
}

impl RuntimeRequestKind {
    pub fn parse(value: &str) -> Self {
        match value {
            "user_input" => Self::UserInput,
            "auth_refresh" => Self::AuthRefresh,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingRuntimeRequest {
    pub kind: RuntimeRequestKind,
    pub created_at: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PendingSubagentRequest {
    Approval,
    UserInput,
}

impl PendingSubagentRequest {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "approval" => Some(Self::Approval),
            "user_input" => Some(Self::UserInput),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionPhase {
    Connecting,
    Reconnecting,
    Available,
    Offline,
    Error,
    Unsupported,
}

impl ConnectionPhase {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "connecting" => Self::Connecting,
            "reconnecting" => Self::Reconnecting,
            "available" => Self::Available,
            "offline" => Self::Offline,
            "error" => Self::Error,
            "unsupported" => Self::Unsupported,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettledOverride {
    Settled,
    Active,
}

impl SettledOverride {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "settled" => Some(Self::Settled),
            "active" => Some(Self::Active),
            _ => None,
        }
    }
}

/// 线程状态派生所需的输入（对齐 `EnvironmentThreadShell` 的相关字段）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadStatusInput {
    pub has_pending_approvals: bool,
    pub has_pending_user_input: bool,
    pub pending_user_input_at: Option<String>,
    pub pending_subagent_request: Option<PendingSubagentRequest>,
    pub pending_guest_message_count: u32,
    /// 上游 `source.pendingRuntimeRequest`。
    pub pending_runtime_request: Option<PendingRuntimeRequest>,
    pub pending_background_tasks: Vec<PendingBackgroundTask>,
    pub runtime: Option<Runtime>,
    pub latest_run: Option<LatestRun>,
    pub blocked_on_thread_wait: bool,
    pub connection_phase: Option<ConnectionPhase>,
    pub remote_working: bool,
    /// 上游 `source.latestRunQuiet`。
    pub latest_run_quiet: bool,
    pub last_visited_at: Option<String>,
    pub latest_user_message_at: Option<String>,
    pub updated_at: Option<String>,
    pub snoozed_until: Option<String>,
    pub snoozed_at: Option<String>,
    pub settled_override: Option<SettledOverride>,
    pub pinned_at: Option<String>,
    pub goal_active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadListStatus {
    Connecting,
    Reconnecting,
    Offline,
    Approval,
    Input,
    Action,
    Request,
    Preparing,
    Working,
    Waiting,
    Failed,
    Limited,
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadStatusIcon {
    Connection,
    Working,
    Waiting,
    Input,
    Action,
    Request,
    Approval,
    Failed,
    Done,
    Woke,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadStatusTone {
    Info,
    Muted,
    Warning,
    Indigo,
    Guest,
    Error,
    Success,
}

/// 状态徽标的展示信息（不含时长，时长由 `resolve_thread_status_badge` 补入）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThreadStatusPresentation {
    pub label: &'static str,
    pub icon: ThreadStatusIcon,
    pub tone: ThreadStatusTone,
}

/// 行右侧状态徽标：图标 + 文案 + 颜色语义 + 可选计时起点。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreadStatusBadge {
    pub label: &'static str,
    pub icon: ThreadStatusIcon,
    pub tone: ThreadStatusTone,
    pub duration_start: Option<String>,
}

/// 一次完整的侧边栏线程状态派生结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedThreadStatus {
    pub status: ThreadListStatus,
    pub badge: Option<ThreadStatusBadge>,
    pub woke_at: Option<String>,
    pub is_woke: bool,
    pub is_unread: bool,
    pub activity_at: Option<String>,
}

fn valid_timestamp(value: Option<&str>) -> Option<String> {
    value
        .filter(|value| parse_iso_ms(value).is_some())
        .map(str::to_owned)
}

fn parse_le(a: &str, b: &str) -> bool {
    match (parse_iso_ms(a), parse_iso_ms(b)) {
        (Some(a), Some(b)) => a <= b,
        _ => false,
    }
}

/// `hasUnseenCompletion`：最新运行完成且晚于已访问水位（静默/中断/取消不算）。
pub fn has_unseen_completion(input: &ThreadStatusInput) -> bool {
    let Some(run) = &input.latest_run else {
        return false;
    };
    let Some(completed_at) = run.completed_at.as_deref().filter(|s| !s.is_empty()) else {
        return false;
    };
    if matches!(run.status, RunStatus::Interrupted | RunStatus::Cancelled) {
        return false;
    }
    if input.latest_run_quiet {
        return false;
    }
    let Some(completed_ms) = parse_iso_ms(completed_at) else {
        return false;
    };
    let Some(visited) = input.last_visited_at.as_deref().filter(|s| !s.is_empty()) else {
        return false;
    };
    match parse_iso_ms(visited) {
        Some(visited_ms) => completed_ms > visited_ms,
        None => true,
    }
}

/// `waitsOnlyOnUserAction`：没有待回答的问题，代理只在等用户完成外部动作。
pub fn waits_only_on_user_action(input: &ThreadStatusInput) -> bool {
    input.pending_subagent_request != Some(PendingSubagentRequest::UserInput)
        && input
            .pending_runtime_request
            .as_ref()
            .is_none_or(|request| request.kind != RuntimeRequestKind::UserInput)
        && background_work_needs_user_action(&input.pending_background_tasks)
}

/// `resolveThreadRequest`：审批 > 输入/动作 > 访客请求。
pub fn resolve_thread_request(input: &ThreadStatusInput) -> Option<ThreadListStatus> {
    if input.has_pending_approvals
        || input.pending_subagent_request == Some(PendingSubagentRequest::Approval)
    {
        return Some(ThreadListStatus::Approval);
    }
    if input.has_pending_user_input
        || input.pending_subagent_request == Some(PendingSubagentRequest::UserInput)
    {
        return Some(if waits_only_on_user_action(input) {
            ThreadListStatus::Action
        } else {
            ThreadListStatus::Input
        });
    }
    if input.pending_guest_message_count > 0 {
        return Some(ThreadListStatus::Request);
    }
    None
}

/// `threadFollowsConnection`：运行中的线程或仍有挂起后台工作时跟随环境连接状态。
pub fn thread_follows_connection(input: &ThreadStatusInput) -> bool {
    let Some(runtime) = &input.runtime else {
        return false;
    };
    match runtime.status {
        ThreadStatusValue::Run(status) => status.is_active(),
        ThreadStatusValue::Idle => {
            background_work_holds_completion(&input.pending_background_tasks)
        }
    }
}

/// `resolveThreadConnectionStatus`。
pub fn resolve_thread_connection_status(input: &ThreadStatusInput) -> Option<ThreadListStatus> {
    if !thread_follows_connection(input) {
        return None;
    }
    match input.connection_phase? {
        ConnectionPhase::Connecting => Some(ThreadListStatus::Connecting),
        ConnectionPhase::Reconnecting => Some(ThreadListStatus::Reconnecting),
        ConnectionPhase::Available
        | ConnectionPhase::Offline
        | ConnectionPhase::Error
        | ConnectionPhase::Unsupported => Some(ThreadListStatus::Offline),
    }
}

/// `resolveThreadListStatus`。
pub fn resolve_thread_list_status(input: &ThreadStatusInput) -> ThreadListStatus {
    if let Some(request) = resolve_thread_request(input) {
        return request;
    }
    if let Some(connection) = resolve_thread_connection_status(input) {
        return connection;
    }
    let runtime_status = input.runtime.as_ref().map(|runtime| runtime.status);
    if runtime_status == Some(ThreadStatusValue::Run(RunStatus::Running))
        && input.blocked_on_thread_wait
    {
        return ThreadListStatus::Waiting;
    }
    if runtime_status == Some(ThreadStatusValue::Run(RunStatus::Preparing)) {
        return ThreadListStatus::Preparing;
    }
    if let Some(ThreadStatusValue::Run(status)) = runtime_status
        && matches!(
            status,
            RunStatus::Queued | RunStatus::Starting | RunStatus::Running | RunStatus::Waiting
        )
    {
        return ThreadListStatus::Working;
    }
    if runtime_status == Some(ThreadStatusValue::Idle) {
        return ThreadListStatus::Waiting;
    }
    if input.remote_working {
        return ThreadListStatus::Working;
    }
    if runtime_status == Some(ThreadStatusValue::Run(RunStatus::Failed)) {
        let limited = input
            .runtime
            .as_ref()
            .is_some_and(|runtime| runtime.last_error_class.as_deref() == Some("usage_limit"));
        return if limited {
            ThreadListStatus::Limited
        } else {
            ThreadListStatus::Failed
        };
    }
    ThreadListStatus::Ready
}

/// `hasUnseenRunFailure`：失败运行是否发生在最后访问之后。
pub fn has_unseen_run_failure(input: &ThreadStatusInput) -> bool {
    let Some(run) = &input.latest_run else {
        return false;
    };
    if run.status != RunStatus::Failed {
        return false;
    }
    let Some(visited) = input.last_visited_at.as_deref().filter(|s| !s.is_empty()) else {
        return true;
    };
    let failed_at = run
        .completed_at
        .as_deref()
        .or(run.started_at.as_deref())
        .or(run.requested_at.as_deref())
        .unwrap_or("");
    match (parse_iso_ms(failed_at), parse_iso_ms(visited)) {
        (Some(failed_ms), Some(visited_ms)) => failed_ms > visited_ms,
        _ => true,
    }
}

/// `resolveThreadListRowStatus`：已看到的失败回落到 `ready`。
pub fn resolve_thread_list_row_status(input: &ThreadStatusInput) -> ThreadListStatus {
    let status = resolve_thread_list_status(input);
    if status != ThreadListStatus::Failed
        || input.latest_run.as_ref().map(|run| run.status) != Some(RunStatus::Failed)
    {
        return status;
    }
    if has_unseen_run_failure(input) {
        status
    } else {
        ThreadListStatus::Ready
    }
}

/// `resolveThreadActivityTimestamp`：取用户消息与最新运行各时间戳中最大者，回退 `updatedAt`。
pub fn resolve_thread_activity_timestamp(input: &ThreadStatusInput) -> Option<String> {
    let run = input.latest_run.as_ref();
    let candidates = [
        input.latest_user_message_at.as_deref(),
        run.and_then(|run| run.requested_at.as_deref()),
        run.and_then(|run| run.started_at.as_deref()),
        run.and_then(|run| run.completed_at.as_deref()),
    ];
    let mut latest: Option<&str> = None;
    let mut latest_ms = i64::MIN;
    for candidate in candidates.into_iter().flatten() {
        let Some(ms) = parse_iso_ms(candidate) else {
            continue;
        };
        if latest.is_none() || ms > latest_ms {
            latest = Some(candidate);
            latest_ms = ms;
        }
    }
    if let Some(latest) = latest {
        return Some(latest.to_owned());
    }
    input
        .updated_at
        .as_deref()
        .and_then(|updated| parse_iso_ms(updated).map(|_| updated.to_owned()))
}

/// `resolveThreadWorkingStartedAt`：优先 `runtime.activityStartedAt`（区分缺失/null），
/// 否则取仍在运行且未完成的当前 run 的 `startedAt` / `requestedAt`。
pub fn resolve_thread_working_started_at(input: &ThreadStatusInput) -> Option<String> {
    let runtime = input.runtime.as_ref();
    if let Some(activity_started) = runtime.and_then(|runtime| runtime.activity_started_at.as_ref())
    {
        return valid_timestamp(activity_started.as_deref());
    }
    let run = input.latest_run.as_ref()?;
    if run.completed_at.is_none()
        && runtime
            .is_some_and(|runtime| runtime.active_run_id.as_deref() == Some(run.run_id.as_str()))
    {
        return valid_timestamp(run.started_at.as_deref())
            .or_else(|| valid_timestamp(run.requested_at.as_deref()));
    }
    None
}

/// `workingDurationShownMs`：前 60 秒按整秒、之后按整分钟显示。
pub fn working_duration_shown_ms(elapsed_ms: i64) -> i64 {
    let seconds = if elapsed_ms <= 0 {
        0
    } else {
        elapsed_ms / 1000
    };
    let shown = if seconds < 60 {
        seconds
    } else {
        seconds - (seconds % 60)
    };
    shown * 1000
}

/// `formatWorkingDurationLabel`：`Ns` / `Nm` / `Hh Mm`。
pub fn format_working_duration_label(elapsed_ms: i64) -> String {
    let seconds = if elapsed_ms <= 0 {
        0
    } else {
        elapsed_ms / 1000
    };
    if seconds < 60 {
        return format!("{seconds}s");
    }
    let minutes = seconds / 60;
    if minutes < 60 {
        return format!("{minutes}m");
    }
    format!("{}h {}m", minutes / 60, minutes % 60)
}

fn pending_question_at(input: &ThreadStatusInput) -> Option<String> {
    input.pending_user_input_at.clone().or_else(|| {
        input
            .pending_runtime_request
            .as_ref()
            .filter(|request| request.kind == RuntimeRequestKind::UserInput)
            .and_then(|request| request.created_at.clone())
    })
}

/// `failureEdgeAt`：区分「未失败」（`None`）与「失败但没有时间戳」（`Some(None)`）。
fn failure_edge_at(input: &ThreadStatusInput) -> Option<Option<String>> {
    let runtime = input.runtime.as_ref()?;
    if runtime.status != ThreadStatusValue::Run(RunStatus::Failed) {
        return None;
    }
    if input.latest_run.as_ref().map(|run| run.status) == Some(RunStatus::Failed) {
        return Some(
            input
                .latest_run
                .as_ref()
                .and_then(|run| run.completed_at.clone()),
        );
    }
    Some(Some(runtime.updated_at.clone()))
}

/// `threadRaisedHandWhileSnoozed`：新的审批/问题/失败会让 snooze 提前结束。
pub fn thread_raised_hand_while_snoozed(input: &ThreadStatusInput) -> bool {
    let request_not_question = input
        .pending_runtime_request
        .as_ref()
        .is_some_and(|request| request.kind != RuntimeRequestKind::UserInput);
    if input.has_pending_approvals || request_not_question {
        return true;
    }
    let question_at = pending_question_at(input);
    let has_question = input.has_pending_user_input
        || input
            .pending_runtime_request
            .as_ref()
            .is_some_and(|request| request.kind == RuntimeRequestKind::UserInput);
    if has_question {
        let question_was_already_snoozed = match (&input.snoozed_at, &question_at) {
            (Some(snoozed_at), Some(question_at)) => parse_le(question_at, snoozed_at),
            _ => false,
        };
        if !question_was_already_snoozed {
            return true;
        }
    }
    if input.pending_subagent_request.is_some() {
        return true;
    }
    if input.pending_guest_message_count > 0 {
        return true;
    }
    match failure_edge_at(input) {
        None => false,
        Some(None) => input.snoozed_at.is_none(),
        Some(Some(failed_at)) => match &input.snoozed_at {
            None => true,
            Some(snoozed_at) => match (parse_iso_ms(&failed_at), parse_iso_ms(snoozed_at)) {
                (Some(failed_ms), Some(snoozed_ms)) => failed_ms > snoozed_ms,
                _ => false,
            },
        },
    }
}

/// `threadWokeAt`：snooze 计时到点或被提前唤醒时返回唤醒时间戳。
pub fn thread_woke_at(input: &ThreadStatusInput, now_ms: i64) -> Option<String> {
    let snoozed_until = input.snoozed_until.as_deref()?;
    let wake_at_ms = parse_iso_ms(snoozed_until)?;
    if thread_raised_hand_while_snoozed(input) {
        let failed_at = failure_edge_at(input);
        let question_at = pending_question_at(input);
        let fresh_failure = match &failed_at {
            Some(Some(failed_at)) => match &input.snoozed_at {
                None => true,
                Some(snoozed_at) => match (parse_iso_ms(failed_at), parse_iso_ms(snoozed_at)) {
                    (Some(failed_ms), Some(snoozed_ms)) => failed_ms > snoozed_ms,
                    _ => false,
                },
            },
            _ => false,
        };
        let fresh_question = match (&question_at, &input.snoozed_at) {
            (Some(question_at), Some(snoozed_at)) => {
                match (parse_iso_ms(question_at), parse_iso_ms(snoozed_at)) {
                    (Some(question_ms), Some(snoozed_ms)) => question_ms > snoozed_ms,
                    _ => false,
                }
            }
            _ => false,
        };
        if fresh_failure {
            let failed_after_question = match (
                failed_at.as_ref().and_then(|value| value.as_deref()),
                question_at.as_deref(),
            ) {
                (Some(failed_at), Some(question_at)) => {
                    match (parse_iso_ms(failed_at), parse_iso_ms(question_at)) {
                        (Some(failed_ms), Some(question_ms)) => failed_ms >= question_ms,
                        _ => false,
                    }
                }
                _ => false,
            };
            if !fresh_question || failed_after_question {
                return failed_at.flatten();
            }
        }
        if fresh_question {
            return question_at;
        }
        if let Some(runtime) = input.runtime.as_ref() {
            return Some(runtime.updated_at.clone());
        }
        return input.snoozed_at.clone();
    }
    (wake_at_ms <= now_ms).then(|| snoozed_until.to_owned())
}

/// `resolveSidebarThreadStatus` 中的 `isWoke`。
pub fn thread_is_woke(
    woke_at: Option<&str>,
    last_visited_at: Option<&str>,
    settled_override: Option<SettledOverride>,
) -> bool {
    if settled_override == Some(SettledOverride::Settled) {
        return false;
    }
    let Some(woke_at) = woke_at else {
        return false;
    };
    let Some(woke_ms) = parse_iso_ms(woke_at) else {
        return false;
    };
    match last_visited_at {
        None => true,
        Some(visited) => match parse_iso_ms(visited) {
            None => true,
            Some(visited_ms) => visited_ms < woke_ms,
        },
    }
}

/// `resolveThreadStatusPresentation`（含连接状态分支）。
pub fn resolve_thread_status_presentation(
    status: ThreadListStatus,
    goal_active: bool,
    woke: bool,
    unread: bool,
) -> Option<ThreadStatusPresentation> {
    let presentation = |label, icon, tone| ThreadStatusPresentation { label, icon, tone };
    Some(match status {
        ThreadListStatus::Connecting => presentation(
            "Connecting",
            ThreadStatusIcon::Connection,
            ThreadStatusTone::Muted,
        ),
        ThreadListStatus::Reconnecting => presentation(
            "Reconnecting",
            ThreadStatusIcon::Connection,
            ThreadStatusTone::Muted,
        ),
        ThreadListStatus::Offline => presentation(
            "Offline",
            ThreadStatusIcon::Connection,
            ThreadStatusTone::Muted,
        ),
        ThreadListStatus::Preparing => presentation(
            "Setting up",
            ThreadStatusIcon::Working,
            ThreadStatusTone::Info,
        ),
        ThreadListStatus::Working => presentation(
            if goal_active { "Goal" } else { "Working" },
            ThreadStatusIcon::Working,
            ThreadStatusTone::Info,
        ),
        ThreadListStatus::Waiting => presentation(
            "Waiting",
            ThreadStatusIcon::Waiting,
            ThreadStatusTone::Muted,
        ),
        ThreadListStatus::Approval => presentation(
            "Approval",
            ThreadStatusIcon::Approval,
            ThreadStatusTone::Warning,
        ),
        ThreadListStatus::Input => {
            presentation("Input", ThreadStatusIcon::Input, ThreadStatusTone::Indigo)
        }
        ThreadListStatus::Action => presentation(
            "Needs you",
            ThreadStatusIcon::Action,
            ThreadStatusTone::Indigo,
        ),
        ThreadListStatus::Request => presentation(
            "Request",
            ThreadStatusIcon::Request,
            ThreadStatusTone::Guest,
        ),
        ThreadListStatus::Limited => presentation(
            "Limited",
            ThreadStatusIcon::Failed,
            ThreadStatusTone::Warning,
        ),
        ThreadListStatus::Failed => {
            presentation("Failed", ThreadStatusIcon::Failed, ThreadStatusTone::Error)
        }
        ThreadListStatus::Ready if woke => {
            presentation("Woke", ThreadStatusIcon::Woke, ThreadStatusTone::Info)
        }
        ThreadListStatus::Ready if unread => {
            presentation("Done", ThreadStatusIcon::Done, ThreadStatusTone::Success)
        }
        ThreadListStatus::Ready => return None,
    })
}

/// 状态徽标（展示 + 计时起点）。
pub fn resolve_thread_status_badge(
    input: &ThreadStatusInput,
    status: ThreadListStatus,
    woke: bool,
    unread: bool,
) -> Option<ThreadStatusBadge> {
    let presentation = resolve_thread_status_presentation(status, input.goal_active, woke, unread)?;
    let duration_start = match status {
        ThreadListStatus::Preparing | ThreadListStatus::Working => {
            resolve_thread_working_started_at(input)
        }
        ThreadListStatus::Waiting => input
            .latest_run
            .as_ref()
            .and_then(|run| run.completed_at.clone()),
        _ => None,
    };
    Some(ThreadStatusBadge {
        label: presentation.label,
        icon: presentation.icon,
        tone: presentation.tone,
        duration_start,
    })
}

/// 上游 `packages/client-runtime/src/state/threadList.ts` 的 `ThreadListSection`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarSection {
    Pinned,
    Active,
    Working,
    Snoozed,
    Settled,
}

impl SidebarSection {
    /// 上游 `SidebarThreadGroup.tsx:136`：Snoozed / Settled 货架默认折叠。
    pub fn starts_collapsed(self) -> bool {
        matches!(self, SidebarSection::Snoozed | SidebarSection::Settled)
    }
}

/// 上游 `effectiveSnoozed`：未到唤醒时间且期间没有举手（新请求/失败/访客消息）才处于 snoozed。
pub fn effective_snoozed(input: &ThreadStatusInput, now_ms: i64) -> bool {
    let Some(wake_at) = input.snoozed_until.as_deref() else {
        return false;
    };
    let Some(wake_ms) = parse_iso_ms(wake_at) else {
        return false;
    };
    if wake_ms <= now_ms {
        return false;
    }
    !thread_raised_hand_while_snoozed(input)
}

/// 上游 `resolveThreadListSection`：snoozed → settled → pinned → working → active。
pub fn resolve_thread_list_section(
    input: &ThreadStatusInput,
    now_ms: i64,
    pinned: bool,
    status: ThreadListStatus,
) -> SidebarSection {
    if effective_snoozed(input, now_ms) {
        return SidebarSection::Snoozed;
    }
    if input.settled_override == Some(SettledOverride::Settled) {
        return SidebarSection::Settled;
    }
    if pinned {
        return SidebarSection::Pinned;
    }
    // 上游 `workingShelfEnabled` 下，只有正在运行的未分组线程进 Working 货架。
    if matches!(
        status,
        ThreadListStatus::Preparing | ThreadListStatus::Working | ThreadListStatus::Waiting
    ) {
        return SidebarSection::Working;
    }
    SidebarSection::Active
}

/// 从 `ThreadStatusInput` 派生侧边栏分区（上游 `partitionThreadList` 的分区优先级）。
pub fn resolve_sidebar_section(
    input: &ThreadStatusInput,
    now_ms: i64,
    status: ThreadListStatus,
) -> SidebarSection {
    resolve_thread_list_section(input, now_ms, input.pinned_at.is_some(), status)
}

/// 一次完整派生：未读完成、行状态、woke、徽标与活动时间。
pub fn resolve_sidebar_thread_status(
    input: &ThreadStatusInput,
    now_ms: i64,
) -> ResolvedThreadStatus {
    let is_unread = has_unseen_completion(input);
    let status = resolve_thread_list_row_status(input);
    let woke_at = thread_woke_at(input, now_ms);
    let is_woke = thread_is_woke(
        woke_at.as_deref(),
        input.last_visited_at.as_deref(),
        input.settled_override,
    );
    let badge = resolve_thread_status_badge(input, status, is_woke, is_unread);
    let activity_at = resolve_thread_activity_timestamp(input);
    ResolvedThreadStatus {
        status,
        badge,
        woke_at,
        is_woke,
        is_unread,
        activity_at,
    }
}

/// `shouldRecedeThreadListRow`：忙碌或已读无新内容的行视觉上后退。
pub fn should_recede_thread_list_row(
    status: ThreadListStatus,
    is_unread: bool,
    is_woke: bool,
    is_active: bool,
    is_selected: bool,
) -> bool {
    if is_active
        || is_selected
        || matches!(
            status,
            ThreadListStatus::Input | ThreadListStatus::Action | ThreadListStatus::Request
        )
    {
        return false;
    }
    if matches!(
        status,
        ThreadListStatus::Preparing | ThreadListStatus::Working | ThreadListStatus::Waiting
    ) {
        return true;
    }
    if matches!(status, ThreadListStatus::Ready | ThreadListStatus::Approval) {
        return !is_unread && !is_woke;
    }
    false
}

/// 上游 `client-runtime/src/state/threadState.ts:23` 的 `ThreadSyncPhase`：
/// 时间线末尾在加载/同步/失败时的提示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadSyncPhase {
    Loading,
    Syncing,
    Failed,
}

impl ThreadSyncPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Loading => "Loading messages...",
            Self::Syncing => "Syncing messages...",
            Self::Failed => "Could not sync messages",
        }
    }
}

/// 对齐上游 `resolveThreadSyncPhase`（threadState.ts:25）。
pub fn resolve_thread_sync_phase(
    shell_exists: bool,
    detail_exists: bool,
    synchronizing: bool,
    has_error: bool,
) -> Option<ThreadSyncPhase> {
    if !shell_exists || !synchronizing {
        return None;
    }
    if has_error {
        Some(ThreadSyncPhase::Failed)
    } else if detail_exists {
        Some(ThreadSyncPhase::Syncing)
    } else {
        Some(ThreadSyncPhase::Loading)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: &str = "2026-12-30T12:00:00.000Z";
    const T1: &str = "2026-12-30T12:01:00.000Z";
    const T2: &str = "2026-12-30T12:02:00.000Z";
    const T3: &str = "2026-12-30T12:03:00.000Z";

    fn runtime(status: ThreadStatusValue) -> Runtime {
        Runtime {
            status,
            active_run_id: None,
            activity_started_at: None,
            last_error_class: None,
            updated_at: T0.to_owned(),
        }
    }

    fn failed_run(completed_at: Option<&str>) -> LatestRun {
        LatestRun {
            run_id: "run-1".into(),
            status: RunStatus::Failed,
            requested_at: Some(T0.to_owned()),
            started_at: None,
            completed_at: completed_at.map(str::to_owned),
        }
    }

    #[test]
    fn request_precedence_approval_input_action_request() {
        let mut input = ThreadStatusInput {
            has_pending_approvals: true,
            has_pending_user_input: true,
            pending_guest_message_count: 1,
            ..Default::default()
        };
        assert_eq!(
            resolve_thread_list_status(&input),
            ThreadListStatus::Approval
        );

        input.has_pending_approvals = false;
        assert_eq!(resolve_thread_list_status(&input), ThreadListStatus::Input);

        input.pending_runtime_request = Some(PendingRuntimeRequest {
            kind: RuntimeRequestKind::UserInput,
            created_at: Some(T0.into()),
        });
        assert_eq!(resolve_thread_list_status(&input), ThreadListStatus::Input);

        // 只有后台任务在等用户外部动作：从 Input 变成 Needs you。
        input.pending_runtime_request = None;
        input.has_pending_user_input = true;
        input.pending_background_tasks = vec![PendingBackgroundTask {
            kind: BackgroundTaskKind::Command,
            needs_user_action: true,
            ..Default::default()
        }];
        assert_eq!(resolve_thread_list_status(&input), ThreadListStatus::Action);

        input.has_pending_user_input = false;
        assert_eq!(
            resolve_thread_list_status(&input),
            ThreadListStatus::Request
        );

        input.pending_guest_message_count = 0;
        assert_eq!(resolve_thread_list_status(&input), ThreadListStatus::Ready);
    }

    #[test]
    fn runtime_status_ordering_and_connection_phase() {
        let mut input = ThreadStatusInput::default();
        assert_eq!(resolve_thread_list_status(&input), ThreadListStatus::Ready);

        input.remote_working = true;
        assert_eq!(
            resolve_thread_list_status(&input),
            ThreadListStatus::Working
        );
        input.remote_working = false;

        input.runtime = Some(runtime(ThreadStatusValue::Run(RunStatus::Preparing)));
        assert_eq!(
            resolve_thread_list_status(&input),
            ThreadListStatus::Preparing
        );
        assert_eq!(
            resolve_thread_working_started_at(&ThreadStatusInput {
                runtime: Some(Runtime {
                    activity_started_at: Some(Some(T1.into())),
                    ..runtime(ThreadStatusValue::Run(RunStatus::Preparing))
                }),
                ..Default::default()
            }),
            Some(T1.to_owned())
        );

        input.runtime = Some(runtime(ThreadStatusValue::Run(RunStatus::Starting)));
        assert_eq!(
            resolve_thread_list_status(&input),
            ThreadListStatus::Working
        );

        input.runtime = Some(runtime(ThreadStatusValue::Run(RunStatus::Running)));
        input.blocked_on_thread_wait = true;
        assert_eq!(
            resolve_thread_list_status(&input),
            ThreadListStatus::Waiting
        );
        input.blocked_on_thread_wait = false;

        // 运行中的线程跟随环境连接态。
        input.connection_phase = Some(ConnectionPhase::Connecting);
        assert_eq!(
            resolve_thread_list_status(&input),
            ThreadListStatus::Connecting
        );
        input.connection_phase = Some(ConnectionPhase::Available);
        assert_eq!(
            resolve_thread_list_status(&input),
            ThreadListStatus::Offline
        );
        // 空闲线程不跟随环境连接态。
        input.runtime = Some(runtime(ThreadStatusValue::Idle));
        assert_eq!(
            resolve_thread_list_status(&input),
            ThreadListStatus::Waiting
        );
        input.connection_phase = None;
        assert_eq!(
            resolve_thread_list_status(&input),
            ThreadListStatus::Waiting
        );

        input.runtime = Some(Runtime {
            last_error_class: Some("usage_limit".into()),
            ..runtime(ThreadStatusValue::Run(RunStatus::Failed))
        });
        assert_eq!(
            resolve_thread_list_status(&input),
            ThreadListStatus::Limited
        );
        input.runtime = Some(runtime(ThreadStatusValue::Run(RunStatus::Failed)));
        assert_eq!(resolve_thread_list_status(&input), ThreadListStatus::Failed);
    }

    #[test]
    fn background_work_parks_running_thread_at_idle() {
        let mut input = ThreadStatusInput {
            pending_background_tasks: vec![PendingBackgroundTask {
                kind: BackgroundTaskKind::Command,
                awaited: false,
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(!background_work_holds_completion(
            &input.pending_background_tasks
        ));

        input.pending_background_tasks[0].awaited = true;
        assert!(background_work_holds_completion(
            &input.pending_background_tasks
        ));
        input.runtime = Some(runtime(ThreadStatusValue::Idle));
        input.connection_phase = Some(ConnectionPhase::Reconnecting);
        assert!(thread_follows_connection(&input));
        assert_eq!(
            resolve_thread_list_status(&input),
            ThreadListStatus::Reconnecting
        );
    }

    #[test]
    fn unseen_completion_checks_quiet_status_and_timestamps() {
        let mut input = ThreadStatusInput {
            latest_run: Some(LatestRun {
                run_id: "run-1".into(),
                status: RunStatus::Completed,
                requested_at: Some(T0.into()),
                started_at: Some(T0.into()),
                completed_at: Some(T2.into()),
            }),
            last_visited_at: Some(T1.into()),
            ..Default::default()
        };
        assert!(has_unseen_completion(&input));

        input.last_visited_at = Some(T2.into());
        assert!(!has_unseen_completion(&input));
        input.last_visited_at = None;
        assert!(!has_unseen_completion(&input));
        input.last_visited_at = Some(T1.into());

        input.latest_run_quiet = true;
        assert!(!has_unseen_completion(&input));
        input.latest_run_quiet = false;

        input.latest_run.as_mut().unwrap().status = RunStatus::Interrupted;
        assert!(!has_unseen_completion(&input));
        input.latest_run.as_mut().unwrap().status = RunStatus::Cancelled;
        assert!(!has_unseen_completion(&input));
        input.latest_run.as_mut().unwrap().status = RunStatus::Completed;

        input.last_visited_at = Some("not-a-date".into());
        assert!(has_unseen_completion(&input));
        input.latest_run.as_mut().unwrap().completed_at = Some("bad".into());
        assert!(!has_unseen_completion(&input));
    }

    #[test]
    fn failed_row_settles_to_ready_after_seen_failure() {
        let mut input = ThreadStatusInput {
            latest_run: Some(failed_run(Some(T2))),
            runtime: Some(runtime(ThreadStatusValue::Run(RunStatus::Failed))),
            last_visited_at: Some(T1.into()),
            ..Default::default()
        };
        assert_eq!(
            resolve_thread_list_row_status(&input),
            ThreadListStatus::Failed
        );
        assert!(has_unseen_run_failure(&input));

        input.last_visited_at = Some(T3.into());
        assert!(!has_unseen_run_failure(&input));
        assert_eq!(resolve_thread_list_status(&input), ThreadListStatus::Failed);
        assert_eq!(
            resolve_thread_list_row_status(&input),
            ThreadListStatus::Ready
        );

        // 大部分时间戳缺失：无 lastVisited 视为未读失败；失败无完成时间回退 start/requested。
        input.last_visited_at = None;
        assert!(has_unseen_run_failure(&input));
        let mut fallback = input.clone();
        fallback.latest_run.as_mut().unwrap().completed_at = None;
        fallback.latest_run.as_mut().unwrap().started_at = Some(T2.into());
        fallback.last_visited_at = Some(T1.into());
        assert!(has_unseen_run_failure(&fallback));
        // runtime failed 但 latestRun 不是 failed：没有可定日期的失败，不回退 ready。
        let mut runtime_only = input.clone();
        runtime_only.latest_run.as_mut().unwrap().status = RunStatus::Cancelled;
        runtime_only.last_visited_at = Some(T3.into());
        assert_eq!(
            resolve_thread_list_row_status(&runtime_only),
            ThreadListStatus::Failed
        );
    }

    #[test]
    fn activity_timestamp_takes_latest_candidate_then_updated_at() {
        let input = ThreadStatusInput {
            latest_user_message_at: Some(T1.into()),
            latest_run: Some(LatestRun {
                run_id: "r".into(),
                status: RunStatus::Completed,
                requested_at: Some(T0.into()),
                started_at: Some(T2.into()),
                completed_at: Some(T1.into()),
            }),
            updated_at: Some(T3.into()),
            ..Default::default()
        };
        assert_eq!(resolve_thread_activity_timestamp(&input), Some(T2.into()));

        let fallback = ThreadStatusInput {
            latest_run: Some(LatestRun {
                run_id: "r".into(),
                status: RunStatus::Running,
                requested_at: None,
                started_at: None,
                completed_at: None,
            }),
            latest_user_message_at: None,
            updated_at: Some(T3.into()),
            ..Default::default()
        };
        assert_eq!(
            resolve_thread_activity_timestamp(&fallback),
            Some(T3.into())
        );
        let invalid = ThreadStatusInput {
            updated_at: Some("bad".into()),
            ..Default::default()
        };
        assert_eq!(resolve_thread_activity_timestamp(&invalid), None);
    }

    #[test]
    fn working_started_at_handles_activity_presence_and_active_run() {
        let run = LatestRun {
            run_id: "run-1".into(),
            status: RunStatus::Running,
            requested_at: Some(T0.into()),
            started_at: Some(T1.into()),
            completed_at: None,
        };
        let base = ThreadStatusInput {
            latest_run: Some(run),
            runtime: Some(Runtime {
                active_run_id: Some("run-1".into()),
                ..runtime(ThreadStatusValue::Run(RunStatus::Running))
            }),
            ..Default::default()
        };
        assert_eq!(resolve_thread_working_started_at(&base), Some(T1.into()));

        let mut explicit_null = base.clone();
        explicit_null.runtime.as_mut().unwrap().activity_started_at = Some(None);
        assert_eq!(resolve_thread_working_started_at(&explicit_null), None);

        let mut activity = base.clone();
        activity.runtime.as_mut().unwrap().activity_started_at = Some(Some(T2.into()));
        assert_eq!(
            resolve_thread_working_started_at(&activity),
            Some(T2.into())
        );

        let mut different_run = base.clone();
        different_run.runtime.as_mut().unwrap().active_run_id = Some("other".into());
        assert_eq!(resolve_thread_working_started_at(&different_run), None);

        let mut completed = base;
        completed.latest_run.as_mut().unwrap().completed_at = Some(T2.into());
        assert_eq!(resolve_thread_working_started_at(&completed), None);
    }

    #[test]
    fn working_duration_rounding_and_labels() {
        assert_eq!(format_working_duration_label(0), "0s");
        assert_eq!(format_working_duration_label(48_900), "48s");
        assert_eq!(format_working_duration_label(59_999), "59s");
        assert_eq!(format_working_duration_label(60_000), "1m");
        assert_eq!(format_working_duration_label(3_599_000), "59m");
        assert_eq!(format_working_duration_label(3_600_000), "1h 0m");
        assert_eq!(format_working_duration_label(3_725_000), "1h 2m");
        assert_eq!(format_working_duration_label(-5), "0s");
        assert_eq!(working_duration_shown_ms(59_900), 59_000);
        assert_eq!(working_duration_shown_ms(61_500), 60_000);
        assert_eq!(working_duration_shown_ms(125_000), 120_000);
        assert_eq!(working_duration_shown_ms(-10), 0);
    }

    #[test]
    fn snooze_wakes_on_timer_or_raised_hand() {
        let input = ThreadStatusInput {
            snoozed_until: Some(T2.into()),
            snoozed_at: Some(T0.into()),
            runtime: Some(runtime(ThreadStatusValue::Idle)),
            ..Default::default()
        };
        let now_before = parse_iso_ms(T1).unwrap();
        let now_after = parse_iso_ms(T3).unwrap();
        assert_eq!(thread_woke_at(&input, now_before), None);
        assert_eq!(thread_woke_at(&input, now_after), Some(T2.into()));

        // 既有问题在 snooze 之前已存在：不提前唤醒。
        let mut existing_question = input.clone();
        existing_question.has_pending_user_input = true;
        existing_question.pending_user_input_at = Some(T0.into());
        assert_eq!(thread_woke_at(&existing_question, now_before), None);
        assert_eq!(
            thread_woke_at(&existing_question, now_after),
            Some(T2.into())
        );

        // snooze 之后的新问题：按问题时间提前唤醒。
        existing_question.pending_user_input_at = Some(T1.into());
        assert_eq!(
            thread_woke_at(&existing_question, now_before),
            Some(T1.into())
        );

        // 审批/访客/后台请求都会唤醒。
        let mut approval = input.clone();
        approval.has_pending_approvals = true;
        assert_eq!(thread_woke_at(&approval, now_before), Some(T0.into()));

        // 新失败晚于 snooze：按失败完成时间唤醒。
        let mut failed = input.clone();
        failed.latest_run = Some(failed_run(Some(T1)));
        failed.runtime = Some(runtime(ThreadStatusValue::Run(RunStatus::Failed)));
        assert_eq!(thread_woke_at(&failed, now_before), Some(T1.into()));

        // 失败在 snooze 之前：继续等到定时。
        failed.latest_run = Some(failed_run(Some("2026-12-30T11:00:00.000Z")));
        assert_eq!(thread_woke_at(&failed, now_before), None);
    }

    #[test]
    fn woke_and_recede_rules() {
        assert!(thread_is_woke(Some(T2), Some(T1), None));
        assert!(!thread_is_woke(Some(T1), Some(T2), None));
        assert!(thread_is_woke(Some(T2), None, None));
        assert!(thread_is_woke(Some(T2), Some("bad"), None));
        assert!(!thread_is_woke(Some("bad"), None, None));
        assert!(!thread_is_woke(
            Some(T2),
            Some(T1),
            Some(SettledOverride::Settled)
        ));
        assert!(thread_is_woke(
            Some(T2),
            Some(T1),
            Some(SettledOverride::Active)
        ));

        assert!(!should_recede_thread_list_row(
            ThreadListStatus::Working,
            false,
            false,
            true,
            false
        ));
        assert!(should_recede_thread_list_row(
            ThreadListStatus::Working,
            false,
            false,
            false,
            false
        ));
        assert!(!should_recede_thread_list_row(
            ThreadListStatus::Input,
            false,
            false,
            false,
            false
        ));
        assert!(!should_recede_thread_list_row(
            ThreadListStatus::Ready,
            false,
            true,
            false,
            false
        ));
        assert!(should_recede_thread_list_row(
            ThreadListStatus::Ready,
            false,
            false,
            false,
            false
        ));
        assert!(!should_recede_thread_list_row(
            ThreadListStatus::Failed,
            true,
            false,
            false,
            false
        ));
    }

    #[test]
    fn resolved_badge_matches_upstream_presentation() {
        let mut input = ThreadStatusInput {
            runtime: Some(Runtime {
                activity_started_at: Some(Some(T0.into())),
                ..runtime(ThreadStatusValue::Run(RunStatus::Running))
            }),
            latest_user_message_at: Some(T0.into()),
            updated_at: Some(T0.into()),
            ..Default::default()
        };
        let resolved = resolve_sidebar_thread_status(&input, parse_iso_ms(T1).unwrap());
        assert_eq!(resolved.status, ThreadListStatus::Working);
        let badge = resolved.badge.unwrap();
        assert_eq!(badge.label, "Working");
        assert_eq!(badge.icon, ThreadStatusIcon::Working);
        assert_eq!(badge.tone, ThreadStatusTone::Info);
        assert_eq!(badge.duration_start, Some(T0.into()));

        input.goal_active = true;
        let goal = resolve_sidebar_thread_status(&input, parse_iso_ms(T1).unwrap());
        assert_eq!(goal.badge.unwrap().label, "Goal");

        let running =
            resolve_thread_status_presentation(ThreadListStatus::Working, true, false, false)
                .unwrap();
        assert_eq!(running.label, "Goal");

        // 空闲完成且未读 -> Done；已读 -> 无徽标。
        let done = ThreadStatusInput {
            latest_run: Some(LatestRun {
                run_id: "run".into(),
                status: RunStatus::Completed,
                requested_at: Some(T0.into()),
                started_at: Some(T0.into()),
                completed_at: Some(T1.into()),
            }),
            runtime: Some(runtime(ThreadStatusValue::Run(RunStatus::Completed))),
            last_visited_at: Some(T0.into()),
            updated_at: Some(T1.into()),
            ..Default::default()
        };
        let resolved_done = resolve_sidebar_thread_status(&done, parse_iso_ms(T2).unwrap());
        assert!(resolved_done.is_unread);
        assert_eq!(resolved_done.badge.as_ref().unwrap().label, "Done");

        let mut read = done;
        read.last_visited_at = Some(T2.into());
        let resolved_read = resolve_sidebar_thread_status(&read, parse_iso_ms(T2).unwrap());
        assert!(!resolved_read.is_unread);
        assert!(resolved_read.badge.is_none());

        // 失败徽标 + 已读时状态回落 Ready 无徽标。
        let failed = ThreadStatusInput {
            latest_run: Some(failed_run(Some(T1))),
            runtime: Some(runtime(ThreadStatusValue::Run(RunStatus::Failed))),
            last_visited_at: Some(T0.into()),
            updated_at: Some(T1.into()),
            ..Default::default()
        };
        let resolved_failed = resolve_sidebar_thread_status(&failed, parse_iso_ms(T2).unwrap());
        let failed_badge = resolved_failed.badge.unwrap();
        assert_eq!(failed_badge.label, "Failed");
        assert_eq!(failed_badge.tone, ThreadStatusTone::Error);
        assert_eq!(failed_badge.icon, ThreadStatusIcon::Failed);

        let mut seen_failed = failed;
        seen_failed.last_visited_at = Some(T2.into());
        let resolved_seen = resolve_sidebar_thread_status(&seen_failed, parse_iso_ms(T2).unwrap());
        assert_eq!(resolved_seen.status, ThreadListStatus::Ready);
        assert!(resolved_seen.badge.is_none());
    }

    #[test]
    fn sidebar_sections_follow_upstream_priority() {
        let now = parse_iso_ms(T2).unwrap();
        assert!(SidebarSection::Snoozed.starts_collapsed());
        assert!(SidebarSection::Settled.starts_collapsed());
        assert!(!SidebarSection::Working.starts_collapsed());

        let base = ThreadStatusInput {
            snoozed_until: Some("2026-12-30T21:00:00.000Z".into()),
            ..Default::default()
        };
        // Snooze 未到点且无举手事件 → Snoozed（优先于 settled/pinned/working）。
        assert_eq!(
            resolve_thread_list_section(&base, now, true, ThreadListStatus::Working),
            SidebarSection::Snoozed
        );
        // 到点后回落至 pinned。
        assert_eq!(
            resolve_thread_list_section(
                &base,
                parse_iso_ms("2026-12-30T21:01:00.000Z").unwrap(),
                true,
                ThreadListStatus::Working
            ),
            SidebarSection::Pinned
        );
        // 举手（新请求）解除 snooze。
        let mut raised = base.clone();
        raised.has_pending_approvals = true;
        assert!(!effective_snoozed(&raised, now));

        let settled = ThreadStatusInput {
            settled_override: Some(SettledOverride::Settled),
            ..Default::default()
        };
        assert_eq!(
            resolve_thread_list_section(&settled, now, true, ThreadListStatus::Working),
            SidebarSection::Settled
        );
        assert_eq!(
            resolve_thread_list_section(
                &ThreadStatusInput::default(),
                now,
                true,
                ThreadListStatus::Ready
            ),
            SidebarSection::Pinned
        );
        assert_eq!(
            resolve_thread_list_section(
                &ThreadStatusInput::default(),
                now,
                false,
                ThreadListStatus::Working
            ),
            SidebarSection::Working
        );
        assert_eq!(
            resolve_thread_list_section(
                &ThreadStatusInput::default(),
                now,
                false,
                ThreadListStatus::Failed
            ),
            SidebarSection::Active
        );
    }

    #[test]
    fn thread_sync_phase_matches_upstream_precedence() {
        assert_eq!(resolve_thread_sync_phase(false, false, true, false), None);
        assert_eq!(resolve_thread_sync_phase(true, false, false, false), None);
        assert_eq!(
            resolve_thread_sync_phase(true, false, true, false),
            Some(ThreadSyncPhase::Loading)
        );
        assert_eq!(
            resolve_thread_sync_phase(true, true, true, false),
            Some(ThreadSyncPhase::Syncing)
        );
        assert_eq!(
            resolve_thread_sync_phase(true, true, true, true),
            Some(ThreadSyncPhase::Failed)
        );
    }
}
