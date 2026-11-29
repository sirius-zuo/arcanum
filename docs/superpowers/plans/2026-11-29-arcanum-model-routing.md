# Configurable model routing across Arcanum implementation plan

> **For agentic workers:** Use `superpowers:executing-plans` for native execution or `superpowers:subagent-driven-development` for delegated execution. Track each checkbox. Follow the repository’s consolidated review and independent signoff rules.

**Goal** — Switch the provider or model for any existing model-backed role, or switch a complete deployment, by changing configuration and restarting the same binary.

**Architecture** — Core parses the provider catalog and selects a profile. Models constructs protocol clients. The engine binds each role once and gives the resulting clients and route metadata to workers, services, and hosts. All seven examples use that engine path.

**Tech stack** — Rust, Serde TOML/YAML, Tokio, existing Arcanum traits, reqwest, Axum, MCP, Redis-backed embedding cache, and existing storage backends.

**Approved design** — [Configurable model routing for Arcanum](../specs/2026-11-29-arcanum-model-routing-design.md). The operator’s subsequent cutover decision supersedes the compatibility and data-preservation clauses in that design. Apply the following rules when the two documents differ.

## Global constraints

- Ship one routing schema, `model_routing`. Delete the old model selectors, legacy resolvers, translation layers, example-local provider factories, and their obsolete tests and instructions. Callers and checked-in configs move together. Keep unrelated engine configuration, including batching, timeouts, verification budgets, and storage settings.
- An engine can intentionally have zero model roles. An embedding-only profile requires only its embedding provider. First-party applications that depend on models must reject a missing route before opening stores. Standalone MCP can still start in its current model-free mode.
- Selection order is an explicit builder selection, a nonempty `ARCANUM_MODEL_PROFILE`, then `model_routing.default_profile`. `ARCANUM_CONFIG_FILE` locates the file in first-party launchers. Credentials come from the environment variables named by the selected providers. Credentials never select a route.
- Existing traits for custom implementations, test doubles and embedding replicas remain active extension points. Their API can change. Delete superseded public methods and unused dependencies once their consumers are moved. Scope the dead-code sweep to model routing and its callers.
- Use fresh data for acceptance. Where an existing vector space is incompatible, rebuild the affected deployment from original sources. Do not build an importer, a dual-reader, a version translation, or a rollback index. Routine restarts for answer or judge changes reuse the current index.
- Native execution is recommended because each task consumes the preceding interface. At execution, start a dedicated implementation branch from the intended baseline. Inventory the pre-existing uncommitted Atlas/OpenAI changes before editing. Preserve useful adapter behavior and unrelated UI edits. Do not add a worktree unless requested.

## Review focus

| Failure an operator could encounter | Owning test |
| --- | --- |
| An inactive provider’s missing key blocks startup or triggers a network call | Task 2, `inactive_provider_is_never_constructed` |
| A bad config silently starts an example with its old provider or touches storage | Task 5, `invalid_route_leaves_workdir_untouched` |
| Two engines in one process accidentally share a selected profile | Task 3, `engine_profiles_are_isolated` |
| Same-width embeddings from different deployments collide in cache or mix through replicas | Task 4, `equal_width_different_space_isolated` |
| A request-level judge override is listed correctly but dispatched to the default | Task 6, `judge_switch_uses_selected_endpoint` |

## Delivery sequence and file ownership

Tasks 1–4 establish the shared path. Task 5 converts the launchers. Task 6 proves the cutover and removes any remaining obsolete paths. For each task, run the named regression before implementation, confirm the expected missing behavior, implement, then repeat the focused test. Treat the sequence as one release. Interim commits must never be deployed as a mixed configuration contract. Collect findings for a single integrated review.

### Task 1 — Define the profile contract in core

**Files** — Create `arcanum-core/src/model_routing.rs` and `arcanum-core/tests/model_routing.rs`. Update `arcanum-core/src/config.rs` and `arcanum-core/src/lib.rs`.

**Interface** — `ArcanumConfig.model_routing: Option<ModelRoutingConfig>`. Define `ModelRoutingConfig::select(&self, requested: Option<&str>, env_profile: Option<&str>) -> Result<SelectedProfile>`. The returned value owns the profile name, bindings, and public generator aliases. Define core’s ModelBinding as the model alias, model definition and referenced provider declaration, without credential values. Keep it free of clients and secret values. Expose a typed adapter enum and enrichment intent mapping for factories and consumers.

