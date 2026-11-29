# Configurable model routing for Arcanum

**Proposed design · November 29, 2026**

An operator can switch the model or provider used by an existing Arcanum role by editing deployment configuration and restarting the same executable. A library host can apply the same change by constructing a new engine from that configuration. An operator can change just the verification judge, give entity extraction its own provider, or select a complete local or hosted setup. All first-party applications use the same names, validation rules, and adapter implementations.

## Where the decision belongs

| Current behavior | Proposed owner |
| --- | --- |
| `arcanum-core` reads TOML and YAML. Embedding, five enrichment intent overrides, named generators, and the verification judge already have settings. | Extend `ArcanumConfig` with one optional `model_routing` section. Core owns the serializable schema and reference validation, with no HTTP client dependencies. |
| `arcanum-models` implements embedding, enrichment, and generation protocols. Some clients assume a model ID or output dimension. Atlas carries additional OpenAI and Ollama request behavior. | Each adapter declares its capabilities, validates its options, and constructs the existing trait clients. Keep wire-format quirks with the adapter. Model IDs, dimensions, and model-specific options come from configuration. |
| `ArcanumEngineBuilder` resolves generators by name, dispatches enrichment by intent, and accepts explicitly injected clients. Worker, retrieval, and context paths obtain their dependencies at different points. | Resolve the active profile once, before starting workers or changing stores. Pass its clients to all consumers. Expose read-only resolved metadata and trait handles to hosts that compose services such as evaluation outside the engine. |
| HTTP and embedded MCP handlers receive an engine. The standalone MCP binary builds a minimal engine. All seven example applications wire some model selection in their own startup. | Hosts choose a config file and continue to supply stores and application behavior. Transports call the engine. Examples and standalone MCP use the shared configuration path. Atlas health and its model picker read engine metadata. |

Two approaches fit the existing code. Extending each role’s existing settings independently is a small change for generation, but it leaves embedding and enrichment factories to each host and makes switching a group of roles error-prone. **Use a named model catalog and named profiles inside the shared config.** The catalog describes how to call a model. A profile assigns catalog entries to the jobs a deployment uses. This requires one migration and gives every host the same switching behavior.

## Operator contract

The following is a complete proposed routing section. A deployment may keep its storage, timeout, and pipeline settings in the same file. Model IDs here are examples from the current Atlas setup. The schema accepts an unfamiliar ID for any supported protocol.

```toml
[model_routing]
default_profile = "hosted"

[model_routing.providers.hosted_api]
adapter = "openai"
api_key_env = "OPENAI_API_KEY"

[model_routing.providers.reviewer_api]
adapter = "anthropic"
api_key_env = "ANTHROPIC_API_KEY"

[model_routing.models.search_vectors]
provider = "hosted_api"
model = "text-embedding-3-small"
dimension = 1536

[model_routing.models.fast_text]
provider = "hosted_api"
model = "gpt-6-luna"
reasoning_effort = "none"
max_output_tokens = 1024

[model_routing.models.independent_review]
provider = "reviewer_api"
model = "claude-sonnet-5-5"
max_output_tokens = 8192

[model_routing.profiles.hosted]
embedding = "search_vectors"
enrichment = "fast_text"
default_generator = "answer"
judge = "answer"

[model_routing.profiles.hosted.generators]
answer = "fast_text"

[model_routing.profiles.reviewed]
embedding = "search_vectors"
enrichment = "fast_text"
default_generator = "answer"
judge = "review"

[model_routing.profiles.reviewed.generators]
answer = "fast_text"
review = "independent_review"
```

- **Switch the judge and keep the answer model.** Select `ARCANUM_MODEL_PROFILE=reviewed` and restart. Only the second profile registers the Anthropic generator and requires its key. To change its model later, edit `independent_review.model`. To share the answer generator again, select `hosted`.
- **Switch one enrichment job.** Add `[model_routing.profiles.hosted.intents]` with `extract_entities = "independent_review"`. Graph query planning and ingestion both use that model for entity extraction. Other enrichment jobs still use `fast_text`. A catalog entry can serve several compatible roles. Editing that shared entry changes every reference to it. To isolate a change, create a separate entry and change one reference.
- **Run embedding alone.** A profile can contain just `embedding = "search_vectors"`. It enables no generators or judge and requires no text-model credentials. Declaring a provider or model in the catalog alone never activates it.
- **Change deployments.** A library host may select a profile explicitly on the builder, for example `.model_profile("reviewed")`. That per-engine selection takes precedence over a nonempty `ARCANUM_MODEL_PROFILE`, which takes precedence over the file’s `default_profile`. Two engines in one process can use different profiles without mutating the environment. An explicit missing profile fails startup. TOML and YAML use the same field names. Activation happens when an engine is constructed. Live reload, automatic provider failover, a control panel, and prompts or tools for new agents are outside this refactor.

