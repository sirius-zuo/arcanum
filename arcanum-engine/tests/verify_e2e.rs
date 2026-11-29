//! End-to-end Verify over the full ingestion harness.

#[path = "support/provenance_harness.rs"]
mod provenance_harness;

use arcanum_core::config::VerifyConfig;
use arcanum_core::traits::{ApproxCl100kCounter, ScriptStep, ScriptedGenerator, StopReason};
use arcanum_core::types::{
    ChunkBackend, ChunkMetadataRecord, OverallVerdict, PassageRef, SentenceVerdict, VerifyRequest,
};
use arcanum_engine::audit::AuditLogger;
use arcanum_engine::auth::{ApiKeyClaims, AuthMiddleware};
use arcanum_engine::services::generate::GeneratorEntry;
use arcanum_engine::services::verify::VerifyService;
use arcanum_middleware::CircuitBreaker;
use provenance_harness::*;
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

#[tokio::test]
async fn verify_over_full_ingestion_traces_evidence_to_source() {
    let fx = ingest_fixture().await;
    let mut chunks: Vec<ChunkMetadataRecord> = fx
        .chunk_metadata
        .get_all()
        .await
        .into_iter()
        .filter(|r| r.backend == ChunkBackend::Vector && r.document_id == fx.doc_a_id)
        .collect();
    chunks.sort_by_key(|r| r.offset_start);
    assert!(
        chunks.len() >= 4,
        "need at least 4 chunks, got {}",
        chunks.len()
    );
    let p1: Vec<&ChunkMetadataRecord> = chunks[..2].iter().collect();
    let p2: Vec<&ChunkMetadataRecord> = chunks[chunks.len() - 2..].iter().collect();

    let judge_reply = json!({"sentences": [
        {"id": 1, "kind": "claim", "claims": [{"text": "Acme Corp builds rockets for orbital delivery",
            "support": [{"ref": "P1", "quote": "builds rockets for orbital delivery"}]}]},
        {"id": 2, "kind": "claim", "claims": [{"text": "Bob mentors new hires on safe engine testing",
            "support": [{"ref": "P2", "quote": "Bob mentors new hires on safe engine testing"}]}]},
        {"id": 3, "kind": "claim", "claims": [{"text": "Acme Corp is based in Berlin", "support": []}]},
        {"id": 4, "kind": "no_claim", "claims": []},
    ]})
    .to_string();

    let auth = Arc::new(AuthMiddleware::new("a-32-char-secret-for-testing-ok!"));
    let judge = Arc::new(ScriptedGenerator::new(
        "judge-model",
        vec![
            ScriptStep::Delta(judge_reply),
            ScriptStep::Done(StopReason::EndTurn),
        ],
    ));
    let mut generators = HashMap::new();
    generators.insert(
        "judge".to_string(),
        GeneratorEntry {
            generator: judge,
            max_output_tokens: 2000,
            breaker: Arc::new(CircuitBreaker::new(
                "judge:judge",
                5,
                Duration::from_secs(30),
            )),
        },
    );
    let config = VerifyConfig {
        judge: Some("judge".into()),
        ..VerifyConfig::default()
    };
    let svc = VerifyService::new(
        fx.chunk_metadata.clone(),
        fx.version_store.clone(),
        Arc::new(generators),
        Arc::new(ApproxCl100kCounter),
        config,
        auth,
        Arc::new(AuditLogger::new()),
    );
    let claims = ApiKeyClaims {
        user_id: "u1".into(),
        allowed_collections: vec![COLLECTION.into()],
        is_admin: false,
        exp: usize::MAX,
    };

    let resp = svc
        .verify(
            VerifyRequest {
                collection_id: COLLECTION.into(),
                answer: "Acme Corp builds rockets for orbital delivery [P1]. Bob mentors new hires on safe engine testing [P1]. Acme Corp is based in Berlin [P1]. Hope this helps!".into(),
                passages: vec![
                    PassageRef {
                        ref_id: "P1".into(),
                        chunk_ids: p1.iter().map(|r| r.chunk_id.clone()).collect(),
                    },
                    PassageRef {
                        ref_id: "P2".into(),
                        chunk_ids: p2.iter().map(|r| r.chunk_id.clone()).collect(),
                    },
                ],
                judge: None,
                strict_citations: false,
            },
            &claims,
        )
        .await
        .unwrap();

    let verdicts: Vec<SentenceVerdict> = resp.sentences.iter().map(|s| s.verdict).collect();
    assert_eq!(
        verdicts,
        vec![
            SentenceVerdict::Supported,
            SentenceVerdict::Miscited,
            SentenceVerdict::Unsupported,
            SentenceVerdict::NoClaim
        ]
    );
    assert_eq!(resp.verdict, OverallVerdict::Fail);

    let mut seen = 0;
    for e in resp
        .sentences
        .iter()
        .flat_map(|s| &s.claims)
        .flat_map(|c| &c.evidence)
    {
        seen += 1;
        assert!(e.quote_matched);
        assert_eq!(e.version_status, "active");
        assert_eq!(&fx.doc_a_text[e.offset_start..e.offset_end], e.quote);
        let passage = if e.ref_id == "P1" { &p1 } else { &p2 };
        let owner = passage
            .iter()
            .find(|r| r.offset_start <= e.offset_start && e.offset_start < r.offset_end)
            .expect("a chunk contains the evidence start");
        assert_eq!(e.chunk_id, owner.chunk_id);
    }
    assert!(seen >= 2, "expected evidence for sentences 1 and 2");
}