- [ ] Encode the approved TOML example and its YAML equivalent as fixtures. Assert equal resolved routes, shared catalog references, a valid embedding-only profile, and an unknown model ID preserved verbatim. Exercise all three selection levels. Reject an explicit unknown profile even when the default is valid.
- [ ] Validate aliases, reserved `llm`, missing references, empty IDs, default-generator and judge membership, positive dimensions and token limits, and intent overrides without a default enricher. Accept the six named enrichment intents and nonempty `custom:<name>` keys. Errors name the profile and field. Resolve structural references without reading credentials.
- [ ] Add the strict new routing section. Keep existing field definitions only while other crates still reference them. As the last consumer moves in Tasks 3 and 5, delete the corresponding old fields, types, and environment reads in `from_env` and `merged`. Update fixtures in the same commit as their consuming code. Preserve defaults for unrelated settings. At cutover, use schema validation to reject old routing syntax in an operator-supplied config, including a mixed old/new file. Do not ship an old-format parser.
- [ ] Run `cargo test -p arcanum-core --test model_routing`. The two formats and all selection and error cases must pass. Commit the core contract.

### Task 2 — Construct clients from catalog entries

**Files** — Create `arcanum-models/src/factory.rs` and `arcanum-models/tests/model_routing.rs`. Update `arcanum-models/src/lib.rs`, the existing adapter modules, and `arcanum-models/src/dispatcher.rs`. Reuse the existing retrieval-side cross-encoder in Task 3.

**Interface** — A resolved binding pairs a catalog entry with its provider declaration and intended use. Provide `ModelFactory::embedder(&self, binding: &ModelBinding) -> Result<Arc<dyn Embedder>>`, plus `enricher` and `generator` returning their respective trait objects. Use one capability table for preflight and construction.

- [ ] Add table-driven tests for all adapter/role combinations. OpenAI and Ollama cover embedding, enrichment and generation. Anthropic covers enrichment and generation. Mistral and LLM2Vec cover embedding and enrichment. TEI and BGE cover embedding. OpenAI-compatible covers generation. GLiNER and spaCy serve only `extract_entities`. Cross-encoder serves only reranking. Reject an entity-only adapter as the catch-all enricher.
- [ ] With recording HTTP fixtures, assert provider, path, model, and request options for representative protocols. For an unfamiliar OpenAI ID, exercise absent and configured reasoning effort and the completion-token limit. For endpoint-bound models, vary the endpoint and verify the request reaches the new service. Preserve working Ollama request semantics for explicitly selected local routes. Keep Atlas-specific prompt choices in Atlas.
- [ ] Implement factory construction and option validation. Require an explicit URL for local/custom endpoints. Use official defaults for hosted native adapters and allow the configured base URL to reach the actual client. Construct only referenced, non-displaced clients. In `inactive_provider_is_never_constructed`, assert zero credential lookups and zero requests for the inactive provider. Ensure errors and traces contain no secret values.
- [ ] Run `cargo test -p arcanum-models --test model_routing`. Keep required retry and streaming tests with their owning adapters when moving them out of Atlas. Commit the factory and adapter changes.

### Task 3 — Resolve once and wire every model-backed service

**Files** — Create `arcanum-engine/src/model_routing.rs` and `arcanum-engine/tests/model_routing.rs`. Modify `arcanum-engine/src/{engine,lib}.rs`, `arcanum-engine/src/services/{generate,verify}.rs`, and the existing dispatcher and reranker integration. Use `arcanum-eval/src/evaluator.rs` for the external evaluator contract.

**Interface** — Provide `ArcanumEngineBuilder::model_profile(self, name: impl Into<String>) -> Self` and a consuming `prepare_models(self) -> Result<PreparedEngineBuilder>`. Preparation validates routing, resolves active credentials and constructs model dependencies. It must precede any host-side store creation. Expose the storage builder methods and asynchronous build on the prepared builder. A normal library `build()` delegates to the same preparation once. Expose `ArcanumEngine::models(&self) -> &ResolvedModels` for redacted role metadata and the resolved enricher. Register custom clients before preparation.

