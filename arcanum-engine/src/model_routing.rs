//! Effective model routes shared by engine services and host applications.

use arcanum_core::{
    model_routing::{Adapter, ModelBinding},
    traits::TextEnricher,
};
use serde::Serialize;
use std::{collections::BTreeMap, sync::Arc};

#[derive(Debug, Clone, Serialize)]
pub struct ModelRoute {
    pub provider: String,
    pub adapter: Option<Adapter>,
    pub model: String,
    pub endpoint: Option<String>,
    pub dimension: Option<usize>,
    #[serde(skip)]
    pub(crate) credential_env: Option<String>,
}

impl ModelRoute {
    pub(crate) fn configured(binding: &ModelBinding) -> arcanum_core::Result<Self> {
        Ok(Self {
            provider: binding.model.provider.clone(),
            adapter: Some(binding.provider.adapter),
            model: binding.model.model.clone(),
            endpoint: Some(arcanum_models::factory::endpoint(binding)?),
            dimension: binding.model.dimension,
            credential_env: binding.provider.api_key_env.clone(),
        })
    }

    pub(crate) fn injected(model: String, dimension: Option<usize>) -> Self {
        Self {
            provider: "injected".into(),
            adapter: None,
            model,
            endpoint: None,
            dimension,
            credential_env: None,
        }
    }

    pub fn credential_env(&self) -> Option<&str> {
        self.credential_env.as_deref()
    }
}

#[derive(Default, Clone)]
pub struct ResolvedModels {
    pub profile: Option<String>,
    pub embedding: Option<ModelRoute>,
    pub enrichment: Option<ModelRoute>,
    pub intents: BTreeMap<String, ModelRoute>,
    pub generators: BTreeMap<String, ModelRoute>,
    pub default_generator: Option<String>,
    pub judge: Option<String>,
    pub reranker: Option<ModelRoute>,
    pub(crate) enricher: Option<Arc<dyn TextEnricher>>,
}

impl ResolvedModels {
    pub fn enricher(&self) -> Option<Arc<dyn TextEnricher>> {
        self.enricher.clone()
    }

    pub fn embedding_dimension(&self) -> Option<usize> {
        self.embedding.as_ref()?.dimension
    }
}

/// A model revision in a logical deployment and its vector width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddingIdentity {
    adapter: String,
    endpoint: String,
    model: String,
    pub dimension: usize,
}

impl EmbeddingIdentity {
    pub fn new(adapter: &str, endpoint: &str, model: &str, dimension: usize) -> Self {
        Self {
            adapter: adapter.into(),
            endpoint: endpoint.trim_end_matches('/').into(),
            model: model.into(),
            dimension,
        }
    }

    pub fn namespace(&self) -> String {
        use sha2::{Digest, Sha256};
        let identity = serde_json::json!([self.adapter, self.endpoint, self.model, self.dimension]);
        hex::encode(Sha256::digest(identity.to_string()))
    }
}

pub(crate) struct RoutedEnricher {
    pub client: Arc<dyn TextEnricher>,
    pub route: ModelRoute,
}

#[async_trait::async_trait]
impl TextEnricher for RoutedEnricher {
    async fn enrich(
        &self,
        request: arcanum_core::types::EnrichRequest,
    ) -> arcanum_core::Result<arcanum_core::types::EnrichedText> {
        use tracing::Instrument;
        let span = tracing::info_span!("model_call", role = "enrichment", intent = ?request.intent,
            provider = %self.route.provider, model = %self.route.model, outcome = tracing::field::Empty);
        let result = self.client.enrich(request).instrument(span.clone()).await;
        span.record("outcome", if result.is_ok() { "ok" } else { "error" });
        result
    }
}

pub(crate) struct RoutedGenerator {
    pub client: Arc<dyn arcanum_core::traits::Generator>,
    pub route: ModelRoute,
}

#[async_trait::async_trait]
impl arcanum_core::traits::Generator for RoutedGenerator {
    async fn stream(
        &self,
        request: arcanum_core::traits::GenerationRequest,
    ) -> arcanum_core::Result<
        futures::stream::BoxStream<
            'static,
            arcanum_core::Result<arcanum_core::traits::GenerationEvent>,
        >,
    > {
        self.client.stream(request).await
    }
    fn model(&self) -> &str {
        self.client.model()
    }
    fn provider(&self) -> &str {
        &self.route.provider
    }
}

pub(crate) struct RoutedReranker {
    pub client: Arc<dyn arcanum_core::traits::Reranker>,
    pub route: ModelRoute,
}

#[async_trait::async_trait]
impl arcanum_core::traits::Reranker for RoutedReranker {
    async fn rerank(
        &self,
        query: &arcanum_core::types::Query,
        chunks: Vec<arcanum_core::types::RetrievedChunk>,
    ) -> arcanum_core::Result<Vec<arcanum_core::types::RetrievedChunk>> {
        use tracing::Instrument;
        let span = tracing::info_span!("model_call", role = "reranking", provider = %self.route.provider,
            model = %self.route.model, outcome = tracing::field::Empty);
        let result = self
            .client
            .rerank(query, chunks)
            .instrument(span.clone())
            .await;
        span.record("outcome", if result.is_ok() { "ok" } else { "error" });
        result
    }
}
