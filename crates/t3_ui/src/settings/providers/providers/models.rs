//! t3code `ProviderModelsSection`：
//! - 收藏 / 显示 / 隐藏分组，行内收藏、上移下移、可见开关；
//! - 支持搜索 >8 个模型、批量显示/隐藏、Add custom model（写入 instance.config.customModels）；
//! - 偏好通过 `server.updateSettings` 的 `setModelFavorites` / `setModelsHidden` /
//!   `setProviderModelOrder` 写回，并先乐观更新本地状态。

use rune::tok::type_;
use rune::{El, Tx, col, el, icon, row, text, text_input};
use rune_kit::IconButton;
use t3_contracts::provider::{ProviderInstanceConfig, ServerProviderModel};
use t3_contracts::server_settings::{
    ModelFavorite, ProviderModelPreferences, ServerSettingsSnapshot,
};
use t3_shared::provider_models::{
    ListedModel, ProviderModelGroup, ProviderModelListing, bulk_hide_models,
    custom_model_slug_problem, list_provider_models, move_provider_model, provider_model_counts,
    provider_models_for_display,
};

use super::appearance::persist_instance;
use crate::app::AppState;
use crate::settings::primitives::{
    ROW_DESC, ROW_TITLE, action_button, selection_color, settings_group,
};
use crate::settings::send_settings_update;
use crate::theme::{self, Palette};
use aa_ui_rune::icons;
use rune_kit::{ControlSize, Switch};

fn custom_entry_slug(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(slug) => {
            let slug = slug.trim();
            (!slug.is_empty()).then(|| slug.to_owned())
        }
        serde_json::Value::Object(object) => object
            .get("slug")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|slug| !slug.is_empty())
            .map(str::to_owned),
        _ => None,
    }
}

fn parse_custom_models(instance: Option<&ProviderInstanceConfig>) -> Vec<ServerProviderModel> {
    let Some(instance) = instance else {
        return Vec::new();
    };
    if instance.driver == "antigravity" {
        return Vec::new();
    }
    let Some(entries) = instance
        .config
        .as_ref()
        .and_then(|config| config.get("customModels"))
        .and_then(serde_json::Value::as_array)
    else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| {
            let slug = custom_entry_slug(entry)?;
            let name = entry
                .get("name")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .unwrap_or(&slug)
                .to_owned();
            Some(ServerProviderModel {
                slug,
                name,
                is_custom: true,
                ..Default::default()
            })
        })
        .collect()
}

fn instance_with_added_custom_model(
    existing: Option<&ProviderInstanceConfig>,
    driver: &str,
    slug: &str,
) -> ProviderInstanceConfig {
    let mut next = existing
        .cloned()
        .unwrap_or_else(|| ProviderInstanceConfig::new(driver));
    let mut config = match next.config.take() {
        Some(serde_json::Value::Object(map)) => map,
        _ => serde_json::Map::new(),
    };
    let mut entries = config
        .get("customModels")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    if !entries
        .iter()
        .any(|entry| custom_entry_slug(entry).as_deref() == Some(slug))
    {
        entries.push(serde_json::Value::String(slug.to_owned()));
    }
    config.insert("customModels".into(), serde_json::Value::Array(entries));
    next.config = Some(serde_json::Value::Object(config));
    next
}

