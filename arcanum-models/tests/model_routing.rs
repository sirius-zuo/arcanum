use arcanum_core::model_routing::ModelRoutingConfig;
use arcanum_core::traits::GenerationRequest;
use arcanum_models::ModelFactory;

#[tokio::test]
async fn inactive_provider_is_never_constructed() {
    let mut server = mockito::Server::new_async().await;
    let endpoint = server
        .mock("POST", "/chat/completions")
        .match_body(mockito::Matcher::PartialJson(serde_json::json!({
            "model": "unfamiliar-id", "max_completion_tokens": 32
        })))
        .with_status(200)
        .with_body("data: [DONE]\n\n")
        .create_async()
        .await;
    let config: ModelRoutingConfig = toml::from_str(&format!(
        r#"
default_profile = "active"
[providers.active]
adapter = "openai"
base_url = "{}"
api_key_env = "ACTIVE_TEST_KEY"
[providers.inactive]
adapter = "anthropic"
api_key_env = "MISSING_TEST_KEY"
[models.answer]
provider = "active"
model = "unfamiliar-id"
max_output_tokens = 32
[profiles.active]
default_generator = "answer"
[profiles.active.generators]
answer = "answer"
"#,
        server.url()
    ))
    .unwrap();
    let selected = config.select(None, None).unwrap();
    let factory = ModelFactory::new(|name| {
        assert_eq!(name, "ACTIVE_TEST_KEY");
        Some("test-key".into())
    });
    let generator = factory.generator(&selected.generators["answer"]).unwrap();
    let _stream = generator
        .stream(GenerationRequest {
            system: "System".into(),
            messages: vec![],
            max_tokens: 32,
            temperature: None,
        })
        .await
        .unwrap();
    endpoint.assert_async().await;
}

#[test]
fn adapter_capabilities_accept_only_supported_roles() {
    use arcanum_core::model_routing::Adapter::*;
    use arcanum_models::factory::{supports, Capability::*};

    let roles = [
        Embedding,
        Enrichment,
        EntityExtraction,
        Generation,
        Reranking,
    ];
    for (adapter, expected) in [
        (Openai, [true, true, true, true, false]),
        (Ollama, [true, true, true, true, false]),
        (Anthropic, [false, true, true, true, false]),
        (Mistral, [true, true, true, false, false]),
        (OpenaiCompatible, [false, false, false, true, false]),
        (HuggingfaceTei, [true, false, false, false, false]),
        (Bge, [true, false, false, false, false]),
        (Llm2vec, [true, true, true, false, false]),
        (Gliner, [false, false, true, false, false]),
        (Spacy, [false, false, true, false, false]),
        (CrossEncoder, [false, false, false, false, true]),
    ] {
        assert_eq!(
            roles.map(|role| supports(adapter, role)),
            expected,
            "{adapter:?}"
        );
    }
}

#[tokio::test]
async fn a_malformed_embedding_rejects_the_entire_batch() {
    use arcanum_core::{traits::Embedder, types::Vector, Result};
    use arcanum_models::factory::DimensionCheckedEmbedder;
    use std::sync::Arc;

    struct WrongSecondVector;
    #[async_trait::async_trait]
    impl Embedder for WrongSecondVector {
        async fn embed(&self, _text: Vec<String>) -> Result<Vec<Vector>> {
            Ok(vec![Vector(vec![0.0; 3]), Vector(vec![0.0; 2])])
        }
        fn dimension(&self) -> usize {
            3
        }
    }
    for dimension in [3, 0] {
        let embedder = DimensionCheckedEmbedder::new(Arc::new(WrongSecondVector), dimension);
        let error = embedder
            .embed(vec!["first".into(), "second".into()])
            .await
            .unwrap_err();
        assert!(error
            .to_string()
            .contains("expected 2 vectors with dimension 3"));
    }
}

#[tokio::test]
async fn anthropic_enrichment_uses_the_native_message_path() {
    use arcanum_core::types::{EnrichIntent, EnrichRequest};

    let mut server = mockito::Server::new_async().await;
    let request = server
        .mock("POST", "/gateway/v1/messages")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"content":[{"type":"text","text":"ok"}]}"#)
        .create_async()
        .await;
    let routing = fixture(
        "anthropic",
        &format!("{}/gateway", server.url()),
        Some("MOCK_KEY"),
    );
    let selected = routing.select(None, None).unwrap();
    let client = ModelFactory::new(|_: &str| Some("mock-key".into()))
        .enricher(&selected.enrichment.unwrap(), false)
        .unwrap();
    let output = client
        .enrich(EnrichRequest {
            text: "text".into(),
            intent: EnrichIntent::Summarize,
            context: None,
        })
        .await
        .unwrap();
    assert_eq!(output.0, "ok");
    request.assert_async().await;
}

#[test]
fn unsupported_local_credentials_are_rejected_before_lookup() {
    let config = fixture("ollama", "http://127.0.0.1:12345", Some("UNSUPPORTED_KEY"));
    let selected = config.select(None, None).unwrap();
    let result = ModelFactory::new(|_: &str| panic!("must reject before reading a key"))
        .enricher(&selected.enrichment.unwrap(), false);
    assert!(matches!(result, Err(err) if err.to_string().contains("api_key_env")));
}

fn fixture(adapter: &str, base_url: &str, key: Option<&str>) -> ModelRoutingConfig {
    serde_json::from_value(serde_json::json!({
        "default_profile":"test",
        "providers":{"local":{"adapter":adapter,"base_url":base_url,"api_key_env":key}},
        "models":{"model":{"provider":"local","model":"test-model"}},
        "profiles":{"test":{"enrichment":"model"}}
    }))
    .unwrap()
}

#[tokio::test]
async fn ollama_preserves_configured_extraction_instructions_and_json_mode() {
    use arcanum_core::types::{EnrichIntent, EnrichRequest};

    let mut server = mockito::Server::new_async().await;
    let request = server
        .mock("POST", "/api/generate")
        .match_body(mockito::Matcher::AllOf(vec![
            mockito::Matcher::PartialJson(
                serde_json::json!({"model":"test-model","think":false,"format":"json"}),
            ),
            mockito::Matcher::Regex("Use the original spelling for entity names".into()),
        ]))
        .with_status(200)
        .with_body(r#"{"response":"ok"}"#)
        .create_async()
        .await;
    let mut config = fixture("ollama", &server.url(), None);
    config
        .models
        .get_mut("model")
        .unwrap()
        .entity_extraction_instructions = Some("Use the original spelling for entity names".into());
    let binding = config.select(None, None).unwrap().enrichment.unwrap();
    let client = ModelFactory::new(|_: &str| None)
        .enricher(&binding, true)
        .unwrap();
    assert_eq!(
        client
            .enrich(EnrichRequest {
                text: "Acme".into(),
                intent: EnrichIntent::ExtractEntities,
                context: None
            })
            .await
            .unwrap()
            .0,
        "ok"
    );
    request.assert_async().await;
}
