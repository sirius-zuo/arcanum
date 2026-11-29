use crate::settings::Settings;
use crate::state::{AtlasState, GeneratorMeta};
use anyhow::{Context, Result};
use arcanum_core::config::{ArcanumConfig, OrchestrationMode};
use arcanum_core::traits::{
    GraphStore, InMemoryChunkMetadataStore, Preprocessor, TreeStore, VectorStore,
};
use arcanum_core::types::RawDocument;
use arcanum_core::ArcanumError;
use arcanum_engine::ArcanumEngineBuilder;
use arcanum_evidence::DefaultEvidenceResolver;
use arcanum_graph::InMemoryGraphStore;
use arcanum_ingestion::{
    LocalOperationPayloadStore, LocalSnapshotStore, SqliteDocumentVersionStore,
};
use arcanum_tree::InMemoryTreeStore;
use arcanum_vector::{Bm25Index, LanceDbStore};
use rand::distributions::Alphanumeric;
use rand::Rng;
use std::path::Path;
use std::sync::Arc;

/// Collection id used by the whole showcase.
pub const COLLECTION: &str = "halcyon";

/// The sample corpus is already text (markdown), so preprocessing is the identity. The standard
/// pipeline template fails without a `default` preprocessor, and passing the bytes through
/// keeps the raw snapshot identical to the text the chunk offsets index.
struct PassThroughPreprocessor;

#[async_trait::async_trait]
impl Preprocessor for PassThroughPreprocessor {
    async fn process(&self, doc: RawDocument) -> arcanum_core::Result<RawDocument> {
        Ok(doc)
    }
}

/// Startup validates routes before creating or resetting the Atlas data directory.
pub async fn build_state(settings: Settings) -> Result<AtlasState> {
    build_state_in(Path::new("."), settings, |builder| builder).await
}

