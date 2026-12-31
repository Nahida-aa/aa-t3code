//! 线程详情内容面板（对齐上游 `ThreadDetailsPanel.tsx`）。
//!
//! 容器与双形态由 `card.rs`（`ThreadDetailsCard.tsx`）负责；本模块按 `density` 生成
//! 区块行，显示项勾选菜单由 `items_menu.rs` 统一收口。

use rune::text;
use rune_kit::PopupItem;
use t3_shared::thread_details::{
    TaskStepStatus, ThreadDetailsData, ThreadDetailsDensity, UsageTone, context_tone,
    current_task_step, format_context_tokens, format_duration, is_visible, latest_task_steps,
    limit_tone, resolve_order, usage_limit_display_percent,
};

use crate::app::AppState;
use crate::chat::thread_details::card::{CHOOSE_KEY, details_divider, details_label, section};
use crate::theme::Theme;

const MAX_TEXT: usize = 72;

fn truncate_text(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() <= MAX_TEXT {
        return s.to_owned();
    }
    let prefix: String = s.chars().take(MAX_TEXT.saturating_sub(1)).collect();
    format!("{prefix}…")
}

/// 一条 `标签 + 值` 元数据行；标签持有稳定 key，值在同一行右侧弱化显示。
fn detail_row(id: &str, label: &str, value: String, theme: &Theme) -> PopupItem {
    PopupItem::new(id, label)
        .label_with(details_label(
            theme,
            label,
            format!("thread-details-row-{id}"),
        ))
        .description(truncate_text(&value))
}

fn tone_color(theme: &Theme, tone: Option<UsageTone>) -> rune::Color {
    match tone {
        Some(UsageTone::Error) => theme.palette.error_foreground,
        Some(UsageTone::Warning) => theme.palette.warning_foreground,
        None => theme.palette.fg,
    }
}

/// 上游 `UsageRow` 的纯文本等价行：标签 + 百分比/数值，语义色与 tone 一致。
fn usage_row(
    id: &str,
    label: &str,
    value: String,
    tone: Option<UsageTone>,
    theme: &Theme,
) -> PopupItem {
    PopupItem::new(id, label)
        .label_with(details_label(
            theme,
            label,
            format!("thread-details-usage-{id}"),
        ))
        .trailing(text(value).color(tone_color(theme, tone)))
}

/// 上游 `ThreadDetailsTasks`：`full` 显示全部步骤，`compact` 仅当前步骤 + 摘要。
fn task_rows(
    theme: &Theme,
    steps: &[t3_shared::thread_details::TaskStep],
    density: ThreadDetailsDensity,
) -> Vec<PopupItem> {
    let done = steps
        .iter()
        .filter(|step| step.status == TaskStepStatus::Completed)
        .count();
    let mut rows = vec![section("section-tasks", "Tasks", theme)];
    let current = current_task_step(steps);
    let color = if done == steps.len() {
        theme.palette.success_foreground
    } else {
        theme.palette.muted
    };
    rows.push(
        PopupItem::new("tasks-summary", "Completed")
            .label_with(details_label(
                theme,
                "Completed",
                "thread-details-tasks-summary",
            ))
            .trailing(text(format!("{done}/{}", steps.len())).color(color)),
    );
    if let Some(step) = current {
        rows.push(detail_row(
            "tasks-current",
            step.status.label(),
            step.text.clone(),
            theme,
        ));
    } else if done == steps.len() {
        rows.push(detail_row(
            "tasks-current",
            "Tasks",
            "All done".to_owned(),
            theme,
        ));
    }
    if density == ThreadDetailsDensity::Full {
        for (index, step) in steps.iter().enumerate() {
            let value = match step.duration_ms {
                Some(ms) => format!("{} · {}", step.text, format_duration(ms)),
                None => step.text.clone(),
            };
            rows.push(detail_row(
                &format!("task-{index}"),
                step.status.label(),
                value,
                theme,
            ));
        }
    }
    rows
}

