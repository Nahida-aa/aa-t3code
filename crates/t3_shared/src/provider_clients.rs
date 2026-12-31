//! 对齐 t3code `packages/client-runtime/src/providerClients.ts` 与
//! `packages/contracts/src/model.ts` 的 driver 元数据单一数据源：
//! label / badge / icon / 默认实例 / 默认启停 / 自定义模型 / settingsSchema。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderBrandIcon {
    OpenAi,
    Claude,
    Anthropic,
    OpenRouter,
    Ollama,
    Copilot,
    Gemini,
    Google,
    XAi,
    Mistral,
    DeepSeek,
    OpenCode,
    Zed,
    LlamaCpp,
    LmStudio,
    Bedrock,
    OpenAiCompat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderSettingsControl {
    Text,
    Password,
    Textarea,
    Switch,
    Select,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProviderSettingsOption {
    pub value: &'static str,
    pub label: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProviderSettingsVisibleWhen {
    pub field: &'static str,
    pub values: &'static [&'static str],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProviderSettingsFieldDefinition {
    pub key: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub control: ProviderSettingsControl,
    pub secret: bool,
    pub accepts_secret_reference: bool,
    pub placeholder: Option<&'static str>,
    pub sign_in: bool,
    pub short: bool,
    pub options: &'static [ProviderSettingsOption],
    pub visible_when: Option<ProviderSettingsVisibleWhen>,
}

impl ProviderSettingsFieldDefinition {
    const fn text(
        key: &'static str,
        label: &'static str,
        description: &'static str,
        placeholder: &'static str,
    ) -> Self {
        Self {
            key,
            label,
            description,
            control: ProviderSettingsControl::Text,
            secret: false,
            accepts_secret_reference: false,
            placeholder: Some(placeholder),
            sign_in: false,
            short: false,
            options: &[],
            visible_when: None,
        }
    }

    const fn password(
        key: &'static str,
        label: &'static str,
        description: &'static str,
        placeholder: &'static str,
        accepts_secret_reference: bool,
    ) -> Self {
        Self {
            key,
            label,
            description,
            control: ProviderSettingsControl::Password,
            secret: true,
            accepts_secret_reference,
            placeholder: Some(placeholder),
            sign_in: false,
            short: false,
            options: &[],
            visible_when: None,
        }
    }

    const fn select(
        key: &'static str,
        label: &'static str,
        description: &'static str,
        options: &'static [ProviderSettingsOption],
        sign_in: bool,
    ) -> Self {
        Self {
            key,
            label,
            description,
            control: ProviderSettingsControl::Select,
            secret: false,
            accepts_secret_reference: false,
            placeholder: None,
            sign_in,
            short: false,
            options,
            visible_when: None,
        }
    }

    const fn sign_in(mut self) -> Self {
        self.sign_in = true;
        self
    }

    const fn short(mut self) -> Self {
        self.short = true;
        self
    }

    const fn visible_when(mut self, field: &'static str, values: &'static [&'static str]) -> Self {
        self.visible_when = Some(ProviderSettingsVisibleWhen { field, values });
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProviderClientDefinition {
    pub driver: &'static str,
    pub label: &'static str,
    pub badge_label: Option<&'static str>,
    pub brand_icon: ProviderBrandIcon,
    pub has_default_instance: bool,
    pub default_enabled: bool,
    pub supports_custom_models: bool,
    pub can_read_usage: bool,
    pub model_families: &'static [&'static str],
    pub settings_fields: &'static [ProviderSettingsFieldDefinition],
}

const IDLE_COMPACTION_MODES: &[ProviderSettingsOption] = &[
    ProviderSettingsOption {
        value: "default",
        label: "Use default",
    },
    ProviderSettingsOption {
        value: "onReturn",
        label: "When you return",
    },
    ProviderSettingsOption {
        value: "beforeCacheExpires",
        label: "Before the cache expires (beta)",
    },
    ProviderSettingsOption {
        value: "off",
        label: "Never",
    },
];

const ANTIGRAVITY_AUTH_METHODS: &[ProviderSettingsOption] = &[
    ProviderSettingsOption {
        value: "oauth-personal",
        label: "Google account",
    },
    ProviderSettingsOption {
        value: "oauth-business",
        label: "Gemini Enterprise",
    },
    ProviderSettingsOption {
        value: "gemini-api-key",
        label: "Gemini API key",
    },
    ProviderSettingsOption {
        value: "agent-platform",
        label: "Agent Platform (Vertex AI)",
    },
];

const ACP_SOURCE_OPTIONS: &[ProviderSettingsOption] = &[
    ProviderSettingsOption {
        value: "registry",
        label: "ACP Registry",
    },
    ProviderSettingsOption {
        value: "local",
        label: "Local command",
    },
];

const CODEX_FIELDS: &[ProviderSettingsFieldDefinition] = &[
    ProviderSettingsFieldDefinition::text(
        "binaryPath",
        "Command",
        "Program to run, as a name or a full path.",
        "codex",
    ),
    ProviderSettingsFieldDefinition::text(
        "homePath",
        "Config folder",
        "Where Codex keeps its settings, sign-in and sessions. Sets CODEX_HOME.",
        "~/.codex",
    ),
    ProviderSettingsFieldDefinition::text(
        "shadowHomePath",
        "Account folder",
        "Separate sign-in for a second account.",
        "Optional",
    ),
    ProviderSettingsFieldDefinition::text(
        "launchArgs",
        "Launch arguments",
        "Extra arguments for codex app-server.",
        "",
    ),
];

const CLAUDE_FIELDS: &[ProviderSettingsFieldDefinition] = &[
    ProviderSettingsFieldDefinition::text(
        "binaryPath",
        "Command",
        "Program to run, as a name or a full path.",
        "claude",
    ),
    ProviderSettingsFieldDefinition::text(
        "homePath",
        "Config folder",
        "Where Claude keeps its settings, sign-in and sessions. Sets CLAUDE_CONFIG_DIR.",
        "~/.claude",
    ),
    ProviderSettingsFieldDefinition::text(
        "autoCompactWindow",
        "Auto-compact after",
        "From 100,000 to 1,000,000 tokens.",
        "e.g. 300000",
    )
    .short(),
    ProviderSettingsFieldDefinition::select(
        "idleCompaction",
        "Compact idle threads",
        "For idle threads over 200,000 tokens.",
        IDLE_COMPACTION_MODES,
        false,
    ),
    ProviderSettingsFieldDefinition::text(
        "launchArgs",
        "Launch arguments",
        "Extra arguments for claude.",
        "e.g. --chrome",
    ),
];

const ANTIGRAVITY_FIELDS: &[ProviderSettingsFieldDefinition] = &[
    ProviderSettingsFieldDefinition::select(
        "authMethod",
        "Sign-in method",
        "API key and Agent Platform charge per use.",
        ANTIGRAVITY_AUTH_METHODS,
        true,
    ),
    ProviderSettingsFieldDefinition::password(
        "apiKey",
        "API key",
        "Gemini or Vertex AI express key.",
        "Optional",
        true,
    )
    .sign_in()
    .visible_when("authMethod", &["gemini-api-key", "agent-platform"]),
    ProviderSettingsFieldDefinition::text(
        "gcpProject",
        "Google Cloud project",
        "The project's ID, not its name.",
        "my-project-id",
    )
    .sign_in()
    .visible_when("authMethod", &["oauth-business", "agent-platform"]),
    ProviderSettingsFieldDefinition::text(
        "gcpLocation",
        "Google Cloud region",
        "Needed together with the project.",
        "us-central1",
    )
    .sign_in()
    .short()
    .visible_when("authMethod", &["oauth-business", "agent-platform"]),
    ProviderSettingsFieldDefinition::text(
        "binaryPath",
        "Command",
        "Program to run, as a name or a full path.",
        "Automatic",
    ),
];

const COPILOT_FIELDS: &[ProviderSettingsFieldDefinition] =
    &[ProviderSettingsFieldDefinition::text(
        "binaryPath",
        "Command",
        "Program to run, as a name or a full path.",
        "copilot",
    )];

const FX_FIELDS: &[ProviderSettingsFieldDefinition] = &[ProviderSettingsFieldDefinition::text(
    "binaryPath",
    "Command",
    "Program to run, as a name or a full path.",
    "fx",
)];

const KIRO_FIELDS: &[ProviderSettingsFieldDefinition] = &[ProviderSettingsFieldDefinition::text(
    "binaryPath",
    "Command",
    "Program to run, as a name or a full path.",
    "kiro-cli",
)];

const MUSE_FIELDS: &[ProviderSettingsFieldDefinition] = &[ProviderSettingsFieldDefinition::text(
    "binaryPath",
    "Command",
    "Program to run, as a name or a full path.",
    "muse",
)];

const OPENCODE_FIELDS: &[ProviderSettingsFieldDefinition] = &[
    ProviderSettingsFieldDefinition::text(
        "binaryPath",
        "Command",
        "Program to run, as a name or a full path.",
        "opencode",
    ),
    ProviderSettingsFieldDefinition::text(
        "serverUrl",
        "Server URL",
        "Leave empty and T3 Code starts one.",
        "http://127.0.0.1:4096",
    ),
    ProviderSettingsFieldDefinition::password(
        "serverPassword",
        "Server password",
        "Only if that server asks for one.",
        "Optional",
        false,
    ),
];

const PI_FIELDS: &[ProviderSettingsFieldDefinition] = &[
    ProviderSettingsFieldDefinition::text(
        "binaryPath",
        "Command",
        "Program to run, as a name or a full path.",
        "pi",
    ),
    ProviderSettingsFieldDefinition::text(
        "launchArgs",
        "Launch arguments",
        "Extra arguments for pi --mode rpc.",
        "",
    ),
];

const ACP_REGISTRY_FIELDS: &[ProviderSettingsFieldDefinition] = &[
    ProviderSettingsFieldDefinition::select(
        "source",
        "Agent source",
        "",
        ACP_SOURCE_OPTIONS,
        false,
    ),
    ProviderSettingsFieldDefinition::text(
        "agentId",
        "Agent ID",
        "From the ACP Registry, such as devin.",
        "devin",
    ),
    ProviderSettingsFieldDefinition::text(
        "commandPath",
        "Command",
        "Runs instead of the registry's program.",
        "Registry default",
    ),
    ProviderSettingsFieldDefinition::text(
        "authMethodId",
        "Sign-in method",
        "ID of a sign-in method the agent offers.",
        "Automatic",
    )
    .sign_in(),
];

pub const PROVIDER_CLIENTS: &[ProviderClientDefinition] = &[
    ProviderClientDefinition {
        driver: "codex",
        label: "Codex",
        badge_label: None,
        brand_icon: ProviderBrandIcon::OpenAi,
        has_default_instance: true,
        default_enabled: true,
        supports_custom_models: true,
        can_read_usage: true,
        model_families: &["GPT-", "GPT "],
        settings_fields: CODEX_FIELDS,
    },
    ProviderClientDefinition {
        driver: "claudeAgent",
        label: "Claude",
        badge_label: None,
        brand_icon: ProviderBrandIcon::Claude,
        has_default_instance: true,
        default_enabled: true,
        supports_custom_models: true,
        can_read_usage: true,
        model_families: &["Claude "],
        settings_fields: CLAUDE_FIELDS,
    },
    ProviderClientDefinition {
        driver: "cursor",
        label: "Grok Build",
        badge_label: None,
        brand_icon: ProviderBrandIcon::XAi,
        has_default_instance: true,
        default_enabled: false,
        supports_custom_models: true,
        can_read_usage: false,
        model_families: &["Composer ", "Claude ", "GPT-", "Grok "],
        settings_fields: &[],
    },
    ProviderClientDefinition {
        driver: "fx",
        label: "fx",
        badge_label: None,
        brand_icon: ProviderBrandIcon::OpenAiCompat,
        has_default_instance: true,
        default_enabled: false,
        supports_custom_models: true,
        can_read_usage: false,
        model_families: &[],
        settings_fields: FX_FIELDS,
    },
    ProviderClientDefinition {
        driver: "opencode",
        label: "OpenCode",
        badge_label: None,
        brand_icon: ProviderBrandIcon::OpenCode,
        has_default_instance: true,
        default_enabled: false,
        supports_custom_models: true,
        can_read_usage: false,
        model_families: &[],
        settings_fields: OPENCODE_FIELDS,
    },
    ProviderClientDefinition {
        driver: "githubCopilot",
        label: "GitHub Copilot",
        badge_label: None,
        brand_icon: ProviderBrandIcon::Copilot,
        has_default_instance: true,
        default_enabled: false,
        supports_custom_models: true,
        can_read_usage: false,
        model_families: &[],
        settings_fields: COPILOT_FIELDS,
    },
    ProviderClientDefinition {
        driver: "antigravity",
        label: "Antigravity",
        badge_label: None,
        brand_icon: ProviderBrandIcon::Gemini,
        has_default_instance: true,
        default_enabled: false,
        supports_custom_models: false,
        can_read_usage: false,
        model_families: &["Gemini "],
        settings_fields: ANTIGRAVITY_FIELDS,
    },
    ProviderClientDefinition {
        driver: "kiro",
        label: "Kiro",
        badge_label: None,
        brand_icon: ProviderBrandIcon::Anthropic,
        has_default_instance: true,
        default_enabled: false,
        supports_custom_models: true,
        can_read_usage: false,
        model_families: &[],
        settings_fields: KIRO_FIELDS,
    },
    ProviderClientDefinition {
        driver: "muse",
        label: "Muse Code",
        badge_label: None,
        brand_icon: ProviderBrandIcon::OpenAiCompat,
        has_default_instance: true,
        default_enabled: false,
        supports_custom_models: true,
        can_read_usage: false,
        model_families: &[],
        settings_fields: MUSE_FIELDS,
    },
    ProviderClientDefinition {
        driver: "pi",
        label: "Pi",
        badge_label: None,
        brand_icon: ProviderBrandIcon::OpenAiCompat,
        has_default_instance: true,
        default_enabled: false,
        supports_custom_models: true,
        can_read_usage: false,
        model_families: &[],
        settings_fields: PI_FIELDS,
    },
    ProviderClientDefinition {
        driver: "acpRegistry",
        label: "ACP Registry",
        badge_label: None,
        brand_icon: ProviderBrandIcon::OpenAiCompat,
        has_default_instance: true,
        default_enabled: false,
        supports_custom_models: true,
        can_read_usage: false,
        model_families: &[],
        settings_fields: ACP_REGISTRY_FIELDS,
    },
];

pub fn provider_client_definition(driver: &str) -> Option<&'static ProviderClientDefinition> {
    PROVIDER_CLIENTS
        .iter()
        .find(|definition| definition.driver == driver)
}

pub fn provider_driver_label(driver: &str) -> &str {
    provider_client_definition(driver).map_or(driver, |definition| definition.label)
}

/// 对齐 `ProviderDriverKind`：trim 后非空、<=64、`^[a-zA-Z][a-zA-Z0-9_-]*$`。
pub fn validate_provider_instance_id(id: &str) -> Result<String, String> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err("Enter an instance ID.".into());
    }
    if trimmed.chars().count() > 64 {
        return Err("Use 64 characters or fewer for the instance ID.".into());
    }
    let mut chars = trimmed.chars();
    let first = chars.next().unwrap_or_default();
    if !first.is_ascii_alphabetic()
        || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        return Err(
            "Start the instance ID with a letter, then use letters, digits, '_' or '-'.".into(),
        );
    }
    Ok(trimmed.to_owned())
}

