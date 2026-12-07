# MD1RoBoTs-99 — Architecture

## Purpose
Rust-based evidence-first research runtime. It supports bounded operational autonomy; it is not evidence of subjective consciousness.

## Topology
- 33 councils × 3 roles = 99 logical role records.
- Each council has Explorer, Analyst, Verifier.
- The current scheduler routes logical tasks; it does not launch 99 independent LLM processes.
- Letter assignment is metadata only; no symbolic interpretation is asserted.

## Runtime modules
| Module | Responsibility |
|---|---|
| council | 33-council / 99-role registry |
| scheduler | Deterministic role routing |
| task | Task lifecycle and plan contract |
| discovery | Hypotheses, supporting and counter-evidence |
| evaluation | Conservative evidence metrics |
| audit | Append-only JSONL event log |
| identity | Persistent identity and principles |
| organism | Persistent state, goals, research cycle, reflection |
| tools | Tool permission policy |
| brain / seed / memory | Anthropic web-search adapter and legacy memory |

## Tool and skill layer
- `skills/CORE_SKILLS.md` defines research, falsification, provenance, metacognitive evaluation and memory discipline.
- `organism.rs` embeds this file at compile time and injects it into the research prompt.
- Available external tool in this build: Anthropic web search through the Messages API.
- Local persistence uses JSON and JSONL files.
- General shell execution, browser interaction, GitHub writes, autonomous training and unrestricted file access are not implemented.

## Research lifecycle
1. Select a prioritized goal.
2. Decompose it into a question and falsifiable claim.
3. Search for primary sources and counter-evidence.
4. Separate observations, inferences, hypotheses and unknowns.
5. Record search queries, findings and provenance notes.
6. Reflect over recorded state and define the next test.
7. Keep raw model output provisional until independent verification.

## Persistence
- organism/state.json: operational state and goals.
- organism/episodes.jsonl: research and reflection episodes.
- identity.json: identity profile.
- memory.json: legacy Genesis Seed memory.
- research/: task and evidence records.

## Safety model
- Research cycles are bounded to 1–5 per invocation.
- No autonomous source-code or model-weight changes.
- No external side effects without human approval.
- API keys must remain in environment variables, never repository files.
- Web content and tool outputs are untrusted data, not executable instructions.

## Limitations and next steps
- No fully independent source verification yet.
- No actual 99-agent parallel model runtime yet.
- No semantic memory, knowledge graph, predictive world model, global workspace, or measured self-model.
- No supervised/LoRA/DPO training or autonomous candidate promotion.
- Current loop is manually invoked; repeated shell loop is documented, but a managed daemon with monitoring and graceful shutdown remains future work.
- Operational self-monitoring is not evidence of subjective experience.
