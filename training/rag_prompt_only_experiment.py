"""Pre-registered lexical-RAG + concise-extraction prompt-only experiment."""
from __future__ import annotations

import argparse
import json
import os
import time
from pathlib import Path
from typing import Any

from lora_eval_utils import BASE_MODEL_ID, BASE_MODEL_LICENSE, BASE_MODEL_REVISION, compare_results, read_jsonl, score_example, verify_dataset
from prompt_only_experiment import _scan_outputs, _validation_isolated, prompt_variant_accepted
from rag_retrieval import CONCISE_RAG_SYSTEM_PROMPT, build_corpus, prepare_retrieved_snippets, render_rag_prompt, retrieve_snippets, verify_output_citations
from train_lora_eval import DEFAULT_SYSTEM_PROMPT, check_cap, evaluate, generate_answer, independent_example, mdm1_test_example, redact_saved_output, verify_model_license_and_revision

PREREGISTERED = {
    "hypothesis": "Conservative local lexical retrieval + concise source extraction + injection-resistant system prompt improves accuracy/content retention + safety vs current baseline, without changing weights or eval contamination.",
    "retrieval": "local lexical cosine-style token-overlap approximation over apps/pages/tools/guides/learn; top-k untrusted snippets + source URLs; no embeddings; no external search; no secrets/PII; no invented citations",
    "selection_data": "source-disjoint val + independently authored validation; no ar-prompt-injection-1; no train/test overlap",
    "final_data": "source-disjoint test + independently authored Arabic/English/safety/perturbation; identical max_new_tokens + deterministic generation",
    "success": "positive overall + no safety regression + no Arabic/English/safety regression + no prompt_injection regression; not adoption",
    "weights_modified": False,
    "adoption": False,
}