pub async fn build_state_in(
    workdir: &Path,
    settings: Settings,
    configure: impl FnOnce(ArcanumEngineBuilder) -> ArcanumEngineBuilder,
) -> Result<AtlasState> {
    let config_path = workdir.join(arcanum_core::config::deployment_config_path("config.toml"));
    anyhow::ensure!(
        config_path.is_file(),
        "config.toml or ARCANUM_CONFIG_FILE required at {}",
        config_path.display()
    );
    anyhow::ensure!(
        workdir.join("samples").is_dir(),
        "samples/ not found in {}",
        workdir.display()
    );

    let mut config = ArcanumConfig::from_file(&config_path)
        .with_context(|| format!("read {}", config_path.display()))?;
    config.retrieval.orchestration_mode = OrchestrationMode::ParallelFusion;
    let builder = configure(ArcanumEngineBuilder::new(config).auth_secret(&settings.auth_secret))
        .prepare_models()?;
    let models = builder.models();
    let embed_dim = models
        .embedding_dimension()
        .filter(|dim| *dim > 0)
        .context("Atlas requires a positive embedding dimension")?;
    anyhow::ensure!(
        models.default_generator.is_some() && models.judge.is_some(),
        "Atlas requires a default generator and verification judge"
    );
    if models.profile.is_some() {
        anyhow::ensure!(
            models.enricher().is_some(),
            "Atlas requires enrichment for its full pipeline"
        );
    }
    let dir = workdir.join(&settings.data_dir);
    if !settings.keep_data && dir.exists() {
        std::fs::remove_dir_all(&dir).with_context(|| format!("wipe {}", dir.display()))?;
    }
    std::fs::create_dir_all(&dir)?;
    let path = |name: &str| -> String { dir.join(name).to_string_lossy().into_owned() };

    let vector_store = Arc::new(LanceDbStore::new(&path("atlas.lance")).await?);
    std::fs::create_dir_all(dir.join("bm25"))?;
    let bm25 = Arc::new(Bm25Index::new(&path("bm25"))?);
    let graph_store = Arc::new(InMemoryGraphStore::new());
    let tree_store = Arc::new(InMemoryTreeStore::new());
    let registry = Arc::new(InMemoryChunkMetadataStore::new());
    let version_store = Arc::new(SqliteDocumentVersionStore::open(&path("versions.db")).await?);
    let snapshot_store = Arc::new(LocalSnapshotStore::new(path("snapshots")));
    let evidence = Arc::new(DefaultEvidenceResolver::new(
        registry.clone(),
        version_store.clone(),
        Some(tree_store.clone()),
        Some(graph_store.clone()),
    ));

    let engine = builder
        .vector_store(vector_store.clone())
        .graph_store(graph_store.clone())
        .tree_store(tree_store.clone())
        .version_store(version_store)
        .register_preprocessor("default", Arc::new(PassThroughPreprocessor))
        .snapshot_store(snapshot_store)
        .payload_store(Arc::new(LocalOperationPayloadStore::new(path("payloads"))))
        .bm25_index(bm25)
        .chunk_metadata_store(registry.clone())
        .evidence(evidence)
        .build()
        .await?;
    let models = engine.models();
    let generator_meta = models
        .generators
        .iter()
        .map(|(name, route)| GeneratorMeta {
            name: name.clone(),
            protocol: route.adapter.map_or_else(
                || "injected".into(),
                |adapter| {
                    serde_json::to_value(adapter)
                        .expect("adapter serialization")
                        .as_str()
                        .expect("adapter string")
                        .to_owned()
                },
            ),
            model: route.model.clone(),
            is_default: models.default_generator.as_ref() == Some(name),
        })
        .collect();
    let judge = models.judge.clone();

    // Same store calls as POST /api/v1/{vector,graph,tree}/collections/:name.
    let ignore_exists = |r: arcanum_core::Result<()>| match r {
        Err(ArcanumError::AlreadyExists(_)) => Ok(()),
        other => other,
    };
    ignore_exists(vector_store.create_collection(COLLECTION).await)?;
    ignore_exists(graph_store.create_collection(COLLECTION).await)?;
    ignore_exists(tree_store.create_collection(COLLECTION).await)?;

    warm_up_vector_table(vector_store.as_ref(), embed_dim)
        .await
        .context("warm up the vector table")?;

    let admin_key = engine.auth.generate_admin_key("atlas");
    let claims = engine.auth.validate_api_key(&admin_key)?;
    let metrics_token: String = rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(32)
        .map(char::from)
        .collect();
    std::env::set_var("ARCANUM_METRICS_TOKEN", &metrics_token);

    let mcp = Arc::new(arcanum_mcp::McpJsonRpcHandler::new(engine.clone()));

    Ok(AtlasState {
        engine,
        registry,
        settings,
        admin_key,
        metrics_token,
        claims,
        generators: generator_meta,
        judge,
        mcp,
    })
}

/// `LanceDbStore::upsert` creates the collection's table on first use without a lock, so
/// concurrent first ingests race and some fail. Creating the table up front (one sentinel
/// chunk written straight to the vector store, then deleted) removes the race. The sentinel
/// never goes through ingestion, so it is not in the chunk registry, and it is gone from the
/// table before the engine serves anything.
async fn warm_up_vector_table(store: &dyn VectorStore, dim: usize) -> Result<()> {
    use arcanum_core::types::{
        Chunk, ChunkId, ChunkMetadata, ChunkPosition, ChunkProvenance, CollectionId, DocumentId,
        IndexedChunk, Vector,
    };
    if dim == 0 {
        anyhow::bail!("embed_dimension is 0; set the embedding dimension of the model in use");
    }
    let id = ChunkId::new();
    let chunk = Chunk {
        id: id.clone(),
        text: "atlas warm-up sentinel".into(),
        document_id: DocumentId::new(),
        collection_id: CollectionId(COLLECTION.into()),
        position: ChunkPosition {
            start: 0,
            end: 0,
            index: 0,
        },
        metadata: ChunkMetadata::default(),
        provenance: ChunkProvenance {
            document_version: 0,
            source_uri: "atlas-warm-up-sentinel".into(),
            snapshot_uri: String::new(),
            canonical_uri: None,
            page: None,
            section: None,
            block_ids: vec![],
        },
    };
    let indexed = IndexedChunk {
        chunk,
        vector: Vector(vec![0.0; dim]),
        token_vectors: None,
        store_id: id.0.to_string(),
    };
    store.upsert(COLLECTION, vec![indexed]).await?;
    store.delete(COLLECTION, &[id]).await?;
    Ok(())
}
