//! 聊天区线程详情卡与 popover（对齐上游 `ThreadDetailsCard`、
//! `ThreadDetailsItemsMenuItems` 与 `PanelLayoutControls`）。
//!
//! 默认状态由当前宽度决定：宽度足够时 placement 存在，取 `inlineOpen = true` 自动内联打开，
//! 作为卡片常驻在聊天区右侧、不因点击其他区域关闭；宽度不足时退化为 popover，取
//! `popoverOpen = false` 默认关闭、点按钮才开，并按聊天列 header 独立定位（而非按钮定位），
//! 点击外部关闭。显示项与顺序在 `t3_shared::thread_details` 纯逻辑化。

use rune::{Align, El, Side, Tx, el, row, text};
use rune_kit::{PopupItem, PopupList};
use t3_shared::sidebar_width::clamp_sidebar_width;
use t3_shared::thread_details::{
    THREAD_DETAILS_CARD_GAP, THREAD_DETAILS_ITEMS, THREAD_DETAILS_PANEL_WIDTH, TaskStepStatus,
    ThreadDetailsCardPlacement, ThreadDetailsData, ThreadPanelVisibility, UsageTone, context_tone,
    current_task_step, format_context_tokens, format_duration, is_visible, latest_task_steps,
    limit_tone, resolve_order, resolve_thread_details_card_layout, set_item_visibility,
    usage_limit_display_percent,
};

use crate::app::{AppState, TITLEBAR_H, persist_ui};
use crate::theme::{Theme, kit};

pub(crate) const TOGGLE_KEY: &str = "titlebar-thread-details-toggle";
const POPOVER_KEY: &str = "thread-details-popover";
const INLINE_KEY: &str = "thread-details-inline-card";
const ITEMS_MENU_KEY: &str = "thread-details-items-menu";
const CHOOSE_KEY: &str = "thread-details-choose-items";
const MAX_TEXT: usize = 72;

// 上游 `ThreadDetailsControl` / `ThreadDetailsSection` / `ThreadDetailsCard` 的内部样式：
// 卡片 dropdown-glass + rounded-2xl(16pt)，行 h-8(32pt) + gap-2.5(10pt) + px-2.5(10pt)，
// 行文本 13pt/500 text-foreground/80，分区标题 2xs(11pt)/500 muted，分区 px-2 pt-2 pb-2.5。
const DETAILS_ROW_HEIGHT: f32 = 32.0;
// rune-kit `PopupRow` 自带 px(8)；外层补 2pt 对齐上游 `ThreadDetailsControl` 的 px-2.5(10pt)。
const DETAILS_LIST_PADDING: f32 = 10.0;
const DETAILS_CARD_RADIUS: f32 = 16.0;
const DETAILS_GLASS_BLUR: f32 = 12.0;
const DETAILS_GLASS_OPACITY: f32 = 0.8;
const DETAILS_SECTION_HEADER_HEIGHT: f32 = 24.0;
const DETAILS_DIVIDER_HEIGHT: f32 = 9.0;

pub(crate) fn main_width(s: &AppState, viewport_w: f32) -> f32 {
    let sidebar_w = if s.sidebar_open {
        clamp_sidebar_width(s.sidebar_width, viewport_w, s.interface_font_size)
    } else {
        0.0
    };
    let right_panel_w = if s.right_panel_open {
        crate::chrome::right_panel::panel_width(s)
    } else {
        0.0
    };
    (viewport_w - sidebar_w - right_panel_w).max(0.0)
}

/// 与 `view` 中 `chat_view` 高度一致的聊天容器高度（窗口高 - 标题栏）。
pub(crate) fn placement_for(
    s: &AppState,
    viewport_w: f32,
    viewport_h: f32,
) -> Option<ThreadDetailsCardPlacement> {
    resolve_thread_details_card_layout(main_width(s, viewport_w), viewport_h - TITLEBAR_H)
}

/// 当前视口下是否处于内联模式（上游 `detailsCardMode === "inline"`）。
pub(crate) fn is_inline_mode(s: &AppState, viewport_w: f32, viewport_h: f32) -> bool {
    placement_for(s, viewport_w, viewport_h).is_some()
}

