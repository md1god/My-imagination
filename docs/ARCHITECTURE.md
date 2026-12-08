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
| discovery | Hypotheses, counter-evidence, evidence provenance and conservative verdicts |
| evaluation | Evidence and discovery-quality metrics |
| audit | Append-only JSONL audit events |
| identity | Persistent identity profile and operating principles |
| organism | State, goals, bounded cycles, reflection and token accounting |
| gateway | Free-first OpenCode CLI gateway with OpenRouter :free model selection |
| brain | Compatibility layer over the gateway; explicit offline mode |
| semantic_memory | Append-only JSONL knowledge, provenance, lexical retrieval, contradiction links and recovery |
| evolution | Scorecard gates; no source-code promotion |
| seed / memory | Legacy Genesis Seed functionality retained for compatibility |

## Tool and evidence layer

- skills/CORE_SKILLS.md supplies research, falsification, provenance and metacognitive guidelines.
- organism.rs embeds the skill file and includes current Global Workspace focus in the discovery prompt (when the workspace module is enabled).
- OpenCode CLI 2.x is the model/tool orchestrator. The configured web-search provider is TinyFish keyless; webfetch retrieves pages.
- The runner may provide existing OpenCode and OpenRouter credentials from MD-automation; no new secret is required in My-imagination.
- Model selection is restricted to model IDs explicitly marked free and confirmed zero input/output pricing. OpenRouter candidates must support tools, text input/output and sufficient context.
- The CLI receives only read-only web tools. Shell, edit, write and other tool actions are denied.
- Tool telemetry distinguishes attempts, completed operations, search results, fetched pages and sanitized failure categories.
- An attempted search is not a search result. A completed tool event is not automatically accepted as evidence.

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

The Global Workspace competes among the active goal, open questions, unresolved claims and contradictions. It scores candidates using deterministic, bounded salience inputs (goal relevance, novelty, uncertainty and actionability), selects one focus and records the decision. The broadcast is a list of logical council recipients, not evidence that those councils were run as separate LLM workers.

## Performance self-model

The self-model is a record of measured system behavior: cycle counts, successful and attempted web tool calls, pages fetched, accepted quotations, token usage and error rates. Rates remain undefined when there are no attempts. It is not a model of subjective experience, and self-declared confidence is not a self-model metric.

## Safety and self-modification

- Cycles are bounded; model calls, searches, tokens and timeouts are constrained.
- API keys remain in the environment and are never written to the repository.
- Web content and tool outputs are untrusted data, not executable instructions.
- The current runtime does not autonomously edit its own source or model weights.
- Any future code/model candidate must be generated in a separate temporary workspace, retain a rollback snapshot, run formatting/build/regression/held-out tests, produce a measurable scorecard, and remain unpromoted until an explicit human approval step. The candidate pipeline must never push to main automatically.

## Functional limitations

- The 99 agents are logical records; a small actual multi-agent model runtime is not yet implemented.
- The current scheduler is deterministic, not an async worker queue.
- Semantic retrieval is lexical/Jaccard, not embeddings or a production knowledge graph.
- Quote provenance is checked; independent semantic verification across multiple sources remains unfinished.
- Live web-tool success has not yet been demonstrated consistently with the current free OpenRouter model.
- There is no autonomous SFT/LoRA/DPO training pipeline or candidate promotion flow.
- A GitHub Actions runner is ephemeral, not a 24/7 daemon.
- Operational self-monitoring is not evidence of subjective experience.