## Role and adapter semantics

| Selector inside a profile | Consumers and behavior |
| --- | --- |
| `embedding` | Ingestion, document and query embeddings, and embedding-based retrievers use the same vector space. Pass the resolved identity and dimension to caches, collection initialization, and monitoring. Keep builder-supplied replica and parallelism support. Replicas must serve the same model revision in the same vector space. |
| `enrichment` and `intents` | A default text enricher plus optional overrides for `context_prefix`, `extract_entities`, `summarize`, `caption`, `rewrite_query`, `rerank`, and quoted `custom:<name>` keys. Unmapped intents use the default. Overrides require a default. This covers conversation rewriting, graph planning, and custom metrics in `arcanum-eval`, including faithfulness. The verification judge is a separate generation role. |
| `generators`, `default_generator`, `judge` | Map public request aliases to catalog entries. A nonempty generator map requires a default alias. A judge is optional and must name a registered alias. Existing request-level generator and judge selectors take precedence for their request. Return an error on an unknown alias. Preserve existing service prerequisites and output-token ceilings. |
| `reranker` | Optional model-backed retrieval reranking. Use the reserved value `llm` to build the existing LLM reranker against the resolved enrichment dispatcher, or a catalog entry backed by the cross-encoder endpoint. Reserve `llm` from catalog entry names. Omitting the role preserves the host’s current reranking behavior. Local score sorting and passthrough need no model catalog entry. |

Support the capabilities already present in the project. OpenAI and Ollama handle embedding, enrichment, and generation. Anthropic handles enrichment and generation. Mistral handles embedding and enrichment through its native adapter. The OpenAI-compatible generation adapter accepts endpoints speaking that protocol. Hugging Face TEI and BGE handle embedding. LLM2Vec handles embedding and enrichment. GLiNER and spaCy handle entity extraction only. Cross-encoder reranking uses the existing retrieval adapter. The engine can compose that adapter without introducing a dependency from core to retrieval.

Use the adapter names `openai`, `ollama`, `anthropic`, `mistral`, `openai_compatible`, `huggingface_tei`, `bge`, `llm2vec`, `gliner`, `spacy`, and `cross_encoder`. A provider declaration carries the adapter, its service `base_url` if needed, and an `api_key_env` reference if required. Local and custom services require an explicit endpoint. Hosted native adapters default to their official endpoints. Respect existing endpoint path conventions for each protocol. Credentials are resolved only for active clients and are excluded from diagnostics.

For APIs with request-level model selection, `model` is the upstream ID. For endpoint-bound services, select the deployment with `base_url` and use `model` as its operator-supplied identity. Editing that label alone cannot change the weights served there. Embedding bindings require a positive `dimension` consistent with returned vectors. Generator bindings require a positive `max_output_tokens`. Text request options such as OpenAI `reasoning_effort` are passed only on supported calls. Omission leaves the option out. Protocol formatting and token-limit field selection must work with unknown model IDs. A newly available model on an existing protocol needs only configuration. A genuinely new protocol or agent workflow needs an adapter or workflow implementation once.

## Integration and migration