/// 已有真实数据支撑的区块，对应上游 `THREAD_DETAILS_BLOCKS` 中的 block id。
fn block_rows(
    block: &str,
    s: &AppState,
    project_title: &str,
    details: &ThreadDetailsData,
    density: ThreadDetailsDensity,
    theme: &Theme,
) -> Vec<PopupItem> {
    let prefs = &s.thread_details_prefs;
    let mut rows = Vec::new();
    match block {
        "environment" if is_visible(&prefs.items, "environment") => {
            rows.push(section("section-environment", "Environment", theme));
            if let Some(env) = s.environment_label.as_deref() {
                rows.push(detail_row(
                    "environment",
                    "Environment",
                    env.to_owned(),
                    theme,
                ));
            }
            if let Some(instance) = details.provider_instance_id.as_deref() {
                rows.push(detail_row(
                    "provider",
                    "Provider",
                    instance.to_owned(),
                    theme,
                ));
            }
            if let Some(model) = details.model.as_deref() {
                rows.push(detail_row("model", "Model", model.to_owned(), theme));
            }
        }
        "workspace" if is_visible(&prefs.items, "workspace") => {
            rows.push(section("section-workspace", "Workspace", theme));
            rows.push(detail_row(
                "project",
                "Project",
                project_title.to_owned(),
                theme,
            ));
            if let Some(branch) = details.branch.as_deref() {
                rows.push(detail_row("branch", "Branch", branch.to_owned(), theme));
            }
            if let Some(worktree) = details.worktree_path.as_deref() {
                rows.push(detail_row(
                    "worktree",
                    "Worktree",
                    worktree.to_owned(),
                    theme,
                ));
            }
        }
        "branch" if is_visible(&prefs.items, "branch") => {
            if let Some(pr) = details.linked_pull_request.as_ref() {
                rows.push(detail_row(
                    "linked-pr",
                    "Pull request",
                    format!("#{}", pr.number),
                    theme,
                ));
            }
            for (index, pr) in details.pull_requests.iter().enumerate() {
                let mut value = format!("#{}", pr.number);
                if !pr.repository.is_empty() {
                    value.push_str(&format!(" · {}", pr.repository));
                }
                if let Some(title) = pr.title.as_deref() {
                    value.push_str(&format!(": {title}"));
                }
                if let Some(state) = pr.state.as_deref() {
                    value.push_str(&format!(" ({state})"));
                }
                rows.push(detail_row(&format!("pr-{index}"), "PR", value, theme));
            }
            for (index, issue) in details.issues.iter().enumerate() {
                let mut value = format!("{}: {}", issue.display_key, issue.title);
                if let Some(scope) = issue.scope.as_deref() {
                    value.push_str(&format!(" · {scope}"));
                }
                if let Some(tracker) = issue.tracker.as_deref() {
                    value.push_str(&format!(" ({tracker})"));
                }
                rows.push(detail_row(&format!("issue-{index}"), "Issue", value, theme));
            }
            if !rows.is_empty() {
                rows.insert(
                    0,
                    section("section-branch", "Branch and pull request", theme),
                );
            }
        }
        "relationships" if is_visible(&prefs.items, "lineage") => {
            if let Some(relationship) = details.lineage_relationship.as_deref() {
                rows.push(detail_row(
                    "lineage",
                    "Relationship",
                    relationship.to_owned(),
                    theme,
                ));
            }
            if let Some(parent) = details.launched_from.as_deref() {
                rows.push(detail_row(
                    "launched-from",
                    "Launched from",
                    parent.to_owned(),
                    theme,
                ));
            }
            if !rows.is_empty() {
                rows.insert(0, section("section-lineage", "Lineage", theme));
            }
            if !details.tags.is_empty() {
                rows.push(detail_row("tags", "Tags", details.tags.join(", "), theme));
            }
        }
        "scripts" if is_visible(&prefs.items, "scripts") => {
            let project_id = s
                .selected_thread
                .as_deref()
                .and_then(|id| s.threads.iter().find(|row| row.id == id))
                .map(|row| row.project_id.as_str());
            let scripts = project_id
                .and_then(|id| {
                    s.shell
                        .projects
                        .iter()
                        .find(|p| p.get("id").and_then(|v| v.as_str()) == Some(id))
                })
                .and_then(|project| project.get("scripts"))
                .and_then(|v| v.as_array());
            if let Some(scripts) = scripts {
                let parsed: Vec<(String, String)> = scripts
                    .iter()
                    .filter_map(|script| {
                        let name = script.get("name")?.as_str()?.trim();
                        let command = script.get("command")?.as_str()?.trim();
                        (!name.is_empty() && !command.is_empty())
                            .then(|| (name.to_owned(), command.to_owned()))
                    })
                    .collect();
                if !parsed.is_empty() {
                    rows.push(section("section-scripts", "Project scripts", theme));
                    for (index, (name, command)) in parsed.iter().enumerate() {
                        let mut value = name.clone();
                        if !command.is_empty() {
                            value.push_str(&format!(" · {command}"));
                        }
                        rows.push(detail_row(
                            &format!("script-{index}"),
                            "Script",
                            value,
                            theme,
                        ));
                    }
                }
            }
        }
        "tasks" if is_visible(&prefs.items, "tasks") => {
            let steps = latest_task_steps(
                &s.timeline
                    .items
                    .iter()
                    .map(|row| row.item.clone())
                    .collect::<Vec<_>>(),
            );
            if !steps.is_empty() {
                rows.extend(task_rows(theme, &steps, density));
            }
        }
        "usage" if is_visible(&prefs.items, "usage") => {
            if !details.usage_limits.is_empty() {
                rows.push(section("section-usage", "Usage limits", theme));
                let show_used = s.usage_limits_show_used;
                for (index, window) in details.usage_limits.iter().enumerate() {
                    let remaining = window.remaining_percent();
                    let displayed = usage_limit_display_percent(remaining, show_used);
                    let tone = limit_tone(remaining, false);
                    rows.push(usage_row(
                        &format!("usage-{index}"),
                        &window.label,
                        format!("{displayed}%"),
                        tone,
                        theme,
                    ));
                }
            }
        }
        "context" if is_visible(&prefs.items, "context") => {
            if let Some(ctx) = details.context_window.as_ref()
                && let Some(used) = ctx.used_percent()
            {
                let tone = context_tone(used);
                let value = match ctx.max_tokens {
                    Some(max) => format!(
                        "{} / {} · {used}%",
                        format_context_tokens(ctx.used_tokens),
                        format_context_tokens(max)
                    ),
                    None => format!("{} · {used}%", format_context_tokens(ctx.used_tokens)),
                };
                rows.push(section("section-context", "Context window", theme));
                rows.push(usage_row("context", "Context", value, tone, theme));
                if let Some(tick) = ctx.compact_tick_percent() {
                    rows.push(detail_row(
                        "context-compact",
                        "Compacts at",
                        format!("{tick}%"),
                        theme,
                    ));
                }
            }
        }
        _ => {}
    }
    rows
}

