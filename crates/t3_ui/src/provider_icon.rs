//! 提供商品牌图标的唯一入口，对齐 t3code `ProviderInstanceIcon`
//! （`apps/web/src/components/chat/ProviderInstanceIcon.tsx`）。
//!
//! Settings → Providers 与 Composer 模型选择器共用这里的 driver → 图标映射，
//! 避免两处各写一份品牌表。

use aa_ui_rune::icons;
use rune::tok::type_;
use rune::{Color, El, el, icon, row, text};

use crate::theme::{self, Palette};

/// 对齐 t3code `ProviderInstanceIcon` 的 driver → 品牌图标映射；未知 driver 回退 initials。
pub(crate) fn provider_glyph(driver: &str) -> Option<&'static rune::Icon> {
    match driver {
        "codex" | "openai" => Some(&icons::AI_OPEN_AI),
        "claudeAgent" => Some(&icons::AI_CLAUDE),
        "anthropic" => Some(&icons::AI_ANTHROPIC),
        "openrouter" => Some(&icons::AI_OPEN_ROUTER),
        "ollama" => Some(&icons::AI_OLLAMA),
        "githubCopilot" => Some(&icons::COPILOT),
        "gemini" => Some(&icons::AI_GEMINI),
        "google" => Some(&icons::AI_GOOGLE),
        "xai" | "grok" => Some(&icons::AI_X_AI),
        "mistral" => Some(&icons::AI_MISTRAL),
        "deepseek" => Some(&icons::AI_DEEP_SEEK),
        "opencode" => Some(&icons::AI_OPEN_CODE),
        "zed" => Some(&icons::AI_ZED),
        "llamaCpp" => Some(&icons::AI_LLAMA_CPP),
        "lmStudio" => Some(&icons::AI_LM_STUDIO),
        "bedrock" => Some(&icons::AI_BEDROCK),
        "openaiCompatible" => Some(&icons::AI_OPEN_AI_COMPAT),
        _ => None,
    }
}

/// Settings → Providers 列表/详情使用的裸图标（未知 driver 回退名称首字母）。
pub(crate) fn provider_driver_icon(
    driver: &str,
    name: &str,
    size: f32,
    enabled: bool,
    p: &Palette,
) -> El {
    let ink = if enabled {
        p.icon_muted
    } else {
        p.icon_muted.alpha(0.5)
    };
    if let Some(glyph) = provider_glyph(driver) {
        return icon(glyph, size).color(ink);
    }
    let initial = name
        .chars()
        .find(|ch| ch.is_alphanumeric())
        .map(|ch| ch.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    el().w(size).h(size).center().child(
        text(initial)
            .font(theme::ui_font(type_::LABEL, false))
            .color(ink),
    )
}

/// Composer 模型选择器触发器的 16pt 圆形提供商图标（对齐
/// `ProviderInstanceIcon` 的 `size-4 rounded-full` + `accentColor` / `indicatorBackground`）。
pub(crate) fn composer_provider_icon(
    driver: &str,
    name: &str,
    accent_color: Option<&str>,
    p: &Palette,
) -> El {
    let size = 16.0;
    let bg = accent_color.and_then(rune::hex).unwrap_or(p.card);
    let fg: Color = if accent_color.is_some() { p.card } else { p.fg };
    row()
        .key("composer-provider-icon")
        .size(size, size)
        .shrink()
        .center()
        .radius(999.0)
        .fill(bg)
        .child(provider_driver_icon(
            driver,
            name,
            12.0,
            false,
            &Palette {
                icon_muted: fg,
                ..*p
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_glyph_maps_known_drivers_and_falls_back_for_unknown() {
        assert_eq!(
            provider_glyph("codex").map(|icon| icon.name),
            Some("ai_open_ai")
        );
        assert_eq!(
            provider_glyph("claudeAgent").map(|icon| icon.name),
            Some("ai_claude")
        );
        assert_eq!(
            provider_glyph("openrouter").map(|icon| icon.name),
            Some("ai_open_router")
        );
        assert_eq!(
            provider_glyph("ollama").map(|icon| icon.name),
            Some("ai_ollama")
        );
        assert_eq!(
            provider_glyph("githubCopilot").map(|icon| icon.name),
            Some("copilot")
        );
        assert!(provider_glyph("unknown-driver").is_none());
    }
}
