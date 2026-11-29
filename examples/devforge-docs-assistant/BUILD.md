# Production Deployment Guide: Devforge Docs Assistant

This guide explains how to replace the dev in-memory stores with production-grade services.

---

## Services to start

| Service | Purpose | Docker image |
|---|---|---|
| PostgreSQL 16 + pgvector | Vector store + metadata | `pgvector/pgvector:pg16` |
| HuggingFace TEI | Embeddings | `ghcr.io/huggingface/text-embeddings-inference:cpu-1.5` |

```yaml
# docker-compose.yml (production services only)
services:
  postgres:
    image: pgvector/pgvector:pg16
    environment:
      POSTGRES_DB: arcanum
      POSTGRES_USER: arcanum
      POSTGRES_PASSWORD: changeme
    ports: ["5432:5432"]

  tei:
    image: ghcr.io/huggingface/text-embeddings-inference:cpu-1.5
    command: --model-id BAAI/bge-base-en-v1.5 --port 8081
    ports: ["8081:8081"]
```

---

## config.toml changes

```toml
[global]
runtime_mode = "production"

[storage]
metadata_backend = "postgres"
```

---

## Model routing

Declare the TEI endpoint in a provider with `adapter = "huggingface_tei"`.
Add its deployed model identity and dimension under `model_routing.models`,
then bind it to `embedding` in the deployment profile. For separate entity
extraction, declare the GLiNER or spaCy endpoint and assign its model entry
to the profile’s `extract_entities` intent. See [model routing](../../DEVELOPMENT.md#model-routing).

## Storage changes in src/main.rs

Replace the dev stores with production equivalents:

```rust
// REMOVE:
let vector_store = Arc::new(LanceDbStore::new("data/devforge.lance").await?);

// ADD:
let db_url  = std::env::var("DATABASE_URL").expect("DATABASE_URL required");

let vector_store = Arc::new(PgVectorStore::new(&db_url, 768).await?);
```

Add imports:
```rust
use arcanum_vector::PgVectorStore;
```

---

## Environment variables

| Variable | Required | Description |
|---|---|---|
| `ARCANUM_AUTH_SECRET` | Yes | 32+ character secret for token signing |
| `DATABASE_URL` | Yes | `postgres://arcanum:password@localhost/arcanum` |
| `PORT` | No | Default: 8080 |

---

## Running

```bash
ARCANUM_AUTH_SECRET=your-secret \
DATABASE_URL=postgres://arcanum:changeme@localhost/arcanum \
./target/release/devforge-docs-assistant
```