/// 上游 `ChatView.tsx:4245` 的 popover anchor：聊天列 header（不是标题栏切换按钮）。
/// `ThreadDetailsCard.tsx:231-238` 在该 header 下方右对齐，宽度受 anchor 约束。
fn popover_anchor_rect(s: &AppState, viewport_w: f32) -> [f32; 4] {
    let sidebar_w = if s.sidebar_open {
        clamp_sidebar_width(s.sidebar_width, viewport_w, s.interface_font_size)
    } else {
        0.0
    };
    let right_panel_w = if s.right_panel_open {
        crate::chrome::right_panel::panel_width(s)
    } else {
        0.0
    };
    let main_w = (viewport_w - sidebar_w - right_panel_w).max(0.0);
    [sidebar_w, 0.0, main_w, TITLEBAR_H]
}

/// 内联卡片占据的右侧宽度（上游 `liveCardReserve`），未打开或 popover 模式为 0。
pub(crate) fn inline_reserve(s: &AppState, viewport_w: f32, viewport_h: f32) -> f32 {
    let Some(p) = placement_for(s, viewport_w, viewport_h) else {
        return 0.0;
    };
    if visibility_for(s).for_mode(true) {
        p.width + p.right + t3_shared::thread_details::DETAILS_CARD_CLEARANCE
    } else {
        0.0
    }
}

pub(crate) fn visibility_for(s: &AppState) -> ThreadPanelVisibility {
    s.thread_details_prefs
        .panel_visibility
        .get(s.selected_thread.as_deref().unwrap_or(""))
        .copied()
        .unwrap_or(ThreadPanelVisibility::DEFAULT)
}

/// 对齐上游 `updateThreadPanelVisibilityMap`：回到默认可见性时删除显式覆写条目。
fn set_visibility(s: &mut AppState, next: ThreadPanelVisibility) {
    let key = s.selected_thread.clone().unwrap_or_default();
    if next.is_default_override() {
        s.thread_details_prefs.panel_visibility.remove(&key);
    } else {
        s.thread_details_prefs.panel_visibility.insert(key, next);
    }
}

pub(crate) fn is_open(s: &AppState, inline: bool) -> bool {
    visibility_for(s).for_mode(inline)
}

/// 标题栏切换按钮：内联模式切换 `inlineOpen`，popover 模式切换 `popoverOpen`。
pub(crate) fn toggle_open(s: &mut AppState, inline: bool) {
    let next = visibility_for(s).with_mode(inline, !is_open(s, inline));
    set_visibility(s, next);
    if !inline {
        s.thread_details_items_open = false;
    }
    persist_ui(s);
}

fn truncate_text(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() <= MAX_TEXT {
        return s.to_owned();
    }
    let prefix: String = s.chars().take(MAX_TEXT.saturating_sub(1)).collect();
    format!("{prefix}…")
}

/// 上游 `THREAD_DETAILS_PANEL_CONTROL_CLASS`：13pt/500，`text-foreground/80`。
fn details_label(theme: &Theme, label: &str, key: impl Into<String>) -> rune::El {
    text(label.to_owned())
        .key(key.into())
        .font(crate::theme::ui_font(
            rune::TextStyle::new(13.0, 500.0),
            false,
        ))
        .color(theme.palette.fg.alpha(0.8))
}

/// 上游 `ThreadDetailsSection` 的分区标题：2xs(11pt)/500，`text-muted-foreground`。
fn details_section(theme: &Theme, id: &str, title: &str) -> PopupItem {
    PopupItem::section_header(id, title)
        .height(DETAILS_SECTION_HEADER_HEIGHT)
        .label_with(
            text(title.to_owned())
                .key(format!("thread-details-section-{id}"))
                .font(crate::theme::ui_font(
                    rune::TextStyle::new(11.0, 500.0),
                    false,
                ))
                .color(theme.palette.muted),
        )
}

