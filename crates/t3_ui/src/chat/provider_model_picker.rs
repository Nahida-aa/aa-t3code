//! Composer 模型选择器（对齐上游 `ProviderModelPicker` / `ComposerControlsBar`）：
//! 触发器显示 16pt 圆形 agent 提供商图标 + 当前模型名 + 下拉箭头；
//! 弹层列出 `ProviderSnapshot` 中支持文本生成的模型，选择即发
//! `server.updateSettings` 的 `textGenerationModelSelection` patch。

use aa_ui_rune::icons;
use rune::{Cursor, El, TextStyle, Tx, col, el, icon, row, text, text_input};
use rune_kit::popover;
use t3_contracts::model::{ModelSelection, ProviderOptionSelection, ProviderOptionSelectionValue};
use t3_contracts::server_settings::ServerSettingsPatch;
use t3_shared::chat_settings::{
    ComposerModelOption, composer_default_model_selection, composer_model_label,
    composer_model_options,
};

use crate::app::AppState;
use crate::provider_icon::composer_provider_icon;
use crate::settings::send_settings_update;
use crate::theme::{self, Palette};

const CONTROL_H: f32 = 28.0;
const CHEVRON_ICON: f32 = 12.0;
const MODEL_FONT_SIZE: f32 = 13.0;

/// 从乐观选中的模型名或 server 设置中解析当前 provider 的 `instanceId`。
fn resolve_active_instance_id<'a>(
    override_label: Option<&str>,
    options: &'a [ComposerModelOption],
    settings: Option<&'a serde_json::Value>,
) -> Option<&'a str> {
    if let Some(label) = override_label
        && let Some(option) = options.iter().find(|option| option.label == label)
    {
        return Some(&option.instance_id);
    }
    settings
        .and_then(|settings| settings.get("textGenerationModelSelection"))
        .and_then(|selection| {
            selection
                .get("instanceId")
                .and_then(serde_json::Value::as_str)
                .or_else(|| selection.as_str())
        })
}

/// 用精确的 `(instanceId, model)` 在模型中找显示名，避免同名模型跨 provider 混淆。
fn resolve_override_label(
    (instance_id, model): (&str, &str),
    options: &[ComposerModelOption],
) -> String {
    options
        .iter()
        .find(|option| option.instance_id == instance_id && option.model == model)
        .map(|option| option.label.clone())
        .unwrap_or_else(|| model.to_owned())
}

/// 解析当前触发器显示的模型与 provider（对齐上游 `draftModelResolution`：
/// 显式选择 → `defaultModelSelection` → 第一个 ready provider 的默认模型）。
fn resolved_model(s: &AppState) -> (String, Option<String>) {
    let settings = s
        .env_server_configs
        .values()
        .find_map(|config| config.settings.as_ref());
    if let Some((instance_id, model)) = &s.composer_model_override {
        let label = resolve_override_label(
            (instance_id, model),
            &composer_model_options(&s.provider_snapshot),
        );
        return (label, Some(instance_id.clone()));
    }
    if let Some(settings) = settings {
        let label = composer_model_label(Some(settings));
        if label != "Choose model" {
            let instance_id = resolve_active_instance_id(
                None,
                &composer_model_options(&s.provider_snapshot),
                Some(settings),
            )
            .map(str::to_owned);
            return (label, instance_id);
        }
    }
    match composer_default_model_selection(settings, &s.provider_snapshot) {
        Some(option) => (option.label, Some(option.instance_id)),
        None => ("Choose model".to_owned(), None),
    }
}

/// 当前 `textGenerationModelSelection` 对应的 provider（对齐上游 `activeEntry`）。
/// 优先用乐观选中的模型名反查 `instanceId`，使图标在 server 配置快照回传前即显示。
fn active_provider(s: &AppState) -> Option<&t3_contracts::provider::ServerProvider> {
    let (_, instance_id) = resolved_model(s);
    s.provider_snapshot
        .providers
        .iter()
        .find(|provider| Some(provider.instance_id.as_str()) == instance_id.as_deref())
}

