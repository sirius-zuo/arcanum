use crate::types::PerBackendChunkConfig;
use crate::{ArcanumError, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path, sync::Arc};
use tokio::sync::RwLock;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub enum RuntimeMode {
    #[default]
    Development,
    Production,
    Enterprise,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MetadataBackend {
    Sqlite,
    Postgres,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GlobalConfig {
    #[serde(default)]
    pub runtime_mode: RuntimeMode,
    #[serde(default)]
    pub log_level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageConfig {
    pub metadata_backend: MetadataBackend,
    pub vector_backend: String,
    pub graph_enabled: bool,
    pub tree_enabled: bool,
    #[serde(default)]
    pub database_url: Option<String>,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            metadata_backend: MetadataBackend::Sqlite,
            vector_backend: "lancedb".into(),
            graph_enabled: false,
            tree_enabled: false,
            database_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryCacheConfig {
    pub max_entries: usize,
    pub ttl_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetrievalConfig {
    pub top_k: usize,
    pub orchestration_mode: OrchestrationMode,
    #[serde(default)]
    pub query_cache: Option<QueryCacheConfig>,
}

impl Default for RetrievalConfig {
    fn default() -> Self {
        Self {
            top_k: 5,
            orchestration_mode: OrchestrationMode::ParallelFusion,
            query_cache: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum OrchestrationMode {
    Static,
    QueryClassified,
    ParallelFusion,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestionConfig {
    pub worker_pool_size: usize,
    pub queue_capacity: usize,
    /// Maximum accepted size for an inline operation payload submitted to
    /// `POST /api/v1/ingestion-operations` (and used to bound multipart
    /// payload staging). Payloads larger than this are rejected with 413.
    #[serde(default = "default_max_upload_bytes")]
    pub max_upload_bytes: usize,
    #[serde(default)]
    pub chunking: PerBackendChunkConfig,
    #[serde(default)]
    pub docling: Option<DoclingConfig>,
}

fn default_max_upload_bytes() -> usize {
    64 * 1024 * 1024 // 64 MiB
}

impl Default for IngestionConfig {
    fn default() -> Self {
        Self {
            worker_pool_size: 4,
            queue_capacity: 10_000,
            max_upload_bytes: default_max_upload_bytes(),
            chunking: PerBackendChunkConfig::default(),
            docling: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoclingConfig {
    #[serde(default)]
    pub backend: DoclingBackendConfig,
}

// TOML note: the `type` discriminant is case-sensitive and must be lowercase:
//   type = "http"   (not "Http" or "HTTP")
//   type = "cli"    (not "Cli" or "CLI")
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DoclingBackendConfig {
    Http {
        base_url: String,
        #[serde(default)]
        api_key: Option<String>,
        #[serde(default = "default_timeout")]
        timeout_secs: u64,
        #[serde(default)]
        use_async: bool,
        #[serde(default = "default_poll_interval")]
        poll_interval_ms: u64,
    },
    Cli {
        command: String,
    },
}

fn default_timeout() -> u64 {
    300
}
fn default_poll_interval() -> u64 {
    2000
}

impl Default for DoclingBackendConfig {
    fn default() -> Self {
        Self::Http {
            base_url: "http://localhost:5001".to_string(),
            api_key: None,
            timeout_secs: 300,
            use_async: false,
            poll_interval_ms: 2000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddingConfig {
    pub provider: String,
    pub model_id: String,
    pub dimension: usize,
    pub batch_size: usize,
    pub parallelism: usize,
    #[serde(default)]
    pub cache_redis_url: Option<String>,
}

impl Default for EmbeddingConfig {
    fn default() -> Self {
        Self {
            provider: "ollama".to_string(),
            model_id: "nomic-embed-text".to_string(),
            dimension: 0,
            batch_size: 32,
            parallelism: 4,
            cache_redis_url: None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnrichmentConfig {
    pub context_prefix_provider: Option<String>,
    pub entity_extraction_provider: Option<String>,
    pub summarize_provider: Option<String>,
    pub caption_provider: Option<String>,
    pub rewrite_query_provider: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalConfig {
    pub enabled: bool,
    pub schedule_cron: Option<String>,
    pub default_k: usize,
}

impl Default for EvalConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            schedule_cron: None,
            default_k: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminConfig {
    pub jwt_rs256_public_key_pem: Option<String>,
    pub ip_allowlist: Vec<String>,
    pub portal_enabled: bool,
    pub audit_retention_days: u32,
    pub secret_store_reload_interval_secs: u64,
}

impl Default for AdminConfig {
    fn default() -> Self {
        Self {
            jwt_rs256_public_key_pem: None,
            ip_allowlist: vec![],
            portal_enabled: false,
            audit_retention_days: 90,
            secret_store_reload_interval_secs: 300,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextConfig {
    pub default_token_budget: usize,
    pub default_candidate_k: usize,
    pub rewrite_max_messages: usize,
}

impl Default for ContextConfig {
    fn default() -> Self {
        Self {
            default_token_budget: 4000,
            default_candidate_k: 50,
            rewrite_max_messages: 6,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GenerateConfig {
    pub default_generator: Option<String>,
    pub default_max_tokens: u32,
    pub summarize_token_budget: usize,
    pub history_max_messages: usize,
    pub first_token_timeout_secs: u64,
    pub total_timeout_secs: u64,
    pub no_context_answer: String,
    pub generators: BTreeMap<String, GeneratorConfig>,
}

impl Default for GenerateConfig {
    fn default() -> Self {
        Self {
            default_generator: None,
            default_max_tokens: 1024,
            summarize_token_budget: 8000,
            history_max_messages: 10,
            first_token_timeout_secs: 30,
            total_timeout_secs: 120,
            no_context_answer: "No relevant information was found in the collection.".into(),
            generators: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratorConfig {
    pub protocol: GeneratorProtocol,
    pub model: String,
    #[serde(default)]
    pub api_key_env: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
    pub max_output_tokens: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeneratorProtocol {
    Anthropic,
    OpenaiCompatible,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VerifyConfig {
    pub judge: Option<String>,
    pub max_answer_chars: usize,
    pub max_passages: usize,
    pub max_judge_input_tokens: usize,
    pub max_sentences_per_batch: usize,
    pub judge_max_output_tokens: u32,
    pub judge_timeout_secs: u64,
}

impl Default for VerifyConfig {
    fn default() -> Self {
        Self {
            judge: None,
            max_answer_chars: 20_000,
            max_passages: 50,
            max_judge_input_tokens: 24_000,
            max_sentences_per_batch: 40,
            judge_max_output_tokens: 8192,
            judge_timeout_secs: 90,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ServerConfig {
    /// Origins allowed for CORS. Empty = deny all cross-origin requests (fail-closed).
    pub cors_allowed_origins: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ArcanumConfig {
    #[serde(default)]
    pub model_routing: Option<crate::model_routing::ModelRoutingConfig>,
    #[serde(default)]
    pub global: GlobalConfig,
    #[serde(default)]
    pub ingestion: IngestionConfig,
    #[serde(default)]
    pub embedding: EmbeddingConfig,
    #[serde(default)]
    pub enrichment: EnrichmentConfig,
    #[serde(default)]
    pub storage: StorageConfig,
    #[serde(default)]
    pub retrieval: RetrievalConfig,
    #[serde(default)]
    pub eval: EvalConfig,
    #[serde(default)]
    pub admin: AdminConfig,
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub context: ContextConfig,
    #[serde(default)]
    pub generate: GenerateConfig,
    #[serde(default)]
    pub verify: VerifyConfig,
}

impl ArcanumConfig {
    pub fn from_env() -> Self {
        let mut cfg = Self::default();
        if let Ok(mode) = std::env::var("ARCANUM_RUNTIME_MODE") {
            cfg.global.runtime_mode = match mode.to_lowercase().as_str() {
                "production" => RuntimeMode::Production,
                "enterprise" => RuntimeMode::Enterprise,
                _ => RuntimeMode::Development,
            };
        }
        if let Ok(v) = std::env::var("ARCANUM_INGESTION_WORKER_POOL_SIZE") {
            if let Ok(n) = v.parse() {
                cfg.ingestion.worker_pool_size = n;
            }
        }
        if let Ok(v) = std::env::var("ARCANUM_INGESTION_QUEUE_CAPACITY") {
            if let Ok(n) = v.parse() {
                cfg.ingestion.queue_capacity = n;
            }
        }
        if let Ok(v) = std::env::var("ARCANUM_INGESTION_MAX_UPLOAD_BYTES") {
            if let Ok(n) = v.parse() {
                cfg.ingestion.max_upload_bytes = n;
            }
        }
        if let Ok(v) = std::env::var("ARCANUM_EMBEDDING_PROVIDER") {
            cfg.embedding.provider = v;
        }
        if let Ok(v) = std::env::var("ARCANUM_EMBEDDING_MODEL_ID") {
            cfg.embedding.model_id = v;
        }
        if let Ok(v) = std::env::var("ARCANUM_EVAL_ENABLED") {
            cfg.eval.enabled = v == "true" || v == "1";
        }
        if let Ok(v) = std::env::var("ARCANUM_CORS_ALLOWED_ORIGINS") {
            cfg.server.cors_allowed_origins = v
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
        cfg
    }

    /// Load config from a TOML or YAML file. Extension determines format.
    pub fn from_file(path: &Path) -> crate::Result<Self> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| crate::ArcanumError::Config(format!("cannot read config file: {}", e)))?;
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        match ext {
            "toml" => toml::from_str(&content)
                .map_err(|e| crate::ArcanumError::Config(format!("TOML parse error: {}", e))),
            "yaml" | "yml" => serde_yaml::from_str(&content)
                .map_err(|e| crate::ArcanumError::Config(format!("YAML parse error: {}", e))),
            other => Err(crate::ArcanumError::Config(format!(
                "unsupported config format '.{}'; use .toml or .yaml",
                other
            ))),
        }
    }

    /// Layer: defaults → file → env. Later layers override earlier ones.
    pub fn merged(file_path: Option<&Path>) -> crate::Result<Self> {
        let mut cfg = Self::default();
        if let Some(path) = file_path {
            cfg = Self::from_file(path)?;
        }
        let from_env = Self::from_env();
        if std::env::var("ARCANUM_RUNTIME_MODE").is_ok() {
            cfg.global.runtime_mode = from_env.global.runtime_mode;
        }
        if std::env::var("ARCANUM_INGESTION_WORKER_POOL_SIZE").is_ok() {
            cfg.ingestion.worker_pool_size = from_env.ingestion.worker_pool_size;
        }
        if std::env::var("ARCANUM_INGESTION_QUEUE_CAPACITY").is_ok() {
            cfg.ingestion.queue_capacity = from_env.ingestion.queue_capacity;
        }
        if std::env::var("ARCANUM_INGESTION_MAX_UPLOAD_BYTES").is_ok() {
            cfg.ingestion.max_upload_bytes = from_env.ingestion.max_upload_bytes;
        }
        if std::env::var("ARCANUM_EMBEDDING_PROVIDER").is_ok() {
            cfg.embedding.provider = from_env.embedding.provider;
        }
        if std::env::var("ARCANUM_EMBEDDING_MODEL_ID").is_ok() {
            cfg.embedding.model_id = from_env.embedding.model_id;
        }
        if std::env::var("ARCANUM_EVAL_ENABLED").is_ok() {
            cfg.eval.enabled = from_env.eval.enabled;
        }
        if std::env::var("ARCANUM_CORS_ALLOWED_ORIGINS").is_ok() {
            cfg.server.cors_allowed_origins = from_env.server.cors_allowed_origins;
        }
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<()> {
        if self.global.runtime_mode != RuntimeMode::Development
            && self.storage.metadata_backend == MetadataBackend::Sqlite
        {
            return Err(ArcanumError::Config(
                "SQLite is not allowed in production or enterprise mode. Use PostgreSQL.".into(),
            ));
        }

        if let Some(dc) = &self.ingestion.docling {
            match &dc.backend {
                DoclingBackendConfig::Http {
                    base_url,
                    timeout_secs,
                    poll_interval_ms,
                    use_async,
                    ..
                } => {
                    if base_url.is_empty() {
                        return Err(ArcanumError::Config(
                            "docling.backend.base_url must not be empty".into(),
                        ));
                    }
                    if *timeout_secs == 0 {
                        return Err(ArcanumError::Config(
                            "docling.backend.timeout_secs must be > 0".into(),
                        ));
                    }
                    if *use_async && *poll_interval_ms == 0 {
                        return Err(ArcanumError::Config(
                            "docling.backend.poll_interval_ms must be > 0 when use_async is true"
                                .into(),
                        ));
                    }
                }
                DoclingBackendConfig::Cli { command } => {
                    if command.is_empty() {
                        return Err(ArcanumError::Config(
                            "docling.backend.command must not be empty".into(),
                        ));
                    }
                }
            }
        }

        Ok(())
    }
}

/// Hot-reloadable config wrapper. The admin API calls `update()` to apply patches at runtime.
#[derive(Clone)]
pub struct LiveConfig(Arc<RwLock<ArcanumConfig>>);

impl LiveConfig {
    pub fn new(config: ArcanumConfig) -> Self {
        Self(Arc::new(RwLock::new(config)))
    }

    pub async fn get(&self) -> ArcanumConfig {
        self.0.read().await.clone()
    }

    pub async fn update(&self, f: impl FnOnce(&mut ArcanumConfig) + Send) {
        let mut cfg = self.0.write().await;
        f(&mut cfg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_defaults() {
        let cfg = ArcanumConfig::default();
        assert_eq!(cfg.global.runtime_mode, RuntimeMode::Development);
        assert_eq!(cfg.retrieval.top_k, 5);
    }

    #[test]
    fn test_config_from_env() {
        std::env::set_var("ARCANUM_RUNTIME_MODE", "production");
        let cfg = ArcanumConfig::from_env();
        assert_eq!(cfg.global.runtime_mode, RuntimeMode::Production);
        std::env::remove_var("ARCANUM_RUNTIME_MODE");
    }

    #[test]
    fn test_production_rejects_sqlite() {
        let mut cfg = ArcanumConfig::default();
        cfg.global.runtime_mode = RuntimeMode::Production;
        cfg.storage.metadata_backend = MetadataBackend::Sqlite;
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn test_new_config_sections_have_defaults() {
        let cfg = ArcanumConfig::default();
        assert_eq!(cfg.ingestion.worker_pool_size, 4);
        assert_eq!(cfg.ingestion.queue_capacity, 10_000);
        assert_eq!(cfg.embedding.provider, "ollama");
        assert!(!cfg.eval.enabled);
        assert!(!cfg.admin.portal_enabled);
    }

    #[test]
    fn test_from_env_ingestion_queue() {
        std::env::set_var("ARCANUM_INGESTION_QUEUE_CAPACITY", "500");
        let cfg = ArcanumConfig::from_env();
        assert_eq!(cfg.ingestion.queue_capacity, 500);
        std::env::remove_var("ARCANUM_INGESTION_QUEUE_CAPACITY");
    }

    #[test]
    fn test_from_toml_file() {
        use std::io::Write;
        let mut f = tempfile::Builder::new().suffix(".toml").tempfile().unwrap();
        writeln!(
            f,
            r#"
[global]
log_level = "info"

[ingestion]
worker_pool_size = 8
queue_capacity = 5000
"#
        )
        .unwrap();
        let cfg = ArcanumConfig::from_file(f.path()).unwrap();
        assert_eq!(cfg.ingestion.worker_pool_size, 8);
    }

    #[test]
    fn test_from_file_unsupported_extension() {
        let result = ArcanumConfig::from_file(std::path::Path::new("config.json"));
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_live_config_hot_update() {
        let live = LiveConfig::new(ArcanumConfig::default());
        live.update(|cfg| cfg.ingestion.worker_pool_size = 99).await;
        assert_eq!(live.get().await.ingestion.worker_pool_size, 99);
    }

    #[test]
    fn test_server_config_cors_defaults_empty() {
        let cfg = ArcanumConfig::default();
        assert!(cfg.server.cors_allowed_origins.is_empty());
    }

    #[test]
    fn test_server_config_cors_from_env() {
        std::env::set_var(
            "ARCANUM_CORS_ALLOWED_ORIGINS",
            "https://a.com, https://b.com",
        );
        let cfg = ArcanumConfig::from_env();
        assert_eq!(
            cfg.server.cors_allowed_origins,
            vec!["https://a.com".to_string(), "https://b.com".to_string()]
        );
        std::env::remove_var("ARCANUM_CORS_ALLOWED_ORIGINS");
    }

    #[test]
    fn ingestion_default_chunking_matches_per_backend_default() {
        let ic = IngestionConfig::default();
        let pbc = PerBackendChunkConfig::default();
        // PerBackendChunkConfig doesn't derive PartialEq, so compare via JSON serialization.
        assert_eq!(
            serde_json::to_value(&ic.chunking).unwrap(),
            serde_json::to_value(&pbc).unwrap(),
            "IngestionConfig::default().chunking must equal PerBackendChunkConfig::default()"
        );
    }

    #[test]
    fn test_docling_config_http_deserializes() {
        let toml = r#"
[ingestion]
worker_pool_size = 4
queue_capacity = 10000

[ingestion.docling.backend]
type = "http"
base_url = "http://localhost:5001"
timeout_secs = 300
"#;
        let cfg: ArcanumConfig = toml::from_str(toml).unwrap();
        let docling = cfg.ingestion.docling.unwrap();
        assert!(matches!(
            docling.backend,
            DoclingBackendConfig::Http { ref base_url, .. } if base_url == "http://localhost:5001"
        ));
    }

    #[test]
    fn test_docling_config_cli_deserializes() {
        let toml = r#"
[ingestion]
worker_pool_size = 4
queue_capacity = 10000

[ingestion.docling.backend]
type = "cli"
command = "docling"
"#;
        let cfg: ArcanumConfig = toml::from_str(toml).unwrap();
        let docling = cfg.ingestion.docling.unwrap();
        assert!(matches!(
            docling.backend,
            DoclingBackendConfig::Cli { ref command } if command == "docling"
        ));
    }

    #[test]
    fn test_docling_config_http_async_deserializes() {
        let toml = r#"
[ingestion]
worker_pool_size = 4
queue_capacity = 10000

[ingestion.docling.backend]
type = "http"
base_url = "http://localhost:5001"
use_async = true
poll_interval_ms = 3000
"#;
        let cfg: ArcanumConfig = toml::from_str(toml).unwrap();
        let dc = cfg.ingestion.docling.unwrap();
        assert!(matches!(
            dc.backend,
            DoclingBackendConfig::Http {
                use_async: true,
                poll_interval_ms: 3000,
                ..
            }
        ));
    }

    #[test]
    fn test_docling_config_absent_leaves_default_none() {
        let toml = r#"
[ingestion]
worker_pool_size = 4
queue_capacity = 10000
"#;
        let cfg: ArcanumConfig = toml::from_str(toml).unwrap();
        assert!(cfg.ingestion.docling.is_none());
    }

    #[test]
    fn test_docling_config_no_enabled_field_required() {
        // DoclingConfig no longer has an `enabled` field;
        // presence of [ingestion.docling] section is the enable signal.
        let toml = r#"
[ingestion]
worker_pool_size = 4
queue_capacity = 10000

[ingestion.docling.backend]
type = "http"
base_url = "http://localhost:5001"
"#;
        let cfg: ArcanumConfig = toml::from_str(toml).unwrap();
        assert!(cfg.ingestion.docling.is_some());
    }

    #[test]
    fn test_validate_docling_empty_base_url_fails() {
        let mut cfg = ArcanumConfig::default();
        cfg.ingestion.docling = Some(DoclingConfig {
            backend: DoclingBackendConfig::Http {
                base_url: "".to_string(),
                api_key: None,
                timeout_secs: 300,
                use_async: false,
                poll_interval_ms: 2000,
            },
        });
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn test_validate_docling_zero_timeout_fails() {
        let mut cfg = ArcanumConfig::default();
        cfg.ingestion.docling = Some(DoclingConfig {
            backend: DoclingBackendConfig::Http {
                base_url: "http://localhost:5001".to_string(),
                api_key: None,
                timeout_secs: 0,
                use_async: false,
                poll_interval_ms: 2000,
            },
        });
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn test_validate_docling_zero_poll_interval_fails() {
        let mut cfg = ArcanumConfig::default();
        cfg.ingestion.docling = Some(DoclingConfig {
            backend: DoclingBackendConfig::Http {
                base_url: "http://localhost:5001".to_string(),
                api_key: None,
                timeout_secs: 300,
                use_async: true,
                poll_interval_ms: 0,
            },
        });
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn test_validate_docling_empty_cli_command_fails() {
        let mut cfg = ArcanumConfig::default();
        cfg.ingestion.docling = Some(DoclingConfig {
            backend: DoclingBackendConfig::Cli {
                command: "".to_string(),
            },
        });
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn test_validate_docling_valid_http_passes() {
        let mut cfg = ArcanumConfig::default();
        cfg.ingestion.docling = Some(DoclingConfig {
            backend: DoclingBackendConfig::Http {
                base_url: "http://localhost:5001".to_string(),
                api_key: None,
                timeout_secs: 300,
                use_async: false,
                poll_interval_ms: 2000,
            },
        });
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn query_cache_config_parses_and_defaults_off() {
        // Default: absent.
        let d = RetrievalConfig::default();
        assert!(
            d.query_cache.is_none(),
            "query cache must default to disabled"
        );
        // Parses when present (via ArcanumConfig which contains RetrievalConfig).
        let toml = r#"
[retrieval]
top_k = 10
orchestration_mode = "ParallelFusion"
query_cache = { max_entries = 500, ttl_secs = 120 }
"#;
        let cfg: ArcanumConfig = toml::from_str(toml).unwrap();
        assert_eq!(cfg.retrieval.query_cache.as_ref().unwrap().max_entries, 500);
    }

    #[test]
    fn embedding_cache_redis_url_parses_and_defaults_off() {
        // Default: absent.
        let d = EmbeddingConfig::default();
        assert!(
            d.cache_redis_url.is_none(),
            "embedding cache must default to disabled"
        );
        // Parses when present (via ArcanumConfig which contains EmbeddingConfig).
        let toml = r#"
[embedding]
provider = "ollama"
model_id = "nomic-embed-text"
dimension = 768
batch_size = 32
parallelism = 4
cache_redis_url = "redis://localhost:6390"
"#;
        let cfg: ArcanumConfig = toml::from_str(toml).unwrap();
        assert_eq!(
            cfg.embedding.cache_redis_url.as_deref(),
            Some("redis://localhost:6390")
        );
    }

    #[test]
    fn storage_database_url_defaults_none() {
        // Default: absent.
        assert!(StorageConfig::default().database_url.is_none());
        // Parses when present (via ArcanumConfig which contains StorageConfig).
        let toml = r#"
[storage]
metadata_backend = "Postgres"
vector_backend = "lancedb"
graph_enabled = false
tree_enabled = false
database_url = "postgres://arcanum:arcanum@localhost:5439/arcanum"
"#;
        let cfg: ArcanumConfig = toml::from_str(toml).unwrap();
        assert_eq!(
            cfg.storage.database_url.as_deref(),
            Some("postgres://arcanum:arcanum@localhost:5439/arcanum")
        );
    }

    const GENERATE_TOML: &str = r#"
[generate]
default_generator = "smart"

[generate.generators.smart]
protocol          = "anthropic"
model             = "claude-sonnet-5-5"
api_key_env       = "ANTHROPIC_API_KEY"
max_output_tokens = 4096

[generate.generators.local]
protocol          = "openai_compatible"
base_url          = "http://localhost:11434/v1"
model             = "llama3.1"
max_output_tokens = 2048
"#;

    #[test]
    fn generate_config_defaults() {
        let g = ArcanumConfig::default().generate;
        assert_eq!(g.default_generator, None);
        assert_eq!(g.default_max_tokens, 1024);
        assert_eq!(g.summarize_token_budget, 8000);
        assert_eq!(g.history_max_messages, 10);
        assert_eq!(g.first_token_timeout_secs, 30);
        assert_eq!(g.total_timeout_secs, 120);
        assert_eq!(
            g.no_context_answer,
            "No relevant information was found in the collection."
        );
        assert!(g.generators.is_empty());
    }

    #[test]
    fn generate_config_parses_generators() {
        let cfg: ArcanumConfig = toml::from_str(GENERATE_TOML).unwrap();
        let g = &cfg.generate;
        assert_eq!(g.default_generator.as_deref(), Some("smart"));
        assert_eq!(g.generators["smart"].protocol, GeneratorProtocol::Anthropic);
        assert_eq!(
            g.generators["smart"].api_key_env.as_deref(),
            Some("ANTHROPIC_API_KEY")
        );
        assert_eq!(g.generators["smart"].max_output_tokens, 4096);
        assert_eq!(
            g.generators["local"].protocol,
            GeneratorProtocol::OpenaiCompatible
        );
        assert_eq!(
            g.generators["local"].base_url.as_deref(),
            Some("http://localhost:11434/v1")
        );
        assert_eq!(g.summarize_token_budget, 8000);
    }

    #[test]
    fn unknown_protocol_fails_to_parse() {
        let toml = r#"
[generate.generators.x]
protocol = "grpc"
model = "m"
max_output_tokens = 1
"#;
        assert!(toml::from_str::<ArcanumConfig>(toml).is_err());
    }

    #[test]
    fn verify_config_defaults() {
        let v = ArcanumConfig::default().verify;
        assert_eq!(v.judge, None);
        assert_eq!(v.max_answer_chars, 20_000);
        assert_eq!(v.max_passages, 50);
        assert_eq!(v.max_judge_input_tokens, 24_000);
        assert_eq!(v.max_sentences_per_batch, 40);
        assert_eq!(v.judge_max_output_tokens, 8192);
        assert_eq!(v.judge_timeout_secs, 90);
    }

    #[test]
    fn verify_config_parses_judge_and_keeps_defaults() {
        let cfg: ArcanumConfig = toml::from_str("[verify]\njudge = \"cheap\"\n").unwrap();
        assert_eq!(cfg.verify.judge.as_deref(), Some("cheap"));
        assert_eq!(cfg.verify.max_passages, 50);
        assert_eq!(cfg.verify.judge_timeout_secs, 90);
    }
}
