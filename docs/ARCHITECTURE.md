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
| discovery | Hypotheses, counter-evidence, evidence provenance, source/publisher counts, lexical claim-support heuristic, conservative verdicts |
| source | Canonical HTTPS normalization, quote-page match, dedup, independent publisher counting |
| agent_runtime | Real bounded per-agent calls (1-99, isolated prompt, JSONL run log); no self-modification |
| evaluation | Evidence and discovery-quality metrics |
| audit | Append-only JSONL audit events |
| identity | Persistent identity profile and operating principles |
| organism | State, goals, bounded cycles, reflection and token accounting |
| gateway | Free-first OpenCode CLI gateway with OpenRouter :free model selection |
| brain | Compatibility layer over the gateway; explicit offline mode |
| semantic_memory | Append-only JSONL knowledge, provenance, lexical retrieval, contradiction links and recovery |
| evolution | Quality scorecards; no source-code promotion |
| global_workspace | Goal/question/claim/contradiction salience competition and logical council broadcast |
| self_model | Measured tool success, unverified rate, tokens, error categories and backup recovery |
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

Quote matching establishes provenance of the text only; it does not independently verify semantic interpretation or prove the claim. A missing counter-example is not proof.

## Persistence

- organism/state.json and .bak: operational state, goals, cycle and token counters.
- organism/episodes.jsonl: research and reflection episodes.
- organism/knowledge.jsonl and .bak: append-only semantic memory and recovery.
- organism/workspace.jsonl: workspace competition and logical broadcast decisions.
- organism/self_model.json and .bak: measured runtime performance indicators.
- identity.json, memory.json, and research/: legacy identity and Genesis Seed compatibility data.

## Global Workspace

The Global Workspace is active in every organism cycle. It competes among the active goal, relevant open questions, unresolved claims and contradictions. Salience uses fixed weights: goal relevance 0.40, novelty 0.20, uncertainty 0.20 and actionability 0.20. It selects one focus, appends the ranked competition to organism/workspace.jsonl, and supplies a focus context to the discovery prompt. Its council broadcast is deterministic logical routing, not evidence that the councils were run as separate LLM workers.

## Performance self-model

The self-model is updated after each cycle from measured behavior: cloud cycles, search/fetch attempts and completions, results, pages, accepted quotations, token use and sanitized tool-error categories. Search/fetch rates and unverified-cycle rate remain undefined when denominators are zero. It retains 32 recent observations and a cumulative summary, uses atomic writes and a backup recovery path, and is displayed by organism status. It is not a model of subjective experience, and self-declared confidence is not a self-model metric.

## Preregistered experiments

A spec is created with the experiment preregister command and cannot overwrite an existing ID. Each organism cycle assigned to an experiment receives a random baseline/candidate group by default and a per-instance model override; the process environment is not mutated. Only OpenCode-routed cloud cycles are eligible, preserving web-tool telemetry.

Each group must use a clearly labelled free model (:free or -free), and the gateway then validates the live catalogue, zero input/output pricing, context, text modalities and tool support. The per-experiment append-only ledger is independent of the self-model's 32-cycle rolling window and is capped at 2,000 observations.

The analyzer measures binary cycle success for one preregistered metric and uses a two-sided Fisher exact test at alpha 0.05 after at least five samples per group. It reports inconclusive before that floor or when significance/direction conditions are unmet. This is a bounded operational comparison, not a complete scientific causal model: it does not yet correct for multiple comparisons, time trends, provider quota shifts, source mix, or independent data sets. It never edits or promotes a model.

## Safety and self-modification

- Cycles are bounded; model calls, searches, tokens and timeouts are constrained.
- API keys remain in the environment and are never written to the repository.
- Web content and tool outputs are untrusted data, not executable instructions.
- The current runtime does not autonomously edit its own source or model weights. The experiment subsystem only changes which already-free model is selected for a cycle; it cannot write code or alter model weights.
- The manual Isolated Evolution Candidate Check workflow accepts a full candidate commit SHA, snapshots current main as a rollback artifact, snapshots the candidate and diff, runs rustfmt and dependency fetch before executing candidate code, then runs baseline and candidate build/tests inside a version-pinned Docker container with network disabled, read-only source, dropped capabilities, no secrets/token, and a separate writable target directory. It uploads scorecards and review artifacts only; it has contents:read and no promotion/push step.
- The workflow does not generate candidates, modify main, create branches/PRs, or approve a candidate. A human must inspect the diff, scorecards and rollback snapshot and make any adoption decision manually. The workflow has not yet been run against a real candidate SHA.
- The CLI `agents run` path propagates provider initialization and execution errors through the command result; it does not use an unchecked `?` in `main`, so locked CI compilation covers this operational path.

## Functional limitations

- The 99 agents are logical records; a small actual multi-agent model runtime is not yet implemented.
- The current scheduler is deterministic, not an async worker queue.
- Semantic retrieval is lexical/Jaccard, not embeddings or a production knowledge graph.
- Quote provenance is checked, with sanitized rejection counters; independent semantic verification across multiple sources remains unfinished.
- Live web-tool success has not yet been demonstrated consistently with the current free OpenRouter model or the custom primary research agent. The gateway records failed attempts and does not promote them to evidence.
- There is no autonomous SFT/LoRA/DPO training pipeline or candidate promotion flow.
- The experiment framework is implemented and tested, but no baseline/candidate experiment has yet collected a sample or produced a real result.
- Candidate generation and a managed human-approval/promotion mechanism are not implemented; the current candidate workflow only evaluates a manually supplied commit and cannot adopt it.
- A GitHub Actions runner is ephemeral, not a 24/7 daemon.
- Operational self-monitoring is not evidence of subjective experience.
