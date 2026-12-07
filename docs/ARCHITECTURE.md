# MD1RoBoTs-99 — Architecture

## Purpose
Rust-based evidence-first research framework. It is software infrastructure, not a claim of machine consciousness.

## Topology
- 33 councils × 3 roles = 99 logical agent records.
- Each council has Explorer, Analyst, Verifier.
- Muqatta'at letter assignment is metadata only; no symbolic interpretation is asserted.
- The current scheduler routes logical tasks. It does not run 99 model instances.

## Runtime modules
| Module | Responsibility |
|---|---|
| council | 33-council/99-agent registry |
| scheduler | Deterministic role routing |
| task | Task lifecycle and plan contract |
| discovery | Hypothesis, supporting/counter evidence, verdict |
| evaluation | Transparent minimum evidence metrics |
| audit | Append-only JSONL event log |
| identity | Persistent identity and principles |\n| organism | Persistent self-model, bounded goals, research cycles and reflection episodes |
| tools | Permission policy |
| brain / seed / memory | Existing Anthropic search adapter and Genesis Seed memory |

## Discovery lifecycle
1. State a question and falsifiable claim.
2. Gather source material with locators.
3. Separate supporting and counter-evidence.
4. Verify source content independently.
5. Evaluate conservatively; consensus is not evidence.
6. Persist task and research events.
7. Revisit unresolved claims when new evidence appears.

## Verdict baseline
- YES: at least two independent verified supporting sources and no verified counter-evidence.
- NO: at least two independent verified counter-sources and no verified support.
- PARTIALLY: verified evidence on both sides.
- UNRESOLVED: evidence absent or insufficient.

This is a configurable conservative baseline, not a universal scientific standard.

## Persistence
- identity.json: identity profile.
- memory.json: legacy Genesis Seed memory.
- research/tasks.jsonl: task plans.
- research/records.jsonl: hypothesis/evidence records.
- thoughts/: legacy research notes.

Never store API keys in repository files.

## Limitations
- 99 are logical agents, not independent live LLM processes.
- The current task command plans and routes work locally; it does not execute web research.
- Anthropic web search remains available through the legacy seed command.
- The organism loop is bounded and manually invoked; it is not a continuously running service.\n- Its self-model and reflection are computational state/log analysis, not evidence of subjective experience.\n- Citation normalization, semantic memory, voice, vision, autonomous training and UI remain roadmap work.
- Identity is application state, not subjective experience.
