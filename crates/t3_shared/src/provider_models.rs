//! 对齐 t3code `packages/client-runtime/src/providerModels.ts`：
//! 模型收藏 / 隐藏偏好排序与分组（纯逻辑，无 GUI/JSON 依赖）。

use std::collections::{BTreeSet, HashSet};

use t3_contracts::provider::ServerProviderModel;

const FILTER_THRESHOLD: usize = 8;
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

/// 收藏、显示、隐藏三组，每组按保存的 modelOrder 与原列表顺序排列。
pub fn list_provider_models(
    models: &[ServerProviderModel],
    hidden_models: &[String],
    favorite_models: &[String],
    model_order: &[String],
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
            } else if is_hidden {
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
        return Some("A built-in model already uses this ID.".into());
    }
    if custom_slugs.iter().any(|candidate| candidate == slug) {
        return Some("A custom model already uses this ID.".into());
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
        .collect::<std::collections::HashMap<_, _>>();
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
    fn unreported_favorite_still_gets_row_and_can_be_unstarred() {
        let models = vec![model("a", "Alpha", false)];
        let listing = list_provider_models(&models, &[], &["gone".into()], &[], "");
        assert_eq!(listing.rows.len(), 2);
        assert_eq!(listing.rows[0].model.slug, "gone");
        assert_eq!(listing.rows[0].group, ProviderModelGroup::Favorite);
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
}
