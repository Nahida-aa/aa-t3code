//! 对齐 t3code `packages/client-runtime/src/providerModels.ts` 与
//! `packages/shared/src/serverSettings.ts` 的模型偏好纯逻辑：
//! 收藏/隐藏/排序、折叠、能力标签、乐观 writes 与 patch 合并。

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use t3_contracts::model::ModelCapabilities;
use t3_contracts::provider::{ServerProvider, ServerProviderModel};
use t3_contracts::server_settings::{
    ModelFavorite, ModelFavoriteChange, ModelHiddenChange, ModelPreferences,
    ProviderModelOrderPatch, ProviderModelPreferences, SecretProviderConfig, ServerSettingsPatch,
    ServerSettingsSnapshot, TextGeneratorConfig, TextGeneratorPatchValue, UsageLimitSourceConfig,
};

const FILTER_THRESHOLD: usize = 8;
const FOLD_THRESHOLD: usize = 25;
const FOLD_ROWS: usize = 20;
const PROVIDER_ALIAS_SLUGS: &[&str] = &["default", "auto"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderModelGroup {
    Favorite,
    Visible,
    Hidden,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ListedModel {
    pub model: ServerProviderModel,
    pub group: ProviderModelGroup,
    /// 不显示在模型选择器（自定义模型始终显示）。
    pub hidden: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProviderModelListing {
    pub rows: Vec<ListedModel>,
    pub shown: Vec<ListedModel>,
    pub filterable: bool,
    pub filtering: bool,
    pub built_in: Vec<ServerProviderModel>,
    pub favorite_count: usize,
    pub hidden_count: usize,
    pub all_built_in_hidden: bool,
    pub flag_missing_reasoning: bool,
}

fn fold_search_text(value: &str) -> String {
    value.trim().to_lowercase()
}

fn sort_models(models: &[ServerProviderModel], model_order: &[String]) -> Vec<ServerProviderModel> {
    let rank = |slug: &str| {
        model_order
            .iter()
            .position(|candidate| candidate == slug)
            .unwrap_or(usize::MAX)
    };
    let mut sorted = models.to_vec();
    sorted.sort_by_key(|model| rank(&model.slug));
    sorted
}

fn model_has_reasoning_control(model: &ServerProviderModel) -> bool {
    model.has_reasoning_control()
}

/// 对齐 `describeModelCapabilities`: `Fast mode` 与（仅当其他模型有推理控制时）`No reasoning`。
pub fn describe_model_capabilities(
    model: &ServerProviderModel,
    flag_missing_reasoning: bool,
) -> Vec<&'static str> {
    let descriptors = model
        .capabilities
        .as_ref()
        .map_or(&[][..], |capabilities| capability_descriptors(capabilities));
    let mut labels = Vec::new();
    let has_fast_mode = descriptors.iter().any(|descriptor| {
        descriptor.id == "fastMode"
            || (descriptor.id == "serviceTier"
                && descriptor.is_select()
                && descriptor
                    .options
                    .iter()
                    .any(|option| option.id == "fast" || option.label == "Fast"))
    });
    if has_fast_mode {
        labels.push("Fast mode");
    }
    if flag_missing_reasoning
        && !model.is_custom
        && model.capabilities.is_some()
        && !PROVIDER_ALIAS_SLUGS.contains(&model.slug.as_str())
        && !has_reasoning_control(model)
    {
        labels.push("No reasoning");
    }
    labels
}

fn capability_descriptors(
    capabilities: &ModelCapabilities,
) -> &[t3_contracts::model::ProviderOptionDescriptor] {
    &capabilities.option_descriptors
}

fn list_provider_models_inner(
    models: &[ServerProviderModel],
    hidden_models: &[String],
    favorite_models: &[String],
    model_order: &[String],
    held: &HashMap<String, bool>,
    filter: &str,
) -> ProviderModelListing {
    let hidden = hidden_models.iter().cloned().collect::<HashSet<_>>();
    let favorites = favorite_models.iter().cloned().collect::<HashSet<_>>();
    let reported = models
        .iter()
        .map(|model| model.slug.clone())
        .collect::<HashSet<_>>();
    let mut all_models: Vec<ServerProviderModel> = models.to_vec();
    for slug in favorite_models {
        if !reported.contains(slug) {
            all_models.push(ServerProviderModel {
                slug: slug.clone(),
                name: slug.clone(),
                ..Default::default()
            });
        }
    }
    let placed = sort_models(&all_models, model_order)
        .into_iter()
        .map(|model| {
            let is_hidden = !model.is_custom && hidden.contains(&model.slug);
            let group = if favorites.contains(&model.slug) {
                ProviderModelGroup::Favorite
            } else if !model.is_custom
                && held
                    .get(&model.slug)
                    .copied()
                    .unwrap_or_else(|| hidden.contains(&model.slug))
            {
                ProviderModelGroup::Hidden
            } else {
                ProviderModelGroup::Visible
            };
            ListedModel {
                model,
                group,
                hidden: is_hidden,
            }
        })
        .collect::<Vec<_>>();
    let mut rows = Vec::with_capacity(placed.len());
    for group in [
        ProviderModelGroup::Favorite,
        ProviderModelGroup::Visible,
        ProviderModelGroup::Hidden,
    ] {
        rows.extend(placed.iter().filter(|row| row.group == group).cloned());
    }
    let built_in = models
        .iter()
        .filter(|model| !model.is_custom)
        .cloned()
        .collect::<Vec<_>>();
    let filterable = models.len() > FILTER_THRESHOLD;
    let needle = fold_search_text(filter);
    let filtering = filterable && !needle.is_empty();
    let shown = if filtering {
        rows.iter()
            .filter(|row| {
                fold_search_text(&row.model.name).contains(&needle)
                    || fold_search_text(&row.model.slug).contains(&needle)
            })
            .cloned()
            .collect()
    } else {
        rows.clone()
    };
    ProviderModelListing {
        favorite_count: rows
            .iter()
            .filter(|row| row.group == ProviderModelGroup::Favorite)
            .count(),
        hidden_count: rows.iter().filter(|row| row.hidden).count(),
        all_built_in_hidden: !built_in.is_empty()
            && built_in.iter().all(|model| hidden.contains(&model.slug)),
        flag_missing_reasoning: models.iter().any(model_has_reasoning_control),
        rows,
        shown,
        filterable,
        filtering,
        built_in,
    }
}

/// 收藏、显示、隐藏三组，每组按保存的 modelOrder 与原列表顺序排列。
pub fn list_provider_models(
    models: &[ServerProviderModel],
    hidden_models: &[String],
    favorite_models: &[String],
    model_order: &[String],
    filter: &str,
) -> ProviderModelListing {
    list_provider_models_inner(
        models,
        hidden_models,
        favorite_models,
        model_order,
        &HashMap::new(),
        filter,
    )
}

/// 带 `held` 的列表：单独切换的模型保持当前分组（隐藏切换传 true）。
#[allow(clippy::too_many_arguments)]
pub fn list_provider_models_with_held(
    models: &[ServerProviderModel],
    hidden_models: &[String],
    favorite_models: &[String],
    model_order: &[String],
    held: &HashMap<String, bool>,
    filter: &str,
) -> ProviderModelListing {
    list_provider_models_inner(
        models,
        hidden_models,
        favorite_models,
        model_order,
        held,
        filter,
    )
}

/// >25 行时折叠到前 20 行，并保留收藏、自定义与 `kept` 行。
pub fn fold_provider_models(rows: &[ListedModel], kept: &HashSet<String>) -> Vec<ListedModel> {
    if rows.len() <= FOLD_THRESHOLD {
        return rows.to_vec();
    }
    rows.iter()
        .enumerate()
        .filter(|(index, row)| {
            *index < FOLD_ROWS
                || row.group == ProviderModelGroup::Favorite
                || row.model.is_custom
                || kept.contains(&row.model.slug)
        })
        .map(|(_, row)| row.clone())
        .collect()
}

/// 一次批量操作隐藏或显示哪些模型（仅内置、仅当前筛选可见）。
pub fn bulk_hide_models(listing: &ProviderModelListing) -> (bool, Vec<String>) {
    let reported = listing
        .built_in
        .iter()
        .map(|model| model.slug.as_str())
        .collect::<BTreeSet<_>>();
    let targets = listing
        .shown
        .iter()
        .filter(|row| reported.contains(row.model.slug.as_str()))
        .collect::<Vec<_>>();
    let visible = targets
        .iter()
        .filter(|row| !row.hidden)
        .map(|row| row.model.slug.clone())
        .collect::<Vec<_>>();
    let hidden = !visible.is_empty();
    let slugs = if hidden {
        visible
    } else {
        targets.iter().map(|row| row.model.slug.clone()).collect()
    };
    (hidden, slugs)
}

/// 在同组内上移/下移一行后得到新的 modelOrder；不能移动时返回 None。
pub fn move_provider_model(rows: &[ListedModel], slug: &str, direction: i8) -> Option<Vec<String>> {
    let from = rows.iter().position(|row| row.model.slug == slug)?;
    let group = rows[from].group;
    let target = if direction < 0 {
        from.checked_sub(1)?
    } else {
        from + 1
    };
    let other = rows.get(target)?;
    if other.group != group {
        return None;
    }
    let mut order: Vec<String> = rows.iter().map(|row| row.model.slug.clone()).collect();
    let moved = order.remove(from);
    order.insert(target, moved);
    Some(order)
}

/// "40 models · 3 favorites · 28 hidden"
pub fn provider_model_counts(
    model_count: usize,
    favorite_count: usize,
    hidden_count: usize,
) -> String {
    let mut parts = vec![if model_count == 1 {
        "1 model".to_owned()
    } else {
        format!("{model_count} models")
    }];
    if favorite_count > 0 {
        parts.push(if favorite_count == 1 {
            "1 favorite".to_owned()
        } else {
            format!("{favorite_count} favorites")
        });
    }
    if hidden_count > 0 {
        parts.push(format!("{hidden_count} hidden"));
    }
    parts.join(" · ")
}

/// 自定义模型 ID 校验：非空、<=256、不能与内置模型或已有自定义模型重复。
pub fn custom_model_slug_problem(
    input: &str,
    models: &[ServerProviderModel],
    custom_slugs: &[String],
) -> Option<String> {
    let slug = input.trim();
    if slug.is_empty() {
        return Some("Enter a model ID.".into());
    }
    if slug.chars().count() > 256 {
        return Some("Model IDs must be 256 characters or fewer.".into());
    }
    if models
        .iter()
        .any(|model| !model.is_custom && model.slug == slug)
    {
        return Some("That model is already built in.".into());
    }
    if custom_slugs.iter().any(|candidate| candidate == slug) {
        return Some("That custom model is already saved.".into());
    }
    None
}

/// 合并 server models 与 instance.config.customModels 得到展示列表。
pub fn provider_models_for_display(
    live_models: &[ServerProviderModel],
    custom_models: &[ServerProviderModel],
) -> Vec<ServerProviderModel> {
    let server_models = live_models
        .iter()
        .filter(|model| !model.is_custom)
        .cloned()
        .collect::<Vec<_>>();
    let server_slugs = server_models
        .iter()
        .map(|model| model.slug.clone())
        .collect::<HashSet<_>>();
    let live_custom = live_models
        .iter()
        .filter(|model| model.is_custom)
        .map(|model| (model.slug.clone(), model.clone()))
        .collect::<HashMap<_, _>>();
    let mut display = server_models;
    for custom in custom_models {
        if server_slugs.contains(&custom.slug) {
            continue;
        }
        let mut entry = live_custom
            .get(&custom.slug)
            .cloned()
            .unwrap_or_else(|| custom.clone());
        entry.is_custom = true;
        entry.name = custom.name.clone();
        display.push(entry);
    }
    display
}

pub fn has_reasoning_control(model: &ServerProviderModel) -> bool {
    !model.is_custom
        && model.capabilities.is_some()
        && !PROVIDER_ALIAS_SLUGS.contains(&model.slug.as_str())
        && model_has_reasoning_control(model)
}

pub fn hide_models_patch(provider: &str, models: &[String], hidden: bool) -> ServerSettingsPatch {
    ServerSettingsPatch {
        set_models_hidden: Some(
            models
                .iter()
                .map(|model| ModelHiddenChange {
                    provider: provider.to_owned(),
                    model: model.clone(),
                    hidden,
                })
                .collect(),
        ),
        ..Default::default()
    }
}

pub fn order_models_patch(provider: &str, model_order: &[String]) -> ServerSettingsPatch {
    ServerSettingsPatch {
        set_provider_model_order: Some(ProviderModelOrderPatch {
            provider: provider.to_owned(),
            model_order: model_order.to_vec(),
        }),
        ..Default::default()
    }
}

/// 收藏在模型目录里的规范 slug：精确匹配优先，其次匹配 alias；目录没有该实例时原样返回。
pub fn resolve_model_favorite_slug(
    providers: &[ServerProvider],
    favorite: &ModelFavorite,
) -> String {
    let Some(models) = providers
        .iter()
        .find(|provider| provider.instance_id == favorite.provider)
        .map(|provider| &provider.models)
    else {
        return favorite.model.clone();
    };
    let mut aliases: HashMap<&str, &str> = HashMap::new();
    for model in models {
        for alias in &model.aliases {
            aliases.entry(alias.as_str()).or_insert(model.slug.as_str());
        }
    }
    for model in models {
        aliases.insert(model.slug.as_str(), model.slug.as_str());
    }
    aliases
        .get(favorite.model.as_str())
        .map_or_else(|| favorite.model.clone(), |slug| (*slug).to_owned())
}

/// 收藏/取消收藏：收藏保存 slug；取消时也带上所有已保存 alias 的变更（服务端按精确名删除）。
pub fn model_favorite_changes(
    providers: &[ServerProvider],
    favorites: &[ModelFavorite],
    row_provider: &str,
    row_model: &str,
    favorite: bool,
) -> Vec<ModelFavoriteChange> {
    let mut models = vec![row_model.to_owned()];
    if !favorite {
        let target = ModelFavorite {
            provider: row_provider.to_owned(),
            model: row_model.to_owned(),
        };
        for candidate in favorites {
            if candidate.provider == row_provider
                && resolve_model_favorite_slug(providers, candidate) == target.model
            {
                models.push(candidate.model.clone());
            }
        }
    }
    let mut seen = HashSet::new();
    models
        .into_iter()
        .filter(|model| seen.insert(model.clone()))
        .map(|model| ModelFavoriteChange {
            provider: row_provider.to_owned(),
            model,
            favorite,
        })
        .collect()
}

pub fn favorite_model_patch(
    providers: &[ServerProvider],
    favorites: &[ModelFavorite],
    provider: &str,
    model: &str,
    favorite: bool,
) -> ServerSettingsPatch {
    ServerSettingsPatch {
        set_model_favorites: Some(model_favorite_changes(
            providers, favorites, provider, model, favorite,
        )),
        ..Default::default()
    }
}

/// 对齐 `applyServerSettingsPatch` 中 Provider 设置页相关的字段（模型偏好、实例、项目覆盖、高级开关与集合）。
pub fn apply_server_settings_patch(
    current: &ServerSettingsSnapshot,
    patch: &ServerSettingsPatch,
) -> ServerSettingsSnapshot {
    let mut next = current.clone();

    if let Some(migrate) = &patch.migrate_model_preferences {
        if next.favorites.is_empty()
            && let Some(favorites) = &migrate.favorites
        {
            next.favorites = favorites.clone();
        }
        if next.provider_model_preferences.is_empty()
            && let Some(preferences) = &migrate.provider_model_preferences
        {
            next.provider_model_preferences = preferences.clone();
        }
    }
    if let Some(favorites) = &patch.favorites {
        next.favorites = favorites.clone();
    }
    if let Some(preferences) = &patch.provider_model_preferences {
        next.provider_model_preferences = preferences.clone();
    }
    if let Some(changes) = &patch.set_model_favorites {
        for change in changes {
            let exists = next.favorites.iter().any(|favorite| {
                favorite.provider == change.provider && favorite.model == change.model
            });
            if change.favorite {
                if !exists {
                    next.favorites.push(ModelFavorite {
                        provider: change.provider.clone(),
                        model: change.model.clone(),
                    });
                }
            } else {
                next.favorites.retain(|favorite| {
                    favorite.provider != change.provider || favorite.model != change.model
                });
            }
        }
    }
    if let Some(changes) = &patch.set_models_hidden
        && !changes.is_empty()
    {
        for change in changes {
            let preferences = next
                .provider_model_preferences
                .entry(change.provider.clone())
                .or_default();
            preferences
                .hidden_models
                .retain(|model| model != &change.model);
            if change.hidden {
                preferences.hidden_models.push(change.model.clone());
            }
        }
    }
    if let Some(order) = &patch.set_provider_model_order {
        let preferences = next
            .provider_model_preferences
            .entry(order.provider.clone())
            .or_default();
        preferences.model_order = order.model_order.clone();
    }
    if let Some(instances) = &patch.provider_instances {
        next.provider_instances = instances.clone();
    }
    if let Some(overrides) = &patch.project_settings_overrides {
        for (project_id, entry) in overrides {
            match entry {
                None => {
                    next.project_settings_overrides.remove(project_id);
                }
                Some(entry) => {
                    next.project_settings_overrides
                        .insert(project_id.clone(), entry.clone());
                }
            }
        }
    }
    if let Some(value) = patch.auto_update_providers {
        next.auto_update_providers = value;
    }
    if let Some(value) = patch.enable_provider_update_checks {
        next.enable_provider_update_checks = value;
    }
    if let Some(value) = patch.continue_threads_after_server_update {
        next.continue_threads_after_server_update = value;
    }
    if let Some(value) = patch.keep_awake_while_agents_work {
        next.keep_awake_while_agents_work = value;
    }
    if let Some(value) = patch.require_connect_device_approval {
        next.require_connect_device_approval = value;
    }
    if let Some(value) = patch.enable_preview_tunnel {
        next.preview_tunnel = value;
    }
    if let Some(background) = &patch.background_activity {
        next.background_activity = background.clone();
    }
    apply_map_patch::<UsageLimitSourceConfig>(
        &mut next.usage_limit_sources,
        patch.usage_limit_sources.as_ref(),
    );
    apply_text_generators_patch(&mut next.text_generators, patch.text_generators.as_ref());
    apply_map_patch::<SecretProviderConfig>(
        &mut next.secret_providers,
        patch.secret_providers.as_ref(),
    );
    if let Some(selection) = &patch.text_generation_model_selection {
        next.text_generation_model_selection = selection.clone();
    }
    next
}

fn apply_map_patch<T: Clone>(
    target: &mut BTreeMap<String, T>,
    patch: Option<&BTreeMap<String, Option<T>>>,
) {
    let Some(patch) = patch else {
        return;
    };
    for (key, value) in patch {
        match value {
            None => {
                target.remove(key);
            }
            Some(value) => {
                target.insert(key.clone(), value.clone());
            }
        }
    }
}

fn apply_text_generators_patch(
    target: &mut BTreeMap<String, TextGeneratorConfig>,
    patch: Option<&BTreeMap<String, Option<TextGeneratorPatchValue>>>,
) {
    let Some(patch) = patch else {
        return;
    };
    for (key, value) in patch {
        match value {
            None => {
                target.remove(key);
            }
            Some(TextGeneratorPatchValue::Update { update }) => {
                // `{ update: config }` 只在仍存在时替换，避免复活已删除的生成器。
                if target.contains_key(key) {
                    target.insert(key.clone(), update.clone());
                }
            }
            Some(TextGeneratorPatchValue::Replace(config)) => {
                target.insert(key.clone(), config.clone());
            }
        }
    }
}

pub fn resolve_model_preferences(settings: &ServerSettingsSnapshot) -> ModelPreferences {
    ModelPreferences {
        favorites: settings.favorites.clone(),
        provider_model_preferences: settings.provider_model_preferences.clone(),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedModelLists {
    pub favorites: Vec<ModelFavorite>,
    pub provider_model_preferences: BTreeMap<String, ProviderModelPreferences>,
}

/// 一次模型偏好写入：补丁尽早显示，直到环境 settings 追上。
#[derive(Clone, Debug, PartialEq)]
pub struct ModelPreferenceWrite {
    pub patch: ServerSettingsPatch,
    /// 环境接受该写入时的 settings，尚未到达时为 None。
    pub saved: Option<SavedModelLists>,
}

fn saved_lists(settings: &ServerSettingsSnapshot) -> SavedModelLists {
    SavedModelLists {
        favorites: settings.favorites.clone(),
        provider_model_preferences: settings.provider_model_preferences.clone(),
    }
}

pub fn outstanding_model_writes(
    writes: &[ModelPreferenceWrite],
    settings: &ServerSettingsSnapshot,
) -> Vec<ModelPreferenceWrite> {
    let current = saved_lists(settings);
    writes
        .iter()
        .filter(|write| write.saved.as_ref().is_none_or(|saved| saved == &current))
        .cloned()
        .collect()
}

/// 记录回复：失败（saved=None）的写入丢弃，回到旧列表。
pub fn settle_model_write(
    writes: &[ModelPreferenceWrite],
    patch: &ServerSettingsPatch,
    saved: Option<SavedModelLists>,
) -> Vec<ModelPreferenceWrite> {
    writes
        .iter()
        .filter_map(|write| {
            if &write.patch != patch {
                Some(write.clone())
            } else {
                saved.clone().map(|saved| ModelPreferenceWrite {
                    patch: write.patch.clone(),
                    saved: Some(saved),
                })
            }
        })
        .collect()
}

pub fn apply_model_preference_writes(
    settings: &ServerSettingsSnapshot,
    writes: &[ModelPreferenceWrite],
) -> ServerSettingsSnapshot {
    writes.iter().fold(settings.clone(), |current, write| {
        apply_server_settings_patch(&current, &write.patch)
    })
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProviderModelLists {
    pub models: Vec<ServerProviderModel>,
    pub hidden_models: Vec<String>,
    pub favorite_models: Vec<String>,
    pub model_order: Vec<String>,
}

/// 一个 provider 实例当前展示的模型列表（含 alias 归一化后的收藏）。
pub fn provider_model_lists(
    settings: &ServerSettingsSnapshot,
    providers: &[ServerProvider],
    instance_id: &str,
    custom_models: &[ServerProviderModel],
) -> ProviderModelLists {
    let live_models = providers
        .iter()
        .find(|provider| provider.instance_id == instance_id)
        .map(|provider| provider.models.as_slice())
        .unwrap_or_default();
    let models = provider_models_for_display(live_models, custom_models);
    let preferences = settings.provider_model_preferences.get(instance_id);
    let hidden_models = preferences
        .map(|preferences| preferences.hidden_models.clone())
        .unwrap_or_default();
    let model_order = preferences
        .map(|preferences| preferences.model_order.clone())
        .unwrap_or_default();
    let mut seen = HashSet::new();
    let favorite_models = settings
        .favorites
        .iter()
        .filter(|favorite| favorite.provider == instance_id)
        .map(|favorite| resolve_model_favorite_slug(providers, favorite))
        .filter(|slug| seen.insert(slug.clone()))
        .collect();
    ProviderModelLists {
        models,
        hidden_models,
        favorite_models,
        model_order,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(slug: &str, name: &str, custom: bool) -> ServerProviderModel {
        ServerProviderModel {
            slug: slug.into(),
            name: name.into(),
            is_custom: custom,
            ..Default::default()
        }
    }

    #[test]
    fn lists_favorites_then_visible_then_hidden_in_saved_order() {
        let models = vec![
            model("a", "Alpha", false),
            model("b", "Beta", false),
            model("c", "Gamma", false),
            model("custom", "Custom", true),
        ];
        let listing = list_provider_models(
            &models,
            &["b".into()],
            &["c".into()],
            &["b".into(), "c".into(), "a".into()],
            "",
        );
        let slugs: Vec<_> = listing
            .rows
            .iter()
            .map(|row| row.model.slug.as_str())
            .collect();
        assert_eq!(slugs, ["c", "a", "custom", "b"]);
        assert_eq!(listing.rows[0].group, ProviderModelGroup::Favorite);
        assert_eq!(listing.rows[1].group, ProviderModelGroup::Visible);
        assert_eq!(listing.rows[2].group, ProviderModelGroup::Visible);
        assert_eq!(listing.rows[3].group, ProviderModelGroup::Hidden);
        assert!(listing.rows[3].hidden);
        assert!(!listing.rows[2].hidden);
        assert_eq!(listing.favorite_count, 1);
        assert_eq!(listing.hidden_count, 1);
    }

    #[test]
    fn held_overrides_hidden_group_while_starred_stays_favorite() {
        let models = vec![model("a", "Alpha", false), model("b", "Beta", false)];
        let listing = list_provider_models_with_held(
            &models,
            &["a".into(), "b".into()],
            &["b".into()],
            &[],
            &HashMap::from([("a".into(), true), ("b".into(), false)]),
            "",
        );
        assert_eq!(listing.rows[0].model.slug, "b");
        assert_eq!(listing.rows[0].group, ProviderModelGroup::Favorite);
        assert_eq!(listing.rows[1].model.slug, "a");
        assert_eq!(listing.rows[1].group, ProviderModelGroup::Hidden);
        assert!(listing.rows[1].hidden);
    }

    #[test]
    fn unreported_favorite_still_gets_row_and_can_be_unstarred() {
        let models = vec![model("a", "Alpha", false)];
        let listing = list_provider_models(&models, &[], &["gone".into()], &[], "");
        assert_eq!(listing.rows.len(), 2);
        assert_eq!(listing.rows[0].model.slug, "gone");
        assert_eq!(listing.rows[0].group, ProviderModelGroup::Favorite);
    }

    #[test]
    fn fold_keeps_favorites_custom_and_kept_rows() {
        let rows: Vec<ListedModel> = (0..30)
            .map(|index| ListedModel {
                model: model(&format!("m{index}"), &format!("Model {index}"), index == 25),
                group: if index == 27 {
                    ProviderModelGroup::Favorite
                } else {
                    ProviderModelGroup::Visible
                },
                hidden: false,
            })
            .collect();
        let folded = fold_provider_models(&rows, &HashSet::from(["m28".into()]));
        let slugs: Vec<_> = folded.iter().map(|row| row.model.slug.as_str()).collect();
        assert_eq!(folded.len(), 23);
        assert_eq!(slugs.last(), Some(&"m28"));
        assert!(slugs.contains(&"m25"));
        assert!(slugs.contains(&"m27"));
        assert!(!slugs.contains(&"m29"));
        assert_eq!(fold_provider_models(&rows[..25], &HashSet::new()).len(), 25);
    }

    #[test]
    fn filter_threshold_and_bulk_hide_only_affect_visible_builtins() {
        let models = (0..9)
            .map(|idx| model(&format!("m{idx}"), &format!("Model {idx}"), false))
            .collect::<Vec<_>>();
        let listing = list_provider_models(&models, &[], &[], &[], "Model 1");
        assert!(listing.filterable);
        assert!(listing.filtering);
        assert_eq!(listing.shown.len(), 1);
        let (hidden, slugs) = bulk_hide_models(&listing);
        assert!(hidden);
        assert_eq!(slugs, ["m1"]);

        let hidden_listing = list_provider_models(&models, &["m1".into()], &[], &[], "Model 1");
        let (hidden, slugs) = bulk_hide_models(&hidden_listing);
        assert!(!hidden);
        assert_eq!(slugs, ["m1"]);
    }

    #[test]
    fn move_only_within_same_group() {
        let models = vec![
            model("a", "Alpha", false),
            model("b", "Beta", false),
            model("c", "Gamma", false),
        ];
        let listing = list_provider_models(&models, &["c".into()], &["a".into()], &[], "");
        assert_eq!(listing.rows[0].model.slug, "a");
        assert_eq!(listing.rows[1].model.slug, "b");
        assert_eq!(listing.rows[2].model.slug, "c");
        assert!(move_provider_model(&listing.rows, "a", -1).is_none());
        assert!(move_provider_model(&listing.rows, "b", -1).is_none());
        let moved = move_provider_model(&listing.rows, "b", 1);
        assert!(moved.is_none());
        let moved = move_provider_model(&listing.rows, "c", -1);
        assert!(moved.is_none());

        let no_hidden = list_provider_models(&models, &[], &[], &[], "");
        let order = move_provider_model(&no_hidden.rows, "b", 1).unwrap();
        assert_eq!(order, ["a", "c", "b"]);
    }

    #[test]
    fn custom_model_slug_validation_reports_duplicates_and_length() {
        let models = vec![model("builtin", "Built", false)];
        assert!(custom_model_slug_problem("", &models, &[]).is_some());
        assert!(custom_model_slug_problem("builtin", &models, &[]).is_some());
        assert!(custom_model_slug_problem("custom", &models, &["custom".into()]).is_some());
        assert!(custom_model_slug_problem("custom-new", &models, &["custom".into()]).is_none());
        let too_long = "x".repeat(257);
        assert!(custom_model_slug_problem(&too_long, &models, &[]).is_some());
    }

    #[test]
    fn display_merges_custom_models_and_avoids_duplicates() {
        let live = vec![
            model("a", "Alpha", false),
            model("live-custom", "Live custom", true),
        ];
        let custom = vec![
            model("live-custom", "Renamed live", true),
            model("new", "New", true),
        ];
        let display = provider_models_for_display(&live, &custom);
        let slugs: Vec<_> = display.iter().map(|m| m.slug.as_str()).collect();
        assert_eq!(slugs, ["a", "live-custom", "new"]);
        assert!(display.iter().all(|m| m.slug != "a" || !m.is_custom));
        assert_eq!(display[1].name, "Renamed live");
    }

    #[test]
    fn counts_label_matches_upstream_style() {
        assert_eq!(provider_model_counts(2, 0, 0), "2 models");
        assert_eq!(
            provider_model_counts(40, 3, 28),
            "40 models · 3 favorites · 28 hidden"
        );
        assert_eq!(provider_model_counts(1, 1, 0), "1 model · 1 favorite");
    }

    #[test]
    fn describes_fast_mode_and_missing_reasoning() {
        let capabilities = ModelCapabilities {
            option_descriptors: vec![t3_contracts::model::ProviderOptionDescriptor {
                id: "serviceTier".into(),
                label: "Speed".into(),
                descriptor_type: "select".into(),
                options: vec![t3_contracts::model::ProviderOptionChoice {
                    id: "fast".into(),
                    label: "Fast".into(),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut fast_model = model("fast", "Fast", false);
        fast_model.capabilities = Some(capabilities);
        assert_eq!(
            describe_model_capabilities(&fast_model, false),
            vec!["Fast mode"]
        );
        assert_eq!(
            describe_model_capabilities(&fast_model, true),
            vec!["Fast mode", "No reasoning"]
        );

        let no_caps = model("plain", "Plain", false);
        assert!(describe_model_capabilities(&no_caps, true).is_empty());

        let alias = model("auto", "Auto", false);
        assert!(describe_model_capabilities(&alias, true).is_empty());

        let reasoning = model("gpt-5", "GPT-5", false);
        let mut with_reasoning = reasoning.clone();
        with_reasoning.capabilities = Some(ModelCapabilities {
            option_descriptors: vec![t3_contracts::model::ProviderOptionDescriptor {
                id: "reasoningEffort".into(),
                label: "Reasoning".into(),
                descriptor_type: "select".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        assert_eq!(
            describe_model_capabilities(&with_reasoning, true),
            Vec::<&str>::new()
        );
    }

    fn catalog_providers() -> Vec<ServerProvider> {
        let mut provider = ServerProvider {
            instance_id: "codex".into(),
            driver: "codex".into(),
            ..Default::default()
        };
        let mut canonical = model("gpt-5.4", "GPT-5.4", false);
        canonical.aliases = vec!["5.4".into(), "gpt-5-codex".into()];
        provider.models = vec![canonical, model("gpt-5.3-codex", "GPT-5.3", false)];
        vec![provider]
    }

    #[test]
    fn resolves_alias_favorites_and_builds_changes() {
        let providers = catalog_providers();
        let favorite = ModelFavorite {
            provider: "codex".into(),
            model: "5.4".into(),
        };
        assert_eq!(
            resolve_model_favorite_slug(&providers, &favorite),
            "gpt-5.4"
        );
        let unknown = ModelFavorite {
            provider: "codex".into(),
            model: "missing".into(),
        };
        assert_eq!(resolve_model_favorite_slug(&providers, &unknown), "missing");

        let favorites = vec![
            ModelFavorite {
                provider: "codex".into(),
                model: "5.4".into(),
            },
            ModelFavorite {
                provider: "codex".into(),
                model: "gpt-5.4".into(),
            },
            ModelFavorite {
                provider: "codex".into(),
                model: "gpt-5.3-codex".into(),
            },
        ];
        let added = model_favorite_changes(&providers, &favorites, "codex", "gpt-5.4", true);
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].model, "gpt-5.4");
        assert!(added[0].favorite);

        let removed = model_favorite_changes(&providers, &favorites, "codex", "gpt-5.4", false);
        let models: Vec<_> = removed.iter().map(|change| change.model.as_str()).collect();
        assert_eq!(models, ["gpt-5.4", "5.4"]);
        assert!(removed.iter().all(|change| !change.favorite));
    }

    #[test]
    fn applies_model_patches_like_server_and_migrates_once() {
        let mut settings = ServerSettingsSnapshot::default();
        let migrate = ServerSettingsPatch {
            migrate_model_preferences: Some(
                t3_contracts::server_settings::MigrateModelPreferences {
                    favorites: Some(vec![ModelFavorite {
                        provider: "codex".into(),
                        model: "gpt-5.4".into(),
                    }]),
                    provider_model_preferences: Some(BTreeMap::from([(
                        "codex".to_string(),
                        ProviderModelPreferences {
                            hidden_models: vec!["old".into()],
                            model_order: vec!["old".into()],
                        },
                    )])),
                },
            ),
            ..Default::default()
        };
        settings = apply_server_settings_patch(&settings, &migrate);
        assert_eq!(settings.favorites.len(), 1);
        assert_eq!(
            settings.provider_model_preferences["codex"].hidden_models,
            ["old"]
        );

        let patch = ServerSettingsPatch {
            set_model_favorites: Some(vec![ModelFavoriteChange {
                provider: "codex".into(),
                model: "gpt-5.4".into(),
                favorite: false,
            }]),
            set_models_hidden: Some(vec![
                ModelHiddenChange {
                    provider: "codex".into(),
                    model: "old".into(),
                    hidden: false,
                },
                ModelHiddenChange {
                    provider: "codex".into(),
                    model: "new".into(),
                    hidden: true,
                },
                ModelHiddenChange {
                    provider: "codex".into(),
                    model: "new".into(),
                    hidden: true,
                },
            ]),
            set_provider_model_order: Some(ProviderModelOrderPatch {
                provider: "codex".into(),
                model_order: vec!["new".into(), "gpt-5.4".into()],
            }),
            ..Default::default()
        };
        settings = apply_server_settings_patch(&settings, &patch);
        assert!(settings.favorites.is_empty());
        assert_eq!(
            settings.provider_model_preferences["codex"].hidden_models,
            ["new"]
        );
        assert_eq!(
            settings.provider_model_preferences["codex"].model_order,
            ["new", "gpt-5.4"]
        );
    }

    #[test]
    fn applies_provider_settings_collection_patches_and_removals() {
        let source = |url: &str| UsageLimitSourceConfig {
            kind: "http".into(),
            label: None,
            url: url.into(),
            management_key: t3_contracts::secret_reference::SettingsSecretValue::default(),
            enabled: true,
        };
        let generator = |url: &str| TextGeneratorConfig {
            kind: "openaiCompatible".into(),
            label: None,
            base_url: url.into(),
            api_key: t3_contracts::secret_reference::SettingsSecretValue::default(),
            enabled: true,
        };
        let mut settings = ServerSettingsSnapshot::default();
        settings
            .usage_limit_sources
            .insert("old".into(), source("https://old.test"));
        settings
            .text_generators
            .insert("gen".into(), generator("https://old.test"));
        let patch = ServerSettingsPatch {
            usage_limit_sources: Some(BTreeMap::from([
                ("old".to_string(), None),
                ("new".to_string(), Some(source("https://new.test"))),
            ])),
            text_generators: Some(BTreeMap::from([
                (
                    "gen".to_string(),
                    Some(TextGeneratorPatchValue::Update {
                        update: generator("https://updated.test"),
                    }),
                ),
                (
                    "gone".to_string(),
                    Some(TextGeneratorPatchValue::Update {
                        update: generator("https://gone.test"),
                    }),
                ),
            ])),
            ..Default::default()
        };
        let next = apply_server_settings_patch(&settings, &patch);
        assert!(!next.usage_limit_sources.contains_key("old"));
        assert_eq!(next.usage_limit_sources["new"].url, "https://new.test");
        assert_eq!(next.text_generators["gen"].base_url, "https://updated.test");
        assert!(!next.text_generators.contains_key("gone"));
    }

    #[test]
    fn provider_model_lists_resolves_alias_favorites_and_writes() {
        let providers = catalog_providers();
        let mut settings = ServerSettingsSnapshot {
            favorites: vec![ModelFavorite {
                provider: "codex".into(),
                model: "5.4".into(),
            }],
            ..Default::default()
        };
        settings.provider_model_preferences.insert(
            "codex".into(),
            ProviderModelPreferences {
                hidden_models: vec!["gpt-5.3-codex".into()],
                model_order: vec!["gpt-5.3-codex".into()],
            },
        );
        let custom = vec![model("my-model", "My model", true)];
        let lists = provider_model_lists(&settings, &providers, "codex", &custom);
        assert_eq!(lists.favorite_models, ["gpt-5.4"]);
        assert_eq!(lists.hidden_models, ["gpt-5.3-codex"]);
        assert_eq!(lists.models.len(), 3);

        // 乐观写入立即生效，直到环境 settings 追上。
        let write = ModelPreferenceWrite {
            patch: favorite_model_patch(
                &providers,
                &settings.favorites,
                "codex",
                "gpt-5.3-codex",
                true,
            ),
            saved: None,
        };
        let optimistic = apply_model_preference_writes(&settings, std::slice::from_ref(&write));
        let lists = provider_model_lists(&optimistic, &providers, "codex", &custom);
        assert_eq!(lists.favorite_models, ["gpt-5.4", "gpt-5.3-codex"]);

        let saved = SavedModelLists {
            favorites: settings.favorites.clone(),
            provider_model_preferences: settings.provider_model_preferences.clone(),
        };
        let writes = settle_model_write(std::slice::from_ref(&write), &write.patch, Some(saved));
        assert_eq!(writes.len(), 1);
        // 环境 settings 仍是旧值时，写入仍 outstanding；追上后清空。
        assert_eq!(outstanding_model_writes(&writes, &settings).len(), 1);
        assert!(outstanding_model_writes(&writes, &optimistic).is_empty());
        assert!(settle_model_write(std::slice::from_ref(&write), &write.patch, None).is_empty());
    }
}
