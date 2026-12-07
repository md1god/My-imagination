# Roadmap and implementation status

Checkboxes represent repository implementation, tests and documentation—not aspirations.

## Implemented
- [x] Rust foundation and Genesis Seed preservation.
- [x] 33 councils and 99 logical role records.
- [x] Identity, principles, task plans and deterministic routing.
- [x] Hypothesis model with supporting and counter-evidence.
- [x] Conservative verdict gate and basic evaluation tests.
- [x] JSONL audit and persistent organism state.
- [x] Prioritized goals, episodic memory and reflection.
- [x] Bounded provider-backed research cycle (1–5 per invocation).
- [x] Embedded research skill pack and research-report protocol.
- [x] CLI commands for status, topology, planning, demo and organism runtime.
- [x] GitHub Actions Rust test workflow.

## Security hardening — completed 2026-12-07
- [x] Retire the hourly workflow that ran the legacy generator and pushed arbitrary workspace changes directly to main.
- [x] Add `cargo fmt --check` to Rust CI alongside locked tests.
- [ ] Observe a green run of the updated CI workflow; the pre-change green run does not cover the new formatting step.

## Stage 1 — Stabilize foundation
- [ ] Verify current CI is green after latest skill integration.
- [ ] Add integration tests for state persistence and malformed episode recovery.
- [ ] Add explicit resource and API cost limits.

## Stage 2 — Tools and evidence
- [x] Anthropic Web Search integration.
- [x] Local JSON/JSONL memory.
- [ ] Provider abstraction and local-model adapter.
- [ ] Canonical source records with URL, title, publisher, date, excerpt and locator.
- [ ] Source deduplication and independence scoring.
- [ ] Independent quote and claim verification.
- [ ] Sandboxed, allowlisted file and code tools.

## Stage 3 — Cognitive architecture
- [ ] Global Workspace with salience competition and controlled broadcast.
- [ ] Measured self-model of capabilities, uncertainty and task outcomes.
- [ ] Predictive model and prediction-error updates.
- [ ] Semantic and procedural memory with provenance.
- [ ] Knowledge graph and temporal retrieval.

## Stage 4 — Real multi-agent runtime
- [x] Logical 99-role registry and deterministic routing.
- [ ] Bounded async task queue, cancellation and retry.
- [ ] Actual model execution for Explorer / Analyst / Verifier roles.
- [ ] Context isolation, token accounting and disagreement preservation.
- [ ] Scale from a small worker pool only after benchmark results.

## Stage 5 — Research and experimentation
- [ ] Reproducible experiment runner and preregistered hypotheses.
- [ ] Independent datasets and held-out evaluation.
- [ ] Novelty checks against literature.
- [ ] Statistical tests and correction for multiple comparisons.
- [ ] Evidence-linked research reports.

## Stage 6 — Continual learning and self-improvement
- [ ] Skill proposal and version registry.
- [ ] Baseline and candidate evaluation on held-out tasks.
- [ ] Correction dataset with provenance.
- [ ] Training pipeline (SFT / LoRA / DPO) only when justified by verified data.
- [ ] Candidate sandbox, regression gate, rollback and human promotion approval.
- [ ] External feedback; self-critique alone is insufficient.

## Stage 7 — Continuous operation and autonomy
- [ ] Managed service with graceful shutdown and scheduler.
- [ ] Resource, token, cost and retry limits.
- [ ] Monitoring, health checks and anomaly reporting.
- [ ] Low-risk local actions inside a sandbox.
- [ ] Human approval for publishing, messaging, deletion, purchases, deployment and permission changes.

## Stage 8 — Multimodal and consciousness research
- [ ] Arabic speech-to-text and text-to-speech.
- [ ] Vision and document understanding with evidence locators.
- [ ] Experimental tests for global broadcast, recurrence, metacognition, attention schema, agency and continuity.
- [ ] Independent controls and adversarial tests.
- [ ] Report evidence and uncertainty without claiming proof of phenomenal consciousness.

A checkbox is complete only when implementation, tests and documentation exist.
