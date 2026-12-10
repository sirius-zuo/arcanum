# Build a runbook search application with Arcanum

Build a local service that answers “Where do I reschedule a pickup?” by returning the relevant passage from an operations runbook. You will create a Rust binary, configure a local embedding model, ingest a Markdown file, and query it from a client. The same service can back a browser UI, an internal tool, or a CLI.

To run the finished application directly from this checkout, use the [runbook search example](examples/runbook-search/README.md).

The application owns the collection name, credentials, storage locations, and presentation of results. Arcanum runs the application’s preprocessor, chunks the resulting text, and handles embedding, indexing, and retrieval. The first version needs only an embedding model. A text-generation model becomes useful when the product needs a composed answer with citations.

If your team already runs an Arcanum host with vector ingestion enabled, start at step 4. Use its base URL, a token scoped to your collection, and that collection ID in the upload and search requests. The client can be written in any language that supports HTTP and JSON.

## 1. Create the application crate

Use a checkout of this repository named `arcanum`, a stable Rust toolchain with Cargo, a native build toolchain and `protoc`. The walkthrough also uses Ollama, OpenSSL, curl and jq. Create a sibling project from the directory **containing** the checkout.

```sh
cargo new --bin --edition 2021 runbook-search
cd runbook-search
```

Replace `Cargo.toml` with the following. The relative paths assume that `arcanum/` and `runbook-search/` are siblings. Keeping the Arcanum crates on one checkout gives the host and storage adapters the same trait definitions.

```toml
[package]
name = "runbook-search"
version = "0.1.0"
edition = "2021"

[dependencies]
anyhow = "1"
async-trait = "0.1"
axum = "0.7"
tokio = { version = "1", features = ["full"] }
arcanum-core = { path = "../arcanum/arcanum-core" }
arcanum-engine = { path = "../arcanum/arcanum-engine" }
arcanum-ingestion = { path = "../arcanum/arcanum-ingestion" }
arcanum-server = { path = "../arcanum/arcanum-server" }
arcanum-vector = { path = "../arcanum/arcanum-vector" }
```

Keep `.local/` (development credentials) and `data/` (indexed documents and databases) in the application's `.gitignore`.

## 2. Configure the model and the documents

Start Ollama locally (use `ollama serve` if it is installed as a CLI), then run `ollama pull nomic-embed-text` once. Save the following as `config.toml` in the application directory. The profile selects the same 768-dimensional model for document and query embeddings. The `structure` chunker suits runbooks because it keeps fenced code blocks together.

```toml
[model_routing]
default_profile = "local"

[model_routing.providers.ollama]
adapter = "ollama"
base_url = "http://127.0.0.1:11434"

[model_routing.models.runbook_embedding]
provider = "ollama"
model = "nomic-embed-text"
dimension = 768

[model_routing.profiles.local]
embedding = "runbook_embedding"

[retrieval]
orchestration_mode = "Static"
top_k = 5

[ingestion]
worker_pool_size = 2
queue_capacity = 100

[ingestion.chunking.vector]
strategy = "structure"
params = { max_chunk_chars = 1200 }
```

## 3. Wire the engine into an HTTP host

Replace `src/main.rs` with the following. The `issue-key` command creates a signed credential for the `runbooks` collection. Starting the binary without arguments serves the API on loopback. Both commands read the same signing secret.

```rust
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
```

`prepare_models()` resolves the profile before opening storage. The vector store holds searchable passages and embeddings. The version store tracks which version of each source is active. Snapshots preserve the original content. The operation database holds upload status across restarts, and the payload store stages submitted bytes for workers. Keep the application working directory stable so these relative paths continue to point at the same data.

Build and start the host in one terminal. The first build compiles LanceDB and its dependencies. Generate the secret once per development installation and reuse it across restarts.

```sh
cargo build
umask 077
mkdir -p .local
test -s .local/signing-secret || openssl rand -hex 32 > .local/signing-secret
export ARCANUM_AUTH_SECRET="$(cat .local/signing-secret)"
./target/debug/runbook-search issue-key > .local/token
./target/debug/runbook-search
```

## 4. Upload a runbook and follow it to completion

