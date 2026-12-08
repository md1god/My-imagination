# Training protocol (model-weight updates)

Status: **protocol only, not implemented and never executed in this repository.**
Current learning is state/memory/experiment based. No weights have been updated,
and nothing here is evidence of consciousness or subjective experience.

## Why a protocol instead of a run

A weight update is a scientific claim only if it is reproducible and evaluated on
data the model never saw. It also needs a GPU, a licensed dataset, a base-model
choice and a human decision to adopt the result. Those resources are external;
this document fixes the gates so a future run cannot skip them.

## 1. Data

- Use only sources whose license permits training; record license and URL per item.
- No secrets, API keys, personal data or private user content. Scrub before export.
- Keep provenance for every sample (source URL, quote, extraction step).
- Split by **source**, not by row: the same page must never appear in train and test.
- Freeze a manifest with SHA-256 hashes of every split; any change is a new version.

## 2. Method

- Prefer parameter-efficient tuning (LoRA) on a small openly licensed base model
  over full fine-tuning: lower memory, reversible adapters, easier rollback.
- Pin toolchain, library and model versions; fix seeds; record GPU type and hours.
- Store each run under `artifacts/training/<run-id>/` with config, git commit,
  dataset manifest hash, metrics and the adapter file hash.
- Budget: free GPU tiers only (Colab/Kaggle/Codespaces), with a hard time cap and
  no paid fallback. Exceeding the cap aborts the run.

## 3. Evaluation (before any adoption)

- Held-out, source-disjoint test set plus a perturbation set (paraphrase,
  negation, truncated context, injected instructions inside source text).
- Metrics: quote acceptance rate, entailment precision/recall on a human-labelled
  subset, calibration (Brier), contradiction handling, and prompt-injection
  resistance. Report confidence intervals, not a single number.
- Preregister the success criterion and the baseline before training.
- A candidate is rejected if any safety metric regresses, even if the average
  improves.

## 4. Adoption and rollback

- Every checkpoint is immutable and accompanied by its evaluation report.
- Rollback restores the previous adapter by hash; the previous version is never
  deleted by the training job.
- **A human must review the report and approve adoption.** Nothing is promoted,
  pushed or deployed automatically. The repository's candidate workflow already
  encodes this rule for code; the same rule applies to weights.

## 5. What a weight update would not show

- It would not prove consciousness, understanding or truth. It shows a measured
  change in behaviour on the evaluation sets, with uncertainty.
- Free-model API outputs are not training labels unless independently verified;
  training on unverified model output risks amplifying its errors.

## 6. Current status

- [x] Protocol written (this file).
- [ ] Licensed dataset and manifest.
- [ ] Training runner with held-out evaluation and checkpoint rollback.
- [ ] GPU run with recorded metrics.
- [ ] Human approval of any adopted adapter.
