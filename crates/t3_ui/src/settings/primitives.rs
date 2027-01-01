//! t3code Settings 页的可复用视觉原语。
//!
//! 对齐 t3code `SettingsSection` / `SettingsGroup` / `SettingsRow` / `Switch` /
//! `FoldedSettingsSection` 的尺寸与层级；只依赖 `Palette` 与宿主状态 `S`，
//! 不绑定 `AppState` 或任何页面数据。

use rune::tok::type_;
use rune::{Color, El, Icon, TextStyle, Tx, col, el, icon, row, text};

use crate::theme::{self, Palette};
use rune_kit::Kit;

use aa_ui_rune::icons;

/// t3code Tailwind 字体标度：section 标题 text-base/600、行标题 text-sm/500、
/// 说明与摘要 text-xs/400、分组标题 text-xs/500。
pub const SECTION_TITLE: TextStyle = TextStyle::new(16.0, 600.0);
pub const ROW_TITLE: TextStyle = TextStyle::new(14.0, 500.0);
pub const ROW_DESC: TextStyle = TextStyle::new(12.0, 400.0);
pub const GROUP_HEADING: TextStyle = TextStyle::new(12.0, 500.0);

pub fn selection_color(p: Palette) -> Color {
    p.action.alpha(0.45)
}

/// 与 `selection_color` 等价的 `Kit` 语义 token 版本，供 `build(&k)` 使用。
pub fn kit_selection_color(k: &Kit) -> Color {
    k.c.bg_accent.alpha(0.45)
}

/// t3code `EnvironmentRow` 的通用行壳：
/// `grid-cols-[auto_minmax(0,1fr)_auto] px-3 sm:px-4 py-2.5 gap-x-3`，
/// 机器图标 + 名称/副标题 + 右侧操作位。具体操作（Pin/Switch/More 或 Select）由调用方追加。
pub fn environment_row_shell(
    key: impl Into<String>,
    icon: &'static Icon,
    label: &str,
    subtitle: &str,
    enabled: bool,
    p: Palette,
) -> El {
    environment_row_shell_with_extra(key, icon, label, subtitle, enabled, None, p)
}

/// 与 [`environment_row_shell`] 相同，但副标题后追加交互元素（如 `Routes` / `Permissions`）。
pub fn environment_row_shell_with_extra(
    key: impl Into<String>,
    icon: &'static Icon,
    label: &str,
    subtitle: &str,
    enabled: bool,
    subtitle_extra: Option<El>,
    p: Palette,
) -> El {
    let mut sub = row().w_full().gap(4.0).items_center().child(
        text(subtitle.to_owned())
            .font(theme::ui_font(type_::LABEL, false))
            .color(if enabled { p.muted } else { p.muted.alpha(0.6) })
            .selectable(true)
            .selection_color(selection_color(p)),
    );
    if let Some(extra) = subtitle_extra {
        sub = sub.child(extra);
    }
    row()
        .key(key.into())
        .w_full()
        .px(16.0)
        .py(10.0)
        .gap(12.0)
        .items_center()
        .child(rune::icon(icon, 16.0).color(p.icon_muted))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(label.to_owned())
                        .font(theme::ui_font(type_::BODY, false))
                        .color(p.fg)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                )
                .child(sub),
        )
}

/// t3code `SettingsGroup`：`rounded-xl border border-border/60 bg-card/40`，
/// 行间用 1px `border-border/50` 分隔，而不是每张卡片独立描边。
pub fn settings_group(key: &str, rows: Vec<El>, k: &Kit) -> El {
    let mut group = col()
        .key(key)
        .w_full()
        .radius(12.0)
        .border(1.0, k.c.border_strong)
        .fill(k.c.layer_01);
    for (idx, item) in rows.into_iter().enumerate() {
        if idx > 0 {
            group = group.child(el().w_full().h(1.0).fill(k.c.border_muted));
        }
        group = group.child(item);
    }
    group
}

/// t3code `SettingsSection`：`space-y-2.5` + 16px 半粗标题行 `min-h-7 px-3 sm:px-4`，
/// 下方是带圆角边框的 `SettingsGroup`。支持 `icon` / `description` /
/// `titleAction` / `headerAction`，对齐上游 `SettingsSection` 的同名属性。
pub struct SettingsSection {
    key: &'static str,
    title: String,
    icon: Option<&'static Icon>,
    description: Option<String>,
    title_action: Option<El>,
    header_action: Option<El>,
    rows: Vec<El>,
}

