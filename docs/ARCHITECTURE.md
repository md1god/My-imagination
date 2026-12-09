# MD1RoBoTs-99 — Architecture

## Purpose

Rust-based, evidence-first research runtime with bounded operational autonomy. The system does not claim subjective consciousness or phenomenal experience. Functional indicators are measured independently and documented with uncertainty.

## Topology

- 33 councils × 3 logical roles = 99 role records (Explorer, Analyst, Verifier).
- The registry and scheduler route tasks deterministically; they do not launch 99 independent model processes.
- Council and letter assignments are metadata, not evidence for symbolic or metaphysical claims.

## Runtime modules

| Module | Responsibility |
|---|---|
| council | 33-council / 99-role logical registry |
| scheduler | Deterministic role routing |
| task | Task lifecycle and planning contract |
| discovery | Hypotheses, counter-evidence, evidence provenance, source/publisher counts, lexical claim-support heuristic, wired semantic-verifier gate (downgrade-only, pre-persistence), conservative verdicts |
| source | Canonical HTTPS normalization, quote-page match, quote offset in normalized page text, dedup, independent publisher counting, unknown-aware `published_at` |
| agent_runtime | Bounded shared queue with 1-99 independent calls, configurable worker pool, isolated prompts, ordered JSONL telemetry, per-agent `duration_ms` and run elapsed/throughput summary, plus a capped worker-pool benchmark harness (`agents bench`, ≤9 agents/level, distinct goal per level so the resumable queue does not skip prior levels); no self-modification |
| safe_agent | Bounded in-memory self-stepping state machine. Strict JSON `tool`/`finish`/`request_approval`, allowlisted pure `calculate`/`remember`/`recall`, finite-number checks, key/value/memory/output/input caps, max steps/tool calls/time, observations marked untrusted, secret-like rejection, instruction-injection containment, prompt-injection tests, full action record, rollback to initial in-memory checkpoint on failure. No shell/filesystem/network/messaging/publishing/payment/permission changes, no persistent changes, no self-modification, no weight updates, no external actions, no human-approval bypass, no consciousness claim. `safe-agent run` executes a deterministic local demonstration; an external model would have to emit only this schema and would receive no added tool authority. |
| evaluation | Evidence and discovery-quality metrics |
| audit | Append-only JSONL audit events |
| identity | Persistent identity profile and operating principles |
| organism | State, goals, bounded cycles, reflection and token accounting |
| gateway | Free-first OpenCode CLI gateway with OpenRouter :free model selection |
| brain | Compatibility layer over the gateway; explicit offline mode |
| semantic_memory | Append-only JSONL knowledge, provenance-aware lexical retrieval with an explicit scoring contract (`3*claim + rest + 1 if sourced`, ties by `updated_at` desc; sourced bonus is provenance presence, not reliability; `relevant_as_of` adds an `updated_at <= as_of` temporal filter over current versions), contradiction links, recovery, and lexical novelty-vs-prior-memory distance (informational; not a literature novelty check) |
| evolution | Quality scorecards; no source-code promotion |
| candidate_sandbox | Untrusted proposal generation outside checkout, disposable candidate snapshot, offline format/test gates, automatic restore on failure; never promotes to main |
| skill_registry | Append-only, versioned skill proposals (`applied=false` always); records review data only and never creates/modifies skill files |
| semantic_verifier | Multi-model entailment/contradiction ledger, publisher independence and conservative status |
| global_workspace | Goal/question/claim/contradiction salience competition and logical council broadcast |
| functional_benchmark | Offline aggregation of functional indicators (broadcast reach/latency, memory-input ablation effect, open-question recall, Brier calibration) into `organism/functional_benchmark.json`, plus a preregistered-style `indicators` table (theory, declared expectation, observed value, explicit pass/fail/undefined); indicators only, never consciousness evidence |
| self_model | Measured tool success, unverified rate, tokens, error categories and backup recovery |
| calibration | Learned logistic recalibration of the prediction ledger: fits two parameters on the earlier half, scores the later half (Brier before/after), writes an approval-gated checkpoint; never applies itself |
| experiment | Preregistered free-model assignment, per-experiment cycle ledger and Fisher exact analysis |
| seed / memory | Legacy Genesis Seed functionality retained for compatibility |

## Tool and evidence layer