/// 对齐上游 `getProviderOptionCurrentValue`：显式 selection → descriptor.currentValue
/// → `options` 中 `isDefault` 的档位。
fn current_select_value(
    descriptor: &t3_contracts::model::ProviderOptionDescriptor,
    options: &[ProviderOptionSelection],
) -> Option<String> {
    if let Some(selected) = options.iter().find(|option| option.id == descriptor.id) {
        return match &selected.value {
            ProviderOptionSelectionValue::String(value) => Some(value.clone()),
            ProviderOptionSelectionValue::Boolean(value) => Some(value.to_string()),
        };
    }
    if let Some(value) = &descriptor.current_value {
        return match value {
            serde_json::Value::String(value) => Some(value.clone()),
            serde_json::Value::Bool(value) => Some(value.to_string()),
            _ => None,
        };
    }
    descriptor
        .options
        .iter()
        .find(|choice| choice.is_default == Some(true))
        .map(|choice| choice.id.clone())
}

/// 当前触发器选中模型在 `ProviderSnapshot` 中的条目（Effort 列与触发器后缀共用）。
fn selected_provider_model(s: &AppState) -> Option<&t3_contracts::provider::ServerProviderModel> {
    let (label, instance_id) = resolved_model(s);
    let selected = s
        .composer_model_override
        .as_ref()
        .map(|(id, model)| (id.as_str(), model.as_str()));
    s.provider_snapshot
        .providers
        .iter()
        .find(|provider| Some(provider.instance_id.as_str()) == instance_id.as_deref())
        .and_then(|provider| {
            provider.models.iter().find(|model| {
                selected == Some((provider.instance_id.as_str(), model.slug.as_str()))
                    || model.name == label
                    || model.slug == label
            })
        })
}

/// 上游 `describeComposerEffort` 的触发器后缀：当前推理强度词（muted 弱色），
/// 无 descriptor 或无当前档位时不显示。
fn effort_trigger_suffix(s: &AppState, p: Palette) -> Option<El> {
    let descriptors = selected_provider_model(s)?
        .capabilities
        .as_ref()?
        .option_descriptors
        .as_slice();
    let descriptor = descriptors.iter().find(|d| d.is_reasoning_control())?;
    let value = current_select_value(descriptor, &s.composer_model_options)?;
    let word = if descriptor.is_select() {
        descriptor
            .options
            .iter()
            .find(|choice| choice.id == value)
            .map(|choice| choice.label.clone())
            .unwrap_or(value)
    } else {
        format!("{} {}", descriptor.label, value)
    };
    Some(
        text(word)
            .key("composer-model-picker-effort-suffix")
            .font(TextStyle::new(12.0, 400.0))
            .color(p.muted),
    )
}

/// 上游 `ComposerModelPicker` 触发器：`ComposerControl size="sm"`（h-7、px-2、
/// 16pt 圆形 provider 图标 + 模型名 + 下拉箭头，对齐 `ProviderModelPicker`）。
pub(super) fn model_button(s: &AppState, p: Palette) -> El {
    let (label, _) = resolved_model(s);
    let provider_icon = active_provider(s).map(|provider| {
        composer_provider_icon(
            &provider.driver,
            provider
                .display_name
                .as_deref()
                .unwrap_or(&provider.instance_id),
            provider.accent_color.as_deref(),
            &p,
        )
    });
    let label_color = if s.composer_model_picker_open {
        p.fg
    } else {
        p.fg.alpha(0.80)
    };
    let mut button = row()
        .key("composer-model-picker")
        .h(CONTROL_H)
        .shrink()
        .items_center()
        .gap(6.0)
        .px(8.0)
        .radius(8.0)
        .role("button")
        .label(label.clone())
        .selection_enabled(false)
        .cursor(Cursor::Pointer)
        .hover_fill(p.hover);
    if let Some(provider_icon) = provider_icon {
        button = button.child(provider_icon.key("composer-trigger-provider-icon"));
    }
    button = button.child(
        text(label.clone())
            .font(TextStyle::new(MODEL_FONT_SIZE, 500.0))
            .color(label_color),
    );
    if let Some(suffix) = effort_trigger_suffix(s, p) {
        button = button.child(suffix);
    }
    button
        .child(icon(&icons::CHEVRON_DOWN, CHEVRON_ICON).color(p.muted))
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.composer_model_picker_open = !s.composer_model_picker_open;
        })
}

