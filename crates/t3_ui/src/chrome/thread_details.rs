//! 标题栏「切换线程详情」弹层/内联卡（对齐上游 `PanelLayoutControls`、
//! `ThreadDetailsCard` 与 `ThreadDetailsItemsMenuItems`）。
//!
//! 宽度足够时默认内联自动打开（上游 `DEFAULT_THREAD_PANEL_VISIBILITY.inlineOpen = true`），
//! 作为卡片常驻在聊天区右侧、不因点击其他区域关闭；宽度不足时退化为 popover，
//! 按上游 `Popover` 语义点击外部关闭。显示项与顺序在 `t3_shared::thread_details` 纯逻辑化。

use rune::{Align, El, Side, Tx, el, text};
use rune_kit::{PopupItem, PopupList};
use t3_shared::sidebar_width::clamp_sidebar_width;
use t3_shared::thread_details::{
    THREAD_DETAILS_BLOCKS, THREAD_DETAILS_ITEMS, ThreadDetailsCardPlacement, ThreadDetailsData,
    ThreadPanelVisibility, is_visible, resolve_thread_details_card_layout, set_item_visibility,
};

use crate::app::{AppState, TITLEBAR_H, persist_ui};
use crate::theme::{Theme, kit};

pub(crate) const TOGGLE_KEY: &str = "titlebar-thread-details-toggle";
const POPOVER_KEY: &str = "thread-details-popover";
const INLINE_KEY: &str = "thread-details-inline-card";
const ITEMS_MENU_KEY: &str = "thread-details-items-menu";
const CHOOSE_KEY: &str = "thread-details-choose-items";
const MAX_TEXT: usize = 72;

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
        .migrate_to_inline()
}

pub(crate) fn is_open(s: &AppState, inline: bool) -> bool {
    visibility_for(s).for_mode(inline)
}

/// 标题栏切换按钮：内联模式切换 `inlineOpen`，popover 模式切换 `popoverOpen`。
pub(crate) fn toggle_open(s: &mut AppState, inline: bool) {
    let key = s.selected_thread.clone().unwrap_or_default();
    let next = visibility_for(s).with_mode(inline, !is_open(s, inline));
    s.thread_details_prefs.panel_visibility.insert(key, next);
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

/// 一条 `标签 + 值` 元数据行；标签持有稳定 key，值在同一行右侧弱化显示。
fn detail_row(id: &str, label: &str, value: String) -> PopupItem {
    PopupItem::new(id, label)
        .label_with(text(label.to_owned()).key(format!("thread-details-row-{id}")))
        .description(truncate_text(&value))
}

fn section(id: &str, title: &str) -> PopupItem {
    PopupItem::section_header(id, title)
}

fn build_items(s: &AppState, theme: &Theme) -> Vec<PopupItem> {
    let prefs = &s.thread_details_prefs;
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
    items.push(section("header", "Thread details"));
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

        items.push(detail_row("title", "Title", thread.title.clone()));
        items.push(detail_row(
            "activity",
            "Activity",
            thread.updated_at.clone(),
        ));
        items.push(detail_row("status", "Status", status));

        // 上游 `environment` / `workspace` 区块：环境标签、provider、模型、项目、分支、worktree。
        if is_visible(&prefs.items, "environment") {
            items.push(PopupItem::divider("divider-environment"));
            items.push(section("section-environment", "Environment"));
            if let Some(env) = s.environment_label.as_deref() {
                items.push(detail_row("environment", "Environment", env.to_owned()));
            }
            if let Some(instance) = details.provider_instance_id.as_deref() {
                items.push(detail_row("provider", "Provider", instance.to_owned()));
            }
            if let Some(model) = details.model.as_deref() {
                items.push(detail_row("model", "Model", model.to_owned()));
            }
        }
        if is_visible(&prefs.items, "workspace") {
            items.push(PopupItem::divider("divider-workspace"));
            items.push(section("section-workspace", "Workspace"));
            items.push(detail_row("project", "Project", project_title.to_owned()));
            if let Some(branch) = details.branch.as_deref() {
                items.push(detail_row("branch", "Branch", branch.to_owned()));
            }
            if let Some(worktree) = details.worktree_path.as_deref() {
                items.push(detail_row("worktree", "Worktree", worktree.to_owned()));
            }
        }

        // 上游 `branch` 区块：关联 PR 与 Issue 行（`ThreadDetailsPrRows` / `ThreadDetailsIssueRows`）。
        if is_visible(&prefs.items, "branch") {
            let mut pr_rows: Vec<PopupItem> = Vec::new();
            if let Some(pr) = details.linked_pull_request.as_ref() {
                pr_rows.push(detail_row(
                    "linked-pr",
                    "Pull request",
                    format!("#{}", pr.number),
                ));
            }
            for (index, pr) in details.pull_requests.iter().enumerate() {
                let mut value = format!("#{}", pr.number);
                if let Some(title) = pr.title.as_deref() {
                    value.push_str(&format!(": {title}"));
                }
                if let Some(state) = pr.state.as_deref() {
                    value.push_str(&format!(" ({state})"));
                }
                pr_rows.push(detail_row(&format!("pr-{index}"), "PR", value));
            }
            for (index, issue) in details.issues.iter().enumerate() {
                pr_rows.push(detail_row(
                    &format!("issue-{index}"),
                    "Issue",
                    format!("{}: {}", issue.display_key, issue.title),
                ));
            }
            if !pr_rows.is_empty() {
                items.push(PopupItem::divider("divider-branch"));
                items.push(section("section-branch", "Branch and pull request"));
                items.extend(pr_rows);
            }
        }

        // 上游 `lineage` 区块：子代理/委派来源。
        if is_visible(&prefs.items, "lineage")
            && (details.lineage_relationship.is_some() || details.launched_from.is_some())
        {
            items.push(PopupItem::divider("divider-lineage"));
            items.push(section("section-lineage", "Lineage"));
            if let Some(relationship) = details.lineage_relationship.as_deref() {
                items.push(detail_row(
                    "lineage",
                    "Relationship",
                    relationship.to_owned(),
                ));
            }
            if let Some(parent) = details.launched_from.as_deref() {
                items.push(detail_row(
                    "launched-from",
                    "Launched from",
                    parent.to_owned(),
                ));
            }
        }
        if !details.tags.is_empty() {
            items.push(PopupItem::divider("divider-tags"));
            items.push(detail_row("tags", "Tags", details.tags.join(", ")));
        }
    } else {
        items.push(
            PopupItem::new("empty", "No thread selected")
                .label_with(text("No thread selected").key("thread-details-row-empty")),
        );
    }

    let choose = if s.thread_details_items_open {
        PopupItem::new("choose-open", "Choose what to show")
            .label_with(
                text("Choose what to show".to_owned())
                    .key(CHOOSE_KEY)
                    .color(theme.palette.accent),
            )
            .trailing(text("▴").color(theme.palette.muted))
    } else {
        PopupItem::new("choose", "Choose what to show")
            .label_with(text("Choose what to show".to_owned()).key(CHOOSE_KEY))
            .trailing(text("▾").color(theme.palette.muted))
    };
    items.push(PopupItem::divider("divider-choose"));
    items.push(choose);
    items
}