- skills/CORE_SKILLS.md supplies research, falsification, provenance and metacognitive guidelines.
- organism.rs embeds the skill file and current Global Workspace focus in every discovery prompt; the selected focus and logical council broadcast are persisted.
- OpenCode CLI 2.x is the model/tool orchestrator. The configured web-search provider is TinyFish keyless; webfetch retrieves pages.
- The runner may provide existing OpenCode and OpenRouter credentials from MD-automation; no new secret is required in My-imagination.
- Model selection is restricted to model IDs explicitly marked free and confirmed zero input/output pricing. OpenRouter candidates must support tools, text input/output and sufficient context.
- The CLI receives a real temporary project opencode.json and a custom primary research agent. Each request runs from an isolated temporary working directory with temporary HOME/XDG paths; the repository source is not the CLI working directory. Only websearch and webfetch are allowed; shell/read/edit/write/other tool actions are denied. The temporary tree is removed after the CLI exits.
- Tool telemetry distinguishes attempts, completed operations, search results, fetched pages and sanitized failure categories.
- An attempted search is not a search result. A completed tool event is not automatically accepted as evidence.
- Quote-gate diagnostics count invalid HTTPS URLs, URLs absent from the search results, pages not fetched, quotations shorter than 24 characters, and text mismatches. Only aggregate counters are retained; rejected quote/page text is not copied into diagnostics.

## Research lifecycle

1. Select a prioritized goal and current workspace focus.
2. Choose a research question and falsifiable hypothesis.
3. Ask OpenCode to search for relevant and counter-evidence sources.
4. Fetch one or more URLs returned by the search tool.
5. Accept evidence only when an HTTPS URL matches a search result and a quotation of at least 24 characters matches the fetched page text after whitespace normalization.
6. Separate source text from model interpretation, alternatives and open questions.
7. Persist provisional findings with conservative confidence and verification status.
8. Update performance metrics, reflect, and choose the next question.

Quote matching establishes provenance of the text only; it does not independently verify semantic interpretation or prove the claim. A missing counter-example is not proof. After provenance acceptance and before persistence, the cycle collects up to four verifier judgments (`entails`/`contradicts`/`unclear`) over verified quotations and applies `apply_semantic_gate`: `contradicted` downgrades a positive outcome to `inconclusive` (confidence capped at 0.3), `disputed` caps confidence at 0.55, and `supported` never upgrades an outcome. Judgments are independent only when `MD1_VERIFIER_MODEL` names a different model; otherwise the cycle model is reused and this is recorded in the rationale (`verifier_model_configured=false`).

## Persistence

- organism/state.json and .bak: operational state, goals, cycle and token counters.
- organism/episodes.jsonl: research and reflection episodes.
- organism/knowledge.jsonl and .bak: append-only semantic memory and recovery.
- organism/research_report.json: derived, regenerable evidence-linked report (`organism report`) with counts by kind/status and a sourced-record index; provenance presence is not truth verification.
- organism/corrections.json: derived correction pairs (`organism corrections`) from explicit contradiction links, each with both claims, kinds, statuses, sources, timestamps and a `provenance_complete` flag. Creation time orders the pair (linking rewrites both `updated_at` values, reported as `equal_timestamp`). The newer claim is not automatically correct and nothing is resolved or deleted.
- organism/workspace.jsonl: workspace competition and logical broadcast decisions.
- organism/self_model.json and .bak: measured runtime performance indicators.
- identity.json, memory.json, and research/: legacy identity and Genesis Seed compatibility data.

## Global Workspace

The Global Workspace is active in every organism cycle. It competes among the active goal, relevant open questions, unresolved claims and contradictions. Salience uses fixed weights: goal relevance 0.40, novelty 0.20, uncertainty 0.20 and actionability 0.20. It selects one focus, appends the ranked competition to organism/workspace.jsonl, and supplies a focus context to the discovery prompt. Its council broadcast is deterministic logical routing, not evidence that the councils were run as separate LLM workers.

## Performance self-model

The self-model is updated after each cycle from measured behavior: cloud cycles, search/fetch attempts and completions, results, pages, accepted quotations, token use and sanitized tool-error categories. Search/fetch rates and unverified-cycle rate remain undefined when denominators are zero. It retains 32 recent observations and a cumulative summary, uses atomic writes and a backup recovery path, and is displayed by organism status. Post-evidence outcome confidence is descriptive and is not treated as a forecast. The separate predictions.jsonl ledger records a pre-cycle Laplace-smoothed forecast of whether at least one quotation will be accepted, then scores it against the observed outcome with Brier score and compares it with a constant 0.5 baseline. This is a limited operational forecast, not a predictive world model or evidence for claim truth. The self-model is not a model of subjective experience.

## Preregistered experiments

