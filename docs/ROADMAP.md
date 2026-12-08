# Roadmap and implementation status

Checkboxes indicate implementation and tests in the repository, not aspirations.

## Implemented and tested

- [x] Rust foundation and Genesis Seed compatibility.
- [x] 33 councils × 3 = 99 logical role registry.
- [x] Identity, principles, tasks and deterministic role routing.
- [x] Hypothesis model with supporting/counter evidence.
- [x] Conservative evidence verdict gate.
- [x] JSONL audit, persistent organism state and recovery backups.
- [x] Bounded research cycle, reflection and token accounting.
- [x] Append-only semantic memory with lexical retrieval, source caps, deduplication, contradictions and recovery.
- [x] OpenCode CLI 2.x / OpenRouter free-first gateway; no Anthropic or local model requirement.
- [x] Tool-event parser with separate attempts, completed searches/fetches, results/pages and sanitized tool error categories.
- [x] Regression tests for failed websearch/webfetch events and untrusted generated URLs.
- [x] Global Workspace salience competition, focus context and logical council broadcast.
- [x] Performance self-model with cycle metrics, capability rates, token accounting, tool-error categories and recovery backup.
- [x] Preregistered baseline/candidate experiment framework, per-experiment sample journals, random assignment and Fisher exact analysis.
- [x] Rust CI with formatting, locked dependency check and locked tests.
- [x] Source provenance hardening (canonical HTTPS URL, quote-page match, dedup, independent publisher count) + lexical claim-support heuristic (`src/source.rs`).
- [x] Bounded real per-agent execution path (`agents run [n<=99] [goal]`, isolated prompt per role, JSONL run log; offline-safe). Not 99 concurrent workers.

## Current verification status

- [x] CI passed on e165795 (Global Workspace/self-model and telemetry).
- [x] CI passed on 9e8bd10 (preregistered experiments and per-experiment ledgers).
- [x] Fixed the `agents run` CLI compilation regression and verified the command remains bounded to 1–99 independent calls.
- [ ] Demonstrate a live OpenCode websearch + webfetch cycle with accepted quotation evidence using the current primary research agent.
- [ ] Demonstrate the same on at least two independent sources.
- [ ] Measure source independence and claim-level semantic verification; quote match alone is provenance only.

## Stage 1 — Evidence and research

- [x] Free-first provider abstraction through OpenCode CLI.
- [x] Per-request isolated OpenCode V2 project config and primary research agent; no source-repository cwd or user config reuse.
- [x] Keyless TinyFish web-search configuration and read-only webfetch.
- [x] Exact quote-to-fetched-page matching.
- [x] Failed tool-call telemetry and redacted error categories.
- [x] Quote-provenance rejection diagnostics with no rejected page/quote text retained.
- [ ] Canonical source records including publisher, publication date and paragraph/locator.
- [ ] Source deduplication and independence scoring.
- [ ] Independent claim/quotation verification.
- [ ] Counter-evidence search policies and multi-source synthesis.

## Stage 2 — Cognitive architecture

- [x] Global Workspace salience competition and controlled logical broadcast.
- [x] Performance self-model with measured capability rates, uncertainty and task outcomes.
- [ ] Prediction-error tracking and predictive world model.
- [ ] Temporal and provenance-aware semantic/procedural retrieval beyond lexical Jaccard.

## Stage 3 — Real multi-agent runtime

- [x] Logical 99-role registry and deterministic routing.
- [ ] Bounded async task queue, cancellation and retries.
- [ ] Actual model calls for separate Explorer, Analyst and Verifier contexts (the current research primary agent is one agent with restricted web tools, not a three-worker council).
- [ ] Isolated context, token accounting, disagreement preservation and worker telemetry.
- [ ] Benchmark a small worker pool before scaling.

## Stage 4 — Independent experiments and continual learning

- [x] Reproducible experiment runner with preregistered hypotheses, randomized baseline/candidate model assignment, bounded sample manifests and Fisher exact analysis.
- [ ] Execute a real experiment to collect the required minimum samples and report its result.
- [ ] Independent datasets and held-out evaluation.
- [ ] Novelty checks against literature and prior memory.
- [ ] Statistical tests with multiple-comparison correction.
- [ ] Evidence-linked research reports and correction dataset with provenance.
- [ ] Skill proposals and version registry; external feedback required.

## Stage 5 — Safe self-improvement and continuous operation

- [ ] Candidate generation in an isolated temporary workspace.
- [x] Immutable rollback snapshot and manifest in the manual candidate review workflow.
- [x] Docker/network-isolated baseline/candidate validation workflow; no repository secrets or write token enter the test container.
- [x] Format/build/locked-test evaluation and baseline-vs-candidate scorecards.
- [ ] Run the candidate workflow against an actual candidate SHA and verify the artifact bundle.
- [ ] Candidate generation and a structured human approval/promotion mechanism; no automatic promotion or push to main.
- [ ] Managed scheduler with graceful shutdown, health checks, bounded resource budgets and monitoring.
- [ ] Human approval for publishing, messaging, deletion, purchases, deployment and permission changes.

## Stage 6 — Multimodal and consciousness-related functional research

- [ ] Arabic speech-to-text and text-to-speech.
- [ ] Vision/document understanding with evidence locators.
- [ ] Functional tests of global broadcast, recurrence, metacognition, attention allocation, agency and continuity.
- [ ] Independent controls and adversarial evaluation.
- [ ] Report operational evidence and uncertainty; never claim proof of phenomenal consciousness.

A checkbox is complete only when implementation, tests and documentation exist.