/// 对齐 `PROVIDER_DISPLAY_NAMES`：模型目录里出现的 provider 名称到展示名。
pub fn provider_display_name(provider: &str) -> Option<&str> {
    Some(match provider {
        "antigravity" => "Antigravity",
        "codex" => "Codex",
        "claudeAgent" => "Claude",
        "cursor" => "Grok Build",
        "githubCopilot" => "GitHub Copilot",
        "grok" => "Grok Build (legacy ACP)",
        "fx" => "fx",
        "kiro" => "Kiro",
        "muse" => "Muse Code",
        "acpRegistry" => "ACP Registry",
        "pi" => "Pi",
        "opencode" => "OpenCode",
        "openai" => "OpenAI",
        "anthropic" => "Anthropic",
        "openrouter" => "OpenRouter",
        "ollama" => "Ollama",
        "gemini" => "Gemini",
        "google" => "Google",
        "xai" => "xAI",
        "mistral" => "Mistral",
        "deepseek" => "DeepSeek",
        "zed" => "Zed",
        "llamaCpp" => "llama.cpp",
        "lmStudio" => "LM Studio",
        "bedrock" => "Amazon Bedrock",
        "openaiCompatible" => "OpenAI Compatible",
        _ => return None,
    })
}

/// 对齐 UI `provider_glyph` 的品牌图标映射（含模型目录中的非 driver 名称）。
pub fn provider_brand_icon(provider: &str) -> Option<ProviderBrandIcon> {
    if let Some(definition) = provider_client_definition(provider) {
        return Some(definition.brand_icon);
    }
    Some(match provider {
        "openai" => ProviderBrandIcon::OpenAi,
        "anthropic" => ProviderBrandIcon::Anthropic,
        "openrouter" => ProviderBrandIcon::OpenRouter,
        "ollama" => ProviderBrandIcon::Ollama,
        "gemini" => ProviderBrandIcon::Gemini,
        "google" => ProviderBrandIcon::Google,
        "xai" | "grok" => ProviderBrandIcon::XAi,
        "mistral" => ProviderBrandIcon::Mistral,
        "deepseek" => ProviderBrandIcon::DeepSeek,
        "zed" => ProviderBrandIcon::Zed,
        "llamaCpp" => ProviderBrandIcon::LlamaCpp,
        "lmStudio" => ProviderBrandIcon::LmStudio,
        "bedrock" => ProviderBrandIcon::Bedrock,
        "openaiCompatible" => ProviderBrandIcon::OpenAiCompat,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definitions_cover_known_drivers_with_metadata() {
        assert_eq!(provider_driver_label("codex"), "Codex");
        assert_eq!(provider_driver_label("claudeAgent"), "Claude");
        assert_eq!(provider_driver_label("cursor"), "Grok Build");
        assert_eq!(provider_driver_label("unknownDriver"), "unknownDriver");
        assert_eq!(
            provider_display_name("githubCopilot"),
            Some("GitHub Copilot")
        );
        assert_eq!(provider_display_name("nope"), None);
        assert_eq!(
            provider_brand_icon("claudeAgent"),
            Some(ProviderBrandIcon::Claude)
        );
        assert_eq!(
            provider_brand_icon("openai"),
            Some(ProviderBrandIcon::OpenAi)
        );
        assert_eq!(provider_brand_icon("nope"), None);

        let codex = provider_client_definition("codex").unwrap();
        assert!(codex.has_default_instance);
        assert!(codex.default_enabled);
        assert!(codex.supports_custom_models);
        assert!(codex.can_read_usage);
        assert_eq!(codex.settings_fields[0].key, "binaryPath");

        let cursor = provider_client_definition("cursor").unwrap();
        assert!(!cursor.default_enabled);
        assert!(cursor.settings_fields.is_empty());

        let claude = provider_client_definition("claudeAgent").unwrap();
        let idle = claude
            .settings_fields
            .iter()
            .find(|field| field.key == "idleCompaction")
            .unwrap();
        assert_eq!(idle.control, ProviderSettingsControl::Select);
        assert_eq!(idle.options.len(), 4);

        let antigravity = provider_client_definition("antigravity").unwrap();
        let api_key = antigravity
            .settings_fields
            .iter()
            .find(|field| field.key == "apiKey")
            .unwrap();
        assert!(api_key.secret);
        assert!(api_key.accepts_secret_reference);
        assert!(api_key.sign_in);
        assert_eq!(
            api_key.visible_when.unwrap().values,
            &["gemini-api-key", "agent-platform"]
        );
    }

    #[test]
    fn validates_provider_instance_ids() {
        assert_eq!(validate_provider_instance_id(" work-1 ").unwrap(), "work-1");
        assert!(validate_provider_instance_id("1bad").is_err());
        assert!(validate_provider_instance_id("has space").is_err());
        assert!(validate_provider_instance_id("").is_err());
        assert!(validate_provider_instance_id(&"a".repeat(65)).is_err());
        assert!(validate_provider_instance_id(&"a".repeat(64)).is_ok());
    }
}
