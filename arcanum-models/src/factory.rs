//! Model clients constructed from selected catalog entries.

use crate::*;
use arcanum_core::{
    model_routing::{Adapter, ModelBinding},
    traits::{Embedder, Generator, TextEnricher},
    types::Vector,
    ArcanumError, Result,
};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    Embedding,
    Enrichment,
    EntityExtraction,
    Generation,
    Reranking,
}

pub fn supports(adapter: Adapter, capability: Capability) -> bool {
    use Adapter::*;
    use Capability::*;
    match capability {
        Embedding => matches!(
            adapter,
            Openai | Ollama | Mistral | Llm2vec | Bge | HuggingfaceTei
        ),
        Enrichment => matches!(adapter, Openai | Ollama | Anthropic | Mistral | Llm2vec),
        EntityExtraction => supports(adapter, Enrichment) || matches!(adapter, Gliner | Spacy),
        Generation => matches!(adapter, Openai | OpenaiCompatible | Ollama | Anthropic),
        Reranking => adapter == CrossEncoder,
    }
}

pub fn endpoint(binding: &ModelBinding) -> Result<String> {
    let default = match binding.provider.adapter {
        Adapter::Openai => Some("https://api.openai.com/v1"),
        Adapter::Anthropic => Some("https://api.anthropic.com/v1"),
        Adapter::Mistral => Some("https://api.mistral.ai/v1"),
        _ => None,
    };
    let raw = binding
        .provider
        .base_url
        .as_deref()
        .or(default)
        .ok_or_else(|| ArcanumError::Config("base_url is required".into()))?;
    let url =
        reqwest::Url::parse(raw).map_err(|_| ArcanumError::Config("invalid base_url".into()))?;
    if !matches!(url.scheme(), "https" | "http")
        || url.host().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(ArcanumError::Config(
            "base_url must be an HTTP(S) endpoint without credentials, query or fragment".into(),
        ));
    }

    let base = url.as_str().trim_end_matches('/');
    if binding.provider.adapter == Adapter::Anthropic && !base.ends_with("/v1") {
        Ok(format!("{base}/v1"))
    } else {
        Ok(base.to_owned())
    }
}

pub struct ModelFactory<F> {
    credential: F,
}

impl<F: Fn(&str) -> Option<String>> ModelFactory<F> {
    pub fn new(credential: F) -> Self {
        Self { credential }
    }

    fn parameters(
        &self,
        binding: &ModelBinding,
        capability: Capability,
    ) -> Result<(String, String)> {
        let adapter = binding.provider.adapter;
        if !supports(adapter, capability) {
            return Err(ArcanumError::Config(format!(
                "{adapter:?} does not support {capability:?}"
            )));
        }
        if binding
            .model
            .reasoning_effort
            .as_deref()
            .is_some_and(|effort| {
                adapter != Adapter::Openai
                    || !matches!(
                        effort,
                        "none" | "minimal" | "low" | "medium" | "high" | "xhigh"
                    )
            })
        {
            return Err(ArcanumError::Config(
                "unsupported reasoning_effort for adapter".into(),
            ));
        }
        if binding.model.entity_extraction_instructions.is_some() && adapter != Adapter::Ollama {
            return Err(ArcanumError::Config(
                "entity_extraction_instructions requires the Ollama adapter".into(),
            ));
        }
        if binding.provider.api_key_env.is_some()
            && !matches!(
                adapter,
                Adapter::Openai | Adapter::Anthropic | Adapter::Mistral | Adapter::OpenaiCompatible
            )
        {
            return Err(ArcanumError::Config(
                "api_key_env is unsupported by this adapter".into(),
            ));
        }
        let url = endpoint(binding)?;
        let key = match &binding.provider.api_key_env {
            Some(name) => (self.credential)(name)
                .filter(|key| !key.trim().is_empty())
                .ok_or_else(|| {
                    ArcanumError::Config(format!(
                        "credential environment variable {name} is missing"
                    ))
                })?,
            None if matches!(
                adapter,
                Adapter::Openai | Adapter::Anthropic | Adapter::Mistral
            ) =>
            {
                return Err(ArcanumError::Config("api_key_env is required".into()))
            }
            None => String::new(),
        };
        Ok((url, key))
    }

