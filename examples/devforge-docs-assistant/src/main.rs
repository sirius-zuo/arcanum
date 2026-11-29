//! Devforge Docs Assistant
//!
//! Developer portal search — Standard ingestion, Static retrieval ([Vector, BM25]).
//!
//! Run:
//!   ARCANUM_MODEL_PROFILE=local cargo run
//!   Open: http://localhost:5173 (dev) or http://localhost:8080 (prod)
//!
//! See BUILD.md to switch to production stores.

use anyhow::Result;
use arcanum_core::config::ArcanumConfig;
use arcanum_engine::ArcanumEngineBuilder;
use arcanum_ingestion::{LocalSnapshotStore, SqliteDocumentVersionStore};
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

    // Dev version store — persists version history across restarts so dedup works.
    // Switch to PostgresDocumentVersionStore for production.
    let version_store = Arc::new(SqliteDocumentVersionStore::open("data/versions.db").await?);
    let snapshot_store = Arc::new(LocalSnapshotStore::new("data/snapshots"));
    let vector_store = Arc::new(LanceDbStore::new("data/devforge.lance").await?);

    let engine = builder
        .vector_store(vector_store)
        .version_store(version_store)
        .snapshot_store(snapshot_store)
        .build()
        .await?;

    // Mint a real admin API key (signed with the engine secret) so the UI can call
    // the protected /api/v1/* routes. A fabricated string would fail validate_api_key.
    // Admin scope = access to any collection the user creates in the UI.
    let dev_key = engine.auth.generate_admin_key("dev-user");
    std::fs::write(".arcanum-dev-key", &dev_key)?;
    std::fs::write("ui/.env.development", format!("VITE_API_KEY={}\n", dev_key))?;

    // ── Build app, optionally serve built UI ─────────────────────────────────
    let is_dev = std::env::var("ARCANUM_DEV").is_ok();
    let mut app: Router = build_app(Some(engine));
    if !is_dev && std::path::Path::new("ui/dist").exists() {
        app = app.fallback_service(
            ServeDir::new("ui/dist").fallback(ServeFile::new("ui/dist/index.html")),
        );
    }

    let addr = format!("0.0.0.0:{}", port);
    let listener = TcpListener::bind(&addr).await?;

    println!("┌────────────────────────────────────────────────┐");
    println!("│  Devforge Docs Assistant                        │");
    println!("│  API  → http://localhost:{port}                 │");
    if !is_dev && std::path::Path::new("ui/dist").exists() {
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