impl SettingsSection {
    pub fn new(key: &'static str, title: impl Into<String>) -> Self {
        Self {
            key,
            title: title.into(),
            icon: None,
            description: None,
            title_action: None,
            header_action: None,
            rows: Vec::new(),
        }
    }

    /// 标题前 16pt 图标（上游 `SettingsSection.icon`）。
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// 标题下说明（上游 `SettingsSection.description`）。
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// 标题右侧动作（上游 `titleAction`，如 Map/List 切换）。
    pub fn title_action(mut self, action: El) -> Self {
        self.title_action = Some(action);
        self
    }

    /// 最右侧动作（上游 `headerAction`，如 Add environment / Create link）。
    pub fn header_action(mut self, action: El) -> Self {
        self.header_action = Some(action);
        self
    }

    pub fn rows(mut self, rows: Vec<El>) -> Self {
        self.rows = rows;
        self
    }

    pub fn build(self, k: &Kit) -> El {
        let sel = kit_selection_color(k);
        let mut heading = row().gap(8.0).items_center();
        if let Some(icon) = self.icon {
            heading = heading.child(rune::icon(icon, 16.0).color(k.c.icon_muted));
        }
        heading = heading.child(
            text(self.title)
                .font(theme::ui_font(SECTION_TITLE, false))
                .color(k.c.text_base)
                .selectable(true)
                .selection_color(sel),
        );
        let mut header = row()
            .key(format!("{}-header", self.key))
            .w_full()
            .min_h(28.0)
            .px(16.0)
            .gap(8.0)
            .items_center()
            .child(heading);
        if let Some(action) = self.title_action {
            header = header.child(action);
        }
        header = header.child(el().grow(1.0));
        if let Some(action) = self.header_action {
            header = header.child(action);
        }
        let mut section = col().key(self.key).w_full().gap(10.0).child(header);
        if let Some(description) = self.description {
            section = section.child(
                text(description)
                    .font(theme::ui_font(type_::LABEL, false))
                    .color(k.c.text_muted)
                    .wrap()
                    .selectable(true)
                    .selection_color(sel),
            );
        }
        section.child(settings_group(&format!("{}-group", self.key), self.rows, k))
    }
}

/// t3code `SettingsRow`：`rounded-xl px-3 sm:px-4 py-3`，
/// 内部 `grid-cols-[minmax(0,1fr)_auto] gap-8 items-center`，左侧 title + description，右侧 control。
pub fn settings_row(
    key: &str,
    title: &str,
    description: &str,
    status: Option<&str>,
    control: Option<El>,
    p: Palette,
) -> El {
    settings_row_inner(key, title, description, status, Vec::new(), control, p)
}

/// 与 `settings_row` 同布局，但在标题右侧插入上游 `SettingsRow::resetAction` 槽位
/// （`settingsLayout.tsx:523`，`h-5 w-5` 紧邻标题）；`title_actions` 可同时放
/// `setting_reset_button` 与 `setting_inheritance_badge`。
pub fn settings_row_with_title_actions(
    key: &str,
    title: &str,
    description: &str,
    title_actions: Vec<El>,
    control: Option<El>,
    p: Palette,
) -> El {
    settings_row_inner(key, title, description, None, title_actions, control, p)
}

/// 与 `settings_row` 同布局，但在标题右侧插入上游 `SettingsRow::resetAction` 槽位
/// （`settingsLayout.tsx:523`，`h-5 w-5` 紧邻标题）。
#[allow(clippy::too_many_arguments)]
pub fn settings_row_with_reset_action<S: 'static>(
    key: &str,
    title: &str,
    description: &str,
    is_default: bool,
    reset_label: &'static str,
    p: Palette,
    on_reset: impl Fn(&mut S, &mut Tx) + 'static,
    control: Option<El>,
) -> El {
    let title_actions = if is_default {
        Vec::new()
    } else {
        vec![setting_reset_button(
            format!("{key}-reset"),
            reset_label,
            p,
            on_reset,
        )]
    };
    settings_row_with_title_actions(key, title, description, title_actions, control, p)
}