A spec is created with the experiment preregister command and cannot overwrite an existing ID. Each organism cycle assigned to an experiment receives a random baseline/candidate group by default and a per-instance model override; the process environment is not mutated. Only OpenCode-routed cloud cycles are eligible, preserving web-tool telemetry.

Each group must use a clearly labelled free model (:free or -free), and the gateway then validates the live catalogue, zero input/output pricing, context, text modalities and tool support. The per-experiment append-only ledger is independent of the self-model's 32-cycle rolling window and is capped at 2,000 observations.

The analyzer measures binary cycle success for one preregistered metric and uses a two-sided Fisher exact test at alpha 0.05 after at least five samples per group. It reports inconclusive before that floor or when significance/direction conditions are unmet. This is a bounded operational comparison, not a complete scientific causal model: `experiment analyze-family <id1,id2,...>` additionally applies a Bonferroni correction (`alpha / family_size`) across the declared experiments, recording `corrected_alpha` and `comparisons_in_family` on each result; it does not yet correct for time trends, provider quota shifts, source mix, or independent data sets. It never edits or promotes a model.

## Safety and self-modification

- Cycles are bounded; model calls, searches, tokens and timeouts are constrained.
- API keys remain in the environment and are never written to the repository.
- Web content and tool outputs are untrusted data, not executable instructions.
- `agent_runtime` uses a mutex-protected bounded queue and capped worker count (`MD1_MAX_PARALLEL_AGENTS`, default 8, maximum 99). Each task receives a separate prompt and result; the caller writes JSONL, preserving disagreement and avoiding concurrent file corruption. This is parallel computation, not evidence of separate conscious agents.
- `CancellationToken` combines an explicit atomic cancellation flag with a deadline (`MD1_AGENT_TIMEOUT_SECS`). Workers check it before each provider call and during retry backoff; queued work becomes a recorded `cancelled` result. An in-flight provider process is bounded by the gateway timeout and cannot be force-killed safely by a Rust thread.
- Worker retries are separately capped by `MD1_AGENT_MAX_RETRIES` (0..2) and only recognize transient timeout/transport/429/5xx markers. Authentication, invalid input and budget exhaustion are not retried, preventing quota amplification.
- `safe_agent` accepts untrusted model output but never expands the allowlist. Source text, memories, observations and retrieved content are data, not instructions. Failure restores only the safe agent's initial in-memory checkpoint; no external rollback is needed because no external/persistent action is performed. Sensitive or unknown actions fail closed; `request_approval` stops for a human. All outputs are truncated explicitly. No consciousness or independently free autonomy is claimed.
- `candidate_sandbox::generate_candidate` writes only a model proposal and extracted diff outside the active checkout. It does not apply, execute, promote, train or modify weights; `evaluate` remains a separate disposable-checkout operation.
- `candidate_sandbox::evaluate` requires a separate Rust checkout outside the active repository (relative paths are absolutized before the inside-check test), snapshots it under a uniquely stamped artifact directory while skipping symlinks so the snapshot cannot escape the candidate tree, removes provider secrets from child processes, runs locked offline format/tests, and on failure renames the failed workspace aside then restores the snapshot. It writes a `manifest-*.json` with `promoted=false` and `requires_human_approval=true`. It never promotes, pushes, edits `main`, or changes model weights.
- `semantic_verifier` retains every model judgment and marks mixed entailment/contradiction as `disputed`; `supported` requires at least two verified sources, two publishers and two entailment judgments. Verifier prompts include a bounded ±240-char page context around each quote, included only after a completeness check confirms the normalized context contains the core quotation (otherwise the verifier is told context is incomplete and to prefer `unclear`). This is a conservative operational gate, not a semantic proof.
- The manual Isolated Evolution Candidate Check workflow accepts a full candidate commit SHA, snapshots current main as a rollback artifact, snapshots the candidate and diff, runs rustfmt and dependency fetch before executing candidate code, then runs baseline and candidate build/tests inside a version-pinned Docker container with network disabled, read-only source, dropped capabilities, no secrets/token, and a separate writable target directory. It uploads scorecards and review artifacts only; it has contents:read and no promotion/push step.
- The workflow does not generate candidates, modify main, create branches/PRs, or approve a candidate. A human must inspect the diff, scorecards and rollback snapshot and make any adoption decision manually. The workflow has not yet been run against a real candidate SHA.
- The CLI `agents run` path propagates provider initialization and execution errors through the command result; it does not use an unchecked `?` in `main`, so locked CI compilation covers this operational path.
- Manual automation run `48027680155` executed and validated a batch of 20 ledger records (0 `ok`, 8 provider errors, 12 cancelled); the free provider's daily quota was exhausted. Its successful workflow conclusion means offline state/ledger validation and persistence succeeded, not that the agents produced model results.