fn instance_with_removed_custom_model(
    existing: Option<&ProviderInstanceConfig>,
    driver: &str,
    slug: &str,
) -> ProviderInstanceConfig {
    let mut next = existing
        .cloned()
        .unwrap_or_else(|| ProviderInstanceConfig::new(driver));
    let mut config = match next.config.take() {
        Some(serde_json::Value::Object(map)) => map,
        _ => serde_json::Map::new(),
    };
    let entries = config
        .get("customModels")
        .and_then(serde_json::Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter(|entry| custom_entry_slug(entry).as_deref() != Some(slug))
                .cloned()
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    config.insert("customModels".into(), serde_json::Value::Array(entries));
    next.config = Some(serde_json::Value::Object(config));
    next
}

fn favorite_models_for(s: &AppState, instance_id: &str) -> Vec<String> {
    s.server_settings
        .favorites
        .iter()
        .filter(|favorite| favorite.provider == instance_id)
        .map(|favorite| favorite.model.clone())
        .collect()
}

fn preferences_for(s: &AppState, instance_id: &str) -> ProviderModelPreferences {
    s.server_settings
        .provider_model_preferences
        .get(instance_id)
        .cloned()
        .unwrap_or_default()
}

fn apply_toggle_favorite(
    settings: &mut ServerSettingsSnapshot,
    instance_id: &str,
    model: &str,
) -> bool {
    let currently = settings
        .favorites
        .iter()
        .any(|favorite| favorite.provider == instance_id && favorite.model == model);
    let next = !currently;
    if next {
        settings.favorites.push(ModelFavorite {
            provider: instance_id.to_owned(),
            model: model.to_owned(),
        });
    } else {
        settings
            .favorites
            .retain(|favorite| !(favorite.provider == instance_id && favorite.model == model));
    }
    next
}

fn toggle_favorite(s: &mut AppState, instance_id: &str, model: &str) {
    let next = apply_toggle_favorite(&mut s.server_settings, instance_id, model);
    send_settings_update(
        s,
        serde_json::json!({
            "patch": {
                "setModelFavorites": [{
                    "provider": instance_id,
                    "model": model,
                    "favorite": next,
                }]
            }
        }),
        format!("更新模型 {model} 收藏状态…"),
    );
}

fn apply_models_hidden(
    settings: &mut ServerSettingsSnapshot,
    instance_id: &str,
    models: &[String],
    hidden: bool,
) {
    let preferences = settings
        .provider_model_preferences
        .entry(instance_id.to_owned())
        .or_default();
    for model in models {
        preferences
            .hidden_models
            .retain(|candidate| candidate != model);
        if hidden {
            preferences.hidden_models.push(model.clone());
        }
    }
}

fn set_models_hidden(s: &mut AppState, instance_id: &str, models: &[String], hidden: bool) {
    if models.is_empty() {
        return;
    }
    apply_models_hidden(&mut s.server_settings, instance_id, models, hidden);
    let changes = models
        .iter()
        .map(|model| {
            serde_json::json!({
                "provider": instance_id,
                "model": model,
                "hidden": hidden,
            })
        })
        .collect::<Vec<_>>();
    send_settings_update(
        s,
        serde_json::json!({ "patch": { "setModelsHidden": changes } }),
        if hidden {
            format!("隐藏 {} 个模型…", models.len())
        } else {
            format!("显示 {} 个模型…", models.len())
        },
    );
}

fn apply_model_order(settings: &mut ServerSettingsSnapshot, instance_id: &str, order: Vec<String>) {
    let preferences = settings
        .provider_model_preferences
        .entry(instance_id.to_owned())
        .or_default();
    preferences.model_order = order;
}

fn set_model_order(s: &mut AppState, instance_id: &str, order: Vec<String>) {
    apply_model_order(&mut s.server_settings, instance_id, order.clone());
    send_settings_update(
        s,
        serde_json::json!({
            "patch": {
                "setProviderModelOrder": {
                    "provider": instance_id,
                    "modelOrder": order,
                }
            }
        }),
        "更新模型顺序…".into(),
    );
}

fn finish_add_custom_model(s: &mut AppState, instance_id: &str, driver: &str) -> bool {
    let slug = s.provider_model_add_slug.text.trim().to_owned();
    let custom = parse_custom_models(s.provider_snapshot.instances.get(instance_id));
    let custom_slugs = custom
        .iter()
        .map(|model| model.slug.clone())
        .collect::<Vec<_>>();
    let live = s
        .provider_snapshot
        .providers
        .iter()
        .find(|provider| provider.instance_id == instance_id)
        .map(|provider| provider.models.clone())
        .unwrap_or_default();
    if let Some(problem) = custom_model_slug_problem(&slug, &live, &custom_slugs) {
        s.provider_model_add_error = problem;
        return false;
    }
    let next = instance_with_added_custom_model(
        s.provider_snapshot.instances.get(instance_id),
        driver,
        &slug,
    );
    persist_instance(s, instance_id, next, format!("添加自定义模型 {slug}…"));
    s.provider_model_add_slug.text.clear();
    s.provider_model_add_slug.set_caret(0);
    s.provider_model_add_error.clear();
    s.provider_model_add_open = false;
    true
}

fn remove_custom_model(s: &mut AppState, instance_id: &str, driver: &str, slug: &str) {
    let next = instance_with_removed_custom_model(
        s.provider_snapshot.instances.get(instance_id),
        driver,
        slug,
    );
    persist_instance(s, instance_id, next, format!("移除自定义模型 {slug}…"));
    s.server_settings
        .favorites
        .retain(|favorite| !(favorite.provider == instance_id && favorite.model == slug));
    if let Some(preferences) = s
        .server_settings
        .provider_model_preferences
        .get_mut(instance_id)
    {
        preferences.model_order.retain(|model| model != slug);
    }
    send_settings_update(
        s,
        serde_json::json!({
            "patch": {
                "setModelFavorites": [{ "provider": instance_id, "model": slug, "favorite": false }],
                "setProviderModelOrder": {
                    "provider": instance_id,
                    "modelOrder": s.server_settings
                        .provider_model_preferences
                        .get(instance_id)
                        .map(|prefs| prefs.model_order.clone())
                        .unwrap_or_default(),
                }
            }
        }),
        format!("移除自定义模型 {slug}…"),
    );
}

fn group_label(group: ProviderModelGroup, favorite_count: usize) -> Option<&'static str> {
    match group {
        ProviderModelGroup::Hidden => Some("Hidden from picker"),
        ProviderModelGroup::Favorite => Some("Favorites"),
        ProviderModelGroup::Visible if favorite_count > 0 => Some("All"),
        ProviderModelGroup::Visible => None,
    }
}

