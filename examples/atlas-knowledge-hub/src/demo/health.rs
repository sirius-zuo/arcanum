use super::{require_key, DemoCtx, DemoError};
use arcanum_core::model_routing::Adapter;
use arcanum_engine::model_routing::ModelRoute;
use async_trait::async_trait;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde::Serialize;
use std::collections::BTreeMap;
use std::time::Duration;

#[async_trait]
pub trait ModelProbe: Send + Sync {
    /// A provider without a model inventory returns None.
    async fn tags(&self, route: &ModelRoute) -> Option<Result<Vec<String>, String>>;
}

pub struct HttpModelProbe {
    client: reqwest::Client,
}

impl HttpModelProbe {
    pub fn new() -> anyhow::Result<Self> {
        Ok(Self {
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(5))
                .build()?,
        })
    }
}

#[async_trait]
impl ModelProbe for HttpModelProbe {
    async fn tags(&self, route: &ModelRoute) -> Option<Result<Vec<String>, String>> {
        let endpoint = route.endpoint.as_deref()?;
        let (suffix, list, id) = match route.adapter? {
            Adapter::Ollama => ("/api/tags", "models", "name"),
            Adapter::Openai => ("/models", "data", "id"),
            _ => return None,
        };
        let result = async {
            let mut request = self.client.get(format!("{endpoint}{suffix}"));
            if let Some(name) = route.credential_env() {
                let key = std::env::var(name).map_err(|_| format!("Missing {name}"))?;
                request = request.bearer_auth(key);
            }
            let response = request
                .send()
                .await
                .map_err(|_| "Model endpoint is unreachable".to_string())?
                .error_for_status()
                .map_err(|error| {
                    format!(
                        "Model listing failed ({})",
                        error.status().expect("HTTP status")
                    )
                })?;
            let json: serde_json::Value = response
                .json()
                .await
                .map_err(|_| "Unreadable model listing".to_owned())?;
            let models = json[list].as_array().ok_or("Model listing missing")?;
            Ok(models
                .iter()
                .filter_map(|model| model[id].as_str().map(str::to_owned))
                .collect())
        }
        .await;
        Some(result)
    }
}

#[derive(Serialize)]
pub struct Check {
    pub id: String,
    pub label: String,
    pub ok: bool,
    pub detail: String,
    pub fix: Option<String>,
}

#[derive(Serialize)]
pub struct Health {
    pub ready: bool,
    pub checks: Vec<Check>,
}

pub async fn health(
    State(ctx): State<DemoCtx>,
    headers: HeaderMap,
) -> Result<Json<Health>, DemoError> {
    require_key(&ctx.state, &headers)?;
    let engine = &ctx.state.engine;
    let models = engine.models();
    let mut roles = Vec::new();
    for (key, label, route) in [
        ("embed_model", "Embedding", models.embedding.as_ref()),
        ("enrich_model", "Enrichment", models.enrichment.as_ref()),
        (
            "judge_model",
            "Verification judge",
            models
                .judge
                .as_ref()
                .and_then(|name| models.generators.get(name)),
        ),
    ] {
        if let Some(route) = route {
            roles.push((key.to_owned(), label.to_owned(), route));
        }
    }
    for (name, route) in &models.generators {
        roles.push((
            format!("generator.{name}"),
            format!("Generator {name}"),
            route,
        ));
    }
    for (intent, route) in &models.intents {
        roles.push((
            format!("intent.{intent}"),
            format!("Enrichment {intent}"),
            route,
        ));
    }
    if let Some(route) = &models.reranker {
        roles.push(("reranker".into(), "Reranker".into(), route));
    }

    let mut inventories = BTreeMap::new();
    let mut checks = Vec::new();
    for (id, label, route) in roles {
        if !inventories.contains_key(&route.provider) {
            inventories.insert(&route.provider, ctx.probe.tags(route).await);
        }
        let inventory = &inventories[&route.provider];
        let (ok, status, fix) = match inventory {
            Some(Ok(tags)) => {
                let available = tags.iter().any(|name| {
                    name == &route.model
                        || (route.adapter == Some(Adapter::Ollama)
                            && name.strip_suffix(":latest") == Some(route.model.as_str()))
                });
                if available {
                    (true, "available".to_owned(), None)
                } else {
                    let fix = if route.adapter == Some(Adapter::Ollama) {
                        format!("ollama pull {}", route.model)
                    } else {
                        "Check model access and the configured model ID".into()
                    };
                    (false, "unavailable".into(), Some(fix))
                }
            }
            Some(Err(error)) => (
                false,
                error.clone(),
                Some("Check the model endpoint and its credentials".into()),
            ),
            None => (true, "configured · availability unverified".into(), None),
        };
        checks.push(Check {
            id,
            label,
            ok,
            detail: format!("{} ({}) · {status}", route.model, route.provider),
            fix,
        });
    }
    let models_ready = checks.iter().all(|check| check.ok);
    for (id, label, present) in [
        (
            "vector_store",
            "Vector store",
            engine.vector_store.is_some(),
        ),
        (
            "lexical_index",
            "Lexical index",
            engine.bm25_index.is_some(),
        ),
        ("graph_store", "Graph store", engine.graph_store.is_some()),
        ("tree_store", "Tree store", engine.tree_store.is_some()),
        (
            "registry",
            "Chunk registry",
            engine.chunk_metadata_store.is_some(),
        ),
        ("generate", "Generate service", engine.generate.is_some()),
        ("verify", "Verify service", engine.verify.is_some()),
        ("evidence", "Evidence resolver", engine.evidence.is_some()),
    ] {
        checks.push(Check {
            id: id.into(),
            label: label.into(),
            ok: present,
            detail: if present { "Configured" } else { "Missing" }.into(),
            fix: (!present).then(|| "Check the engine configuration".into()),
        });
    }
    let ready = models_ready
        && engine.vector_store.is_some()
        && engine.chunk_metadata_store.is_some()
        && engine.generate.is_some()
        && engine.verify.is_some();
    Ok(Json(Health { ready, checks }))
}
