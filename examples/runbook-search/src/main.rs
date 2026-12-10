use anyhow::{ensure, Result};
use arcanum_core::{config::ArcanumConfig, traits::Preprocessor, types::RawDocument, ArcanumError};
use arcanum_engine::{auth::AuthMiddleware, ArcanumEngineBuilder};
use arcanum_ingestion::{
    LocalOperationPayloadStore, LocalSnapshotStore, SqliteDocumentVersionStore,
    SqliteOperationStore,
};
use arcanum_server::server::build_app_with_config;
use arcanum_vector::LanceDbStore;
use std::{env, path::Path, sync::Arc};
use tokio::net::TcpListener;

struct RunbookText;

#[async_trait::async_trait]
impl Preprocessor for RunbookText {
    async fn process(&self, doc: RawDocument) -> arcanum_core::Result<RawDocument> {
        if !matches!(doc.mime_type.as_str(), "text/markdown" | "text/plain") {
            return Err(ArcanumError::Ingestion(
                "expected a Markdown or plain text runbook".into(),
            ));
        }
        std::str::from_utf8(&doc.content)
            .map_err(|_| ArcanumError::Ingestion("expected UTF-8 runbook text".into()))?;
        Ok(doc)
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let secret = env::var("ARCANUM_AUTH_SECRET")?;
    ensure!(
        secret.len() >= 32,
        "supply at least 32 bytes of signing secret"
    );

    if env::args().nth(1).as_deref() == Some("issue-key") {
        let auth = AuthMiddleware::new(&secret);
        println!(
            "{}",
            auth.generate_api_key("runbook-editor", vec!["runbooks".into()])
        );
        return Ok(());
    }

    let config = ArcanumConfig::from_file(Path::new("config.toml"))?;
    let builder = ArcanumEngineBuilder::new(config.clone())
        .auth_secret(&secret)
        .prepare_models()?;
    ensure!(
        builder.models().embedding_dimension().is_some(),
        "select an embedding model"
    );

    std::fs::create_dir_all("data")?;
    let engine = builder
        .register_preprocessor("default", Arc::new(RunbookText))
        .vector_store(Arc::new(LanceDbStore::new("data/vectors").await?))
        .version_store(Arc::new(
            SqliteDocumentVersionStore::open("data/versions.db").await?,
        ))
        .operation_store(Arc::new(
            SqliteOperationStore::open("data/operations.db").await?,
        ))
        .payload_store(Arc::new(LocalOperationPayloadStore::new("data/payloads")))
        .snapshot_store(Arc::new(LocalSnapshotStore::new("data/snapshots")))
        .build()
        .await?;

    let app = build_app_with_config(Some(engine), config);
    let listener = TcpListener::bind("127.0.0.1:8080").await?;
    axum::serve(listener, app).await?;
    Ok(())
}