/// 上游 `ModelPickerContent` / `ModelPickerSidebar` 的双栏弹层：
/// 左侧 44pt provider 竖栏（Favorites + 各 provider 图标 + 选中指示条），
/// 右侧 `Search models...` 搜索框 + 带 provider 图标/选中勾/收藏星的模型行。
pub(super) fn model_picker_popup(s: &AppState, theme: &theme::Theme, layer: &mut Vec<El>) {
    if !s.composer_model_picker_open {
        return;
    }
    let p = theme.palette;
    let kit = theme::kit(&p);
    let options = composer_model_options(&s.provider_snapshot);
    let (_, current_instance) = resolved_model(s);
    let selected_instance = s
        .composer_model_picker_instance
        .clone()
        .unwrap_or_else(|| current_instance.clone().unwrap_or_default());
    let query = s.composer_model_search.text.as_str().trim().to_lowercase();

    // 左侧 provider 栏：Favorites、分隔线、各已启用 provider。
    let mut rail = col()
        .key("composer-model-picker-menu-rail")
        .w(44.0)
        .min_h(0.0)
        .items_center()
        .gap(4.0)
        .px(6.0)
        .py(6.0)
        .fill(p.card.mix(p.bg, 0.30));
    let fav_selected = selected_instance == "favorites";
    rail = rail.child(
        row()
            .key("composer-model-picker-favorites")
            .size(32.0, 32.0)
            .center()
            .radius(8.0)
            .role("button")
            .label("Favorites")
            .selection_enabled(false)
            .cursor(Cursor::Pointer)
            .hover_fill(p.hover)
            .child(icon(&icons::STAR, 18.0).color(if fav_selected { p.fg } else { p.muted }))
            .on_press(|s: &mut AppState, _: &mut Tx| {
                s.composer_model_picker_instance = Some("favorites".into());
            }),
    );
    rail = rail.child(el().w(28.0).h(1.0).fill(p.border));

    let providers: Vec<&t3_contracts::provider::ServerProvider> = s
        .provider_snapshot
        .providers
        .iter()
        .filter(|provider| {
            !provider.instance_id.is_empty()
                && provider.enabled
                && provider.supports_text_generation != Some(false)
        })
        .collect();
    let mut rail_rows = col()
        .key("composer-model-picker-rail-providers")
        .gap(4.0)
        .items_center();
    for provider in &providers {
        let active = selected_instance == provider.instance_id;
        let badge = composer_provider_icon(
            &provider.driver,
            provider
                .display_name
                .as_deref()
                .unwrap_or(&provider.instance_id),
            provider.accent_color.as_deref(),
            &p,
        );
        rail_rows = rail_rows.child(
            row()
                .key(format!(
                    "composer-model-picker-provider-{}",
                    provider.instance_id
                ))
                .size(32.0, 32.0)
                .center()
                .radius(8.0)
                .role("button")
                .label(
                    provider
                        .display_name
                        .clone()
                        .unwrap_or_else(|| provider.instance_id.clone()),
                )
                .selection_enabled(false)
                .cursor(Cursor::Pointer)
                .fill(if active { p.selected } else { p.bg.alpha(0.0) })
                .hover_fill(p.hover)
                .child(badge)
                .child(if active {
                    el().key("composer-model-picker-selected-indicator")
                        .w(3.0)
                        .h(20.0)
                        .radius(999.0)
                        .fill(p.action)
                } else {
                    el()
                })
                .on_press({
                    let instance_id = provider.instance_id.clone();
                    move |s: &mut AppState, _: &mut Tx| {
                        s.composer_model_picker_instance = Some(instance_id.clone());
                    }
                }),
        );
    }
    rail = rail.child(
        popover::fit_scroll(rail_rows)
            .key("composer-model-picker-rail-scroll")
            .w(32.0)
            .grow(1.0),
    );
    rail = rail.child(
        row()
            .key("composer-model-picker-add-provider")
            .size(32.0, 32.0)
            .shrink()
            .center()
            .radius(8.0)
            .role("button")
            .label("Add provider")
            .selection_enabled(false)
            .cursor(Cursor::Pointer)
            .hover_fill(p.hover)
            .child(icon(&icons::PLUS, 18.0).color(p.muted))
            .on_press(|s: &mut AppState, _: &mut Tx| {
                s.composer_model_picker_open = false;
                s.settings_open = true;
                s.settings_section = crate::settings::SettingsNavSection::Providers;
            }),
    );
    // 右侧：搜索框 + 模型列表。
    let search = row()
        .key("composer-model-picker-search-row")
        .w_full()
        .h(36.0)
        .items_center()
        .gap(6.0)
        .px(8.0)
        .child(icon(&icons::SEARCH, 14.0).color(p.muted))
        .child(
            text_input(&s.composer_model_search, TextStyle::new(13.0, 400.0))
                .key("composer-model-picker-search")
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .color(p.fg)
                .placeholder("Search models...", p.muted)
                .label("Search models")
                .on_edit(|s: &mut AppState| &mut s.composer_model_search),
        );

    let selected_selection = s.composer_model_override.clone().or_else(|| {
        let (label, instance_id) = resolved_model(s);
        instance_id.map(|id| (id, label))
    });
    let mut list = col()
        .key("composer-model-picker-menu-list")
        .w_full()
        .gap(2.0)
        .px(8.0)
        .pb(8.0);
    // 上游 `sortProviderModelItems`：收藏模型排在前面，其余保持 provider 顺序。
    let mut sorted = options;
    sorted.sort_by_key(|option| {
        !s.composer_model_favorites
            .contains(&(option.instance_id.clone(), option.model.clone()))
    });
    let mut visible = 0usize;
    for option in &sorted {
        if selected_instance != "favorites"
            && !selected_instance.is_empty()
            && option.instance_id != selected_instance
        {
            continue;
        }
        if selected_instance == "favorites"
            && !s
                .composer_model_favorites
                .contains(&(option.instance_id.clone(), option.model.clone()))
        {
            continue;
        }
        if !query.is_empty()
            && !option.label.to_lowercase().contains(&query)
            && !option.model.to_lowercase().contains(&query)
        {
            continue;
        }
        let idx = visible;
        visible += 1;
        let is_selected = selected_selection.as_ref().is_some_and(|(id, model)| {
            id == &option.instance_id && (model == &option.model || model == &option.label)
        });
        let is_favorite = s
            .composer_model_favorites
            .contains(&(option.instance_id.clone(), option.model.clone()));
        let provider = s
            .provider_snapshot
            .providers
            .iter()
            .find(|provider| provider.instance_id == option.instance_id);
        let unavailable = provider.is_some_and(|provider| !provider.enabled || !provider.installed);
        let model_meta = provider.and_then(|provider| {
            provider
                .models
                .iter()
                .find(|model| model.slug == option.model || model.name == option.label)
        });
        let sub_provider = model_meta
            .and_then(|model| model.sub_provider.as_deref())
            .filter(|text| !text.is_empty());
        let notice = model_meta
            .and_then(|model| model.notice.as_deref())
            .filter(|text| !text.is_empty());
        let provider_icon = provider.map(|provider| {
            composer_provider_icon(
                &provider.driver,
                provider
                    .display_name
                    .as_deref()
                    .unwrap_or(&provider.instance_id),
                provider.accent_color.as_deref(),
                &p,
            )
        });
        let select_instance_id = option.instance_id.clone();
        let select_model = option.model.clone();
        let mut row_el = row()
            .key(format!("composer-model-picker-menu-option-{idx}"))
            .min_h(36.0)
            .w_full()
            .shrink()
            .items_center()
            .gap(8.0)
            .px(8.0)
            .py(6.0)
            .radius(8.0)
            .role("option")
            .label(option.label.clone())
            .selection_enabled(false)
            .cursor(if unavailable {
                Cursor::NotAllowed
            } else {
                Cursor::Pointer
            })
            .hover_fill(p.hover)
            .on_hover_change(move |s: &mut AppState, hovered: bool, tx: &mut Tx| {
                s.composer_model_hover_row = if hovered { Some(idx) } else { None };
                tx.request_poll();
            });
        if let Some(provider_icon) = provider_icon {
            row_el = row_el.child(provider_icon);
        }
        let mut text_column = col()
            .key(format!("composer-model-picker-option-text-{idx}"))
            .min_w(0.0)
            .gap(2.0)
            .grow(1.0)
            .child(
                text(option.label.clone())
                    .key(format!("composer-model-option-{idx}"))
                    .font(TextStyle::new(13.0, 400.0))
                    .color(p.fg),
            );
        // 对齐 `ModelListRow.tsx:110-120`：subProvider 用更弱的 70% muted，notice 用 muted。
        if let Some(sub_provider) = sub_provider {
            text_column = text_column.child(
                text(sub_provider.to_owned())
                    .key(format!("composer-model-picker-subprovider-{idx}"))
                    .font(TextStyle::new(11.0, 400.0))
                    .color(p.secondary_label),
            );
        }
        if let Some(notice) = notice {
            text_column = text_column.child(
                text(notice.to_owned())
                    .key(format!("composer-model-picker-notice-{idx}"))
                    .font(TextStyle::new(11.0, 400.0))
                    .color(p.muted)
                    .wrap(),
            );
        }
        row_el = row_el.child(text_column);
        if is_selected {
            row_el = row_el.child(icon(&icons::CHECK, 14.0).color(p.accent));
        }
        let star_fill = if is_favorite {
            p.warning_foreground
        } else {
            p.muted
        };
        row_el = row_el
            .child(
                row()
                    .key(format!("composer-model-picker-favorite-{idx}"))
                    .size(20.0, 20.0)
                    .center()
                    .radius(4.0)
                    .role("button")
                    .label(if is_favorite {
                        "Remove from favorites"
                    } else {
                        "Add to favorites"
                    })
                    .selection_enabled(false)
                    .cursor(Cursor::Pointer)
                    .hover_fill(p.hover)
                    .child(icon(&icons::STAR, 12.0).color(star_fill))
                    .on_press({
                        let key = (option.instance_id.clone(), option.model.clone());
                        move |s: &mut AppState, _: &mut Tx| {
                            if !s.composer_model_favorites.remove(&key) {
                                s.composer_model_favorites.insert(key.clone());
                            }
                            crate::app::persist_ui(s);
                        }
                    }),
            )
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                choose_model(s, &select_instance_id, &select_model);
            });
        list = list.child(row_el);
    }
    if visible == 0 {
        list = list.child(
            row()
                .key("composer-model-picker-menu-empty")
                .h(36.0)
                .px(8.0)
                .items_center()
                .child(
                    text(if query.is_empty() {
                        "No models available"
                    } else {
                        "No results"
                    })
                    .font(TextStyle::new(13.0, 400.0))
                    .color(p.muted),
                ),
        );
    }

    let right = col()
        .key("composer-model-picker-menu-right")
        .w(316.0)
        .min_h(0.0)
        .fill(p.card)
        .child(search)
        .child(popover::fit_scroll(list).key("composer-model-picker-menu-scroll"));
    let effort = effort_column(s, p);
    let body = row()
        .key("composer-model-picker-menu-content")
        .w(552.0)
        .h(346.0)
        .radius(12.0)
        .border(1.0, p.border)
        .fill(p.card)
        .child(rail)
        .child(right)
        .child(effort);
    let surface = popover::raised(&kit, body, 12.0);
    let anchored = popover::anchored(
        &kit,
        surface,
        "composer-model-picker",
        rune_kit::Placement::TopStart,
        6.0,
    );
    let surface =
        rune_kit::Dismiss::non_modal("composer-model-picker-menu-scrim", |s: &mut AppState| {
            s.composer_model_picker_open = false;
        })
        .mount_anchored(anchored, "composer-model-picker", layer);
    layer.push(surface);
}

