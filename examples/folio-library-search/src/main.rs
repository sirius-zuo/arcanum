//! Folio Library Search
//!
//! Digital library search — FULL ingestion (author/character/series graph + RAPTOR
//! tree + contextual enrichment), ParallelFusion retrieval. Passage, chapter-summary,
//! book-summary, and graph results coexist; RRF fuses them.
//!
//! Dev uses in-memory graph + tree stores and an Ollama enricher. See BUILD.md for
//! production stores.
//!
//! Run:
//!   ARCANUM_MODEL_PROFILE=local cargo run
//!   Open: http://localhost:5173 (dev) or http://localhost:8080 (prod)

use anyhow::Result;
use arcanum_core::config::ArcanumConfig;
use arcanum_core::traits::InMemoryChunkMetadataStore;
use arcanum_engine::ArcanumEngineBuilder;
use arcanum_evidence::DefaultEvidenceResolver;
use arcanum_graph::InMemoryGraphStore;
use arcanum_ingestion::SqliteDocumentVersionStore;
use arcanum_server::build_app;
use arcanum_tree::InMemoryTreeStore;
use arcanum_vector::LanceDbStore;
use axum::Router;
use std::sync::Arc;
use tokio::net::TcpListener;
use tower_http::services::{ServeDir, ServeFile};

#[tokio::main]
async fn main() -> Result<()> {
    let _telemetry = arcanum_telemetry::init(arcanum_telemetry::TelemetryConfig::from_env());

    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());
    let secret = std::env::var("ARCANUM_AUTH_SECRET")
        .unwrap_or_else(|_| "arcanum-dev-secret-minimum-32chars!!".into());

    let config =
        ArcanumConfig::from_file(&arcanum_core::config::deployment_config_path("config.toml"))?;
    let builder = ArcanumEngineBuilder::new(config)
        .auth_secret(&secret)
        .prepare_models()?;
    let models = builder.models();
    anyhow::ensure!(
        models.embedding_dimension().is_some(),
        "an embedding model is required"
    );
    anyhow::ensure!(
        models.enricher().is_some(),
        "an enrichment model is required"
    );

    std::fs::create_dir_all("data")?;

    // ── Vector store: LanceDB local file ─────────────────────────────────────
    let vector_store = Arc::new(LanceDbStore::new("data/folio.lance").await?);

    // ── Graph store: in-memory (dev) ──────────────────────────────────────────
    // Production: Neo4jStore::new(&neo4j_url, &user, &password).await?
    let graph_store = Arc::new(InMemoryGraphStore::new());

    // ── Tree store: in-memory (dev) — 3 levels for full books ─────────────────
    // Production: PgTreeStore::new(&db_url).await?
    let tree_store = Arc::new(InMemoryTreeStore::new());

    // ── Version store: SQLite local file ──────────────────────────────────────
    // Production: PostgresDocumentVersionStore::new(&db_url).await?
    let version_store = Arc::new(SqliteDocumentVersionStore::open("data/versions.db").await?);

    // ── Chunk metadata store: in-memory (dev) — backs the evidence resolver ───
    // Production: PostgresChunkMetadataStore::new(&db_url).await?
    let chunk_metadata_store = Arc::new(InMemoryChunkMetadataStore::new());

    // ── Evidence resolver — answers "show me the source" for a chunk/tree
    // node/entity/relation, served under /evidence/*.
    let evidence_resolver = Arc::new(DefaultEvidenceResolver::new(
        chunk_metadata_store.clone(),
        version_store.clone(),
        Some(tree_store.clone()),
        Some(graph_store.clone()),
    ));

    let engine = builder
        .vector_store(vector_store)
        .graph_store(graph_store)
        .tree_store(tree_store)
        .version_store(version_store)
        .chunk_metadata_store(chunk_metadata_store)
        .evidence(evidence_resolver)
        // GC worker requires Postgres (retention-policy bookkeeping lives in
        // document_versions). Not wired in this in-memory dev example — production:
        //   .gc_worker(Arc::new(arcanum_evidence::PostgresGcWorker::new(
        //       &db_url, version_store, snapshot_store, vector_store,
        //       tree_store, graph_store, chunk_metadata_store,
        //   ).await?))
        .build()
        .await?;

    // Real admin API key (signed JWT) — a fabricated string would fail validate_api_key.
    let dev_key = engine.auth.generate_admin_key("dev-user");
    std::fs::write(".arcanum-dev-key", &dev_key)?;
    std::fs::write("ui/.env.development", format!("VITE_API_KEY={}\n", dev_key))?;

    // /api/v1/graph is served by arcanum-server (the engine exposes graph_store).
    let mut app: Router = build_app(Some(engine));

    if std::path::Path::new("ui/dist").exists() {
        app = app.fallback_service(
            ServeDir::new("ui/dist").fallback(ServeFile::new("ui/dist/index.html")),
        );
    }

    let listener = TcpListener::bind(format!("0.0.0.0:{}", port)).await?;

    println!("┌────────────────────────────────────────────────┐");
    println!("│  Folio Library Search                           │");
    println!("│  API   → http://localhost:{port}                │");
    println!("│  Graph → http://localhost:{port}/api/v1/graph   │");
    if std::path::Path::new("ui/dist").exists() {
        println!("│  UI    → http://localhost:{port}                │");
    } else {
        println!("│  UI    → http://localhost:5173 (run: make dev) │");
    }
    println!("└────────────────────────────────────────────────┘");
    println!("  API key (admin, dev): {dev_key}");

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            tokio::signal::ctrl_c().await.unwrap();
            println!("\nShutting down…");
        })
        .await?;

    Ok(())
}
