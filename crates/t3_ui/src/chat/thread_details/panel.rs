//! 线程详情内容面板（对齐上游 `ThreadDetailsPanel.tsx` 与 `ThreadDetailsBlocks.tsx`）。
//!
//! 卡片容器与双形态由 `card.rs` 负责；显示项菜单由 `items_menu.rs` 负责。
//! 本模块按 `THREAD_DETAILS_BLOCKS` 的顺序与分组（group runs）生成区块行：
//!   - workspace 组：environment / workspace / openIn / scripts
//!   - versionControl 组：branch / git / repositories
//!   - 独立区块：servers / automations / relationships / tasks / usage / context / machineLoad
//!
//! 上游没有 `Thread details` 标题、`Title`/`Activity`/`Status` 行；`Choose what to show`
//! 只在全部区块都为空时显示。

use aa_ui_rune::icons;
use rune::{Icon, icon, text};
use rune_kit::PopupItem;
use t3_shared::thread_details::{
    TaskStepStatus, ThreadDetailsData, ThreadDetailsDensity, UsageTone, context_tone,
    current_task_step, format_context_tokens, format_duration, group_blocks, is_visible,
    latest_task_steps, limit_tone, open_in_editor_label, resolve_order, resolve_preferred_editor,
    usage_limit_display_percent,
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

/// 上游 `ThreadDetailsControl` 行：16pt muted 图标 + 13pt/500 标签 + 弱化值。
/// 可选 `chevron` 对齐上游 `part="select"` 行右侧的 `ChevronDownIcon`。
fn detail_row(
    id: &str,
    label: &str,
    value: String,
    leading_icon: &'static Icon,
    theme: &Theme,
    chevron: bool,
) -> PopupItem {
    let mut item = PopupItem::new(id, label)
        .label_with(details_label(
            theme,
            label,
            format!("thread-details-row-{id}"),
        ))
        .leading(icon(leading_icon, 16.0).color(theme.palette.muted))
        .description(truncate_text(&value));
    if chevron {
        item = item.trailing(icon(&icons::CHEVRON_DOWN_1, 16.0).color(theme.palette.muted));
    }
    item
}

/// 上游 `ThreadDetailsControl part="select"` 的纯标签行：图标 + 标签 + 下拉箭头，无附加值。
fn select_row(id: &str, label: &str, leading_icon: &'static Icon, theme: &Theme) -> PopupItem {
    PopupItem::new(id, label)
        .label_with(details_label(
            theme,
            label,
            format!("thread-details-row-{id}"),
        ))
        .leading(icon(leading_icon, 16.0).color(theme.palette.muted))
        .trailing(icon(&icons::CHEVRON_DOWN_1, 16.0).color(theme.palette.muted))
}

/// 上游 `editorIconOptions` 中主要编辑器的品牌图标，缺省回退 `SquareArrowOutUpRightIcon`。
fn editor_icon(preferred: Option<(&'static str, &'static str)>) -> &'static Icon {
    match preferred.map(|(id, _)| id) {
        Some("cursor") => &icons::EDITOR_CURSOR,
        Some("vscode") | Some("vscode-insiders") | Some("vscodium") => &icons::EDITOR_VS_CODE,
        Some("zed") => &icons::CODE,
        Some("idea") | Some("clion") | Some("pycharm") | Some("rustrover") => {
            &icons::EDITOR_JET_BRAINS
        }
        _ => &icons::ARROW_UP_RIGHT,
    }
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
        .leading(icon(&icons::BOLT_OUTLINED, 16.0).color(theme.palette.muted))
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
    let mut rows = vec![section("section-tasks", "Agent tasks", theme)];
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
            &icons::CHECK_1,
            theme,
            false,
        ));
    } else if done == steps.len() {
        rows.push(detail_row(
            "tasks-current",
            "Tasks",
            "All done".to_owned(),
            &icons::CHECK_1,
            theme,
            false,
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
                &icons::CHECK_1,
                theme,
                false,
            ));
        }
    }
    rows
}