Open a second terminal in `runbook-search/`. The following commands use a POSIX-compatible shell. The first request should return `{"status":"alive"}`. The collection creation returns HTTP 201 on a fresh installation and 409 if you already created it.

```sh
BASE=http://127.0.0.1:8080
AUTH="Authorization: Bearer $(cat .local/token)"
curl -fsS "$BASE/health"
curl -sS -o /dev/null -w '%{http_code}\n' -X POST -H "$AUTH" \
  "$BASE/api/v1/vector/collections/runbooks"

cat > pickup.md <<'RUNBOOK'
# Missed warehouse pickup

Open Dispatch Desk, select the missed pickup, and choose Reschedule.
Enter the next available loading window and notify the shift lead.
RUNBOOK

OP=$(curl -fsS -H "$AUTH" -H 'Content-Type: application/octet-stream' \
  --data-binary @pickup.md \
  "$BASE/api/v1/upload?collection_id=runbooks&filename=pickup.md&pipeline=standard" \
  | jq -er '.operation_id')
```

The host registers the UTF-8 validator as the default preprocessor. It preserves the original Markdown for chunking. The loader receives the file bytes and a MIME hint derived from `filename`. Here the filename also identifies the logical source within the collection. Keep it stable when uploading a revision. If two departments both call their document `pickup.md`, give them distinct source names or collections.

An upload receipt means the request was accepted. Keep its operation ID so the client can resume polling after a page refresh. Run this bounded check before searching.

```sh
wait_for_runbook() {
  attempt=0
  while [ "$attempt" -lt 60 ]; do
    operation=$(curl -fsS --max-time 5 -H "$AUTH" \
      "$BASE/api/v1/ingestion-operations/$OP") || return 1
    case "$(printf '%s' "$operation" | jq -r '.status')" in
      Succeeded)
        printf '%s\n' "$operation" | jq '.terminal_report | {outcome, content_uri}'
        return 0 ;;
      Failed)
        printf '%s\n' "$operation" | jq '.terminal_report.error' >&2
        return 1 ;;
      Accepted|Running) sleep 1 ;;
      *) printf 'Unexpected operation response\n' >&2; return 1 ;;
    esac
    attempt=$((attempt + 1))
  done
  printf 'Still pending. Resume polling operation %s.\n' "$OP" >&2
  return 1
}
wait_for_runbook
```

For the first upload, expect `Ingested` and a version-specific `content_uri`. Replaying the identical upload can return the original operation ID and report. A separate operation that reaches document deduplication can report `Unchanged`. Both are successful outcomes. In a UI, display a pending state until the operation reaches `Succeeded` or `Failed`.

## 5. Build the search interaction

The client controls the query text and the number of passages to display. This shell function is a minimal runbook client. It safely encodes user input as JSON and selects just the fields an operator needs.

```sh
find_runbook() {
  request=$(jq -n --arg query "$1" '{query: $query, collection_id: "runbooks", top_k: 3}') || return 1
  results=$(curl -fsS -H "$AUTH" -H 'Content-Type: application/json' \
    --data-binary "$request" "$BASE/api/v1/search") || return 1
  printf '%s\n' "$results" |
    jq -r '.chunks[] | .indexed_chunk.chunk | "[\(.provenance.source_uri)]\n\(.text)\n"'
}
find_runbook 'Where do I reschedule a pickup?'
```

The result should name `pickup.md` and include “Open Dispatch Desk”. In a browser UI, render the passage as text and use its source identifier to open the corresponding document in your application. An empty `chunks` array is a valid empty search result. Handle a non-success HTTP response as a request error. A TypeScript implementation of the search request and response types is available in the [Devforge search client](examples/devforge-docs-assistant/ui/src/api/search.ts).

To check that the application serves your own corpus, add a second runbook with a distinct procedure, submit it under a different filename, and search for that procedure. For a restart check, stop and restart the Rust host from the same directory, fetch the completed operation by ID, then repeat the search. Together these checks exercise both the operation database and the vector index.

## 6. Adapt the application to your domain