1. **Existing deployments and library callers.** Without `model_routing`, retain legacy config resolution, environment behavior, and explicit builder injection. With a profile, its routes take precedence over legacy model selectors and generator catalogs. Continue honoring non-routing settings such as timeouts, batch size, and budgets. A malformed explicit profile fails before legacy fallback or destructive startup work. A shared config contains no global default that silently starts a paid service.
2. **Custom clients.** Keep existing builder methods available. An explicitly injected default embedder, enricher, reranker, or named generator takes precedence for its corresponding slot. An injected named enricher can supply an intent binding under its registered name. An injected replacement satisfies that slot without reading a displaced client’s key. Other references to the same catalog model still resolve normally. Retain service-level validation and mark an injected implementation as such in route metadata. First-party applications use the configuration path for standard adapters.
3. **First-party applications.** Migrate the seven example configs and launchers. Canopy, DevForge, and Meridian use embedding. Folio, Helix, and Vantage also use enrichment. Atlas exercises the full pipeline, model picker, generator and judge selection, and health probes. Its OpenAI setup explicitly selects OpenAI, with zero Ollama clients or probes. Preserve public generator aliases and the current example-specific model behavior in migration profiles. Keep Atlas’s existing Ollama request compatibility available when a local profile is explicitly selected. Put protocol behavior in shared adapters and keep example-specific prompt policy scoped to Atlas.
4. **Launch compatibility.** Ship the per-example legacy model choices in configuration. For example launches without the new routing section, retain existing environment conventions through a compatibility translation at startup. For migrated Atlas stock configs, precedence is `ARCANUM_MODEL_PROFILE`, then legacy `ATLAS_MODEL_PROVIDER`, then the file default. Preserve the current OpenAI launcher’s `ATLAS_CHAT_MODEL` and `ATLAS_ENRICH_MODEL` overrides for its compatibility profile, including enrichment following chat when previously coupled. Preserve the local example `OLLAMA_URL` override when an Ollama compatibility profile is active. A custom profile uses only shared selectors and its declared credential references. Credentials alone never change an explicit profile’s routes.
5. **Server, MCP, and other callers.** HTTP and MCP use the host engine, including the same request-alias validation. The standalone MCP executable accepts an explicit `ARCANUM_CONFIG_FILE` (TOML or YAML) and uses the shared loader before opening storage. Without a file it keeps its current minimal startup. Selecting a model does not provision a vector store or enable a service that lacks its existing prerequisites. The workspace has no separate general-purpose CLI to migrate. For downstream embedders, document one engine construction example and how a host-created evaluator reuses the resolved enricher.
6. **Operate a switch.** Before starting workers or changing data, reject invalid active references, incompatible roles or options, missing active credentials, or invalid dimensions and budgets. Report the profile, role, and config field. Use resolved metadata for bootstrap and existing health checks. On a model-call trace record the effective role or intent, provider, model or endpoint identity, and result, correlated to the existing request or ingestion operation. Keep prompts and credentials out of these attributes.
7. **Existing vectors.** An answer, judge, or enrichment change needs no vector rebuild. Changing the embedding model or vector space requires a separate index and re-ingestion even when dimensions match. Namespace persistent caches by adapter, normalized logical deployment endpoint, model ID or pinned revision, and vector dimension. Exclude aliases and credentials, so renaming a route or rotating its key retains cache compatibility. For an endpoint behind a load balancer, all replicas must serve that same revision. An injected embedder must supply its own identity to reuse a persistent cache. Otherwise bypass that cache. Validate returned dimensions before writes and respect existing collection dimension checks. Document preserving the old index for rollback. Automated index migration or a new storage metadata subsystem is a separate project.

## Evidence required from implementation

| Requirement | Verification |
| --- | --- |
| Switch without code changes | Run the same executable twice with the two sample profiles against recording test endpoints. In the first run every model call goes to the hosted endpoint. In the second only verification goes to the reviewer. Change the reviewer ID to an unfamiliar value and verify the outgoing request contains it. |
| Cover project entry points | Exercise library-built, HTTP-served, and MCP-served engines with the same config. Compare resolved routes and exercise a real model call wherever the service prerequisites exist. Start all seven examples with their migrated configs. Check their active roles and that ordinary startup no longer constructs vendor clients in each app. |
| Route each class of work | Observe document and query embeddings, one overridden ingestion and graph-planning intent, a default enrichment call, a custom evaluation intent, generation, verification, and optional model-backed reranking. Check per-request selection and the corresponding trace against the actual client call. |
| Preserve partial and legacy setups | Start an embedding-only profile with inactive credentials unset, a pre-profile deployment, a library host with injected clients, and standalone MCP without a config file. Build two engines in the same process with different explicit profiles. Exercise a TOML/YAML equivalent pair and the Atlas legacy OpenAI launcher. |
| Detect a bad switch | Supply an unknown profile, invalid judge, entity-only adapter as default enricher, missing active key, and mismatched vector length. Startup configuration errors identify the failing field before side effects. A bad vector batch is rejected before writing it. |
| Verify Atlas as a consumer | With Ollama unreachable and no requests to it, load ten sample documents using the full OpenAI pipeline, obtain indexed chunks, a cited answer, and a completed verification. This complements the framework and other-host checks above. |

The shared schema, role semantics, precedence, and compatibility behavior are the proposed public contract. Rust type names, internal module layout, and test fixture structure are implementation choices.
