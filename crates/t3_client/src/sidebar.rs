//! 侧边栏线程的原始 shell JSON 投影。
//!
//! 对齐上游 `packages/client-runtime/src/state/models.ts` 的 `presentThreadShell` 与
//! `shellRuntime`：把服务端 `OrchestrationV2ThreadShell`（JSON `Value`）投影成
//! [`ThreadStatusInput`]，再交给 `t3_shared::thread_status` 派生状态徽标、未读、
//! 唤醒与活动时间。这一层是纯函数，不依赖 Rune，GUI/CLI 共用。

use serde_json::Value;
use t3_shared::thread_status::{
    BackgroundTaskKind, ConnectionPhase, LatestRun, PendingBackgroundTask, PendingRuntimeRequest,
    PendingSubagentRequest, ResolvedThreadStatus, RunStatus, Runtime, RuntimeRequestKind,
    SettledOverride, ThreadStatusInput, ThreadStatusValue, background_work_holds_completion,
    background_work_needs_user_action, resolve_sidebar_thread_status,
};

fn string_field(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn bool_field(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool) == Some(true)
}

fn runtime_request(value: &Value) -> Option<PendingRuntimeRequest> {
    let request = value.get("pendingRuntimeRequest")?;
    if request.is_null() {
        return None;
    }
    let kind = string_field(request, "kind")
        .map(|kind| RuntimeRequestKind::parse(&kind))
        .unwrap_or(RuntimeRequestKind::Other);
    Some(PendingRuntimeRequest {
        kind,
        created_at: string_field(request, "createdAt"),
    })
}

