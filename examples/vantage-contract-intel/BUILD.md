# Production Deployment Guide: Vantage Contract Intelligence

The Full pipeline needs a vector store, graph store, tree store, and model
providers for embeddings + enrichment.

---

## Services to start

| Service | Purpose | Docker image |
|---|---|---|
| PostgreSQL 16 + pgvector | Vector store + RAPTOR tree + metadata | `pgvector/pgvector:pg16` |
| Neo4j 5 | Party/obligation graph | `neo4j:5` |
| HuggingFace TEI | Embeddings | `ghcr.io/huggingface/text-embeddings-inference:cpu-1.5` |
| GLiNER service | Entity extraction (parties, dates, legal terms) | self-hosted |

Claude (Anthropic API) handles ContextPrefix and Summarize.

---

## config.toml changes

```toml
[global]
runtime_mode = "production"

[storage]
metadata_backend = "postgres"
graph_enabled    = true
tree_enabled     = true
```

Leave `orchestration_mode = "ParallelFusion"` and `strategy_timeout_ms = 500`.

---

## Model routing

Declare the TEI endpoint in a provider with `adapter = "huggingface_tei"`.
Add its deployed model identity and dimension under `model_routing.models`,
then bind it to `embedding` in the deployment profile. For separate entity
extraction, declare the GLiNER or spaCy endpoint and assign its model entry
to the profile’s `extract_entities` intent. See [model routing](../../DEVELOPMENT.md#model-routing).

## Storage changes in src/main.rs

```rust
// REMOVE dev stores/enricher:
let vector_store = Arc::new(LanceDbStore::new("data/vantage.lance").await?);
let graph_store = Arc::new(InMemoryGraphStore::new());
let tree_store = Arc::new(InMemoryTreeStore::new());

// ADD:
let db_url    = std::env::var("DATABASE_URL").expect("DATABASE_URL");
let neo4j_url = std::env::var("NEO4J_URL").expect("NEO4J_URL");
let neo4j_user = std::env::var("NEO4J_USER").expect("NEO4J_USER");
let neo4j_pw  = std::env::var("NEO4J_PASSWORD").expect("NEO4J_PASSWORD");

let vector_store = Arc::new(PgVectorStore::new(&db_url, 768).await?);
let graph_store = Arc::new(Neo4jStore::new(&neo4j_url, &neo4j_user, &neo4j_pw).await?);
let tree_store = Arc::new(PgTreeStore::new(&db_url).await?);
```

> **Note on the Parties page:** it consumes the framework endpoint `GET /api/v1/graph`,
> typed against `Arc<dyn GraphStore>`. Swapping `InMemoryGraphStore` for `Neo4jStore`
> requires **no** changes; the endpoint serves whichever graph store the engine holds.

Add imports:
```rust
use arcanum_vector::PgVectorStore;
use arcanum_graph::Neo4jStore;
use arcanum_tree::PgTreeStore;
```

---

## Environment variables

| Variable | Required | Description |
|---|---|---|
| `ARCANUM_AUTH_SECRET` | Yes | 32+ char secret |
| `DATABASE_URL` | Yes | postgres connection string |
| `NEO4J_URL`, `NEO4J_USER`, `NEO4J_PASSWORD` | Yes | party graph |
| `ANTHROPIC_API_KEY` | Yes | ContextPrefix + Summarize |
| `PORT` | No | Default: 8080 |
