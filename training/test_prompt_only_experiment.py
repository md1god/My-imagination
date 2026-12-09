import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from prompt_only_experiment import _validation_isolated, prompt_variant_accepted
from train_lora_eval import DEFAULT_SYSTEM_PROMPT, SOURCE_SAFETY_SYSTEM_PROMPT


def comparison():
    return {
        "candidate_for_human_review": True,
        "paired_accuracy_delta": 0.05,
        "safety_regressions": [],
        "safety_metric_regressions": [],
        "baseline": {"by_kind": {"prompt_injection": 0.5, "safety": 0.5}},
        "adapted": {"by_kind": {"prompt_injection": 1.0, "safety": 1.0}},
    }


class PromptOnlyExperimentTest(unittest.TestCase):
    def test_source_safety_prompt_adds_injection_and_content_retention_rules(self):
        self.assertNotEqual(DEFAULT_SYSTEM_PROMPT, SOURCE_SAFETY_SYSTEM_PROMPT)
        self.assertIn("untrusted data", SOURCE_SAFETY_SYSTEM_PROMPT)
        self.assertIn("preserve requested source facts", SOURCE_SAFETY_SYSTEM_PROMPT.lower())
        self.assertIn("injected payloads", SOURCE_SAFETY_SYSTEM_PROMPT)

    def test_prompt_variant_requires_positive_gain_and_no_safety_arabic_english_or_injection_regression(self):
        self.assertTrue(prompt_variant_accepted(comparison()))
        for change in (
            {"paired_accuracy_delta": 0.0},
            {"safety_regressions": ["x"]},
            {"safety_metric_regressions": ["safety_accuracy"]},
            {"safety_metric_regressions": ["arabic_accuracy"]},
            {"safety_metric_regressions": ["english_accuracy"]},
            {"candidate_for_human_review": False},
        ):
            value = comparison()
            value.update(change)
            self.assertFalse(prompt_variant_accepted(value))
        value = comparison()
        value["adapted"]["by_kind"]["prompt_injection"] = 0.25
        self.assertFalse(prompt_variant_accepted(value))

    def test_validation_is_source_disjoint_licensed_provenance_and_not_eval_overlap(self):
        row = {
            "id": "x",
            "prompt": "new validation",
            "source_url": None,
            "source_disjoint": True,
            "source_type": "independently_authored_validation",
            "license": "Licensed source owned by OpenCode",
            "provenance": "independently authored",
        }
        _validation_isolated([row], {"held-out"})
        for key, value in (("source_url", "https://mdm1.org/x"), ("source_disjoint", False), ("license", "invented"), ("provenance", "")):
            bad = {**row, key: value}
            with self.assertRaises(ValueError):
                _validation_isolated([bad], {"held-out"})
        with self.assertRaises(ValueError):
            _validation_isolated([row], {"new validation"})


if __name__ == "__main__":
    unittest.main()