/// 上游 `ThreadDetailsPanel.tsx:227-359` 中一个 block 的内容。
/// 只渲染有真实数据支撑的行；没有数据的 block 返回空，由调用方隐藏对应 unit。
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
        // 上游 `BranchToolbar(panelSection="machine")` / `RunContextSelector(mode="machine")`：
        // 运行环境下拉行（`Run on` / 环境名），与 workspace 共属 Workspace 分组。
        "environment" if is_visible(&prefs.items, "environment") => {
            let machine = s
                .environment_label
                .as_deref()
                .or(details.provider_instance_id.as_deref())
                .unwrap_or("Run on");
            rows.push(detail_row(
                "environment",
                "Run on",
                machine.to_owned(),
                &icons::SERVER,
                theme,
                true,
            ));
        }
        // 上游 `BranchToolbar(panelSection="workspace")` / `RunContextSelector(mode="workspace")`：
        // 当前项目/工作区路径；没有 worktree 时显示项目标题。
        "workspace" if is_visible(&prefs.items, "workspace") => {
            let workspace = details.worktree_path.as_deref().unwrap_or(project_title);
            rows.push(detail_row(
                "workspace",
                "Workspace",
                workspace.to_owned(),
                if details.worktree_path.is_some() {
                    &icons::FOLDER_GIT_2
                } else {
                    &icons::FOLDER
                },
                theme,
                true,
            ));
        }
        // 上游 `OpenInPicker(displayMode="panel")`：`Open in <editor>` + 编辑器图标 + 下拉箭头。
        // 可用编辑器来自 `serverConfig.availableEditors`（server 启动时探测本机 PATH）。
        "openIn" if is_visible(&prefs.items, "openIn") => {
            let preferred = resolve_preferred_editor(&s.available_editors, None);
            let label = open_in_editor_label(preferred);
            rows.push(select_row("open-in", &label, editor_icon(preferred), theme));
        }
        // 上游 `ProjectScriptsControl(displayMode="panel")`：项目脚本列表。
        "scripts"
            if is_visible(&prefs.items, "scripts")
                && density != ThreadDetailsDensity::Essential =>
        {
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
                        rows.push(detail_row(
                            &format!("script-{index}"),
                            name,
                            command.clone(),
                            &icons::PLAY_FILLED,
                            theme,
                            false,
                        ));
                    }
                }
            }
        }
        // 上游 `BranchToolbar(panelSection="branch")` + PR/Issue 行。
        "branch" if is_visible(&prefs.items, "branch") => {
            if let Some(branch) = details.branch.as_deref() {
                rows.push(detail_row(
                    "branch",
                    "Branch",
                    branch.to_owned(),
                    &icons::GIT_BRANCH,
                    theme,
                    true,
                ));
            }
            if let Some(pr) = details.linked_pull_request.as_ref() {
                rows.push(detail_row(
                    "linked-pr",
                    "Pull request",
                    format!("#{}", pr.number),
                    &icons::GIT_MERGE_CONFLICT,
                    theme,
                    false,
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
                rows.push(detail_row(
                    &format!("pr-{index}"),
                    "PR",
                    value,
                    &icons::GIT_MERGE_CONFLICT,
                    theme,
                    false,
                ));
            }
            for (index, issue) in details.issues.iter().enumerate() {
                let mut value = format!("{}: {}", issue.display_key, issue.title);
                if let Some(scope) = issue.scope.as_deref() {
                    value.push_str(&format!(" · {scope}"));
                }
                if let Some(tracker) = issue.tracker.as_deref() {
                    value.push_str(&format!(" ({tracker})"));
                }
                rows.push(detail_row(
                    &format!("issue-{index}"),
                    "Issue",
                    value,
                    &icons::LIST_TODO,
                    theme,
                    false,
                ));
            }
        }
        // 上游 `GitActionsControl` / `ThreadRepositorySections`：当前数据模型尚无 git 操作与
        // 跟踪仓库投影，留空由调用方隐藏（不造占位行）。
        "git" | "repositories" => {}
        // 上游 `ThreadServersPanel` / `ThreadAutomationsPanel`：仅 full 密度显示；
        // 当前数据模型尚无对应投影，留空。
        "servers" | "automations" if density == ThreadDetailsDensity::Full => {}
        // 上游 `ThreadRelationshipsPanel`（Lineage / Side chats）：仅 full 密度显示。
        "relationships" if density == ThreadDetailsDensity::Full => {
            if let Some(relationship) = details.lineage_relationship.as_deref() {
                rows.push(detail_row(
                    "lineage",
                    "Relationship",
                    relationship.to_owned(),
                    &icons::GIT_GRAPH,
                    theme,
                    false,
                ));
            }
            if let Some(parent) = details.launched_from.as_deref() {
                rows.push(detail_row(
                    "launched-from",
                    "Launched from",
                    parent.to_owned(),
                    &icons::GIT_GRAPH,
                    theme,
                    false,
                ));
            }
            if !details.tags.is_empty() {
                rows.push(detail_row(
                    "tags",
                    "Tags",
                    details.tags.join(", "),
                    &icons::GIT_GRAPH,
                    theme,
                    false,
                ));
            }
        }
        // 上游 `ThreadDetailsTasks`：默认不可见，开启后显示任务步骤。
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
        // 上游 `ThreadDetailsUsage` / `ThreadDetailsContext` / `ThreadDetailsMachineLoad`。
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
                        &icons::CLOCK,
                        theme,
                        false,
                    ));
                }
            }
        }
        "machineLoad" if is_visible(&prefs.items, "machineLoad") => {}
        _ => {}
    }
    rows
}

