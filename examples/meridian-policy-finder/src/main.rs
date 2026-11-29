//! Meridian Policy Finder
//!
//! Internal HR/policy Q&A — Standard ingestion, QueryClassified retrieval.
//! The classifier routes keyword lookups to BM25 and conceptual questions to Vector.
//!
//! Run:
//!   ARCANUM_MODEL_PROFILE=local cargo run
//!   Open: http://localhost:5173 (dev) or http://localhost:8080 (prod)
//!
//! See BUILD.md to switch to production stores.

use anyhow::Result;
use arcanum_core::config::ArcanumConfig;
use arcanum_engine::ArcanumEngineBuilder;
use arcanum_server::build_app;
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

    std::fs::create_dir_all("data")?;

    // ── Vector store: LanceDB local file ─────────────────────────────────────
    let vector_store = Arc::new(LanceDbStore::new("data/meridian.lance").await?);

    let engine = builder
        .vector_store(vector_store)
        .version_store(Arc::new(
            arcanum_ingestion::SqliteDocumentVersionStore::open("data/versions.db").await?,
        ))
        .build()
        .await?;

    // Real admin API key (signed JWT) — a fabricated string would fail validate_api_key.
    let dev_key = engine.auth.generate_admin_key("dev-user");
    std::fs::write(".arcanum-dev-key", &dev_key)?;
    // Only write .env.development in dev mode (when the pre-built UI is not present).
    // In production (ui/dist exists), Vite is not running and this file has no reader.
    if !std::path::Path::new("ui/dist").exists() {
        std::fs::write("ui/.env.development", format!("VITE_API_KEY={}\n", dev_key))?;
    }

    let mut app: Router = build_app(Some(engine));
    if std::path::Path::new("ui/dist").exists() {
        app = app.fallback_service(
            ServeDir::new("ui/dist").fallback(ServeFile::new("ui/dist/index.html")),
        );
    }

    let listener = TcpListener::bind(format!("0.0.0.0:{}", port)).await?;

    println!("┌────────────────────────────────────────────────┐");
    println!("│  Meridian Policy Finder                         │");
    println!("│  API  → http://localhost:{port}                 │");
    if std::path::Path::new("ui/dist").exists() {
        println!("│  UI   → http://localhost:{port}                 │");
    } else {
        println!("│  UI   → http://localhost:5173  (run: make dev)  │");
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