fn choose_action(s: &mut AppState, id: &str, viewport_w: f32, viewport_h: f32) {
    if id == "choose" || id == "choose-open" {
        s.thread_details_items_open = !s.thread_details_items_open;
    } else {
        let key = s.selected_thread.clone().unwrap_or_default();
        let next = visibility_for(s).with_mode(is_inline_mode(s, viewport_w, viewport_h), false);
        s.thread_details_prefs.panel_visibility.insert(key, next);
        s.thread_details_items_open = false;
    }
}

/// 渲染当前视口下的线程详情：内联卡片（默认自动打开，不因外部点击关闭）或 popover。
pub(crate) fn thread_details(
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
    let kit = kit(&theme.palette);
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
            .fill(theme.palette.surface_overlay)
            .border(1.0, theme.palette.border)
            .radius(12.0)
            .child(card);
        layer.push(surface);
    } else {
        PopupList::<AppState>::new(POPOVER_KEY, TOGGLE_KEY)
            .anchored(TOGGLE_KEY, Side::Bottom, Align::End, 4.0)
            .width(320.0)
            .max_height(440.0)
            .open(true)
            .label("Thread details")
            .items(items)
            .exclude_dismiss_key(ITEMS_MENU_KEY)
            .on_choose(move |s: &mut AppState, id: &str, _: &mut Tx| {
                choose_action(s, id, viewport_w, viewport_h);
            })
            .on_close(|s: &mut AppState| {
                let key = s.selected_thread.clone().unwrap_or_default();
                let next = visibility_for(s).with_mode(false, false);
                s.thread_details_prefs.panel_visibility.insert(key, next);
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
    let mut items = vec![section("items-header", "Show in thread details")];
    for (id, label, _) in THREAD_DETAILS_ITEMS {
        let checked = is_visible(&s.thread_details_prefs.items, id);
        items.push(
            PopupItem::new(format!("toggle-{id}"), *label)
                .label_with(text((*label).to_owned()).key(format!("thread-details-item-{id}")))
                .trailing(
                    text(if checked { "✓" } else { " " }.to_owned()).color(if checked {
                        theme.palette.accent
                    } else {
                        theme.palette.muted
                    }),
                ),
        );
    }
    items.push(PopupItem::divider("items-divider"));
    items.push(
        PopupItem::new("reset", "Reset to default")
            .label_with(text("Reset to default".to_owned()).key("thread-details-reset")),
    );
    PopupList::<AppState>::new(ITEMS_MENU_KEY, CHOOSE_KEY)
        .anchored(CHOOSE_KEY, Side::Bottom, Align::End, 4.0)
        .width(320.0)
        .max_height(440.0)
        .open(true)
        .label("Show in thread details")
        .items(items)
        .exclude_dismiss_key(POPOVER_KEY)
        .on_choose(|s: &mut AppState, id: &str, _: &mut Tx| {
            if id == "reset" {
                s.thread_details_prefs.items.clear();
                s.thread_details_prefs.order = THREAD_DETAILS_BLOCKS
                    .iter()
                    .map(|(block, _)| (*block).to_owned())
                    .collect();
            } else if let Some(item_id) = id.strip_prefix("toggle-") {
                let visible = !is_visible(&s.thread_details_prefs.items, item_id);
                set_item_visibility(&mut s.thread_details_prefs.items, item_id, visible);
            }
            persist_ui(s);
        })
        .on_close(|s: &mut AppState| {
            s.thread_details_items_open = false;
        })
        .build(&kit(&theme.palette), layer);
}