| Product requirement | Change to make | How to check it |
| --- | --- | --- |
| Import a proprietary text format | Implement `arcanum_core::traits::Preprocessor` as `RunbookText` does. Convert supported input to UTF-8 text and preserve the document ID and source URI. Register it under `default` or select its registered name in the collection's configuration. | Ingest one representative file and search for text that only appears after conversion. For a custom filename extension, handle the upload route's `application/octet-stream` fallback or supply an explicit MIME hint through the Rust ingestion API. |
| Import PDFs or office documents | Use an `[ingestion.docling.backend]` configuration and remove the sample's `register_preprocessor("default", ...)` call. A builder registration with that name overrides the configured Docling preprocessor. | Follow an operation for a small document to completion and inspect the extracted passage. See the [Docling setup](DEVELOPMENT.md#7-choosing-a-preprocessor-backend). |
| Search by exact part or error codes | Attach a `Bm25Index` with `.bm25_index(...)` and a chunk registry with `.chunk_metadata_store(...)`. Choose `ParallelFusion` to combine lexical and vector results, then ingest the documents into both indexes. | Use one query containing the exact code and one paraphrase. Inspect each hit's `strategy` and text. The [Atlas engine setup](examples/atlas-knowledge-hub/src/engine_setup.rs) shows both adapters. |
| Find relationships across documents or summarize a long manual | For relationships, attach a graph store and use the `graph` pipeline. For hierarchical summaries, attach a tree store and use the `raptor` pipeline. Both need a chunk registry and an enrichment model. Use a retrieval mode that can select those strategies, such as `ParallelFusion`. | Ingest a document with a known relationship or hierarchy, then query it. The [example catalog](EXAMPLES.md) pairs domain questions with ingestion templates and retrieval modes. |
| Produce an answer with citations | Attach a chunk registry before ingestion. Use `POST /api/v1/context` for numbered passages to send to your own model. For Arcanum-generated answers, configure a generator alias and default on the active model profile, then call `POST /api/v1/generate`. Add a judge alias for `POST /api/v1/verify`. | Verify the answer against the same passages used for generation. Return the cited passage alongside the answer. See the [Atlas model profiles](examples/atlas-knowledge-hub/config.toml) and [answer and verification examples](README.md#verify-a-generate-answer). |
| Serve several teams | Map each authenticated application user to allowed collection IDs on the server. Issue scoped credentials there. Keep the signing secret and key issuance code in the host. Expose only the routes your client needs. | Search a permitted collection, then request search on an out-of-scope collection with the same key and check for HTTP 403. |
| Change the embedding model | Select the new model and dimension in a new profile. Index the corpus into a fresh collection, then switch ingestion and search together. Even equal-dimensional models may encode text into different vector spaces. | Run the same representative queries against both indexes before switching readers. See the [embedding migration procedure](DEVELOPMENT.md#rebuild-for-an-embedding-change). |

If a Rust application already owns the request loop, it can keep the same engine and call `engine.ingestion.ingest(...)` and `engine.retrieval.search(...)` directly. Authenticate the caller and authorize ingestion for the target collection before calling the ingestion service, which accepts a user ID for attribution. The HTTP handlers show how to translate claims, collection, query, and result into service calls. [HTTP handler implementations](arcanum-server/src/routes/api.rs)

## Diagnosing a first run

| Symptom | What to inspect |
| --- | --- |
| The process exits before listening | Read the startup error. Check the working directory for `config.toml`, the signing secret length, the profile's model aliases, and write access to `data/`. |
| The server is alive but the upload fails | Read `terminal_report.error` from the operation. Check for a registered preprocessor, a supported UTF-8 input, and a reachable embedding provider with the selected model installed. The health route only confirms HTTP liveness. |
| Search returns no passages | Confirm the upload succeeded and both calls used `runbooks`. Query a distinctive phrase from the uploaded file. Check that ingestion and search use the same model and data directory. |
| Search returns 401 or 403 | For 401, check the bearer token and whether the running host uses the secret that signed it. For 403, compare the requested collection ID with the key's allowed collections. |
| A local demo works until restart | Check that both runs opened the same `data/` directory. A persistent version store, vector index, and operation database serve different reads. When adding a chunk registry for citations, give that store the same persistence policy. |

For broader backend and deployment choices, continue with the [development reference](DEVELOPMENT.md). For complete applications with UIs, browse the [example catalog](EXAMPLES.md).
