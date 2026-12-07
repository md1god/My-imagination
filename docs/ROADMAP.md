# Roadmap

## Foundation (this release)
- [x] Preserve the existing Rust seed and memory modules.
- [x] Define 33 councils and 99 logical agent roles.
- [x] Add identity persistence.
- [x] Add evidence and counter-evidence records.
- [x] Add conservative verdicts and JSONL audit logging.
- [x] Add CLI status, topology, and local demo commands.

## Next: orchestrated research
- [ ] Add task contracts and bounded work queues.
- [ ] Route council tasks through a configurable model provider.
- [ ] Require source URL, quote/context, retrieval date, and verification state for evidence.
- [ ] Add duplicate-source detection and source independence checks.
- [ ] Add explicit reviewer sign-off for high-impact conclusions.

## Next: memory and evaluation
- [ ] Add searchable semantic memory with provenance.
- [ ] Add episodic run records and goal tracking.
- [ ] Add benchmark datasets and regression tests.
- [ ] Measure factuality, citation precision, calibration, and reproducibility.

## Next: multimodal interaction
- [ ] Add speech-to-text and text-to-speech adapters.
- [ ] Add image understanding through a pluggable provider.
- [ ] Add a user-facing interface and permissioned tools.

## Release gates
A feature is not considered complete until it has tests, documented configuration, failure handling, and a reproducible evaluation. Never equate agent agreement with proof or generated text with a verified discovery.