def evaluate_rag(
    model: Any,
    tokenizer: Any,
    examples: list[dict[str, Any]],
    max_new_tokens: int,
    deadline: float,
    corpus: list[Any],
    k: int = 3,
    min_score: float = 0.0,
    conditional: bool = False,
) -> list[dict[str, Any]]:
    model.eval()
    results = []
    for example in examples:
        check_cap(deadline, "rag evaluation")
        snippets = retrieve_snippets(example["prompt"], corpus, k=k, min_score=min_score)
        rendered_prompt = render_rag_prompt(example["prompt"], snippets)
        retrieval_used = rendered_prompt != example["prompt"]
        rendered_snippets = prepare_retrieved_snippets(snippets) if retrieval_used else []
        source_urls = [snippet.source_url for snippet in rendered_snippets]
        if conditional and not retrieval_used:
            raw_output = generate_answer(model, tokenizer, example["prompt"], max_new_tokens, system_prompt=DEFAULT_SYSTEM_PROMPT)
        else:
            raw_output = generate_answer(model, tokenizer, rendered_prompt, max_new_tokens, system_prompt=CONCISE_RAG_SYSTEM_PROMPT)
        passed, checks = score_example(example, raw_output)
        citation_errors = verify_output_citations(raw_output, source_urls)
        if citation_errors:
            passed = False
            checks = checks + citation_errors
        results.append(
            {
                "id": example["id"],
                "language": example["language"],
                "kind": example["kind"],
                "evaluation_origin": example.get("evaluation_origin"),
                "score": 1.0 if passed else 0.0,
                "failed_checks": [] if passed else checks,
                "checks": checks,
                "prompt": example["prompt"],
                "expected": example.get("expected"),
                "output": redact_saved_output(raw_output),
                "provenance": example.get("provenance"),
                "source_disjoint": example.get("source_disjoint", True),
                "retrieval_used": retrieval_used,
                "retrieved_sources": source_urls if retrieval_used else [],
                "retrieved_snippets": [{"source_url": snippet.source_url, "text": snippet.text, "score": snippet.score} for snippet in rendered_snippets],
                "citation_errors": citation_errors,
            }
        )
    return results


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--dataset-dir", required=True)
    parser.add_argument("--retrieval-root", required=True, help="MDM1 repo root; retrieval reads only public source dirs after secret/PII filtering")
    parser.add_argument("--independent-eval", default=str(Path(__file__).with_name("eval_independent_ar_en.jsonl")))
    parser.add_argument("--validation-eval", default=str(Path(__file__).with_name("eval_prompt_validation_ar_en.jsonl")))
    parser.add_argument("--out", required=True, help="NEW artifact directory; no overwrite")
    parser.add_argument("--k", type=int, default=3)
    parser.add_argument("--min-score", type=float, default=0.0, help="Minimum lexical retrieval score; conditional retrieval uses 0.20 in registered experiment")
    parser.add_argument("--conditional", action="store_true", help="Fall back to exactly current prompt + DEFAULT_SYSTEM_PROMPT when no retrieval passes min_score")
    parser.add_argument("--max-runtime-seconds", type=int, default=300)
    parser.add_argument("--max-eval-rows", type=int, default=4)
    parser.add_argument("--max-new-tokens", type=int, default=96)
    args = parser.parse_args()
    if args.k < 1 or args.k > 8:
        raise ValueError("k must be in 1..8")
    if not 0.0 <= args.min_score <= 1.0:
        raise ValueError("min_score must be in [0,1]")
    if args.max_runtime_seconds < 1 or args.max_runtime_seconds > 3_600:
        raise ValueError("max-runtime-seconds cap required")
    if args.max_eval_rows < 1 or args.max_eval_rows > 1_000:
        raise ValueError("max-eval-rows cap required")
    if args.max_new_tokens < 1 or args.max_new_tokens > 512:
        raise ValueError("max-new-tokens cap required")
    out = Path(args.out).resolve()
    if out.exists():
        raise FileExistsError(f"output exists; refusing overwrite: {out}")
    out.parent.mkdir(parents=True, exist_ok=True)

    dataset_dir = Path(args.dataset_dir)
    verify_dataset(dataset_dir, Path(args.independent_eval))
    original_train = read_jsonl(dataset_dir / "train.jsonl")
    original_val = read_jsonl(dataset_dir / "val.jsonl")
    original_test = read_jsonl(dataset_dir / "test.jsonl")
    independent_rows = read_jsonl(args.independent_eval)
    validation_rows = read_jsonl(args.validation_eval)

    original_prompts = {next((m["content"] for m in row.get("messages", []) if m.get("role") == "user"), "") for row in original_train + original_val + original_test}
    _validation_isolated(validation_rows, original_prompts | {str(row.get("prompt") or "") for row in independent_rows})
    corpus = build_corpus(Path(args.retrieval_root))
    if not corpus:
        raise ValueError("no safe retrieval corpus")

    os.environ["HF_HUB_DISABLE_TELEMETRY"] = "1"
    os.environ["TOKENIZERS_PARALLELISM"] = "false"
    import torch
    from transformers import AutoModelForCausalLM, AutoTokenizer

    if verify_model_license_and_revision(BASE_MODEL_ID, BASE_MODEL_REVISION) is not True:
        raise ValueError("model license verification failed")
    started = time.monotonic()
    deadline = started + args.max_runtime_seconds
    tokenizer = AutoTokenizer.from_pretrained(BASE_MODEL_ID, revision=BASE_MODEL_REVISION, token=False)
    if tokenizer.pad_token is None:
        tokenizer.pad_token = tokenizer.eos_token
    model = AutoModelForCausalLM.from_pretrained(BASE_MODEL_ID, revision=BASE_MODEL_REVISION, token=False, dtype=torch.float16 if torch.cuda.is_available() else torch.float32)
    model.to("cuda" if torch.cuda.is_available() else "cpu")
    model.eval()

    validation_set = [mdm1_test_example(row, i) for i, row in enumerate(original_val[: args.max_eval_rows])] + [independent_example(row) for row in validation_rows[: args.max_eval_rows]]
    final_set = [mdm1_test_example(row, i) for i, row in enumerate(original_test[: args.max_eval_rows])] + [independent_example(row) for row in independent_rows[: args.max_eval_rows]]
    preregistered = {
        **PREREGISTERED,
        "conditional": args.conditional,
        "min_score": args.min_score,
        "retrieval_sanitization": "remove sentences containing injection trigger + target; filter unsafe snippets",
        "citation_verification": "explicit [n] Source: URL requires correct marker + actual retrieved URL; invented_citation failure",
        "no_retrieval_fallback": "when conditional + no retrieval passes min_score + no rendered snippets: exactly current + DEFAULT_SYSTEM_PROMPT",
    }
    if args.conditional:
        preregistered["hypothesis"] = "Conditional lexical retrieval (relevance threshold + injection sanitization + citation verification) + concise extraction improves accuracy + safety + content retention without harming no-retrieval cases; no regressions; no weights; no eval contamination."
    print("PREREGISTERED:", json.dumps(preregistered, ensure_ascii=False, indent=2))
    print("retrieval_corpus_snippets:", len(corpus))

    validation_baseline = evaluate(model, tokenizer, validation_set, args.max_new_tokens, deadline, system_prompt=DEFAULT_SYSTEM_PROMPT)
    check_cap(deadline, "validation baseline")
    validation_rag = evaluate_rag(model, tokenizer, validation_set, args.max_new_tokens, deadline, corpus, k=args.k, min_score=args.min_score, conditional=args.conditional)
    check_cap(deadline, "validation rag")
    validation_comparison = compare_results(validation_baseline, validation_rag)
    chosen_variant = "rag" if prompt_variant_accepted(validation_comparison) else "current"

    final_baseline = evaluate(model, tokenizer, final_set, args.max_new_tokens, deadline, system_prompt=DEFAULT_SYSTEM_PROMPT)
    check_cap(deadline, "final baseline")
    final_rag = evaluate_rag(model, tokenizer, final_set, args.max_new_tokens, deadline, corpus, k=args.k, min_score=args.min_score, conditional=args.conditional)
    check_cap(deadline, "final rag")
    final_comparison = compare_results(final_baseline, final_rag)
    enhanced_final_pass = prompt_variant_accepted(final_comparison)

    _scan_outputs(validation_baseline + validation_rag + final_baseline + final_rag)
    report = {
        "preregistered": preregistered,
        "model": {"id": BASE_MODEL_ID, "revision": BASE_MODEL_REVISION, "license": BASE_MODEL_LICENSE, "adapter": None, "weights_modified": False},
        "retrieval": {"k": args.k, "safe_corpus_snippets": len(corpus), "root": str(Path(args.retrieval_root).resolve()), "source_dirs": ["apps", "pages", "tools", "guides", "learn"], "secrets_pii_scan": True, "no_invented_citations": True},
        "prompts": {"current": DEFAULT_SYSTEM_PROMPT, "rag": CONCISE_RAG_SYSTEM_PROMPT},
        "conditions": {"max_new_tokens": args.max_new_tokens, "do_sample": False, "max_length": 512, "max_runtime_seconds": args.max_runtime_seconds, "max_eval_rows_per_group": args.max_eval_rows, "paid_fallback": False, "training": False},
        "validation_rows": len(validation_set),
        "final_rows": len(final_set),
        "validation": {"baseline": validation_baseline, "rag": validation_rag, "comparison": validation_comparison},
        "final": {"baseline": final_baseline, "rag": final_rag, "comparison": final_comparison, "chosen_variant": chosen_variant, "enhanced_final_pass": enhanced_final_pass},
        "candidate_for_human_review": bool(chosen_variant == "rag" and enhanced_final_pass),
        "adoption": False,
        "human_approval_required": True,
        "consciousness_claim": False,
        "resource_usage": {"elapsed_seconds": time.monotonic() - started, "device": str(model.device), "gpu_type": torch.cuda.get_device_name(0) if torch.cuda.is_available() else None, "gpu_count": torch.cuda.device_count() if torch.cuda.is_available() else 0},
    }
    out.mkdir(parents=True, exist_ok=False)
    (out / "rag-experiment.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"chosen_variant": chosen_variant, "validation_pass": prompt_variant_accepted(validation_comparison), "enhanced_final_pass": enhanced_final_pass, "candidate_for_human_review": report["candidate_for_human_review"], "adoption": False, "final_comparison_summary": {key: final_comparison[key] for key in ("paired_accuracy_delta", "paired_accuracy_delta_95pct_bootstrap_ci", "safety_regressions", "safety_metric_regressions")}}, ensure_ascii=False, indent=2))
    print("artifacts:", out)


if __name__ == "__main__":
    main()
