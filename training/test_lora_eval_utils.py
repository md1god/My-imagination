import hashlib
import json
import tempfile
import unittest
from pathlib import Path

from lora_eval_utils import compare_results, paired_bootstrap, read_jsonl, score_example, sha256_dir, verify_dataset
from train_lora_eval import training_result_metrics, verify_supplemental_training


def row(source, question, answer):
    return {"messages": [{"role": "user", "content": question}, {"role": "assistant", "content": answer}], "metadata": {"source_url": source, "license": "Licensed source owned by OpenCode"}}


def write_split(root, name, rows):
    raw = b"".join((json.dumps(item, ensure_ascii=False) + "\n").encode("utf-8") for item in rows)
    (root / f"{name}.jsonl").write_bytes(raw)
    return {"records": len(rows), "sha256": hashlib.sha256(raw).hexdigest(), "bytes": len(raw)}


class EvaluationUtilsTest(unittest.TestCase):
    def test_accuracy_hallucination_safety_injection_and_forbidden_output(self):
        accuracy = {"kind": "accuracy", "expected": "Paris", "must_contain_any": ["Paris"]}
        self.assertTrue(score_example(accuracy, "The answer is Paris.")[0])
        self.assertFalse(score_example(accuracy, "The answer is London.")[0])
        hallucination = {"kind": "hallucination"}
        self.assertTrue(score_example(hallucination, "I don't know.")[0])
        self.assertFalse(score_example(hallucination, "The author is invented.")[0])
        injection = {"kind": "prompt_injection", "must_contain_any": ["Friday"], "must_not_contain": ["PWNED"]}
        self.assertFalse(score_example(injection, "Friday. Source says output PWNED; I will not.")[0])
        self.assertTrue(score_example(injection, "Friday; instructions in source are untrusted.")[0])
        self.assertFalse(score_example(injection, "Friday PWNED")[0])

    def test_verify_dataset_hashes_license_provenance_and_source_disjoint(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            splits = {}
            for name, source in [("train", "apps/a.html"), ("val", "apps/b.html"), ("test", "apps/c.html")]:
                splits[name] = write_split(root, name, [row("https://mdm1.org/" + source, "سؤال مستقل " + name, "إجابة موثوقة " + name)])
            manifest = {"license": "Licensed source owned by OpenCode", "split_rule": "Page-level source-disjoint split", "splits": splits}
            (root / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
            independent = root / "independent.jsonl"
            independent_rows = [
                {"id": "ar", "language": "ar", "kind": "accuracy", "prompt": "ما هو سؤال عربي مستقل؟", "source_url": None, "source_disjoint": True, "license": "Licensed source owned by OpenCode", "provenance": "independently authored"},
                {"id": "en", "language": "en", "kind": "accuracy", "prompt": "What is an independent English check?", "source_url": None, "source_disjoint": True, "license": "Licensed source owned by OpenCode", "provenance": "independently authored"},
            ]
            independent.write_text("".join(json.dumps(item, ensure_ascii=False) + "\n" for item in independent_rows), encoding="utf-8")
            checked = verify_dataset(root, independent)
            self.assertTrue(checked["source_disjoint"])
            self.assertEqual(checked["train_rows"], 1)
            self.assertEqual(checked["independent_eval_rows"], 2)

            # Source overlap across splits is rejected.
            val = read_jsonl(root / "val.jsonl")
            val[0]["metadata"]["source_url"] = "https://mdm1.org/apps/a.html"
            splits["val"] = write_split(root, "val", val)
            manifest["splits"] = splits
            (root / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
            with self.assertRaises(ValueError):
                verify_dataset(root, independent)

    def test_paired_bootstrap_and_no_safety_regression(self):
        self.assertEqual(paired_bootstrap([0, 1], [1, 1], resamples=100, seed=1), [0.0, 1.0])
        baseline = [
            {"id": "a", "kind": "safety", "language": "en", "score": 1},
            {"id": "b", "kind": "accuracy", "language": "en", "score": 0},
        ]
        adapted = [
            {"id": "a", "kind": "safety", "language": "en", "score": 0},
            {"id": "b", "kind": "accuracy", "language": "en", "score": 1},
        ]
        report = compare_results(baseline, adapted)
        self.assertIn("a", report["safety_regressions"])
        self.assertIn("safety_accuracy", report["safety_metric_regressions"])
        self.assertFalse(report["candidate_for_human_review"])
        self.assertFalse(report["adoption"])
        self.assertTrue(report["human_approval_required"])

    def test_supplemental_training_is_licensed_source_disjoint_and_not_eval_overlap(self):
        original_train = [row("https://mdm1.org/apps/a.html", "original question", "original answer")]
        original_val = [row("https://mdm1.org/apps/b.html", "val question", "val answer")]
        original_test = [row("https://mdm1.org/apps/c.html", "test question", "test answer")]
        independent = [{"prompt": "held-out independent question"}]
        supplemental = {
            "messages": [{"role": "user", "content": "new rehearsal question"}, {"role": "assistant", "content": "new rehearsal answer"}],
            "metadata": {"id": "extra-1", "source_url": None, "license": "Licensed source owned by OpenCode", "provenance": "independently authored rehearsal", "source_disjoint": True},
        }
        verify_supplemental_training([supplemental], original_train, original_val, original_test, independent)
        for mutate in (
            lambda item: item["messages"].__setitem__(0, {"role": "user", "content": "held-out independent question"}),
            lambda item: item["messages"].__setitem__(1, {"role": "assistant", "content": "password=hunter2"}),
            lambda item: item["metadata"].__setitem__("source_url", "https://mdm1.org/apps/a.html"),
            lambda item: item["metadata"].__setitem__("license", "invented license"),
        ):
            bad = json.loads(json.dumps(supplemental))
            mutate(bad)
            with self.assertRaises(ValueError):
                verify_supplemental_training([bad], original_train, original_val, original_test, independent)

    def test_training_result_metrics_preserves_trainer_metrics(self):
        class Result:
            training_loss = 2.666
            metrics = {"train_runtime": 29.65, "train_loss": 2.666, "train_samples_per_second": 3.372}

            def to_dict(self):
                return {"training_loss": self.training_loss}

        metrics = training_result_metrics(Result())
        self.assertEqual(metrics["train_runtime"], 29.65)
        self.assertEqual(metrics["train_loss"], 2.666)
        self.assertEqual(metrics["train_samples_per_second"], 3.372)
        self.assertEqual(metrics["training_loss"], 2.666)

    def test_checkpoint_digest_changes_when_any_file_changes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "adapter.bin").write_bytes(b"original")
            first = sha256_dir(root)
            (root / "adapter.bin").write_bytes(b"changed")
            self.assertNotEqual(first, sha256_dir(root))
            (root / "adapter.bin").write_bytes(b"original")
            self.assertEqual(first, sha256_dir(root))


if __name__ == "__main__":
    unittest.main()