/// 上游 `ComposerEffortColumn`：弹层第三栏（w-48，border-l，bg-muted/40），
/// 按当前选中模型的 `capabilities.optionDescriptors` 渲染 Effort/Options 行。
fn effort_column(s: &AppState, p: Palette) -> El {
    let (label, _) = resolved_model(s);
    let descriptors = selected_provider_model(s)
        .and_then(|model| model.capabilities.as_ref())
        .map(|capabilities| capabilities.option_descriptors.as_slice())
        .unwrap_or(&[]);

    let primary = descriptors
        .iter()
        .find(|descriptor| descriptor.is_reasoning_control());
    let column_title = if let Some(primary) = primary {
        primary.label.clone()
    } else if descriptors.is_empty() {
        "Effort".to_owned()
    } else {
        "Options".to_owned()
    };

    let mut rows = col()
        .key("composer-model-picker-effort-rows")
        .w_full()
        .gap(2.0)
        .px(8.0)
        .py(8.0);
    let mut row_count = 0usize;
    for descriptor in descriptors {
        let selected_value = current_select_value(descriptor, &s.composer_model_options);
        if descriptor.is_select() {
            for choice in &descriptor.options {
                let idx = row_count;
                row_count += 1;
                let selected = selected_value.as_deref() == Some(choice.id.as_str());
                rows = rows.child(
                    row()
                        .key(format!("composer-model-picker-effort-{idx}"))
                        .h(32.0)
                        .w_full()
                        .shrink()
                        .items_center()
                        .gap(8.0)
                        .px(8.0)
                        .radius(4.0)
                        .role("radio")
                        .label(choice.label.clone())
                        .selection_enabled(false)
                        .cursor(Cursor::Pointer)
                        .hover_fill(p.hover)
                        .child(
                            text(choice.label.clone())
                                .font(TextStyle::new(13.0, 400.0))
                                .color(p.fg)
                                .grow(1.0),
                        )
                        .child(if selected {
                            icon(&icons::CHECK, 14.0)
                                .key(format!("composer-model-picker-effort-check-{idx}"))
                                .color(p.accent)
                        } else {
                            el()
                        })
                        .on_press({
                            let descriptor_id = descriptor.id.clone();
                            let choice_id = choice.id.clone();
                            move |s: &mut AppState, _: &mut Tx| {
                                choose_model_option(s, &descriptor_id, &choice_id);
                            }
                        }),
                );
            }
        } else if descriptor.is_boolean() {
            let default_bool = descriptor.current_value.as_ref().and_then(|v| v.as_bool());
            for (value, text_value) in [(true, "On"), (false, "Off")] {
                let idx = row_count;
                row_count += 1;
                let selected = if s
                    .composer_model_options
                    .iter()
                    .any(|o| o.id == descriptor.id)
                {
                    selected_value.as_deref() == Some(text_value)
                } else {
                    default_bool == Some(value)
                };
                rows = rows.child(
                    row()
                        .key(format!("composer-model-picker-effort-{idx}"))
                        .h(32.0)
                        .w_full()
                        .shrink()
                        .items_center()
                        .gap(8.0)
                        .px(8.0)
                        .radius(4.0)
                        .role("radio")
                        .label(text_value)
                        .selection_enabled(false)
                        .cursor(Cursor::Pointer)
                        .hover_fill(p.hover)
                        .child(
                            text(text_value)
                                .font(TextStyle::new(13.0, 400.0))
                                .color(p.fg)
                                .grow(1.0),
                        )
                        .child(if selected {
                            icon(&icons::CHECK, 14.0).color(p.accent)
                        } else {
                            el()
                        })
                        .on_press({
                            let descriptor_id = descriptor.id.clone();
                            move |s: &mut AppState, _: &mut Tx| {
                                s.composer_model_options.retain(|o| o.id != descriptor_id);
                                s.composer_model_options.push(ProviderOptionSelection {
                                    id: descriptor_id.clone(),
                                    value: ProviderOptionSelectionValue::Boolean(value),
                                });
                                send_current_model_selection(s);
                            }
                        }),
                );
            }
        }
    }
    if row_count == 0 {
        rows = rows.child(
            row()
                .key("composer-model-picker-effort-empty")
                .h(32.0)
                .px(8.0)
                .items_center()
                .child(
                    text("No effort levels")
                        .font(TextStyle::new(13.0, 400.0))
                        .color(p.muted),
                ),
        );
    }

    col()
        .key("composer-model-picker-effort")
        .w(192.0)
        .min_h(0.0)
        .fill(p.card.mix(p.bg, 0.40))
        .child(
            row()
                .key("composer-model-picker-effort-header")
                .h(36.0)
                .w_full()
                .items_center()
                .gap(8.0)
                .px(12.0)
                .border(1.0, p.border)
                .child(
                    text(column_title)
                        .font(TextStyle::new(12.0, 500.0))
                        .color(p.muted)
                        .shrink(),
                )
                .child(
                    text(label)
                        .font(TextStyle::new(12.0, 400.0))
                        .color(p.muted)
                        .grow(1.0),
                ),
        )
        .child(popover::fit_scroll(rows).key("composer-model-picker-effort-scroll"))
}

