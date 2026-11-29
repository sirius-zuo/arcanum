//! Shared model catalog and per-engine role selection.

use crate::{types::EnrichIntent, ArcanumError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Adapter {
    Openai,
    Ollama,
    Anthropic,
    Mistral,
    OpenaiCompatible,
    HuggingfaceTei,
    Bge,
    Llm2vec,
    Gliner,
    Spacy,
    CrossEncoder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderConfig {
    pub adapter: Adapter,
    pub base_url: Option<String>,
    pub api_key_env: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelConfig {
    pub provider: String,
    pub model: String,
    pub dimension: Option<usize>,
    pub max_output_tokens: Option<u32>,
    pub reasoning_effort: Option<String>,
    pub entity_extraction_instructions: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProfileConfig {
    pub embedding: Option<String>,
    pub enrichment: Option<String>,
    pub intents: BTreeMap<String, String>,
    pub generators: BTreeMap<String, String>,
    pub default_generator: Option<String>,
    pub judge: Option<String>,
    pub reranker: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelRoutingConfig {
    pub default_profile: String,
    #[serde(default)]
    pub providers: BTreeMap<String, ProviderConfig>,
    #[serde(default)]
    pub models: BTreeMap<String, ModelConfig>,
    pub profiles: BTreeMap<String, ProfileConfig>,
}

#[derive(Debug, Clone)]
pub struct ModelBinding {
    pub alias: String,
    pub model: ModelConfig,
    pub provider: ProviderConfig,
}

#[derive(Debug, Clone)]
pub enum RerankerBinding {
    Llm,
    CrossEncoder(ModelBinding),
}

#[derive(Debug, Clone)]
pub struct SelectedProfile {
    pub name: String,
    pub embedding: Option<ModelBinding>,
    pub enrichment: Option<ModelBinding>,
    pub intents: BTreeMap<String, ModelBinding>,
    pub generators: BTreeMap<String, ModelBinding>,
    pub default_generator: Option<String>,
    pub judge: Option<String>,
    pub reranker: Option<RerankerBinding>,
}

pub fn enrichment_intent(key: &str) -> Option<EnrichIntent> {
    Some(match key {
        "context_prefix" => EnrichIntent::ContextPrefix,
        "extract_entities" => EnrichIntent::ExtractEntities,
        "summarize" => EnrichIntent::Summarize,
        "caption" => EnrichIntent::Caption,
        "rewrite_query" => EnrichIntent::RewriteQuery,
        "rerank" => EnrichIntent::Rerank,
        _ => {
            let custom = key
                .strip_prefix("custom:")
                .filter(|key| !key.trim().is_empty())?;
            EnrichIntent::Custom(custom.to_owned())
        }
    })
}

fn valid_alias(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

impl ModelRoutingConfig {
    pub fn select(
        &self,
        requested: Option<&str>,
        env_profile: Option<&str>,
    ) -> Result<SelectedProfile> {
        let name = requested
            .or_else(|| env_profile.filter(|value| !value.trim().is_empty()))
            .unwrap_or(&self.default_profile);
        let error = |field: &str, message: &str| {
            ArcanumError::Config(format!(
                "model_routing profile '{name}' field '{field}': {message}"
            ))
        };
        let profile = self
            .profiles
            .get(name)
            .filter(|_| valid_alias(name))
            .ok_or_else(|| error("profile", "unknown or invalid profile name"))?;
        if self.models.contains_key("llm") {
            return Err(error("models.llm", "model alias 'llm' is reserved"));
        }
        let bind = |field: &str, alias: &str| -> Result<ModelBinding> {
            let model = self
                .models
                .get(alias)
                .filter(|_| valid_alias(alias))
                .ok_or_else(|| {
                    error(field, &format!("unknown or invalid model alias '{alias}'"))
                })?;
            let provider = self
                .providers
                .get(&model.provider)
                .filter(|_| valid_alias(&model.provider))
                .ok_or_else(|| {
                    error(
                        field,
                        &format!("unknown or invalid provider alias '{}'", model.provider),
                    )
                })?;
            if model.model.trim().is_empty()
                || model.dimension == Some(0)
                || model.max_output_tokens == Some(0)
            {
                return Err(error(
                    field,
                    "model ID must be nonblank and numeric limits must be positive",
                ));
            }
            Ok(ModelBinding {
                alias: alias.to_owned(),
                model: model.clone(),
                provider: provider.clone(),
            })
        };

        if !profile.intents.is_empty() && profile.enrichment.is_none() {
            return Err(error(
                "intents",
                "intent overrides require a default enrichment model",
            ));
        }
        let intents = profile
            .intents
            .iter()
            .map(|(key, alias)| {
                let field = format!("intents.{key}");
                enrichment_intent(key).ok_or_else(|| error(&field, "unknown enrichment intent"))?;
                Ok((key.clone(), bind(&field, alias)?))
            })
            .collect::<Result<_>>()?;
        let generators = profile
            .generators
            .iter()
            .map(|(name, alias)| {
                let field = format!("generators.{name}");
                if !valid_alias(name) {
                    return Err(error(&field, "invalid generator alias"));
                }
                let binding = bind(&field, alias)?;
                if binding.model.max_output_tokens.is_none() {
                    return Err(error(&field, "max_output_tokens is required"));
                }
                Ok((name.clone(), binding))
            })
            .collect::<Result<_>>()?;
        if !profile.generators.is_empty() && profile.default_generator.is_none() {
            return Err(error(
                "default_generator",
                "required when generators are configured",
            ));
        }
        for (field, alias) in [
            ("default_generator", &profile.default_generator),
            ("judge", &profile.judge),
        ] {
            if let Some(alias) = alias
                .as_ref()
                .filter(|alias| !profile.generators.contains_key(*alias))
            {
                return Err(error(field, &format!("unknown generator alias '{alias}'")));
            }
        }

        let embedding = profile
            .embedding
            .as_deref()
            .map(|alias| bind("embedding", alias))
            .transpose()?;
        if embedding
            .as_ref()
            .is_some_and(|binding| binding.model.dimension.is_none())
        {
            return Err(error("embedding", "dimension is required"));
        }
        Ok(SelectedProfile {
            name: name.to_owned(),
            embedding,
            enrichment: profile
                .enrichment
                .as_deref()
                .map(|alias| bind("enrichment", alias))
                .transpose()?,
            intents,
            generators,
            default_generator: profile.default_generator.clone(),
            judge: profile.judge.clone(),
            reranker: profile
                .reranker
                .as_deref()
                .map(|alias| {
                    if alias == "llm" {
                        Ok(RerankerBinding::Llm)
                    } else {
                        bind("reranker", alias).map(RerankerBinding::CrossEncoder)
                    }
                })
                .transpose()?,
        })
    }
}
