use arcanum_core::{traits::*, types::*, ArcanumError, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tracing::instrument;

pub struct OllamaProvider {
    base_url: String,
    embed_model: String,
    dimension: usize,
    generate_model: String,
    client: reqwest::Client,
    entity_extraction_instructions: Option<String>,
}

impl OllamaProvider {
    pub fn new(base_url: &str, embed_model: &str, generate_model: &str, dimension: usize) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            embed_model: embed_model.to_string(),
            dimension,
            generate_model: generate_model.to_string(),
            client: reqwest::Client::new(),
            entity_extraction_instructions: None,
        }
    }
    pub(crate) fn with_entity_extraction_instructions(
        mut self,
        instructions: Option<String>,
    ) -> Self {
        self.entity_extraction_instructions = instructions;
        self
    }
}

#[derive(Serialize)]
struct EmbedRequest<'a> {
    model: &'a str,
    prompt: &'a str,
}

#[derive(Deserialize)]
struct EmbedResponse {
    embedding: Vec<f32>,
}

#[derive(Serialize)]
struct GenerateRequest {
    model: String,
    prompt: String,
    stream: bool,
    think: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<&'static str>,
}

#[derive(Deserialize)]
struct GenerateResponse {
    response: String,
}

#[async_trait]
impl Embedder for OllamaProvider {
    #[instrument(skip(self, texts), fields(model = %self.embed_model, text_count = texts.len(), dimension), err)]
    async fn embed(&self, texts: Vec<String>) -> Result<Vec<Vector>> {
        let start = std::time::Instant::now();
        let result: Result<Vec<Vector>> = async {
            let mut results = vec![];
            for text in &texts {
                let resp: EmbedResponse = self
                    .client
                    .post(format!("{}/api/embeddings", self.base_url))
                    .json(&EmbedRequest {
                        model: &self.embed_model,
                        prompt: text,
                    })
                    .send()
                    .await
                    .map_err(|e| ArcanumError::Embedding(e.to_string()))?
                    .json()
                    .await
                    .map_err(|e| ArcanumError::Embedding(e.to_string()))?;
                results.push(Vector(resp.embedding));
            }
            tracing::Span::current().record("dimension", self.dimension());
            Ok(results)
        }
        .await;
        let status = if result.is_ok() { "ok" } else { "error" };
        metrics::counter!("arcanum_model_calls_total", "provider" => "ollama", "operation" => "embed", "status" => status).increment(1);
        metrics::histogram!("arcanum_model_call_duration_seconds", "provider" => "ollama", "operation" => "embed").record(start.elapsed().as_secs_f64());
        result
    }

    fn dimension(&self) -> usize {
        self.dimension
    }
}

#[async_trait]
impl TextEnricher for OllamaProvider {
    #[instrument(skip(self, request), fields(model = %self.generate_model, intent = ?request.intent), err)]
    async fn enrich(&self, request: EnrichRequest) -> Result<EnrichedText> {
        let start = std::time::Instant::now();
        let entities = matches!(request.intent, EnrichIntent::ExtractEntities);
        let prompt = match self
            .entity_extraction_instructions
            .as_deref()
            .filter(|_| entities)
        {
            Some(instructions) => {
                format!("{instructions}\n\n{}", build_prompt_for_enricher(&request))
            }
            None => build_prompt_for_enricher(&request),
        };
        let result = self
            .client
            .post(format!("{}/api/generate", self.base_url))
            .json(&GenerateRequest {
                model: self.generate_model.clone(),
                prompt,
                stream: false,
                think: false,
                format: entities.then_some("json"),
            })
            .send()
            .await
            .map_err(|e| ArcanumError::Enrichment(e.to_string()))?
            .json()
            .await
            .map_err(|e| ArcanumError::Enrichment(e.to_string()));
        let result = result.map(|resp: GenerateResponse| EnrichedText(resp.response));
        let status = if result.is_ok() { "ok" } else { "error" };
        metrics::counter!("arcanum_model_calls_total", "provider" => "ollama", "operation" => "enrich", "status" => status).increment(1);
        metrics::histogram!("arcanum_model_call_duration_seconds", "provider" => "ollama", "operation" => "enrich").record(start.elapsed().as_secs_f64());
        result
    }
}

pub fn build_prompt_for_enricher(req: &EnrichRequest) -> String {
    match &req.intent {
        EnrichIntent::ContextPrefix => format!(
            "Generate a brief context sentence for this chunk that will help with retrieval. \
             Chunk: {}\nContext sentence:",
            req.text
        ),
        EnrichIntent::Summarize => format!("Summarize the following text concisely:\n{}", req.text),
        EnrichIntent::ExtractEntities => format!(
            "Extract named entities and relationships from the following text as JSON \
             with entities having name and entity_type keys and relations having source, relation, and target keys. \
             Use only entity names from entities in the relations. Return a JSON object with entities and relations arrays.\n{}",
            req.text
        ),
        EnrichIntent::Caption => format!("Describe this image content: {}", req.text),
        EnrichIntent::Rerank => format!(
            "Rate the relevance of this passage to the query on a scale of 0-1. \
             Return only the number. Passage: {}",
            req.text
        ),
        EnrichIntent::RewriteQuery => format!(
            "Rewrite the final user message in the conversation below as a single standalone question. \
Resolve pronouns and references using the earlier messages. Return only the question as plain text, with no preamble.\n\n\
Conversation:\n{}\n\nStandalone question:",
            req.text
        ),
        EnrichIntent::Custom(prompt_prefix) => format!("{}\n{}", prompt_prefix, req.text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrite_query_prompt_wraps_conversation() {
        let p = build_prompt_for_enricher(&EnrichRequest {
            text: "User: hi".into(),
            intent: EnrichIntent::RewriteQuery,
            context: None,
        });
        assert_eq!(p, "Rewrite the final user message in the conversation below as a single standalone question. \
Resolve pronouns and references using the earlier messages. Return only the question as plain text, with no preamble.\n\n\
Conversation:\nUser: hi\n\nStandalone question:");
    }
}