/// 上游 `ThreadDetailsPanel` 的 `children(density)`，区块分组对齐
/// `ThreadDetailsBlocks.tsx:61-67`（`t3_shared::thread_details::group_blocks`）。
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
    let project_title = selected
        .and_then(|thread| {
            s.projects
                .iter()
                .find(|p| p.id == thread.project_id)
                .map(|p| p.title.as_str())
                .filter(|title| !title.is_empty())
                .or(Some(thread.project_title.as_str()))
        })
        .unwrap_or("");

    let order = resolve_order(&s.thread_details_prefs.order);
    let shown: Vec<&str> = order
        .iter()
        .copied()
        .filter(|block| !block_rows(block, s, project_title, &details, density, theme).is_empty())
        .collect();
    let runs = group_blocks(shown);

    let mut items: Vec<PopupItem> = Vec::new();
    for (index, run) in runs.iter().enumerate() {
        if index > 0 {
            items.push(details_divider(theme, &format!("divider-block-{index}")));
        }
        for block in run {
            items.extend(block_rows(
                block,
                s,
                project_title,
                &details,
                density,
                theme,
            ));
        }
    }

    // 上游 `ThreadDetailsPanel.tsx:369`：只有没有任何区块显示内容时才提供选择入口。
    if runs.is_empty() {
        let leading = icon(&icons::CONTROL, 16.0).color(theme.palette.muted);
        let choose = if s.thread_details_items_open {
            PopupItem::new("choose-open", "Choose what to show")
                .label_with(
                    details_label(theme, "Choose what to show", CHOOSE_KEY)
                        .color(theme.palette.accent),
                )
                .leading(leading)
                .trailing(text("▴").color(theme.palette.muted))
        } else {
            PopupItem::new("choose", "Choose what to show")
                .label_with(details_label(theme, "Choose what to show", CHOOSE_KEY))
                .leading(leading)
                .trailing(text("▾").color(theme.palette.muted))
        };
        items.push(choose);
    }
    items
}