fn choose_model_option(s: &mut AppState, descriptor_id: &str, choice_id: &str) {
    s.composer_model_options
        .retain(|option| option.id != descriptor_id);
    s.composer_model_options.push(ProviderOptionSelection {
        id: descriptor_id.to_owned(),
        value: ProviderOptionSelectionValue::String(choice_id.to_owned()),
    });
    send_current_model_selection(s);
}

/// 用当前 `composer_model_override`（或 server 设置）与已选 options 发送 `server.updateSettings`。
fn send_current_model_selection(s: &mut AppState) {
    let (instance_id, model) = match s.composer_model_override.clone() {
        Some(selection) => selection,
        None => s
            .env_server_configs
            .values()
            .find_map(|config| config.settings.as_ref())
            .and_then(|settings| {
                let selection = settings.get("textGenerationModelSelection")?;
                Some((
                    selection
                        .get("instanceId")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    selection
                        .get("model")
                        .and_then(serde_json::Value::as_str)
                        .or_else(|| selection.as_str())
                        .unwrap_or_default()
                        .to_owned(),
                ))
            })
            .unwrap_or_default(),
    };
    let patch = ServerSettingsPatch {
        text_generation_model_selection: Some(ModelSelection {
            instance_id,
            model: model.clone(),
            options: s.composer_model_options.clone(),
        }),
        ..Default::default()
    };
    let payload = t3_client::commands::update_settings_payload(&patch, None);
    send_settings_update(s, payload, format!("已选择模型 {}", model));
}