#[allow(clippy::too_many_arguments)]
fn settings_row_inner(
    key: &str,
    title: &str,
    description: &str,
    status: Option<&str>,
    title_actions: Vec<El>,
    control: Option<El>,
    p: Palette,
) -> El {
    // 上游 `SettingsRow` 的 `<h3 className="min-h-5">`：title 为空时仍占 20pt 行高，
    // 用于 Word wrap / Separate fonts / Font smoothing 这类仅显示描述的设置行。
    let mut title_row = row().gap(6.0).min_h(20.0).items_center();
    if !title.is_empty() {
        title_row = title_row.child(
            text(title.to_owned())
                .font(theme::ui_font(type_::BODY, false))
                .color(p.fg)
                .wrap()
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    }
    for action in title_actions {
        title_row = title_row.child(action);
    }
    let mut left = col().grow(1.0).min_w(0.0).gap(4.0).child(title_row).child(
        text(description.to_owned())
            .font(theme::ui_font(type_::LABEL, false))
            .color(p.muted)
            .wrap()
            .selectable(true)
            .selection_color(selection_color(p)),
    );
    if let Some(status) = status {
        left = left.child(
            text(status.to_owned())
                .font(theme::ui_font(type_::LABEL, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    }
    let mut r = row()
        .key(key)
        .w_full()
        .px(16.0)
        .py(12.0)
        .gap(32.0)
        .items_center()
        .child(left);
    if let Some(control) = control {
        r = r.child(control);
    }
    r
}

/// t3code `SettingResetButton`（`settingsLayout.tsx:707`）：`Undo2Icon` 12pt，
/// `size="icon-micro" variant="ghost-muted"`。全设置页唯一构造器。
pub fn setting_reset_button<S: 'static>(
    key: impl Into<String>,
    aria_label: &'static str,
    p: Palette,
    on_reset: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    setting_reset_button_with_help(key, aria_label, "Reset to default", p, on_reset)
}

/// `SettingResetButton` 的可覆盖 tooltip 变体：项目覆盖行用 `Reset to inherited value`。
pub fn setting_reset_button_with_help<S: 'static>(
    key: impl Into<String>,
    aria_label: &'static str,
    help: &'static str,
    p: Palette,
    on_reset: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    rune_kit::IconButton::new(&icons::UNDO_2)
        .variant(rune_kit::IconButtonVariant::GhostMuted)
        .control_size(rune_kit::ControlSize::Mini)
        .label(aria_label)
        .help(help)
        .on_press(on_reset)
        .build(&theme::kit(&p))
        .key(key.into())
}

/// `SettingsRow` + 偏离默认时在标题右侧显示的重置按钮 + 右侧控件。
/// 上游 `resetAction` 槽位在标题旁（`settingsLayout.tsx:523`），统一走
/// `settings_row_with_reset_action`，避免每个设置行手写一份。
#[allow(clippy::too_many_arguments)]
pub fn settings_row_with_reset<S: 'static>(
    key: &str,
    title: &str,
    description: &str,
    control: El,
    is_default: bool,
    reset_label: &'static str,
    p: Palette,
    on_reset: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    settings_row_with_reset_action(
        key,
        title,
        description,
        is_default,
        reset_label,
        p,
        on_reset,
        Some(control),
    )
}

/// t3code `SettingsRow` 的只读值展示（title + description + 右侧值）。
pub fn setting_row(title: &str, description: &str, value: &str, p: Palette) -> El {
    settings_row(
        &format!("setting-row-{title}"),
        title,
        description,
        Some(value),
        None,
        p,
    )
}

/// `SettingsRow` 右侧/标题行操作按钮的统一构造；
/// `px` 与 `fill` 区分常规按钮与 Environments 的紧凑按钮。
pub fn styled_action_button<S: 'static>(
    key: impl Into<String>,
    label: &'static str,
    px: f32,
    fill: Color,
    p: Palette,
    handler: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    action_button_with_glyph(key, label, px, fill, None, p, handler)
}

