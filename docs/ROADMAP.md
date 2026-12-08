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
- [x] Rust CI with formatting, locked dependency check and locked tests.

## Current verification status

- [x] Latest CI before tool-telemetry work was green.
- [ ] Confirm CI for the tool-telemetry commit after its formatting correction.
- [ ] Demonstrate a live OpenCode websearch + webfetch cycle with accepted quotation evidence.
- [ ] Demonstrate the same on at least two independent sources.
- [ ] Measure source independence and claim-level semantic verification; quote match alone is provenance only.

## Stage 1 — Evidence and research

- [x] Free-first provider abstraction through OpenCode CLI.
- [x] Keyless TinyFish web-search configuration and read-only webfetch.
- [x] Exact quote-to-fetched-page matching.
- [x] Failed tool-call telemetry and redacted error categories.
- [ ] Canonical source records including publisher, publication date and paragraph/locator.
- [ ] Source deduplication and independence scoring.
- [ ] Independent claim/quotation verification.
- [ ] Counter-evidence search policies and multi-source synthesis.

## Stage 2 — Cognitive architecture

- [ ] Global Workspace salience competition and controlled broadcast.
- [ ] Performance self-model with capability rates, uncertainty and task outcomes.
- [ ] Prediction-error tracking and predictive world model.
- [ ] Temporal and provenance-aware semantic/procedural retrieval beyond lexical Jaccard.

## Stage 3 — Real multi-agent runtime

- [x] Logical 99-role registry and deterministic routing.
- [ ] Bounded async task queue, cancellation and retries.
- [ ] Actual model calls for separate Explorer, Analyst and Verifier contexts.
- [ ] Isolated context, token accounting, disagreement preservation and worker telemetry.
- [ ] Benchmark a small worker pool before scaling.

## Stage 4 — Independent experiments and continual learning

- [ ] Reproducible experiment runner with preregistered hypotheses, controls and result manifests.
- [ ] Independent datasets and held-out evaluation.
- [ ] Novelty checks against literature and prior memory.
- [ ] Statistical tests with multiple-comparison correction.
- [ ] Evidence-linked research reports and correction dataset with provenance.
- [ ] Skill proposals and version registry; external feedback required.

## Stage 5 — Safe self-improvement and continuous operation

- [ ] Candidate generation in an isolated temporary workspace.
- [ ] Immutable rollback snapshot and manifest.
- [ ] Format/build/regression/security/held-out evaluation.
- [ ] Candidate scorecard with measured baseline comparison.
- [ ] Explicit human approval before any promotion; no autonomous push to main.
- [ ] Managed scheduler with graceful shutdown, health checks, bounded resource budgets and monitoring.
- [ ] Human approval for publishing, messaging, deletion, purchases, deployment and permission changes.

## Stage 6 — Multimodal and consciousness-related functional research

- [ ] Arabic speech-to-text and text-to-speech.
- [ ] Vision/document understanding with evidence locators.
- [ ] Functional tests of global broadcast, recurrence, metacognition, attention allocation, agency and continuity.
- [ ] Independent controls and adversarial evaluation.
- [ ] Report operational evidence and uncertainty; never claim proof of phenomenal consciousness.

A checkbox is complete only when implementation, tests and documentation exist.