/// 对齐上游 `ModelPickerContent.handleModelClick` → `onInstanceModelChange(instanceId, model)`：
/// 直接传模型行所属的 `(instanceId, model)`，不能用可见行下标反查未过滤的全量列表。
fn choose_model(s: &mut AppState, instance_id: &str, model: &str) {
    s.composer_model_override = Some((instance_id.to_owned(), model.to_owned()));
    s.composer_model_options.clear();
    // 上游 `handleInstanceModelChange`：docked 弹层选模型后保持展开，以便继续在第三栏选 Effort。
    send_current_model_selection(s);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> Vec<ComposerModelOption> {
        vec![
            ComposerModelOption {
                instance_id: "codex".into(),
                model: "gpt-5.3-codex".into(),
                label: "gpt-5.3-codex".into(),
            },
            ComposerModelOption {
                instance_id: "pi".into(),
                model: "aimock/mock".into(),
                label: "Mock".into(),
            },
        ]
    }

    #[test]
    fn override_label_matches_exact_instance_and_model_for_duplicate_labels() {
        let options = vec![
            ComposerModelOption {
                instance_id: "codex".into(),
                model: "gpt-5.4".into(),
                label: "gpt-5.4".into(),
            },
            ComposerModelOption {
                instance_id: "opencode".into(),
                model: "gpt-5.4".into(),
                label: "GPT-5.4".into(),
            },
        ];
        assert_eq!(
            resolve_override_label(("opencode", "gpt-5.4"), &options),
            "GPT-5.4"
        );
        assert_eq!(
            resolve_override_label(("codex", "gpt-5.4"), &options),
            "gpt-5.4"
        );
        assert_eq!(
            resolve_override_label(("opencode", "unknown"), &options),
            "unknown"
        );
    }

    #[test]
    fn current_select_value_uses_explicit_then_descriptor_default() {
        use t3_contracts::model::{ProviderOptionChoice, ProviderOptionDescriptor};

        let descriptor = ProviderOptionDescriptor {
            id: "reasoningEffort".into(),
            options: vec![
                ProviderOptionChoice {
                    id: "low".into(),
                    label: "Low".into(),
                    ..Default::default()
                },
                ProviderOptionChoice {
                    id: "medium".into(),
                    label: "Medium".into(),
                    is_default: Some(true),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        assert_eq!(
            current_select_value(&descriptor, &[]),
            Some("medium".into())
        );
        let explicit = vec![ProviderOptionSelection {
            id: "reasoningEffort".into(),
            value: ProviderOptionSelectionValue::String("low".into()),
        }];
        assert_eq!(
            current_select_value(&descriptor, &explicit),
            Some("low".into())
        );
    }

    #[test]
    fn active_provider_prefers_composer_override_then_server_selection() {
        let options = options();
        assert_eq!(
            resolve_active_instance_id(Some("Mock"), &options, None),
            Some("pi")
        );
        let settings = serde_json::json!({
            "textGenerationModelSelection": { "instanceId": "codex", "model": "gpt-5.3-codex" }
        });
        assert_eq!(
            resolve_active_instance_id(None, &options, Some(&settings)),
            Some("codex")
        );
        assert_eq!(
            resolve_active_instance_id(Some("Mock"), &options, Some(&settings)),
            Some("pi")
        );
        assert_eq!(
            resolve_active_instance_id(None, &options, Some(&serde_json::json!({}))),
            None
        );
    }
}
