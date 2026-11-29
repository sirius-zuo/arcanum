//! Helix Research Copilot
//!
//! Research intelligence — FULL ingestion (entity graph + RAPTOR tree + contextual
//! enrichment), QueryClassified retrieval. The classifier routes entity queries to
//! Graph, synthesis queries to RAPTOR, and broad queries to Vector + BM25.
//!
//! Dev uses in-memory graph + tree stores and an Ollama enricher — no external
//! services required. See BUILD.md for the production stores (Neo4j, Postgres, GLiNER,
//! Claude).
//!
//! Run:
//!   ARCANUM_MODEL_PROFILE=local cargo run
//!   Open: http://localhost:5173 (dev) or http://localhost:8080 (prod)

use anyhow::Result;
use arcanum_core::config::ArcanumConfig;
use arcanum_core::traits::InMemoryChunkMetadataStore;
use arcanum_engine::ArcanumEngineBuilder;
use arcanum_graph::InMemoryGraphStore;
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
    let vector_store = Arc::new(LanceDbStore::new("data/helix.lance").await?);

    // ── Graph store: in-memory (dev) ──────────────────────────────────────────
    // Production: Neo4jStore::new(&neo4j_url, &user, &password).await?
    let graph_store = Arc::new(InMemoryGraphStore::new());

    // ── Tree store: in-memory (dev) ───────────────────────────────────────────
    // Production: PgTreeStore::new(&db_url).await?
    let tree_store = Arc::new(InMemoryTreeStore::new());

    let engine = builder
        .vector_store(vector_store)
        .version_store(Arc::new(
            arcanum_ingestion::SqliteDocumentVersionStore::open("data/versions.db").await?,
        ))
        .graph_store(graph_store)
        .tree_store(tree_store)
        .chunk_metadata_store(Arc::new(InMemoryChunkMetadataStore::new()))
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
    println!("│  Helix Research Copilot                         │");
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