fn background_tasks(value: &Value) -> Vec<PendingBackgroundTask> {
    value
        .get("pendingBackgroundTasks")
        .and_then(Value::as_array)
        .map(|tasks| {
            tasks
                .iter()
                .map(|task| {
                    let kind = string_field(task, "kind")
                        .map(|kind| BackgroundTaskKind::parse(&kind))
                        .unwrap_or_default();
                    PendingBackgroundTask {
                        kind,
                        awaited: bool_field(task, "awaited"),
                        needs_user_action: bool_field(task, "needsUserAction"),
                        needs_user_action_at: string_field(task, "needsUserActionAt"),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn activity_started_at(value: &Value) -> Option<Option<String>> {
    match value.get("activityRunStartedAt") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::String(value)) => Some(Some(value.clone())),
        Some(_) => Some(None),
    }
}

fn parse_activity_run_status(value: &Value) -> Option<RunStatus> {
    let status = RunStatus::parse(value.get("activityRunStatus")?.as_str()?)?;
    matches!(
        status,
        RunStatus::Preparing | RunStatus::Starting | RunStatus::Running | RunStatus::Waiting
    )
    .then_some(status)
}

/// `presentThreadShell` + `shellRuntime` + `presentThreadShell` 的请求/输入布尔字段。
pub fn thread_status_input(shell: &Value) -> ThreadStatusInput {
    let updated_at = string_field(shell, "updatedAt");
    let status = string_field(shell, "status")
        .and_then(|status| ThreadStatusValue::parse(&status))
        .unwrap_or(ThreadStatusValue::Idle);
    let latest_run_id = string_field(shell, "latestRunId");
    let tasks = background_tasks(shell);
    let waits_on_user_action = background_work_needs_user_action(&tasks);
    let request = runtime_request(shell);
    let has_pending_approvals = request.as_ref().is_some_and(|request| {
        request.kind != RuntimeRequestKind::UserInput
            && request.kind != RuntimeRequestKind::AuthRefresh
    });
    let has_pending_user_input = request
        .as_ref()
        .is_some_and(|request| request.kind == RuntimeRequestKind::UserInput)
        || waits_on_user_action;
    let mut pending_user_input_at = request
        .as_ref()
        .filter(|request| request.kind == RuntimeRequestKind::UserInput)
        .and_then(|request| request.created_at.clone());
    for task in &tasks {
        if !task.needs_user_action {
            continue;
        }
        let Some(at) = task.needs_user_action_at.as_ref() else {
            continue;
        };
        if pending_user_input_at
            .as_ref()
            .is_none_or(|newest| at > newest)
        {
            pending_user_input_at = Some(at.clone());
        }
    }

    let latest_run = latest_run_id.map(|run_id| {
        let run_status = match status {
            ThreadStatusValue::Idle => RunStatus::Completed,
            ThreadStatusValue::Run(run_status) => run_status,
        };
        let completed_at = match shell.get("latestRunCompletedAt") {
            None => {
                let terminal = match status {
                    ThreadStatusValue::Idle => true,
                    ThreadStatusValue::Run(status) => status.is_terminal(),
                };
                (status == ThreadStatusValue::Idle || terminal)
                    .then(|| updated_at.clone().unwrap_or_default())
            }
            Some(Value::Null) => None,
            Some(Value::String(value)) => Some(value.clone()),
            Some(_) => None,
        };
        LatestRun {
            run_id,
            status: run_status,
            requested_at: string_field(shell, "latestRunRequestedAt"),
            started_at: string_field(shell, "latestRunStartedAt"),
            completed_at,
        }
    });

    let activity_status = parse_activity_run_status(shell);
    let park_at_idle = background_work_holds_completion(&tasks)
        && status != ThreadStatusValue::Run(RunStatus::Failed);
    let runtime = if latest_run.is_none() && !park_at_idle && activity_status.is_none() {
        None
    } else {
        let runtime_status = if park_at_idle {
            ThreadStatusValue::Idle
        } else {
            activity_status
                .map(ThreadStatusValue::Run)
                .unwrap_or(status)
        };
        Some(Runtime {
            status: runtime_status,
            active_run_id: string_field(shell, "activeRunId"),
            activity_started_at: activity_started_at(shell),
            last_error_class: string_field(shell, "lastErrorClass"),
            updated_at: updated_at.clone().unwrap_or_default(),
        })
    };

    ThreadStatusInput {
        has_pending_approvals,
        has_pending_user_input,
        pending_user_input_at,
        pending_subagent_request: string_field(shell, "pendingSubagentRequest")
            .and_then(|value| PendingSubagentRequest::parse(&value)),
        pending_guest_message_count: shell
            .get("pendingGuestMessageCount")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32,
        pending_runtime_request: request,
        pending_background_tasks: tasks,
        runtime,
        latest_run,
        blocked_on_thread_wait: bool_field(shell, "blockedOnThreadWait"),
        connection_phase: string_field(shell, "connectionPhase")
            .and_then(|phase| ConnectionPhase::parse(&phase)),
        remote_working: bool_field(shell, "remoteWorking"),
        latest_run_quiet: bool_field(shell, "latestRunQuiet"),
        last_visited_at: string_field(shell, "lastVisitedAt"),
        latest_user_message_at: string_field(shell, "latestUserMessageAt"),
        updated_at,
        snoozed_until: string_field(shell, "snoozedUntil"),
        snoozed_at: string_field(shell, "snoozedAt"),
        settled_override: string_field(shell, "settledOverride")
            .and_then(|value| SettledOverride::parse(&value)),
        pinned_at: string_field(shell, "pinnedAt"),
        goal_active: shell
            .get("goal")
            .and_then(|goal| goal.get("status"))
            .and_then(Value::as_str)
            == Some("active"),
    }
}

/// 从原始 shell JSON 解析完整侧边栏线程状态（状态、徽标、woke、未读、活动时间）。
pub fn resolve_thread_status(shell: &Value, now_ms: i64) -> ResolvedThreadStatus {
    resolve_sidebar_thread_status(&thread_status_input(shell), now_ms)
}

/// 从原始 shell JSON 派生侧边栏分区（Working / Snoozed / Settled / Pinned / Active）。
pub fn resolve_thread_section(
    shell: &Value,
    now_ms: i64,
    status: t3_shared::thread_status::ThreadListStatus,
) -> t3_shared::thread_status::SidebarSection {
    t3_shared::thread_status::resolve_sidebar_section(&thread_status_input(shell), now_ms, status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t3_shared::thread_status::{
        ThreadListStatus, ThreadStatusIcon, ThreadStatusTone, ThreadStatusValue,
    };
    use t3_shared::timestamp::parse_iso_ms;

    fn live_failed_shell() -> Value {
        serde_json::json!({
            "id": "thread:1",
            "projectId": "project:1",
            "title": "New thread",
            "status": "failed",
            "latestRunId": "run:1",
            "latestRunRequestedAt": "2026-12-30T20:45:37.881Z",
            "latestRunStartedAt": null,
            "latestRunCompletedAt": "2026-12-30T20:45:46.230Z",
            "activeRunId": null,
            "activityRunStartedAt": null,
            "activityRunStatus": null,
            "blockedOnThreadWait": false,
            "pendingRuntimeRequest": null,
            "pendingBackgroundTasks": [],
            "pendingGuestMessageCount": 0,
            "lastVisitedAt": "2026-12-27T19:11:06.625Z",
            "lastErrorClass": "provider_error",
            "goal": null,
            "latestRunQuiet": false,
            "latestUserMessageAt": "2026-12-30T20:45:37.881Z",
            "updatedAt": "2026-12-30T20:45:46.347Z",
            "settledOverride": null,
            "settledAt": null,
            "snoozedUntil": null,
            "snoozedAt": null,
            "pinnedAt": null,
            "createdAt": "2026-12-27T18:01:37.695Z"
        })
    }

    #[test]
    fn failed_live_shape_projects_to_failed_badge() {
        let shell = live_failed_shell();
        let input = thread_status_input(&shell);
        assert!(!input.has_pending_approvals);
        assert!(!input.has_pending_user_input);
        assert!(matches!(
            input.runtime.as_ref().map(|runtime| runtime.status),
            Some(ThreadStatusValue::Run(RunStatus::Failed))
        ));
        assert_eq!(
            input.latest_run.as_ref().map(|run| run.status),
            Some(RunStatus::Failed)
        );
        let resolved = resolve_thread_status(&shell, 1_798_600_000_000);
        assert_eq!(resolved.status, ThreadListStatus::Failed);
        let badge = resolved.badge.expect("failed badge");
        assert_eq!(badge.label, "Failed");
        assert_eq!(badge.icon, ThreadStatusIcon::Failed);
        assert_eq!(badge.tone, ThreadStatusTone::Error);
        assert_eq!(
            resolved.activity_at.as_deref(),
            Some("2026-12-30T20:45:46.230Z")
        );
    }

    #[test]
    fn missing_latest_run_completed_at_falls_back_to_updated_at_only_when_terminal() {
        let mut shell = live_failed_shell();
        shell
            .as_object_mut()
            .unwrap()
            .remove("latestRunCompletedAt");
        let input = thread_status_input(&shell);
        assert_eq!(
            input
                .latest_run
                .as_ref()
                .and_then(|run| run.completed_at.as_deref()),
            Some("2026-12-30T20:45:46.347Z")
        );

        let mut running = live_failed_shell();
        running["status"] = serde_json::json!("running");
        running
            .as_object_mut()
            .unwrap()
            .remove("latestRunCompletedAt");
        let input = thread_status_input(&running);
        assert_eq!(
            input
                .latest_run
                .as_ref()
                .and_then(|run| run.completed_at.clone()),
            None
        );

        let mut explicit_null = live_failed_shell();
        explicit_null["latestRunCompletedAt"] = Value::Null;
        let input = thread_status_input(&explicit_null);
        assert_eq!(
            input
                .latest_run
                .as_ref()
                .and_then(|run| run.completed_at.clone()),
            None
        );
    }

    #[test]
    fn shell_runtime_requires_latest_run_or_background_work_or_activity() {
        let shell = serde_json::json!({
            "id": "t",
            "status": "ready",
            "latestRunId": null,
            "activityRunStatus": null,
            "pendingBackgroundTasks": [],
            "updatedAt": "2026-12-30T12:00:00.000Z"
        });
        let input = thread_status_input(&shell);
        assert!(input.runtime.is_none());
        assert!(input.latest_run.is_none());
        let resolved = resolve_thread_status(&shell, 1_798_600_000_000);
        assert_eq!(resolved.status, ThreadListStatus::Ready);
        assert!(resolved.badge.is_none());

        // 活动运行没有 run：runtime 仍然存在。
        let mut activity = shell.clone();
        activity["activityRunStatus"] = serde_json::json!("preparing");
        let input = thread_status_input(&activity);
        assert!(matches!(
            input.runtime.as_ref().map(|runtime| runtime.status),
            Some(ThreadStatusValue::Run(RunStatus::Preparing))
        ));

        // awaited 后台任务在非 failed 线程上 park 到 idle；failed 不 park。
        let mut held = shell.clone();
        held["pendingBackgroundTasks"] =
            serde_json::json!([{ "kind": "command", "awaited": true }]);
        let input = thread_status_input(&held);
        assert!(matches!(
            input.runtime.as_ref().map(|runtime| runtime.status),
            Some(ThreadStatusValue::Idle)
        ));
        // failed 线程不再 park；缺少 latestRunId 且无 activity 时 runtime 为空。
        let mut failed = held.clone();
        failed["status"] = serde_json::json!("failed");
        let input = thread_status_input(&failed);
        assert!(input.runtime.is_none());
        let mut failed_with_run = failed;
        failed_with_run["latestRunId"] = serde_json::json!("run:1");
        let input = thread_status_input(&failed_with_run);
        assert!(matches!(
            input.runtime.as_ref().map(|runtime| runtime.status),
            Some(ThreadStatusValue::Run(RunStatus::Failed))
        ));
    }

    #[test]
    fn runtime_request_and_background_tasks_drive_input_and_action() {
        let base = serde_json::json!({
            "id": "t",
            "status": "running",
            "latestRunId": "run:1",
            "activityRunStatus": "running",
            "latestRunCompletedAt": null,
            "pendingRuntimeRequest": { "id": "req", "kind": "user_input", "createdAt": "2026-12-30T12:01:00.000Z" },
            "pendingBackgroundTasks": [],
            "updatedAt": "2026-12-30T12:00:00.000Z"
        });
        let input = thread_status_input(&base);
        assert!(input.has_pending_user_input);
        assert!(!input.has_pending_approvals);
        assert_eq!(
            input.pending_user_input_at.as_deref(),
            Some("2026-12-30T12:01:00.000Z")
        );
        assert_eq!(
            resolve_thread_status(&base, 1_798_600_000_000).status,
            ThreadListStatus::Input
        );

        let mut approval = base.clone();
        approval["pendingRuntimeRequest"] = serde_json::json!({
            "id": "req", "kind": "command_execution", "createdAt": "2026-12-30T12:01:00.000Z"
        });
        let input = thread_status_input(&approval);
        assert!(input.has_pending_approvals);
        assert!(!input.has_pending_user_input);
        assert_eq!(
            resolve_thread_status(&approval, 1_798_600_000_000).status,
            ThreadListStatus::Approval
        );

        let auth_refresh = {
            let mut value = base.clone();
            value["pendingRuntimeRequest"] = serde_json::json!({
                "id": "req", "kind": "auth_refresh", "createdAt": "2026-12-30T12:01:00.000Z"
            });
            value
        };
        let input = thread_status_input(&auth_refresh);
        assert!(!input.has_pending_approvals);
        assert!(!input.has_pending_user_input);

        // 后台任务 needsUserAction：无 runtime 问题卡片时为 Needs you，并带待处理时间。
        let action = serde_json::json!({
            "id": "t",
            "status": "idle",
            "latestRunId": null,
            "pendingRuntimeRequest": null,
            "pendingBackgroundTasks": [{
                "kind": "command",
                "needsUserAction": true,
                "needsUserActionAt": "2026-12-30T12:02:00.000Z"
            }],
            "updatedAt": "2026-12-30T12:00:00.000Z"
        });
        let input = thread_status_input(&action);
        assert!(input.has_pending_user_input);
        assert_eq!(
            input.pending_user_input_at.as_deref(),
            Some("2026-12-30T12:02:00.000Z")
        );
        assert_eq!(
            resolve_thread_status(&action, 1_798_600_000_000).status,
            ThreadListStatus::Action
        );
    }

    #[test]
    fn resolve_thread_section_maps_shell_triage_fields() {
        use t3_shared::thread_status::SidebarSection;
        let now = parse_iso_ms("2026-12-30T20:50:00.000Z").unwrap();
        let active = serde_json::json!({ "status": "ready" });
        assert_eq!(
            resolve_thread_section(&active, now, ThreadListStatus::Ready),
            SidebarSection::Active
        );
        assert_eq!(
            resolve_thread_section(
                &serde_json::json!({ "status": "ready", "pinnedAt": "2026-12-30T20:00:00.000Z" }),
                now,
                ThreadListStatus::Ready,
            ),
            SidebarSection::Pinned
        );
        assert_eq!(
            resolve_thread_section(
                &serde_json::json!({ "status": "ready", "settledOverride": "settled" }),
                now,
                ThreadListStatus::Ready,
            ),
            SidebarSection::Settled
        );
        assert_eq!(
            resolve_thread_section(
                &serde_json::json!({
                    "status": "ready",
                    "snoozedUntil": "2026-12-31T00:00:00.000Z",
                    "snoozedAt": "2026-12-30T20:00:00.000Z"
                }),
                now,
                ThreadListStatus::Ready,
            ),
            SidebarSection::Snoozed
        );
        assert_eq!(
            resolve_thread_section(&active, now, ThreadListStatus::Working),
            SidebarSection::Working
        );
    }
}