/// 上游 `ThreadDetailsBlocks` 的分区分隔线：`border-border/65`，相邻分区间 9pt 呼吸。
fn details_divider(theme: &Theme, id: &str) -> PopupItem {
    PopupItem::new(id, "")
        .label_with(
            row()
                .key(format!("thread-details-divider-{id}"))
                .h(1.0)
                .fill(theme.palette.border.alpha(0.65)),
        )
        .height(DETAILS_DIVIDER_HEIGHT)
        .disabled(true)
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

fn section(id: &str, title: &str, theme: &Theme) -> PopupItem {
    details_section(theme, id, title)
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

/// 上游 `ThreadDetailsTasks` 的紧凑/完整表示：紧凑仅显示当前步骤，完整显示所有步骤。
fn task_rows(theme: &Theme, steps: &[t3_shared::thread_details::TaskStep]) -> Vec<PopupItem> {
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
    rows
}

/// 已有真实数据支撑的区块，对应上游 `THREAD_DETAILS_BLOCKS` 中的 block id。
fn block_rows(
    block: &str,
    s: &AppState,
    project_title: &str,
    details: &ThreadDetailsData,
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
                rows.extend(task_rows(theme, &steps));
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

fn build_items(s: &AppState, theme: &Theme) -> Vec<PopupItem> {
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

        // 按上游 `resolveThreadDetailsOrder` 的持久化顺序渲染已有区块。
        for (index, block) in resolve_order(&s.thread_details_prefs.order)
            .into_iter()
            .enumerate()
        {
            let rows = block_rows(block, s, project_title, &details, theme);
            if rows.is_empty() {
                continue;
            }
            items.push(details_divider(
                theme,
                &format!("divider-block-{index}-{block}"),
            ));
            items.extend(rows);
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

fn choose_action(s: &mut AppState, id: &str, viewport_w: f32, viewport_h: f32) {
    if id == "choose" || id == "choose-open" {
        s.thread_details_items_open = !s.thread_details_items_open;
    } else {
        let next = visibility_for(s).with_mode(is_inline_mode(s, viewport_w, viewport_h), false);
        set_visibility(s, next);
        s.thread_details_items_open = false;
    }
}

/// 上游 `dropdown-glass` + `ThreadDetailsCard` 的专属 Kit：32pt 行高、8pt 行圆角、
/// `rounded-2xl` 表面、`--glass-opacity 80%` 与 `blur(12px)`。
/// 只用于线程详情卡与它的显示项菜单，不污染全局 `kit(&palette)`。
fn details_kit(theme: &Theme) -> rune_kit::Kit {
    let mut k = kit(&theme.palette);
    k.metrics.popup_row = Some(rune_kit::PopupRowMetrics {
        height: DETAILS_ROW_HEIGHT,
        radius: 8.0,
        selected_fill: None,
    });
    k.metrics.popover = Some(rune_kit::PopoverMetrics {
        min_width: 200.0,
        max_width: 320.0,
        border_width: 1.0,
        border_color: Some(theme.palette.border.alpha(0.65)),
    });
    k.metrics.popup_backdrop = Some(rune_kit::PopupBackdrop {
        sigma: DETAILS_GLASS_BLUR,
        fill_alpha: DETAILS_GLASS_OPACITY,
        fill: None,
    });
    k
}

/// 渲染当前视口下的线程详情：内联卡片（默认自动打开，不因外部点击关闭）或 popover。
pub(crate) fn thread_details_card(
    s: &AppState,
    theme: &Theme,
    viewport_w: f32,
    viewport_h: f32,
    layer: &mut Vec<El>,
) {
    let placement = placement_for(s, viewport_w, viewport_h);
    let inline = placement.is_some();
    if !visibility_for(s).for_mode(inline) {
        return;
    }
    let kit = details_kit(theme);
    let items = build_items(s, theme);

    if inline {
        let p = placement.unwrap();
        let right_panel_w = if s.right_panel_open {
            crate::chrome::right_panel::panel_width(s)
        } else {
            0.0
        };
        let card_left = viewport_w - right_panel_w - p.right - p.width;
        // 内联卡按聊天 canvas 的专属 placement 定位，不锚定标题栏按钮。
        let card = PopupList::<AppState>::new(INLINE_KEY, "")
            .items(items)
            .width(p.width)
            .max_height(p.height)
            .padding(DETAILS_LIST_PADDING)
            .label("Thread details")
            .on_choose(move |s: &mut AppState, id: &str, _: &mut Tx| {
                choose_action(s, id, viewport_w, viewport_h);
            })
            .build_list(&kit);
        let surface = el()
            .key("thread-details-inline-surface")
            .pin(Some(card_left), Some(TITLEBAR_H + p.y), None, None)
            .w(p.width)
            .max_h(p.height)
            .fill(theme.palette.surface_overlay.alpha(DETAILS_GLASS_OPACITY))
            .backdrop_blur(DETAILS_GLASS_BLUR)
            .border(1.0, theme.palette.border.alpha(0.65))
            .radius(DETAILS_CARD_RADIUS)
            .padding(DETAILS_LIST_PADDING)
            .child(card);
        layer.push(surface);
    } else {
        // 上游 popover.tsx:130：`min(var(--thread-details-panel-width)+16, anchor-8)` = 296pt；
        // anchor 是聊天列 header 而非切换按钮，弹层按 header 右对齐并下移 gap。
        let anchor_rect = popover_anchor_rect(s, viewport_w);
        let popup_w = (THREAD_DETAILS_PANEL_WIDTH + 16.0).min(anchor_rect[2] - 8.0);
        PopupList::<AppState>::new(POPOVER_KEY, TOGGLE_KEY)
            .anchored_rect(
                anchor_rect,
                Side::Bottom,
                Align::End,
                THREAD_DETAILS_CARD_GAP,
            )
            .width(popup_w)
            .max_height(440.0)
            .padding(DETAILS_LIST_PADDING)
            .open(true)
            .non_blocking_dismiss(true)
            .label("Thread details")
            .items(items)
            .exclude_dismiss_key(ITEMS_MENU_KEY)
            .exclude_dismiss_key(TOGGLE_KEY)
            .on_choose(move |s: &mut AppState, id: &str, _: &mut Tx| {
                choose_action(s, id, viewport_w, viewport_h);
            })
            .on_close(|s: &mut AppState| {
                let next = visibility_for(s).with_mode(false, false);
                set_visibility(s, next);
                s.thread_details_items_open = false;
            })
            .build(&kit, layer);
    }

    if s.thread_details_items_open {
        items_menu(s, theme, layer);
    }
}

/// 上游 `ThreadDetailsItemsMenuItems`：显示项勾选列表，点击即时切换并持久化到 `UiPrefs`。
fn items_menu(s: &AppState, theme: &Theme, layer: &mut Vec<El>) {
    let mut items = vec![section("items-header", "Show in thread details", theme)];
    for (id, label, _) in THREAD_DETAILS_ITEMS {
        let checked = is_visible(&s.thread_details_prefs.items, id);
        items.push(
            PopupItem::new(format!("toggle-{id}"), *label)
                .label_with(details_label(
                    theme,
                    label,
                    format!("thread-details-item-{id}"),
                ))
                .trailing(
                    text(if checked { "✓" } else { " " }.to_owned()).color(if checked {
                        theme.palette.accent
                    } else {
                        theme.palette.muted
                    }),
                ),
        );
    }
    items.push(details_divider(theme, "items-divider"));
    items.push(
        PopupItem::new("reset", "Reset to default").label_with(details_label(
            theme,
            "Reset to default",
            "thread-details-reset",
        )),
    );
    PopupList::<AppState>::new(ITEMS_MENU_KEY, CHOOSE_KEY)
        .anchored(CHOOSE_KEY, Side::Bottom, Align::End, 4.0)
        .width(320.0)
        .max_height(440.0)
        .padding(DETAILS_LIST_PADDING)
        .open(true)
        .label("Show in thread details")
        .items(items)
        .exclude_dismiss_key(POPOVER_KEY)
        .on_choose(|s: &mut AppState, id: &str, _: &mut Tx| {
            if id == "reset" {
                // 对齐上游 RESET_THREAD_DETAILS_ITEMS：只清空显式覆盖，回到默认可见性/顺序。
                s.thread_details_prefs.items.clear();
                s.thread_details_prefs.order.clear();
            } else if let Some(item_id) = id.strip_prefix("toggle-") {
                let visible = !is_visible(&s.thread_details_prefs.items, item_id);
                set_item_visibility(&mut s.thread_details_prefs.items, item_id, visible);
            }
            persist_ui(s);
        })
        .on_close(|s: &mut AppState| {
            s.thread_details_items_open = false;
        })
        .build(&details_kit(theme), layer);
}