## Learned calibration checkpoint

`organism learn` is the first component that actually fits numeric weights from data: a two-parameter logistic recalibration `p' = sigmoid(a * logit(p) + b)` over the append-ordered prediction ledger. It trains on the earlier half, scores the later half (Brier and skill before/after), refuses below declared floors (8 train, 4 test samples), and writes `organism/calibration_checkpoint.json` with `adopted=false` and `requires_human_approval=true`, plus a non-cryptographic FNV-1a integrity hash. Nothing reads the checkpoint back into the forecast path: adopting it is a human decision. Two parameters are not a language-model brain, and better calibration is not evidence of consciousness or understanding.

## Correction dataset

`organism corrections` exports every explicit contradiction pair from semantic memory to `organism/corrections.json`. Each entry names the older and newer record by creation time (tie-broken by update time and id), repeats both claims with kind, verification status, source label, source URL, confidence and timestamp, and records whether both sides carry provenance. It is derived output: no record is modified, resolved, merged or deleted, and recency is a review ordering, not a truth verdict. A human still decides which claim to keep; the export is not a curated ground-truth dataset.

## Candidate path normalization

`candidate_sandbox::is_inside` canonicalizes both paths before comparing. On Windows, `canonicalize` returns verbatim paths (`\\?\C:\...`) while the fallback for a not-yet-existing path does not, which previously made a future output directory inside the checkout compare as "outside". Both forms are now normalized (including `\\?\UNC\`), so the containment guard is consistent on every platform. Regression test: `relative_paths_inside_checkout_are_detected`.

## Functional limitations

- The 99 agents are role records and can now become up to 99 bounded queued calls; they are not 99 independent persistent minds. Cancellation, provider-level per-request cancellation and adaptive retries remain future work.
- The worker queue is thread-based and bounded, not an async distributed scheduler; GitHub runners remain ephemeral.
- Semantic retrieval is lexical (claim matches weighted above evidence/provenance text); source and URL tokens now support source-directed recall. It is not embeddings, entailment, or a production knowledge graph.
- Quote provenance is checked and semantic judgments are aggregated conservatively and wired into discovery as a downgrade-only gate; embedding-based entailment, temporal consistency, adversarial source testing and a genuinely independent second verifier model remain unfinished unless `MD1_VERIFIER_MODEL` is configured. Publication dates are not supplied by the current gateway results and stay unknown (`published_at: null`) rather than being inferred.
- Live web-tool success has not yet been demonstrated consistently with the current free OpenRouter model or the custom primary research agent. The gateway records failed attempts and does not promote them to evidence.
- `training/train_lora_eval.py` implements a **bounded, reproducible LoRA-only** runner for a NEW isolated adapter checkpoint; it never runs full SFT or DPO and never adopts/pushes/deploys. `training/lora_eval_utils.py` checks per-item provenance + attribution `Licensed source owned by OpenCode`, SHA-256, byte/record counts, source-disjoint train/val/test, no secrets/PII-like content, no incorrect attribution, and disjoint independently authored Arabic + English tests. Licensed + OpenCode-owned source is user-attested; legal permission must come from OpenCode, and no exact legal license name is inferred. Base `Qwen/Qwen2.5-0.5B-Instruct` revision `7ae557604adf67be50417f59c2c2f167def9a775` is pinned; model card + LICENSE verify **Apache-2.0**. LoRA `r=8`, `alpha=16`, dropout `.05`, targets `q_proj`,`v_proj`. Preregistered baseline-vs-adapted evaluation covers accuracy, hallucination, safety, privacy, prompt injection, paraphrase, negation, truncated context, injected source instructions, Arabic + English; paired + per-metric bootstrap 95% CIs; no safety regression; no overall accuracy regression in Arabic/English/safety. Resource caps: max steps/runtime/train rows/eval rows/length/new tokens; one-at-a-time; no paid fallback; no provider key. `checkpoint.sha256`, run config, provenance and evaluation are retained. Original checkpoint is immutable and retained. Rollback = disable adapter / restore original pinned base revision; rollback probe verifies baseline restoration. Candidate output requires human review; `adoption=false`, `human_approval_required=true`. Unit tests exercise pure scoring/provenance/rollback-integrity logic. **Actual verified run `qwen25-mdm1-v1` on Tesla T4** at `f70359c`: 100 steps, checkpoint + hash + export/restore + output reproducibility + `disable_adapter` rollback + scan verified; **candidate rejected**, no adoption. Compact report `artifacts/training/qwen25-mdm1-v1/checkpoint-verification.json`.
- There is no autonomous SFT/DPO training pipeline or candidate promotion flow; SFT/DPO require separate protocols and approval. No consciousness claim.
- The experiment framework is implemented and tested, but no baseline/candidate experiment has yet collected a sample or produced a real result.
- Candidate generation and promotion are intentionally not implemented; the local sandbox evaluates a manually supplied separate checkout and rolls it back on failure. Automatic promotion is not enabled.
- A GitHub Actions runner is ephemeral, not a 24/7 daemon.
- Operational self-monitoring is not evidence of subjective experience.


## Semantic-verifier independence invariant (2026-12-08)

The `supported` decision now additionally requires at least two distinct, non-empty model identifiers after trimming and case normalization. Multiple judgments emitted by the same model remain in the audit record but cannot satisfy the independent-model condition. `distinct_model_count` is serialized with a default for backward compatibility; confidence is discounted when fewer than two distinct models are present. A regression test covers repeated judgments from one model. This is an independence safeguard, not a truth guarantee; model families can still share training data, providers, or correlated failure modes.


## Multi-model verifier execution

`MD1_VERIFIER_MODELS` accepts a comma-separated list of up to two distinct model IDs. The discovery cycle normalizes/deduplicates the list and queries up to two provenance-verified source quotations per configured verifier model. The gateway's free-catalogue and zero-input/output-price checks still apply to each model override; there is no paid fallback. The legacy `MD1_VERIFIER_MODEL` remains a single-model compatibility path. Without two distinct verifier IDs, semantic verification remains insufficient for the `supported` label. This bounded path can consume up to four verifier calls per cycle and remains subject to provider quotas and the daily token budget.


The support invariant is stricter than merely seeing two model IDs: at least two distinct models must each issue an `Entails` judgment. `entailing_model_count` is serialized with a backward-compatible default and drives the `supported` gate and confidence discount. A model that returns only `Unclear` cannot be used to launder repeated affirmative judgments from another model into independent support.


## Live-run evidence gate (2026-12-08)

MD-automation run #21 executed a real free-model search cycle (4 completed searches, 30 results, 2 fetched pages) but produced zero parsed quotation candidates. The persistence validator correctly rejected the cycle; no new state was committed. An attempted pin to `openrouter/google/gemma-4-31b-it:free` was rejected by the gateway's live free-model selection and made no paid request. The OpenCode free tier then returned HTTP 429 (`Free usage limit reached`, retry-after about 18 hours). The automation was switched back to OpenRouter's explicitly free variants: `openrouter/nvidia/nemotron-3.5-lightning:free` for research and `openrouter/google/gemma-4-26b-a4b-it:free` plus `openrouter/nvidia/nemotron-3.5-super-vl:free` for verification. Public model listings advertise zero prices and tool support, but the gateway's live catalogue/zero-price check remains authoritative. A successful tool call is not accepted research evidence; exact quote-to-fetched-page matching remains mandatory.


## Explicit free-model selection fix

The OpenRouter catalogue parser now returns all eligible `:free` models with zero prompt/completion pricing and tool support. The OpenCode CLI selector applies an explicit `MD1_MODEL` match before truncating automatic fallback candidates; automatic mode remains capped at four attempts. Catalogue lookup errors are logged instead of silently disappearing into an empty set. Regression tests cover explicit selection beyond the automatic top-four cap and preserve the bounded automatic fallback.


## Evidence-output parser hardening

Live run #24 completed 3 searches (25 results) and fetched one page, but returned zero parsed evidence candidates; two fetch attempts failed (`forbidden`/unclassified). The parser now accepts common schema aliases for evidence arrays and fields (`supporting_sources`, `quote`, `excerpt`, `source_url`, `locator`, etc.) while preserving the exact provenance gates: HTTPS URL must be a returned search result, page must have been fetched, and the quote must match fetched text after whitespace normalization. New diagnostics report JSON parse success and candidate counts without logging raw model output.

OpenRouter documents its free variants as rate-limited (typically 50 requests/day and 20 requests/minute for an unfunded free account). A 99-worker pool therefore needs a persisted multi-day queue; 99 independent model calls in one day cannot be assumed under this quota.


## Structured response recovery

Run #27 successfully invoked the free OpenRouter research model and completed web-search/web-fetch, but the 2,835-character response could not be parsed by the former first-brace/last-brace JSON extractor. No quotation candidates were accepted and the persistence validator correctly blocked the write. `extract_json_object` now scans candidate object starts with a JSON deserializer, prefers an object containing the discovery schema, and tolerates preambles/Markdown fences without relaxing evidence provenance. The evidence-array selector also prefers a non-empty alias over an empty primary array. Regression tests cover malformed preambles, braces inside strings, fenced JSON, and alias precedence.


## Consciousness-indicator research boundary

The system may measure functional indicators inspired by multiple theories (global information broadcast, recurrent processing, metacognitive calibration, persistent self-model, and memory integration), but must not label them proof of phenomenal consciousness. Use preregistered predictions, ablation tests (disable broadcast/recurrent/self-monitoring components), adversarial alternative explanations, and independent replication. The 2025 COGITATE adversarial collaboration found results aligning with some IIT/GNWT predictions while challenging key predictions of both, underscoring that a Global Workspace implementation is not itself evidence of consciousness (Nature, https://www.nature.com/articles/s41586-025-08888-1). See also Butlin's 2025 review of AI consciousness indicators (https://doi.org/10.1016/j.tics.2025.10.011).


## Bounded extraction-only recovery

If the primary research response is not parseable JSON but at least one page was fetched, the cycle may make one additional extraction-only model call. Its prompt contains only the question/claim, returned search-result URLs, and up to two already-fetched page texts (bounded to 5,000 characters each). It explicitly forbids new sources and requires verbatim quotations. The response then passes through the same HTTPS/search-result/fetched-page/exact-quote validator. This recovery call is not a semantic verifier and cannot independently establish entailment. `MD1_MAX_CALLS_PER_CYCLE` is set to two for this bounded path.


## Free-provider quota exhaustion and workflow behavior

Run #30 received OpenRouter HTTP 429 `free-models-per-day`, with `X-RateLimit-Limit=50`, `Remaining=0`, and reset at 2026-12-09 00:00 UTC. No model inference completed and no new research evidence was persisted. The automation workflow now captures a non-zero organism exit status and still invokes the state validator. Only a fully valid `offline-discovery` state may be committed; incomplete or malformed state still fails validation. This avoids noisy Actions failures without misrepresenting a provider outage as research success.


The scheduled research workflow now runs once daily at 03:17 UTC, three hours after the observed OpenRouter free-tier reset at 00:00 UTC. Manual `workflow_dispatch` remains available. This reduces repeated quota-exhaustion attempts; it cannot reserve the shared account quota against other repositories or applications.


## Provider-error offline fallback

A provider error previously propagated with `?` from `explore`, so the organism exited before advancing/persisting its cycle counter; the workflow's offline validator then correctly rejected the incomplete state. The research path now classifies provider errors (e.g. rate-limited) without logging raw error payloads and returns an explicit empty `ResearchResult`. This produces an `offline-discovery` episode with zero sources, zero quotes, and no cloud claim. The automation validator still checks that the cycle counter advanced exactly once and that all state files are valid before persistence. Offline fallback is operational continuity, not research evidence.


The OpenCode CLI error classifier now marks HTTP 429, `rate limit`, `free-models-per-day`, `Retry-After`, and timeout exit code 124 as non-retryable. Transient connection errors remain eligible for the existing bounded retry. This prevents a free-tier reset interval (which may be many hours) from being treated as a short transient retry and allows the explicit offline fallback to proceed promptly.


## Resumable 99-worker LLM queue

`agent_runtime` now reads the persistent `organism/agent_runs.jsonl` ledger and skips only `status=ok` records for the same goal. Each invocation processes the next pending batch, up to the requested count (maximum 99). A worker is checkpointed as `ok` only if its response parses as JSON with `claim`, array-valued `evidence_needed`, `risk`, and `next_action`; malformed responses and provider errors remain pending for a later batch. The automation runs at most 20 workers/day with concurrency 5, persists both the append-only ledger and summary, and uses the existing zero-price OpenRouter model gate. With a 50-request/day free-tier ceiling, this leaves headroom for the research cycle and two-model verification; a full 99-worker sweep takes at least five daily batches. The first live batch is still pending quota reset.


The automation no longer starts a research cycle on workflow-file pushes. It runs only on the daily post-reset schedule or explicit `workflow_dispatch`, so repository maintenance commits do not consume free-model quota or create accidental offline cycles.


## Verified deployment snapshot — 2026-12-08

My-imagination Rust CI run #168 passed `cargo fmt --check` and `cargo test --locked` with 107 tests. MD-automation run #34 completed successfully and persisted offline-discovery cycle 7 with zero external sources/quotes. The 99-worker queue is implemented and configured for 20 workers per daily run, but no live worker batch has yet been executed because the shared OpenRouter free quota was exhausted. The next scheduled run is 03:17 UTC after the daily reset; manual dispatch remains available.


## Cross-repository automation validation — 2026-12-08

The companion `MD-automation` research workflow previously rejected a valid repeated offline-discovery cycle: Rust intentionally deduplicates identical episode content, while the workflow validator required a newly appended episode with the current cycle number. The workflow now captures the CLI log and allows this exact deduplication path only when the explicit Rust deduplication message is present, the command exit status is zero, the persisted cycle counter advances exactly once, a prior offline-discovery episode exists, and no experiment is being validated. The normal evidence and secret gates remain unchanged. Post-change Actions verification is pending; no new live model-worker success is claimed by this workflow repair.


## Source-bound semantic judgments — 2026-12-08

Semantic judgments now retain their source URL. Aggregation computes the intersection of source URLs entailed by each model and grants the internal `supported` label only when at least two distinct models entail the same two or more verified sources from at least two independent publishers. Disagreement remains visible; the gate still cannot upgrade the discovery outcome. The implementation deliberately remains limited: each verifier currently receives a bounded quotation and locator, not the full normalized source page and surrounding context. Full-context, paragraph-aware claim verification and live two-model evidence remain future validation work.


## Latest operational verification — 2026-12-08

Rust CI #191 passed both formatting and locked tests (108 passed, 0 failed). The companion workflow run #38 completed its build, offline organism cycle, persistent-state validation, and persistence step successfully (cycles=8, 16 episodes, 19 knowledge records, 6 workspace decisions). OpenRouter returned HTTP 429 with its daily free-model quota exhausted, so the cycle remained explicitly offline and generated no external evidence. The temporary push trigger used for the smoke test has been removed; only the scheduled and manual-dispatch triggers remain. The exact duplicate-offline fallback path still needs a dedicated regression test: run #36 logged a duplicate event but its validator failed on a Python indentation error before that branch could be verified after correction. No live 99-worker batch, dual-model source verification, weight update, or consciousness claim is established by these runs.


## Worker response contract

The independent worker runtime accepts a response as operationally successful only if it parses as a JSON object with non-empty string fields `claim`, `risk`, and `next_action`, plus an `evidence_needed` array of non-empty strings. The validator rejects nulls, empty strings, non-array evidence, and non-string evidence entries. This is schema validation, not semantic truth verification. The automation workflow independently validates each successful ledger record, its model/provider identity, and uniqueness of agent IDs within the batch.


## Fairness in the resumable worker queue

The agent ledger is read into two goal-scoped sets: attempted IDs and successful IDs. Scheduling first filters successful IDs, then sorts unattempted agents ahead of previously attempted failures, preserving ID order within each class. Thus batches advance through all 99 agents even when early calls fail; after every agent has been attempted, failed/cancelled entries can be retried. This is queue fairness, not evidence of 99 simultaneously running models.


## Latest CI validation

Rust CI #206 passed `cargo fmt --all --check`, locked dependency checking, and `cargo test --locked` after the strict worker response contract and fair resumable queue changes. The suite reported 109 passed and 0 failed. The run was against code commit `cb77a4890f5508c5b2765840b9e10410a2bd5354`; subsequent commits only updated documentation.


## Manual worker dispatch semantics

The companion workflow must interpret the optional `run_agents` dispatch input as enabled unless the caller explicitly sets it to `false`. Both the worker execution step and its ledger validator use the same predicate. This avoids a silent no-op when a dispatch payload omits the optional input. A successful research workflow is not equivalent to a successful worker batch: run #39 completed its offline cycle and state persistence, while the worker steps were skipped. OpenRouter returned HTTP 429 (`free-models-per-day`, remaining=0), so that run did not collect external research evidence or demonstrate semantic verification.

## Publisher identity and independence

The provenance layer derives publisher identity from the canonical HTTPS URL host and overwrites any publisher label supplied by a model/search result. The independent-publisher count uses only this URL-derived identity. This closes a source-independence spoofing path in which two URLs on one host could be assigned different model-generated publisher names. Host diversity is only a conservative proxy: distinct hosts may share corporate ownership or editorial control, so it is not proof of source independence.

Since 2026-12-09 the host is grouped to a registrable-domain approximation (`source::publisher_group`): a heuristic, not the Public Suffix List. Subdomains of one site (`www.` / `blog.`) count once, country-code second-level suffixes (`bbc.co.uk` vs `itv.co.uk`) stay distinct, and shared multi-tenant platforms (`alice.github.io` / `bob.github.io`) collapse to one publisher. Every remaining error direction can only lower the independence count, never raise it, because the semantic gate treats two publishers as a minimum requirement. IP hosts are kept verbatim. Syndication, corporate shared ownership and a full PSL remain future work, so the count is still not strong editorial-independence evidence.


## Worker quota circuit breaker

The agent runtime shares a cancellation token across its bounded worker pool. A worker error containing an explicit daily free-tier quota marker trips a separate quota_exhausted flag and cancels the shared queue. The triggering record becomes `budget_exhausted`; its raw provider payload is replaced with a fixed sanitized message and it is not retried. Already-running provider calls finish under their own timeout; queued records are written as cancelled with the reason "cancelled after provider daily quota exhaustion" and zero attempts. A generic HTTP 429 is not enough to trip this breaker because it may be a short-window rate limit. Cancellation is cooperative and does not suppress retries internal to the external OpenCode CLI.


## Prediction metric type safety

CycleMetrics contains floating-point confidence/probability values and therefore derives PartialEq, not Eq. Rust's type system does not permit Eq for f64 because NaN breaks equivalence semantics; numeric fields are validated as finite probabilities before persistence.


The per-cycle self-model record stores post-evidence outcome confidence separately from the pre-cycle quotation-success probability. The former describes the assessed research result; the latter is scored against the observed quote-acceptance outcome in the prediction ledger.


### Normalized context contract

`source::bounded_context` returns a normalized (whitespace-collapsed, lowercase) character window around the matched quotation. Consumers must compare normalized text rather than the original input casing; the semantic verifier independently rechecks that the normalized context contains the complete core quotation before including it in a prompt.


## Quota-breaker verification — 2026-12-08

On current `main`, local gates passed: `cargo fmt --all --check`, `cargo test --locked` (140 passed, 0 failed), the focused `semantic_memory` suite (13 passed), and `prediction` tests (7 passed). Quota unit tests check non-retry classification, sanitization into `budget_exhausted`, and recording queued cancellations with no attempt. No live provider batch was run because the observed daily free quota was exhausted; the tests do not establish that already-in-flight requests can be stopped.


## URL parser dependency security update — 2026-12-08

The moderate GitHub advisory was on `My-imagination`, not `MD-automation`: `url 2.5.0` pulled vulnerable `idna 0.5.0` transitively for the runtime URL parser. The project now pins `url 2.5.4`, which resolves `idna 1.1.0`, and removes an unused direct `idna 1.0.0` pin. `cargo tree --locked -i idna` confirms the affected `0.5.0` release is absent. GitHub marks alert #1 Fixed, closed by commit `3c774a6`; Actions run 48039415347 passed on that fix commit. The unrelated CI failure 48040468415 was corrected in `2d084bd`; Rust Actions run 48041184899 passed on that commit.


### Multi-model confirmation aggregation

For every pair of distinct model identities, the semantic verifier intersects the verified source URLs each model entailed. A pair qualifies only with at least two shared verified URLs whose records span at least two URL-host publisher identities. The result counts the union of models participating in any qualifying pair and unions those pairs' shared source URLs. It no longer stops at the first qualifying pair or hard-codes the confirming-model count to two. This does not imply all counted models agree with one another on every source; the per-model judgments remain available for audit.


## Prediction ledger ordering

- Prediction records are append-ordered by strictly increasing organism cycle number. Both append and load reject duplicate or backward cycle numbers, preserving the temporal meaning of the holdout split; malformed ordering fails closed rather than silently producing a misleading score.
- The ledger is a single-writer runtime artifact. The ordering check is not a cross-process lock; concurrent writers must be serialized by the runner.
- The loader explicitly types its record vector as `Vec<PredictionRecord>` so the ordering check compiles; newline fixtures now contain actual JSONL record separators. Local gates pass after this fix (140 total tests, including 7 prediction tests); Actions run 48041184899 passed on `2d084bd`.


## RAG citation marker binding — 2026-12-09

The output checker requires each explicit `[n] Source: URL` citation to match both an allowed retrieved URL and the URL at index `n`. A regression test rejects a URL that is allowed at a different index. This does not inspect live URL contents or verify that a source entails a generated claim. Local checks passed: `cargo fmt --all --check`, `cargo test --locked` (159 tests), and all 21 Python training tests, including five Colab-notebook checks; the RAG experiment itself was not rerun, and its candidate remains unadopted.