fn header_button(
    key: &str,
    label: String,
    icon_source: Option<&'static rune::Icon>,
    p: Palette,
    handler: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let mut button = row()
        .key(key.to_owned())
        .h(28.0)
        .px(10.0)
        .radius(6.0)
        .border(1.0, p.input)
        .fill(p.card)
        .hover(p.hover)
        .gap(6.0)
        .items_center()
        .role("button")
        .label(label.clone())
        .on_press(handler);
    if let Some(icon_source) = icon_source {
        button = button.child(icon(icon_source, 14.0).color(p.fg));
    }
    button.child(
        text(label)
            .font(theme::ui_font(type_::LABEL, false))
            .color(p.fg),
    )
}

struct ModelRowActions {
    can_move_up: bool,
    can_move_down: bool,
    filtering: bool,
    up_order: Option<Vec<String>>,
    down_order: Option<Vec<String>>,
}

fn model_row(
    item: &crate::settings::providers::ProviderRow,
    listed: &ListedModel,
    actions: ModelRowActions,
    p: Palette,
    k: &rune_kit::Kit,
) -> El {
    let ModelRowActions {
        can_move_up,
        can_move_down,
        filtering,
        up_order,
        down_order,
    } = actions;
    let instance_id = item.instance_id.clone();
    let driver = item.driver.clone();
    let model = &listed.model;
    let slug = model.slug.clone();
    let is_custom = model.is_custom;
    let is_favorite = listed.group == ProviderModelGroup::Favorite;
    let hidden = listed.hidden;

    let mut right = row().gap(2.0).items_center();
    if !filtering {
        let up_key = format!("provider-model-up-{}-{}", item.instance_id, slug);
        let up_order_for_click = up_order.clone();
        let up_id = instance_id.clone();
        right = right.child(
            IconButton::new(&icons::ARROW_UP)
                .variant(rune_kit::IconButtonVariant::GhostMuted)
                .control_size(rune_kit::ControlSize::Regular)
                .label(format!("Move {} up", model.name))
                .help("Move up")
                .disabled(!can_move_up || up_order_for_click.is_none())
                .on_press(move |s: &mut AppState, _: &mut Tx| {
                    if let Some(order) = up_order_for_click.clone() {
                        set_model_order(s, &up_id, order);
                    }
                })
                .build(k)
                .key(up_key),
        );
        let down_key = format!("provider-model-down-{}-{}", item.instance_id, slug);
        let down_order_for_click = down_order.clone();
        let down_id = instance_id.clone();
        right = right.child(
            IconButton::new(&icons::ARROW_DOWN)
                .variant(rune_kit::IconButtonVariant::GhostMuted)
                .control_size(rune_kit::ControlSize::Regular)
                .label(format!("Move {} down", model.name))
                .help("Move down")
                .disabled(!can_move_down || down_order_for_click.is_none())
                .on_press(move |s: &mut AppState, _: &mut Tx| {
                    if let Some(order) = down_order_for_click.clone() {
                        set_model_order(s, &down_id, order);
                    }
                })
                .build(k)
                .key(down_key),
        );
    }
    let fav_id = instance_id.clone();
    let fav_slug = slug.clone();
    right = right.child(
        IconButton::new(if is_favorite {
            &icons::STAR_FILLED
        } else {
            &icons::STAR
        })
        .variant(rune_kit::IconButtonVariant::GhostMuted)
        .control_size(rune_kit::ControlSize::Regular)
        .label(if is_favorite {
            format!("Remove {} from favorites", model.name)
        } else {
            format!("Add {} to favorites", model.name)
        })
        .help(if is_favorite {
            "Remove from favorites"
        } else {
            "Add to favorites"
        })
        .on_press(move |s: &mut AppState, _: &mut Tx| {
            toggle_favorite(s, &fav_id, &fav_slug);
        })
        .build(k)
        .key(format!(
            "provider-model-favorite-{}-{}",
            item.instance_id, slug
        )),
    );
    if is_custom {
        let remove_id = instance_id.clone();
        let remove_driver = driver.clone();
        let remove_slug = slug.clone();
        right = right.child(
            IconButton::new(&icons::TRASH)
                .variant(rune_kit::IconButtonVariant::GhostMuted)
                .control_size(rune_kit::ControlSize::Regular)
                .label(format!("Remove {}", model.name))
                .help("Remove")
                .on_press(move |s: &mut AppState, _: &mut Tx| {
                    remove_custom_model(s, &remove_id, &remove_driver, &remove_slug);
                })
                .build(k)
                .key(format!(
                    "provider-model-remove-{}-{}",
                    item.instance_id, slug
                )),
        );
    } else {
        let hidden_id = instance_id.clone();
        let hidden_slug = slug.clone();
        let key = format!("provider-model-hidden-{}-{}", item.instance_id, slug);
        right = right.child(
            Switch::new(!hidden)
                .key(key)
                .label("Show model")
                .hide_label()
                .control_size(ControlSize::Mini)
                .track_on_color(p.action)
                .on_toggle_tx(move |s: &mut AppState, _: &mut Tx| {
                    set_models_hidden(s, &hidden_id, std::slice::from_ref(&hidden_slug), !hidden);
                })
                .build(&theme::kit(&p)),
        );
    }

    let slug_repeats_name = model.name.to_lowercase().replace([' ', '.', '_', '-'], "-")
        == model.slug.to_lowercase().replace([' ', '.', '_', '-'], "-");
    let mut title_row = row().gap(8.0).items_center().child(
        text(model.name.clone())
            .font(theme::ui_font(ROW_TITLE, false))
            .color(if hidden { p.muted } else { p.fg })
            .selectable(true)
            .selection_color(selection_color(p)),
    );
    if is_custom {
        title_row = title_row.child(
            text("custom")
                .font(theme::ui_font(ROW_DESC, false))
                .color(p.muted),
        );
    }
    if !slug_repeats_name {
        title_row = title_row.child(
            text(model.slug.clone())
                .font(theme::ui_font(ROW_DESC, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    }
    row()
        .key(format!("provider-model-row-{}-{}", item.instance_id, slug))
        .w_full()
        .min_h(36.0)
        .px(4.0)
        .py(2.0)
        .gap(8.0)
        .items_center()
        .radius(6.0)
        .hover(p.hover)
        .child(title_row.grow(1.0).min_w(0.0))
        .child(right)
}

fn detail_description(listing: &ProviderModelListing) -> &'static str {
    if listing.rows.is_empty() {
        "No models yet. They appear here once this provider is set up."
    } else {
        "Turn a model off to hide it from the model picker."
    }
}

pub(crate) fn view(s: &AppState, item: &crate::settings::providers::ProviderRow, p: Palette) -> El {
    let k = theme::kit(&p);
    let live = s
        .provider_snapshot
        .providers
        .iter()
        .find(|provider| provider.instance_id == item.instance_id)
        .map(|provider| provider.models.clone())
        .unwrap_or_default();
    let custom = parse_custom_models(s.provider_snapshot.instances.get(&item.instance_id));
    let models = provider_models_for_display(&live, &custom);
    let favorites = favorite_models_for(s, &item.instance_id);
    let preferences = preferences_for(s, &item.instance_id);
    let listing = list_provider_models(
        &models,
        &preferences.hidden_models,
        &favorites,
        &preferences.model_order,
        &s.provider_model_filter.text,
    );
    let can_add_models = item.driver != "antigravity";

    let bulk = bulk_hide_models(&listing);
    let mut actions = row().gap(8.0).items_center();
    if listing.built_in.len() > 1 && !bulk.1.is_empty() {
        let bulk_hidden = bulk.0;
        let bulk_slugs = bulk.1.clone();
        let id = item.instance_id.clone();
        let label = if bulk_hidden {
            "Hide all".to_owned()
        } else {
            "Show all".to_owned()
        };
        actions = actions.child(header_button(
            "provider-models-bulk",
            label,
            None,
            p,
            move |s: &mut AppState, _: &mut Tx| {
                set_models_hidden(s, &id, &bulk_slugs, bulk_hidden);
            },
        ));
    }
    if can_add_models {
        actions = actions.child(header_button(
            "provider-models-add",
            "Add custom model".into(),
            Some(&icons::PLUS_1),
            p,
            |s: &mut AppState, _: &mut Tx| {
                s.provider_model_add_open = !s.provider_model_add_open;
                s.provider_model_add_error.clear();
            },
        ));
    }

    let mut body = col()
        .key("provider-models-body")
        .w_full()
        .px(12.0)
        .py(12.0)
        .gap(8.0)
        .child(
            text(detail_description(&listing))
                .font(theme::ui_font(ROW_DESC, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    if can_add_models && s.provider_model_add_open {
        let add_id = item.instance_id.clone();
        let add_driver = item.driver.clone();
        let confirm_id = item.instance_id.clone();
        let confirm_driver = item.driver.clone();
        let mut form = col()
            .key("provider-model-add-form")
            .w_full()
            .gap(6.0)
            .child(
                text("Model ID")
                    .font(theme::ui_font(ROW_DESC, false))
                    .color(p.muted),
            );
        form = form.child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    text_input(
                        &s.provider_model_add_slug,
                        theme::ui_font(type_::LABEL, false),
                    )
                    .key("provider-model-add-input")
                    .single_line()
                    .grow(1.0)
                    .min_w(0.0)
                    .h(28.0)
                    .px(8.0)
                    .radius(6.0)
                    .border(1.0, p.input)
                    .color(p.fg)
                    .placeholder("model-slug".to_owned(), p.icon_muted)
                    .label("Model ID")
                    .on_edit(|s: &mut AppState| &mut s.provider_model_add_slug)
                    .on_submit(move |s: &mut AppState, _: &mut Tx| {
                        finish_add_custom_model(s, &add_id, &add_driver);
                    }),
                )
                .child(action_button(
                    "provider-model-add-confirm",
                    "Add",
                    p,
                    move |s: &mut AppState, _: &mut Tx| {
                        finish_add_custom_model(s, &confirm_id, &confirm_driver);
                    },
                ))
                .child(action_button(
                    "provider-model-add-cancel",
                    "Cancel",
                    p,
                    move |s: &mut AppState, _: &mut Tx| {
                        s.provider_model_add_open = false;
                        s.provider_model_add_slug.text.clear();
                        s.provider_model_add_slug.set_caret(0);
                        s.provider_model_add_error.clear();
                    },
                )),
        );
        if !s.provider_model_add_error.is_empty() {
            form = form.child(
                text(s.provider_model_add_error.clone())
                    .font(theme::ui_font(ROW_DESC, false))
                    .color(p.destructive),
            );
        }
        body = body.child(form);
    }

    if listing.filterable {
        body = body.child(
            row()
                .key("provider-model-filter-row")
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    text_input(
                        &s.provider_model_filter,
                        theme::ui_font(type_::LABEL, false),
                    )
                    .key("provider-model-filter-input")
                    .single_line()
                    .w(224.0)
                    .h(28.0)
                    .px(8.0)
                    .radius(6.0)
                    .border(1.0, p.input)
                    .color(p.fg)
                    .placeholder("Filter models", p.icon_muted)
                    .label("Filter models")
                    .on_edit(|s: &mut AppState| &mut s.provider_model_filter),
                )
                .child(
                    text(provider_model_counts(
                        models.len(),
                        listing.favorite_count,
                        listing.hidden_count,
                    ))
                    .font(theme::ui_font(ROW_DESC, false))
                    .color(p.muted),
                ),
        );
    }

    if listing.filtering && listing.shown.is_empty() {
        body = body.child(
            row()
                .key("provider-model-no-matches")
                .gap(12.0)
                .items_center()
                .child(
                    text("No models match.")
                        .font(theme::ui_font(ROW_DESC, false))
                        .color(p.muted),
                )
                .child(action_button(
                    "provider-model-clear-filter",
                    "Clear filter",
                    p,
                    |s: &mut AppState, _: &mut Tx| {
                        s.provider_model_filter.text.clear();
                        s.provider_model_filter.set_caret(0);
                    },
                )),
        );
    }

    let positions = listing
        .rows
        .iter()
        .enumerate()
        .map(|(index, row)| (row.model.slug.clone(), index))
        .collect::<std::collections::HashMap<_, _>>();
    let mut previous_group = None;
    for listed in &listing.shown {
        if previous_group != Some(listed.group) {
            if let Some(label) = group_label(listed.group, listing.favorite_count) {
                body = body.child(
                    text(label)
                        .key(format!(
                            "provider-model-group-{}-{:?}",
                            item.instance_id, listed.group
                        ))
                        .font(theme::ui_font(type_::LABEL, false))
                        .color(p.muted),
                );
            }
            previous_group = Some(listed.group);
        }
        let pos = positions
            .get(&listed.model.slug)
            .copied()
            .unwrap_or_default();
        let same_group =
            |idx: Option<&ListedModel>| idx.is_some_and(|row| row.group == listed.group);
        let can_move_up =
            pos > 0 && same_group(pos.checked_sub(1).and_then(|i| listing.rows.get(i)));
        let can_move_down = same_group(listing.rows.get(pos + 1));
        let up_order = move_provider_model(&listing.rows, &listed.model.slug, -1)
            .filter(|_| can_move_up && !listing.filtering);
        let down_order = move_provider_model(&listing.rows, &listed.model.slug, 1)
            .filter(|_| can_move_down && !listing.filtering);
        body = body.child(model_row(
            item,
            listed,
            ModelRowActions {
                can_move_up,
                can_move_down,
                filtering: listing.filtering,
                up_order,
                down_order,
            },
            p,
            &k,
        ));
    }

    let header = row()
        .key("provider-models-section-header")
        .w_full()
        .min_h(28.0)
        .px(16.0)
        .gap(8.0)
        .items_center()
        .child(
            text("Models")
                .font(theme::ui_font(
                    crate::settings::primitives::SECTION_TITLE,
                    false,
                ))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(el().grow(1.0))
        .child(actions);
    col()
        .key("provider-models-section")
        .w_full()
        .gap(10.0)
        .child(header)
        .child(settings_group(
            "provider-models-group",
            vec![body],
            &crate::theme::kit(&p),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use t3_contracts::server_settings::ServerSettingsSnapshot;

    fn instance_with_config(config: serde_json::Value) -> ProviderInstanceConfig {
        ProviderInstanceConfig {
            driver: "codex".into(),
            config: Some(config),
            ..Default::default()
        }
    }

    #[test]
    fn parses_string_and_object_custom_models_and_skips_antigravity() {
        let instance = instance_with_config(serde_json::json!({
            "customModels": [
                "gpt-custom",
                { "slug": "gpt-object", "name": "GPT Object" }
            ],
            "other": true
        }));
        let models = parse_custom_models(Some(&instance));
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].slug, "gpt-custom");
        assert_eq!(models[0].name, "gpt-custom");
        assert_eq!(models[1].slug, "gpt-object");
        assert_eq!(models[1].name, "GPT Object");
        assert!(models.iter().all(|model| model.is_custom));

        let mut antigravity = instance.clone();
        antigravity.driver = "antigravity".into();
        assert!(parse_custom_models(Some(&antigravity)).is_empty());
    }

    #[test]
    fn add_and_remove_custom_model_preserve_config_and_other_entries() {
        let existing = instance_with_config(serde_json::json!({
            "enabled": true,
            "customModels": ["keep-me", { "slug": "gpt-object", "name": "GPT Object" }]
        }));
        let added = instance_with_added_custom_model(Some(&existing), "codex", "new-model");
        let models = parse_custom_models(Some(&added));
        let slugs: Vec<_> = models.iter().map(|model| model.slug.as_str()).collect();
        assert_eq!(slugs, ["keep-me", "gpt-object", "new-model"]);
        assert_eq!(
            added
                .config
                .as_ref()
                .and_then(|c| c.get("enabled"))
                .and_then(|v| v.as_bool()),
            Some(true)
        );

        let removed = instance_with_removed_custom_model(Some(&added), "codex", "gpt-object");
        let models = parse_custom_models(Some(&removed));
        let slugs: Vec<_> = models.iter().map(|model| model.slug.as_str()).collect();
        assert_eq!(slugs, ["keep-me", "new-model"]);
        assert_eq!(
            removed
                .config
                .as_ref()
                .and_then(|c| c.get("enabled"))
                .and_then(|v| v.as_bool()),
            Some(true)
        );
    }

    #[test]
    fn favorite_and_hidden_helpers_update_settings_snapshot() {
        let mut settings = ServerSettingsSnapshot::default();
        assert!(apply_toggle_favorite(&mut settings, "codex", "gpt-5.4"));
        assert_eq!(
            settings.favorites,
            vec![ModelFavorite {
                provider: "codex".into(),
                model: "gpt-5.4".into()
            }]
        );
        assert!(!apply_toggle_favorite(&mut settings, "codex", "gpt-5.4"));
        assert!(settings.favorites.is_empty());

        apply_models_hidden(&mut settings, "codex", &["gpt-5.4".into()], true);
        assert_eq!(
            settings.provider_model_preferences["codex"].hidden_models,
            ["gpt-5.4"]
        );
        apply_models_hidden(&mut settings, "codex", &["gpt-5.4".into()], true);
        assert_eq!(
            settings.provider_model_preferences["codex"].hidden_models,
            ["gpt-5.4"]
        );
        apply_models_hidden(&mut settings, "codex", &["gpt-5.4".into()], false);
        assert!(
            settings.provider_model_preferences["codex"]
                .hidden_models
                .is_empty()
        );

        apply_model_order(&mut settings, "codex", vec!["b".into(), "a".into()]);
        assert_eq!(
            settings.provider_model_preferences["codex"].model_order,
            ["b", "a"]
        );
    }
}
