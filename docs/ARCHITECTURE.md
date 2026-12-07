# MD1RoBoTs-99 — Architecture

## Purpose

A Rust-based, evidence-first multi-agent research framework. The current implementation is a runnable foundation, not a claim that machine consciousness has been achieved.

## Topology

- 33 councils × 3 functional agents = 99 agent records.
- Each council has an Explorer, Analyst, and Verifier role.
- The initial Muqatta'at character assignment is a deterministic metadata mapping. It does not assert a proven symbolic meaning.
- Agents are logical roles. They do not imply 99 simultaneously running language models.

## Core modules

| Module | Responsibility |
|---|---|
| \`council.rs\` | Council topology and deterministic agent registry |
| \`discovery.rs\` | Hypothesis/evidence model and conservative verdict gate |
| \`identity.rs\` | Persistent identity profile and operating principles |
| \`engine.rs\` | Status, topology, and local demonstration orchestration |
| \`brain.rs\` | Existing Anthropic Messages API research adapter |
| \`memory.rs\` | Existing persistent JSON memory |
| \`seed.rs\` | Existing research-cycle runner |

## Discovery lifecycle

1. Define a question and falsifiable claim.
2. Gather sources with precise locators.
3. Record supporting and counter-evidence separately.
4. Mark evidence independently verified only after source inspection.
5. Assess conservatively; consensus is not evidence.
6. Persist the record in JSONL for auditability.
7. Revisit unresolved claims when new evidence becomes available.

## Verdict policy

- \`YES\`: at least two independently verified supporting items and no verified counter-evidence.
- \`NO\`: at least two independently verified counter-evidence items and no verified supporting evidence.
- \`PARTIALLY\`: verified evidence exists on both sides.
- \`UNRESOLVED\`: evidence is absent or insufficient.

This is a conservative baseline policy, not a universal scientific standard. Domain-specific review is still required.

## Persistence

- \`identity.json\`: identity and principles.
- \`memory.json\`: legacy seed memory, preserved for compatibility.
- \`research/records.jsonl\`: append-only research records.
- \`thoughts/\`: legacy generated research notes.

Do not put API keys in these files. Use environment variables or repository secrets.

## Current limitations

- The 99 agents are metadata-backed logical workers; parallel model execution and task routing are future work.
- The existing Anthropic adapter performs web search but does not yet normalize all citations into the evidence schema.
- Identity persistence is application state, not evidence of subjective experience.
- No automatic model-weight self-modification is performed.
