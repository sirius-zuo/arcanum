# Runbook Search

Search a warehouse runbook and return the matching passage with its source filename. This is the runnable application from the [custom application guide](../../CUSTOM_APPLICATION.md).

## Run locally

Use a stable Rust toolchain, a native build toolchain with `protoc`, Ollama, OpenSSL, curl, and jq. With Ollama running locally on port 11434, install the embedding model once:

```sh
ollama pull nomic-embed-text
```

From the repository root, start the host. The first run compiles the Rust dependencies and creates a signing secret and a collection-scoped token in `.local/` under this example.

```sh
./examples/runbook-search/run.sh
```

Once the host is listening on port 8080, run the client from the repository root in another terminal:

```sh
./examples/runbook-search/demo.sh
```

The client creates the `runbooks` collection, uploads [pickup.md](samples/pickup.md), waits for ingestion to succeed, and searches for “Where do I reschedule a pickup?” The result includes:

```text
[pickup.md]
# Missed warehouse pickup

Open Dispatch Desk, select the missed pickup, and choose Reschedule.
```

Pass a different question as a single argument, for example `./examples/runbook-search/demo.sh 'Who do I notify?'`. You can also edit the sample and rerun the client to index a revision. Stop the host with Ctrl-C. Restarting it from the launcher reuses the stores in `data/` and the saved signing secret.

The [configuration](config.toml) selects the embedding model and chunking strategy. The [Rust host](src/main.rs) registers a preprocessor for UTF-8 Markdown and plain text and wires the local stores.