/// `action_button` 的唯一构造器，可选前导图标（对齐上游 `Add project` 的 `FolderPlusIcon`）。
pub fn action_button_with_glyph<S: 'static>(
    key: impl Into<String>,
    label: &'static str,
    px: f32,
    fill: Color,
    glyph: Option<&'static rune::Icon>,
    p: Palette,
    handler: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let mut r = row()
        .key(key.into())
        .h(28.0)
        .px(px)
        .gap(if glyph.is_some() { 6.0 } else { 0.0 })
        .radius(6.0)
        .center()
        .fill(fill)
        .hover(p.hover)
        .role("button")
        .label(label)
        .on_press(handler);
    if let Some(glyph) = glyph {
        r = r.child(icon(glyph, 14.0).color(p.icon_muted));
    }
    r.child(
        text(label)
            .font(theme::ui_font(type_::LABEL, false))
            .color(p.fg)
            .selectable(true)
            .selection_color(selection_color(p)),
    )
}

pub fn action_button<S: 'static>(
    key: impl Into<String>,
    label: &'static str,
    p: Palette,
    handler: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    styled_action_button(key, label, 12.0, p.card, p, handler)
}

/// t3code `AdvancedSettings`（`AdvancedSettings.tsx:38`）：与同段设置行共享
/// 同一个 `SettingsGroup` 卡片，作为卡片末行附着（`rounded-b-xl`，展开时圆角归零），
/// 不是独立卡片。折叠触发器 `min-h-10 px-3 sm:px-4`、12pt chevron、12pt/500 muted 标题。
pub fn advanced_settings_row<S: 'static>(
    key: &'static str,
    title: &str,
    hovered: bool,
    p: Palette,
    on_toggle: impl Fn(&mut S, &mut Tx) + 'static,
    on_hover: impl Fn(&mut S, bool, &mut Tx) + 'static,
    body: Option<El>,
) -> El {
    let open = body.is_some();
    // 上游 `hover:text-foreground`：muted → foreground，chevron 同色。
    let tint = if hovered { p.fg } else { p.muted };
    let chevron = icon(&icons::CHEVRON_RIGHT_1, 14.0)
        .color(tint)
        .rotate(if open {
            std::f32::consts::FRAC_PI_2
        } else {
            0.0
        });
    let header = row()
        .key(format!("{key}-header"))
        .w_full()
        .min_h(40.0)
        .px(16.0)
        .gap(6.0)
        .items_center()
        // 整行是按钮：禁用文本选区，避免悬停显示 I-beam 光标（上游 cursor-pointer）。
        .selection_enabled(false)
        .role("button")
        .label(title.to_owned())
        .on_press(on_toggle)
        .on_hover_change(on_hover)
        .child(chevron)
        .child(
            text(title.to_owned())
                .font(theme::ui_font(GROUP_HEADING, false))
                .color(tint),
        );
    let mut group = col().key(key).w_full().child(header);
    if let Some(body) = body {
        group = group.child(el().w_full().h(1.0).fill(p.border)).child(body);
    }
    group
}

