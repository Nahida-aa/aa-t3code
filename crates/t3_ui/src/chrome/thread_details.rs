//! 标题栏「切换线程详情」弹层（对齐上游 `PanelLayoutControls` 的 thread details toggle
//! 与 `ThreadDetailsPanel` 的第一层：展示当前线程真实元数据）。

use rune::{Align, El, Side, Tx, text};
use rune_kit::{PopupItem, PopupList};

use crate::app::AppState;
use crate::theme::Theme;

pub(crate) const TOGGLE_KEY: &str = "titlebar-thread-details-toggle";
const POPOVER_KEY: &str = "thread-details-popover";

/// 锚定在标题栏切换按钮下方的线程详情弹层。
/// 内容全部来自当前 `AppState` 中已订阅的线程数据，不放静态占位文案。
pub(crate) fn thread_details(s: &AppState, theme: &Theme, layer: &mut Vec<El>) {
    if !s.thread_details_open {
        return;
    }
    let selected = s
        .selected_thread
        .as_deref()
        .and_then(|id| s.threads.iter().find(|row| row.id == id));
    let mut items = vec![PopupItem::section_header("header", "Thread details")];
    if let Some(thread) = selected {
        let project_title = s
            .projects
            .iter()
            .find(|p| p.id == thread.project_id)
            .map(|p| p.title.as_str())
            .filter(|title| !title.is_empty())
            .unwrap_or(thread.project_title.as_str());
        items.push(
            PopupItem::new("title", "Title")
                .label_with(text("Title").key("thread-details-row-title"))
                .description(thread.title.clone()),
        );
        items.push(PopupItem::divider("divider-project"));
        items.push(
            PopupItem::new("project", "Project")
                .label_with(text("Project").key("thread-details-row-project"))
                .description(project_title.to_owned()),
        );
        let status = thread
            .badge
            .as_ref()
            .map(|badge| badge.label.to_owned())
            .unwrap_or_else(|| "Settled".to_owned());
        items.push(
            PopupItem::new("status", "Status")
                .label_with(text("Status").key("thread-details-row-status"))
                .description(status),
        );
        items.push(
            PopupItem::new("activity", "Activity")
                .label_with(text("Activity").key("thread-details-row-activity"))
                .description(thread.updated_at.clone()),
        );
    } else {
        items.push(
            PopupItem::new("empty", "No thread selected")
                .label_with(text("No thread selected").key("thread-details-row-empty")),
        );
    }
    PopupList::<AppState>::new(POPOVER_KEY, TOGGLE_KEY)
        .anchored(TOGGLE_KEY, Side::Bottom, Align::End, 4.0)
        .width(280.0)
        .max_height(320.0)
        .open(true)
        .label("Thread details")
        .items(items)
        .on_choose(|s: &mut AppState, _: &str, _: &mut Tx| {
            s.thread_details_open = false;
        })
        .on_close(|s: &mut AppState| {
            s.thread_details_open = false;
        })
        .build(&crate::theme::kit(&theme.palette), layer);
}