- [ ] Write `engine_profiles_are_isolated`. Build two engines with different explicit profiles in one process, without editing global environment between builds. Assert independent request destinations. Test a custom injected client replacing one slot while another slot still needs the original provider. A fully displaced provider must require no key. Mark the injected route in metadata.
- [ ] Replace the generation and enrichment resolvers scattered through `engine.rs`. Bind workers, vector/ColBERT/RAPTOR queries, graph query planning, context rewriting, grounded generation, and verification to the resolved clients. Route default enrichment and every intent override through one dispatcher. Use the existing LLM or cross-encoder reranker when selected. Supply the dispatcher to host-constructed evaluators so `custom:faithfulness` reaches the configured model.
- [ ] Preserve each service’s genuine prerequisites and existing token/breaker behavior. Cover missing default or judge, a valid request override, and an unknown request alias. At the actual call boundary attach role/intent, provider, model identity and outcome to the existing request or operation trace. Exercise a failed call and verify no cross-provider fallback or sensitive payload is logged.
- [ ] Run `cargo test -p arcanum-engine --test model_routing`. Use recording clients to assert ingestion and graph planning agree on `extract_entities`, default enrichment still works, and LLM versus cross-encoder reranking uses the selected binding. Commit engine wiring and updated library fixtures.

### Task 4 — Protect vector-space identity and rebuild semantics

**Files** — Update `arcanum-models/src/{cache,router}.rs`, `arcanum-engine/src/model_routing.rs`, and `arcanum-engine/src/engine.rs`. Add coverage to the Task 2 and Task 3 routing tests.

**Interface** — Define a shared `EmbeddingIdentity` containing adapter, normalized logical deployment endpoint, exact model or pinned revision, and output dimension. Thread it into cache construction, replica validation, model metadata, and host collection initialization. An injected embedder can supply an identity explicitly.

- [ ] Add `equal_width_different_space_isolated`. Assert equal-width models or logical deployments get different cache keys, while credential rotation and alias renaming preserve keys. Verify stale source associations and invalidation cannot hit another space. Verify that replicas must describe the same vector space. An injected embedder without identity bypasses persistent caching.
- [ ] Validate batch cardinality and every vector’s width before indexing or caching the batch. Exercise a short second vector and assert zero writes. Use the resolved dimension for collection creation and the same identity for document and query embeddings. Keep operational concurrency, cache invalidation and model-call monitoring intact.
- [ ] Document the clean-rebuild procedure in `DEVELOPMENT.md`: identify the deployment and original sources, stop writers, provision a fresh database/index/cache namespace or clear only that deployment’s generated stores, initialize with the selected profile, re-ingest, and verify retrieval. Include both equal-width embedding-model changes and dimension changes. An ordinary text-model switch requires neither deletion nor re-ingestion. Use a disposable deployment for the rebuild test.
- [ ] Run `cargo test -p arcanum-models --test model_routing` and the new embedding-specific engine cases. Verify the new namespace requires no reads from old-format cache keys. Commit vector handling and rebuild instructions.

### Task 5 — Convert all launchers and delete application-local routing

**Files** — For each row below, change its `config.toml`, `src/main.rs`, relevant dependency/lock entries, and affected startup or operator instructions. Update `arcanum-mcp/src/main.rs` and `arcanum-mcp/tests/mcp_test.rs`. Atlas additionally owns `src/{settings,engine_setup,state,lib}.rs`, `src/demo/{mod,health}.rs`, its integration tests, and affected UI consumers of bootstrap metadata.

| Exact example directory under `examples/` | Model roles in its shipped profile |
| --- | --- |
| `canopy-product-search`, `devforge-docs-assistant`, `meridian-policy-finder` | Embedding only |
| `folio-library-search`, `helix-research-copilot`, `vantage-contract-intel` | Embedding and enrichment |
| `atlas-knowledge-hub` | OpenAI embedding, full-pipeline enrichment, answer generation and verification. A local setup is available only by selecting its profile. |

