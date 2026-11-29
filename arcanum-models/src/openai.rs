use arcanum_core::{traits::*, types::*, ArcanumError, Result};
use async_trait::async_trait;
use metrics;
use serde::{Deserialize, Serialize};
use tracing::instrument;

pub struct OpenAiProvider {
    api_key: String,
    base_url: String,
    pub embed_model: String,
    dimension: usize,
    pub generate_model: String,
    client: reqwest::Client,
    reasoning_effort: Option<String>,
}

impl OpenAiProvider {
    pub fn new(api_key: &str, embed_model: &str, generate_model: &str, dimension: usize) -> Self {
        Self {
            api_key: api_key.to_string(),
            base_url: "https://api.openai.com/v1".into(),
            embed_model: embed_model.to_string(),
            dimension,
            generate_model: generate_model.to_string(),
            client: reqwest::Client::new(),
            reasoning_effort: None,
        }
    }

    pub fn with_reasoning_effort(mut self, effort: impl Into<String>) -> Self {
        self.reasoning_effort = Some(effort.into());
        self
    }
    pub(crate) fn at_endpoint(mut self, url: &str) -> Self {
        self.base_url = url.to_owned();
        self
    }
}

#[derive(Serialize)]
struct OaiEmbedRequest<'a> {
    input: &'a str,
    model: &'a str,
}

#[derive(Deserialize)]
struct OaiEmbedResponse {
    data: Vec<OaiEmbedData>,
}

#[derive(Deserialize)]
struct OaiEmbedData {
    embedding: Vec<f32>,
}

#[derive(Serialize)]
struct OaiChatRequest<'a> {
    model: &'a str,
    messages: Vec<OaiMessage<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_effort: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<serde_json::Value>,
    store: bool,
}

#[derive(Serialize)]
struct OaiMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Deserialize)]
struct OaiChatResponse {
    choices: Vec<OaiChoice>,
}

#[derive(Deserialize)]
struct OaiChoice {
    message: OaiMessageContent,
}

#[derive(Deserialize)]
struct OaiMessageContent {
    content: String,
}

#[async_trait]
impl Embedder for OpenAiProvider {
    #[instrument(skip(self, texts), fields(model = %self.embed_model, text_count = texts.len(), dimension), err)]
    async fn embed(&self, texts: Vec<String>) -> Result<Vec<Vector>> {
        let start = std::time::Instant::now();
        let result: Result<Vec<Vector>> = async {
            let mut results = Vec::new();
            for text in &texts {
                let resp: OaiEmbedResponse = self
                    .client
                    .post(format!("{}/embeddings", self.base_url))
                    .bearer_auth(&self.api_key)
                    .json(&OaiEmbedRequest {
                        input: text,
                        model: &self.embed_model,
                    })
                    .send()
                    .await
                    .map_err(|e| ArcanumError::Embedding(e.to_string()))?
                    .error_for_status()
                    .map_err(|e| ArcanumError::Embedding(e.to_string()))?
                    .json()
                    .await
                    .map_err(|e| ArcanumError::Embedding(e.to_string()))?;
                if let Some(d) = resp.data.into_iter().next() {
                    results.push(Vector(d.embedding));
                }
            }
            tracing::Span::current().record("dimension", self.dimension());
            Ok(results)
        }
        .await;
        let status = if result.is_ok() { "ok" } else { "error" };
        metrics::counter!("arcanum_model_calls_total", "provider" => "openai", "operation" => "embed", "status" => status).increment(1);
        metrics::histogram!("arcanum_model_call_duration_seconds", "provider" => "openai", "operation" => "embed").record(start.elapsed().as_secs_f64());
        result
    }

    fn dimension(&self) -> usize {
        self.dimension
    }
}

#[async_trait]
impl TextEnricher for OpenAiProvider {
    #[instrument(skip(self, request), fields(model = %self.generate_model, intent = ?request.intent), err)]
    async fn enrich(&self, request: EnrichRequest) -> Result<EnrichedText> {
        let start = std::time::Instant::now();
        let extract_entities = matches!(request.intent, EnrichIntent::ExtractEntities);
        let prompt = if extract_entities {
            format!(
                concat!(
                    "Extract named entities and their relationships from the text. ",
                    "Return only a JSON object with this shape: ",
                    "{{\"entities\":[{{\"name\":\"...\",\"entity_type\":\"...\"}}],",
                    "\"relations\":[{{\"source\":\"...\",\"relation\":\"...\",\"target\":\"...\"}}]}}. ",
                    "Use those entity names exactly in source and target.\n\nText:\n{}"
                ),
                request.text
            )
        } else {
            crate::ollama::build_prompt_for_enricher(&request)
        };
        let result = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .bearer_auth(&self.api_key)
            .json(&OaiChatRequest {
                model: &self.generate_model,
                messages: vec![OaiMessage {
                    role: "user",
                    content: &prompt,
                }],
                reasoning_effort: self.reasoning_effort.as_deref(),
                response_format: extract_entities
                    .then(|| serde_json::json!({"type": "json_object"})),
                store: false,
            })
            .send()
            .await
            .map_err(|e| ArcanumError::Enrichment(e.to_string()))?
            .error_for_status()
            .map_err(|e| ArcanumError::Enrichment(e.to_string()))?
            .json::<OaiChatResponse>()
            .await
            .map_err(|e| ArcanumError::Enrichment(e.to_string()));
        let result = result.map(|resp| {
            let text = resp
                .choices
                .into_iter()
                .next()
                .map(|c| c.message.content)
                .unwrap_or_default();
            EnrichedText(text)
        });
        let status = if result.is_ok() { "ok" } else { "error" };
        metrics::counter!("arcanum_model_calls_total", "provider" => "openai", "operation" => "enrich", "status" => status).increment(1);
        metrics::histogram!("arcanum_model_call_duration_seconds", "provider" => "openai", "operation" => "enrich").record(start.elapsed().as_secs_f64());
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_openai_provider_construction() {
        let p = OpenAiProvider::new("sk-fake-key", "text-embedding-3-small", "gpt-4o", 1536);
        assert_eq!(p.embed_model, "text-embedding-3-small");
        assert_eq!(p.generate_model, "gpt-4o");
    }

    #[test]
    fn test_openai_dimension() {
        let p = OpenAiProvider::new("k", "text-embedding-3-large", "gpt-4o", 3072);
        assert_eq!(p.dimension(), 3072);
        let p2 = OpenAiProvider::new("k", "text-embedding-3-small", "gpt-4o", 1536);
        assert_eq!(p2.dimension(), 1536);
    }
}