/// t3code `FoldedSettingsSection`：`SettingsGroup divided={false}`，折叠行 `min-h-11 px-3 sm:px-4`
/// 内 chevron 16px + 14px 中等标题 + 摘要，展开内容以 `border-t border-border/50` 分隔。
pub fn folded_settings_section<S: 'static>(
    key: &'static str,
    title: &str,
    summary: &str,
    p: Palette,
    on_toggle: impl Fn(&mut S, &mut Tx) + 'static,
    control: Option<El>,
    body: Option<El>,
) -> El {
    let open = body.is_some();
    let chevron = icon(&icons::CHEVRON_RIGHT_1, 16.0)
        .color(p.muted)
        .rotate(if open {
            std::f32::consts::FRAC_PI_2
        } else {
            0.0
        });
    let mut header = row()
        .key(format!("{key}-header"))
        .w_full()
        .min_h(44.0)
        .px(16.0)
        .gap(8.0)
        .items_center()
        .role("button")
        .label(title.to_owned())
        .on_press(on_toggle)
        .child(chevron)
        .child(
            text(title.to_owned())
                .font(theme::ui_font(ROW_TITLE, false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            text(summary.to_owned())
                .font(theme::ui_font(ROW_DESC, false))
                .color(p.muted)
                .grow(1.0)
                .min_w(40.0)
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    if let Some(control) = control {
        header = header.child(control);
    }
    let mut group = col()
        .key(key)
        .w_full()
        .radius(12.0)
        .border(1.0, p.input)
        .fill(p.card)
        .child(header);
    if let Some(body) = body {
        group = group
            .child(el().w_full().h(1.0).fill(p.divider))
            .child(body);
    }
    group
}

/// t3code `WorkspacePageContainer`：`mx-auto flex w-full flex-col gap-8 px-5 sm:px-6 pt-6 pb-12 max-w-4xl`。
pub fn settings_page_container(key: &'static str, page: El) -> El {
    row()
        .key(format!("{key}-wrap"))
        .w_full()
        .child(el().grow(1.0))
        .child(page)
        .child(el().grow(1.0))
}

/// 自定义整行控件（用于主题卡片与外观模式选择器，占整行宽度）。
pub fn custom_row(key: &'static str, control: El) -> El {
    row().key(key).w_full().px(16.0).py(4.0).child(control)
}

/// t3code `settings-slider`（`index.css:1175`）：左侧 `<output>` 数值 readout
/// + 右侧 6pt 细轨进度滑块（16pt thumb），用于对比度、玻璃透明度等连续设置。
#[allow(clippy::too_many_arguments)]
pub fn appearance_slider<S: 'static>(
    key: &'static str,
    value: u8,
    min: u8,
    max: u8,
    step: u8,
    suffix: &str,
    p: Palette,
    apply: fn(&mut S, u8),
) -> El {
    let ratio = (value - min) as f32 / (max - min).max(1) as f32;
    let readout = format!("{value}{suffix}");
    let track_w = 208.0;
    let thumb_d = 16.0;
    let usable = track_w - thumb_d;
    let fill_w = (ratio * usable).max(0.0);
    let thumb_x = fill_w;
    row()
        .key(key)
        .w(272.0)
        .gap(12.0)
        .items_center()
        .child(
            el().key(format!("{key}-value"))
                .min_w(48.0)
                .h(28.0)
                .px(8.0)
                .radius(6.0)
                .center()
                .fill(p.hover)
                .child(
                    text(readout)
                        .font(theme::ui_font(TextStyle::new(12.0, 500.0), true))
                        .color(p.fg)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                ),
        )
        .child(
            el().key(format!("{key}-slider"))
                .w(track_w)
                .h(24.0)
                .cursor(rune::Cursor::Pointer)
                .on_drag(move |s: &mut S, d: &mut rune::Drag, _: &mut Tx| {
                    use rune::Phase;
                    if matches!(d.phase, Phase::Down | Phase::Move) {
                        let t = ((d.x - thumb_d * 0.5) / usable).clamp(0.0, 1.0);
                        let raw = min as f32 + t * (max - min) as f32;
                        let stepped = (raw / step as f32).round() as i32 * step as i32;
                        let next = stepped.clamp(min as i32, max as i32) as u8;
                        apply(s, next);
                    }
                })
                .child(
                    el().key("track")
                        .w(track_w)
                        .h(6.0)
                        .radius(3.0)
                        .fill(p.muted.alpha(0.22))
                        .border(1.0, p.border.alpha(0.55))
                        .absolute(0.0, 9.0),
                )
                .child(
                    el().key("fill")
                        .w(fill_w)
                        .h(6.0)
                        .radius(3.0)
                        .fill(p.action)
                        .absolute(0.0, 9.0),
                )
                .child(
                    el().key("thumb")
                        .size(thumb_d, thumb_d)
                        .radius(8.0)
                        .border(2.0, p.action)
                        .fill(p.bg)
                        .absolute(thumb_x, 4.0),
                ),
        )
}

/// `IntervalSecondsField` 的标签与无障碍文案。
pub struct IntervalFieldLabels {
    pub decrease: &'static str,
    pub input: &'static str,
    pub increase: &'static str,
}

/// t3code `IntervalSecondsField`（`NumberFieldGroup`）：单个整体圆角框
/// `rounded-lg border border-input bg-background` + `size="sm"`（`w-32` 128×30），
/// 左侧 `MinusIcon`、中间 `tabular-nums` 数值、右侧 `PlusIcon`。
/// keys 由 `key` 派生：`{key}-decrease` / `{key}-value` / `{key}-increase`。
pub fn interval_seconds_field<S: 'static>(
    key: &str,
    value: u64,
    min: u64,
    step: u64,
    labels: IntervalFieldLabels,
    p: Palette,
    on_change: impl Fn(&mut S, u64) + Clone + 'static,
) -> El {
    let value_label = value.to_string();
    // dark:bg-input/32，亮色 bg-background。
    let track_fill = if theme::is_dark(p.bg) {
        p.input.alpha(0.32)
    } else {
        p.bg
    };
    row()
        .key(format!("{key}-control"))
        .w(128.0)
        .h(30.0)
        .radius(8.0)
        .border(1.0, p.input)
        .fill(track_fill)
        .items_center()
        .child(interval_stepper_button(
            key,
            "decrease",
            "−",
            labels.decrease,
            value <= min,
            p,
            {
                let on_change = on_change.clone();
                move |s: &mut S, _: &mut Tx| {
                    on_change(s, value.saturating_sub(step).max(min));
                }
            },
        ))
        .child(
            el().key(format!("{key}-value"))
                .grow(1.0)
                .min_w(0.0)
                .center()
                .child(
                    text(value_label)
                        .font(theme::ui_font(type_::LABEL, false))
                        .color(p.fg)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                ),
        )
        .child(interval_stepper_button(
            key,
            "increase",
            "+",
            labels.increase,
            false,
            p,
            move |s: &mut S, _: &mut Tx| {
                on_change(s, value.saturating_add(step));
            },
        ))
}

fn interval_stepper_button<S: 'static>(
    key: &str,
    suffix: &str,
    glyph: &'static str,
    aria_label: &'static str,
    dimmed: bool,
    p: Palette,
    handler: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    row()
        .key(format!("{key}-{suffix}"))
        .w(28.0)
        .h(28.0)
        .radius(7.0)
        .center()
        .hover(p.accent.alpha(0.1))
        .role("button")
        .label(aria_label)
        .on_press(handler)
        .child(
            text(glyph)
                .font(theme::ui_font(type_::BODY, false))
                .color(if dimmed { p.muted.alpha(0.45) } else { p.fg }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{AppearanceMode, Theme, ThemeId};

    #[test]
    fn kit_selection_color_matches_palette_selection_color() {
        for mode in [AppearanceMode::Dark, AppearanceMode::Light] {
            let theme = Theme::from_prefs(ThemeId::T3Code, mode, 100, true);
            let k = theme::kit(&theme.palette);
            assert_eq!(kit_selection_color(&k), selection_color(theme.palette));
        }
    }

    #[derive(Default)]
    struct HoverState {
        hovered: bool,
    }

    #[test]
    fn advanced_settings_row_hovers_as_pointer_button_with_foreground_tint() {
        let palette = Theme::from_prefs(ThemeId::T3Code, AppearanceMode::Dark, 100, true).palette;
        fn view(s: &HoverState, cx: &mut rune::Cx<HoverState>) -> El {
            cx.press_cursor(rune::Cursor::Pointer);
            let p = Theme::from_prefs(ThemeId::T3Code, AppearanceMode::Dark, 100, true).palette;
            advanced_settings_row(
                "advanced-test",
                "Advanced",
                s.hovered,
                p,
                |_: &mut HoverState, _: &mut Tx| {},
                |s: &mut HoverState, hovered: bool, tx: &mut Tx| {
                    s.hovered = hovered;
                    tx.request_poll();
                },
                Some(text("Body").color(p.fg)),
            )
        }
        let mut rt = rune::Runtime::new(
            HoverState::default(),
            view,
            (800.0, 600.0),
            rune::Env::new(true, 1.0),
        );
        rt.frame(0.0);
        let header = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("advanced-test-header"))
            .unwrap();
        assert_eq!(header.role, "button");
        let center = (
            header.rect[0] + header.rect[2] / 2.0,
            header.rect[1] + header.rect[3] / 2.0,
        );
        let title_color = |rt: &rune::Runtime<HoverState>| {
            rt.elements()
                .into_iter()
                .find(|e| e.text.as_deref() == Some("Advanced"))
                .unwrap()
                .text_color
                .unwrap()
        };
        assert_eq!(title_color(&rt), palette.muted);
        rt.pointer_move(center.0, center.1);
        for step in 1..=20 {
            rt.frame(step as f64 * 0.016);
        }
        assert_eq!(rt.cursor(), rune::Cursor::Pointer);
        assert_eq!(title_color(&rt), palette.fg);
        rt.pointer_move(400.0, 500.0);
        for step in 21..=40 {
            rt.frame(step as f64 * 0.016);
        }
        assert_eq!(title_color(&rt), palette.muted);
    }
}