- [ ] For each example load `ARCANUM_CONFIG_FILE` or its working-directory `config.toml`, prepare model routes, then provision application stores. Remove `unwrap_or_default()` on config errors. Correct shipped TOML values exposed by strict loading so all seven real files parse. Standalone MCP loads an explicitly supplied path before opening SQLite and stays minimal if none was supplied. HTTP and embedded MCP share their host’s engine.
- [ ] In Atlas replace the per-provider bootstrap/health branches and generator-name heuristics with resolved metadata. Adapt the existing local launch instructions to use `ARCANUM_MODEL_PROFILE` and an ordinary provider credential variable. Probe only selected providers where supported. Report configured-only status when availability cannot be checked. Move necessary protocol behavior and tests to shared adapters. Delete the draft `src/model_profiles.rs`, its duplicate schema tests, and Atlas’s `ollama_generator.rs` and `ollama_shim.rs` once active protocol or prompt behavior is represented in its proper owner.
- [ ] Remove app-side model constants, `ATLAS_MODEL_PROVIDER`, `ATLAS_CHAT_MODEL`, `ATLAS_ENRICH_MODEL`, `OLLAMA_URL` routing overrides, and implicit selection based on key presence. Update active READMEs, BUILD instructions, example scripts and dependency manifests. The current OpenAI setup supplies its key through the configured credential variable and selects its model/profile in shared config.
- [ ] Include a negative parser test for mixed old/new config and a launch test with retired environment variables set, confirming they cannot override the selected profile. Add `invalid_route_leaves_workdir_untouched` and a missing-credential variant using a sentinel in a temporary deployment. Verify a bad startup leaves the sentinel intact and does not open/create stores or start workers. Boot every example from a disposable work directory with its actual checked-in config; check effective roles against the table. Use recording endpoints for model calls.
- [ ] Run `cargo test --manifest-path examples/atlas-knowledge-hub/Cargo.toml --test integration` and `cargo test -p arcanum-mcp --test mcp_test`. Check each other example via its own manifest because examples are excluded from the root workspace. Commit the first-party cutover.

### Task 6 — Prove switching on the wire and close the cutover

**Files** — Extend `arcanum-server/tests/api_test.rs`, `arcanum-mcp/tests/mcp_test.rs`, and `examples/atlas-knowledge-hub/tests/integration/{engine_setup,demo_basic,demo_ingest}.rs`. Use existing engine integration fixtures. Update `README.md`, `DEVELOPMENT.md`, and `EXAMPLES.md` where they describe routing.

- [ ] Implement `judge_switch_uses_selected_endpoint` using one executable and two configs/profiles. Capture actual requests for embedding, enrichment, answering and verifying. First route them all to the hosted fixture. Then change only the judge to the reviewer fixture and repeat with an unfamiliar model ID. Assert precisely which endpoint, ID, and trace changed. Exercise request-level overrides separately and show that the unchanged answer and embedding routes still receive their calls. Verify library, HTTP and MCP callers against the same config using their available operations.
- [ ] Run full Atlas acceptance in an isolated deployment with OpenAI selected and an instrumented unreachable Ollama endpoint. Load all ten samples, wait for terminal outcomes, count indexed chunks, ask a grounded question, verify its citations, and record the active roles, results, and zero Ollama calls/probes. For the embedding cutover exercise, initialize fresh storage and re-ingest from original samples. Never remove source corpora, credential files, or unrelated deployments.
- [ ] Sweep live source, manifests, tests, sample configs, UI labels, launch instructions, and scripts with `rg` for the deleted selectors, the draft `[atlas.model_profiles.*]` tables, displaced generator config, and example-side vendor constructors. Remove stranded modules, feature flags, direct dependencies and tests tied solely to the deleted paths. Retain adapter protocol identifiers, non-routing settings, valid test fixtures, and historical design documents. Document a one-role edit, whole-profile selection, library use, and the rebuild procedure.
- [ ] Review the combined diff once. Reuse focused test evidence. In one verification pass, run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked`, and affected workspace tests not already covered. Check excluded example manifests separately for compilation and formatting. If Atlas UI bindings changed, run its `npm run type-check`, `npm test`, and `npm run build`. Resolve in-scope findings together and rerun only affected checks.
- [ ] Obtain final independent signoff against the evidence table below. Record results, commands, and any genuine external blockers separately. Commit the acceptance coverage and cleanup.

## Acceptance and handoff

| Requested outcome | Evidence to collect during implementation |
| --- | --- |
| Project-wide configuration can switch a role or whole deployment without code edits | Same binary and recorded requests before/after the switch, TOML/YAML equivalence, selection precedence, and independent engine profiles |
| All supported consumers and adapters use the contract | Capability tests, intent/default/override routing, cache identity checks, all seven example boots, and library/HTTP/MCP probes |
| Former model-routing code is removed | Diff and reference sweep show a single parser/factory path per responsibility, no legacy selectors or translators, and no surviving example-specific vendor selection |
| Deployment can start clean and rebuild data as necessary | Fresh initialization, successful re-ingestion and retrieval, plus a judge-only switch that reuses the index |
| Atlas exercises the complete OpenAI pipeline | Ten successful terminal documents, positive indexed chunk count, cited answer and completed verification, recorded model destinations, zero Ollama traffic |

Completion of this document delivers the plan. Runtime verification and data rebuilds belong to implementation.