/// 上游 `ThreadDetailsPanel` 的 `children(density)`：essential 密度仅留顶部标识与选择入口，
/// compact 隐藏 tasks 明细与深层区块，full 显示全部有数据的区块。
pub(crate) fn build_items(
    s: &AppState,
    theme: &Theme,
    density: ThreadDetailsDensity,
) -> Vec<PopupItem> {
    let selected = s
        .selected_thread
        .as_deref()
        .and_then(|id| s.threads.iter().find(|row| row.id == id));
    let raw_thread = s.selected_thread.as_deref().and_then(|id| {
        s.shell
            .threads
            .iter()
            .find(|t| t.get("id").and_then(|v| v.as_str()) == Some(id))
    });
    let details = raw_thread
        .map(ThreadDetailsData::from_thread_shell)
        .unwrap_or_default();

    let mut items: Vec<PopupItem> = Vec::new();
    items.push(section("header", "Thread details", theme));
    if let Some(thread) = selected {
        let project_title = s
            .projects
            .iter()
            .find(|p| p.id == thread.project_id)
            .map(|p| p.title.as_str())
            .filter(|title| !title.is_empty())
            .unwrap_or(thread.project_title.as_str());
        let status = thread
            .badge
            .as_ref()
            .map(|badge| badge.label.to_owned())
            .unwrap_or_else(|| "Settled".to_owned());

        items.push(detail_row("title", "Title", thread.title.clone(), theme));
        items.push(detail_row(
            "activity",
            "Activity",
            thread.updated_at.clone(),
            theme,
        ));
        items.push(detail_row("status", "Status", status, theme));

        if density != ThreadDetailsDensity::Essential {
            for (index, block) in resolve_order(&s.thread_details_prefs.order)
                .into_iter()
                .enumerate()
            {
                if density == ThreadDetailsDensity::Compact
                    && matches!(block, "scripts" | "usage" | "context")
                {
                    continue;
                }
                let rows = block_rows(block, s, project_title, &details, density, theme);
                if rows.is_empty() {
                    continue;
                }
                items.push(details_divider(
                    theme,
                    &format!("divider-block-{index}-{block}"),
                ));
                items.extend(rows);
            }
        }
    } else {
        items.push(
            PopupItem::new("empty", "No thread selected").label_with(details_label(
                theme,
                "No thread selected",
                "thread-details-row-empty",
            )),
        );
    }

    let choose = if s.thread_details_items_open {
        PopupItem::new("choose-open", "Choose what to show")
            .label_with(
                details_label(theme, "Choose what to show", CHOOSE_KEY).color(theme.palette.accent),
            )
            .trailing(text("▴").color(theme.palette.muted))
    } else {
        PopupItem::new("choose", "Choose what to show")
            .label_with(details_label(theme, "Choose what to show", CHOOSE_KEY))
            .trailing(text("▾").color(theme.palette.muted))
    };
    items.push(details_divider(theme, "divider-choose"));
    items.push(choose);
    items
}