    pub fn embedder(&self, binding: &ModelBinding) -> Result<Arc<dyn Embedder>> {
        use Adapter::*;
        let (url, key) = self.parameters(binding, Capability::Embedding)?;
        let model = &binding.model.model;
        let width = binding
            .model
            .dimension
            .filter(|width| *width > 0)
            .ok_or_else(|| ArcanumError::Config("dimension is required".into()))?;
        let client: Arc<dyn Embedder> = match binding.provider.adapter {
            Openai => Arc::new(OpenAiProvider::new(&key, model, model, width).at_endpoint(&url)),
            Ollama => Arc::new(OllamaProvider::new(&url, model, model, width)),
            Mistral => Arc::new(MistralProvider::new(&key, model, model, width).at_endpoint(&url)),
            HuggingfaceTei => Arc::new(HuggingFaceTeiProvider::new(&url, model, width)),
            Bge => Arc::new(BgeProvider::new(&url, width)),
            Llm2vec => Arc::new(Llm2VecProvider::new(&url, width)),
            _ => unreachable!("unsupported capability already rejected"),
        };
        Ok(Arc::new(DimensionCheckedEmbedder::new(client, width)))
    }

    pub fn enricher(
        &self,
        binding: &ModelBinding,
        entity_only: bool,
    ) -> Result<Arc<dyn TextEnricher>> {
        use Adapter::*;
        let capability = if entity_only {
            Capability::EntityExtraction
        } else {
            Capability::Enrichment
        };
        let (url, key) = self.parameters(binding, capability)?;
        let model = &binding.model.model;
        Ok(match binding.provider.adapter {
            Openai => {
                let mut client = OpenAiProvider::new(&key, model, model, 0).at_endpoint(&url);
                if let Some(effort) = &binding.model.reasoning_effort {
                    client = client.with_reasoning_effort(effort);
                }
                Arc::new(client)
            }
            Anthropic => Arc::new(AnthropicProvider::new(&key, model).at_endpoint(&url)),
            Mistral => Arc::new(MistralProvider::new(&key, model, model, 0).at_endpoint(&url)),
            Ollama => Arc::new(
                OllamaProvider::new(&url, model, model, 0).with_entity_extraction_instructions(
                    binding.model.entity_extraction_instructions.clone(),
                ),
            ),
            Gliner => Arc::new(GlinerProvider::new(&url)),
            Spacy => Arc::new(SpacyProvider::new(&url)),
            Llm2vec => Arc::new(Llm2VecProvider::new(&url, 0)),
            _ => unreachable!("unsupported capability already rejected"),
        })
    }

    pub fn generator(&self, binding: &ModelBinding) -> Result<Arc<dyn Generator>> {
        use Adapter::*;
        let (url, key) = self.parameters(binding, Capability::Generation)?;
        let model = binding.model.model.clone();
        Ok(match binding.provider.adapter {
            Openai => {
                let mut generator =
                    OpenAiCompatibleGenerator::new(model, Some(key), Some(url)).native_openai();
                if let Some(effort) = &binding.model.reasoning_effort {
                    generator = generator.with_reasoning_effort(effort);
                }
                Arc::new(generator)
            }
            Anthropic => {
                let root = url.strip_suffix("/v1").unwrap_or(&url);
                Arc::new(AnthropicGenerator::new(model, key, Some(root.to_owned())))
            }
            OpenaiCompatible => Arc::new(OpenAiCompatibleGenerator::new(
                model,
                (!key.is_empty()).then_some(key),
                Some(url),
            )),
            Ollama => Arc::new(
                OpenAiCompatibleGenerator::new(model, None, Some(format!("{url}/v1"))).ollama(),
            ),
            _ => unreachable!("unsupported capability already rejected"),
        })
    }
}

pub struct DimensionCheckedEmbedder {
    inner: Arc<dyn Embedder>,
    dimension: usize,
}

impl DimensionCheckedEmbedder {
    pub fn new(inner: Arc<dyn Embedder>, dimension: usize) -> Self {
        Self { inner, dimension }
    }
}

#[async_trait::async_trait]
impl Embedder for DimensionCheckedEmbedder {
    async fn embed(&self, texts: Vec<String>) -> Result<Vec<Vector>> {
        let count = texts.len();
        let vectors = self.inner.embed(texts).await?;
        let width = if self.dimension == 0 {
            vectors.first().map_or(0, |vector| vector.0.len())
        } else {
            self.dimension
        };
        if vectors.len() != count
            || (count > 0 && width == 0)
            || vectors.iter().any(|vector| vector.0.len() != width)
        {
            return Err(ArcanumError::Embedding(format!(
                "expected {count} vectors with dimension {width}"
            )));
        }
        Ok(vectors)
    }

    fn dimension(&self) -> usize {
        self.dimension
    }
}