#[tokio::test]
async fn judge_switch_uses_selected_endpoint() {
    use arcanum_core::{
        types::{
            EnrichIntent, EnrichRequest, GenerateContextOptions, GenerateMode, GenerateRequest,
            GenerateStatus,
        },
        ArcanumConfig,
    };
    use arcanum_engine::ArcanumEngineBuilder;

    let fx = ingest_fixture().await;
    let chunk = fx
        .chunk_metadata
        .get_all()
        .await
        .into_iter()
        .find(|r| r.backend == ChunkBackend::Vector && r.document_id == fx.doc_a_id)
        .unwrap();
    let mut hosted = mockito::Server::new_async().await;
    let mut reviewer = mockito::Server::new_async().await;
    let judge_answer = json!({"sentences":[{"id":1,"kind":"no_claim","claims":[]}]}).to_string();
    let mock_reply = format!(
        "data: {}\n\ndata: [DONE]\n\n",
        json!({
            "choices":[{"delta":{"content":judge_answer},"finish_reason":"stop"}]
        })
    );
    let query = "What does Acme Corp build?";
    let embedding_call = hosted
        .mock("POST", "/embeddings")
        .match_body(mockito::Matcher::PartialJson(
            json!({"model":"hosted-embedding","input":query}),
        ))
        .expect_at_least(3)
        .with_body(json!({"data":[{"embedding":KeywordEmbedder::embed_one(query).0}]}).to_string())
        .create_async()
        .await;
    let enrichment_call = hosted
        .mock("POST", "/chat/completions")
        .match_body(mockito::Matcher::PartialJson(
            json!({"model":"hosted-enrichment"}),
        ))
        .expect(3)
        .with_body(r#"{"choices":[{"message":{"content":"ok"}}]}"#)
        .create_async()
        .await;
    let hosted_call = hosted
        .mock("POST", "/chat/completions")
        .match_body(mockito::Matcher::PartialJson(
            json!({"model":"hosted-answer"}),
        ))
        .expect(5)
        .with_body(&mock_reply)
        .create_async()
        .await;
    let reviewer_reply = format!(
        "data: {}\n\ndata: {{\"type\":\"message_stop\"}}\n\n",
        json!({"type":"content_block_delta","delta":{"type":"text_delta","text":judge_answer}})
    );
    std::env::set_var("ARCANUM_ROUTING_TEST_ANTHROPIC", "routing-fixture-key");
    std::env::set_var("ARCANUM_ROUTING_TEST_OPENAI", "hosted-fixture-key");
    let reviewer_call = reviewer
        .mock("POST", "/v1/messages")
        .match_header("x-api-key", "routing-fixture-key")
        .match_body(mockito::Matcher::PartialJson(
            json!({"model":"unfamiliar-reviewer-v2"}),
        ))
        .expect(1)
        .with_body(&reviewer_reply)
        .create_async()
        .await;
    let config: ArcanumConfig = serde_json::from_value(json!({
        "model_routing": {
            "default_profile":"hosted",
            "providers": {
                "first":{"adapter":"openai","base_url":hosted.url(),"api_key_env":"ARCANUM_ROUTING_TEST_OPENAI"},
                "second":{"adapter":"anthropic","base_url":reviewer.url(),"api_key_env":"ARCANUM_ROUTING_TEST_ANTHROPIC"}
            },
            "models":{
                "answer":{"provider":"first","model":"hosted-answer","max_output_tokens":100},
                "vectors":{"provider":"first","model":"hosted-embedding","dimension":64},
                "enrich":{"provider":"first","model":"hosted-enrichment"},
                "review":{"provider":"second","model":"unfamiliar-reviewer-v2","max_output_tokens":100}
            },
            "profiles":{
                "hosted":{"embedding":"vectors","enrichment":"enrich","default_generator":"answer","judge":"answer","generators":{"answer":"answer"}},
                "reviewed":{"embedding":"vectors","enrichment":"enrich","default_generator":"answer","judge":"review","generators":{"answer":"answer","review":"review"}}
            }
        }
    })).unwrap();
    let claims = ApiKeyClaims {
        user_id: "u1".into(),
        allowed_collections: vec![COLLECTION.into()],
        is_admin: false,
        exp: usize::MAX,
    };
    for (profile, override_judge, expected) in [
        ("hosted", None, "hosted-answer"),
        ("reviewed", None, "unfamiliar-reviewer-v2"),
        ("reviewed", Some("answer"), "hosted-answer"),
    ] {
        let engine = ArcanumEngineBuilder::new(config.clone())
            .model_profile(profile)
            .auth_secret("a-32-char-secret-for-testing-ok!")
            .version_store(fx.version_store.clone())
            .chunk_metadata_store(fx.chunk_metadata.clone())
            .vector_store(fx.vector_store.clone())
            .build()
            .await
            .unwrap();
        assert_eq!(engine.models().default_generator.as_deref(), Some("answer"));
        let enriched = engine
            .models()
            .enricher()
            .unwrap()
            .enrich(EnrichRequest {
                text: "An evaluation example".into(),
                intent: EnrichIntent::Custom("faithfulness".into()),
                context: None,
            })
            .await
            .unwrap();
        assert_eq!(enriched.0, "ok");
        let answer = engine
            .generate
            .as_ref()
            .unwrap()
            .generate(
                GenerateRequest {
                    collection_id: COLLECTION.into(),
                    mode: GenerateMode::Answer,
                    query: Some(query.into()),
                    messages: None,
                    generator: None,
                    max_tokens: None,
                    temperature: None,
                    instructions: None,
                    context: GenerateContextOptions {
                        token_budget: Some(600),
                        background_share: None,
                        candidate_k: None,
                    },
                    stream: false,
                    verify: false,
                },
                &claims,
            )
            .await
            .unwrap();
        assert_eq!(answer.outcome.status, GenerateStatus::Ok);
        assert_eq!(answer.outcome.generator.model, "hosted-answer");
        let result = engine
            .verify
            .as_ref()
            .unwrap()
            .verify(
                VerifyRequest {
                    collection_id: COLLECTION.into(),
                    answer: "Acme Corp builds rockets [P1].".into(),
                    passages: vec![PassageRef {
                        ref_id: "P1".into(),
                        chunk_ids: vec![chunk.chunk_id.clone()],
                    }],
                    judge: override_judge.map(str::to_owned),
                    strict_citations: false,
                },
                &claims,
            )
            .await
            .unwrap();
        assert_eq!(result.judge.model, expected);
    }
    embedding_call.assert_async().await;
    enrichment_call.assert_async().await;
    hosted_call.assert_async().await;
    reviewer_call.assert_async().await;
}
