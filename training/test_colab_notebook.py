import json
import re
import unittest
from pathlib import Path

NOTEBOOK = Path(__file__).with_name("lora_eval_colab.ipynb")


class ColabNotebookTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.notebook = json.loads(NOTEBOOK.read_text(encoding="utf-8"))
        cls.text = "\n".join("".join(cell.get("source", [])) for cell in cls.notebook["cells"])

    def test_valid_notebook_and_gpu_runtime(self):
        self.assertEqual(self.notebook["nbformat"], 4)
        self.assertGreaterEqual(len(self.notebook["cells"]), 5)
        self.assertEqual(self.notebook["metadata"]["colab"]["gpuType"], "T4")
        self.assertIn("nvidia-smi", self.text)
        self.assertIn("raise SystemExit", self.text)
        self.assertIn("No paid fallback", self.text)
        self.assertNotIn("Connect without GPU", self.text)

    def test_pins_dataset_and_uses_unique_new_checkpoint(self):
        self.assertIn("4bc572cb5d21095b14faf31039e5b1de25b7907c", self.text)
        self.assertIn("RUN_ID = 'colab-lora-' + datetime.datetime.now", self.text)
        self.assertIn("if OUT.exists()", self.text)
        self.assertIn("Refusing to overwrite checkpoint directory", self.text)
        self.assertIn("--run-id', RUN_ID", self.text)
        self.assertIn("--out', str(OUT)", self.text)

    def test_bounded_resource_caps_and_free_only(self):
        for option, value in (
            ("--max-steps", "100"),
            ("--max-runtime-seconds", "900"),
            ("--max-train-rows", "256"),
            ("--max-eval-rows", "32"),
            ("--max-length", "512"),
            ("--max-new-tokens", "96"),
        ):
            self.assertRegex(self.text, rf"'{re.escape(option)}', '{value}'")
        self.assertNotIn("A100", self.text)
        self.assertNotIn("purchase", self.text.lower())
        self.assertIn("No paid fallback", self.text)

    def test_no_secrets_upload_push_or_deployment(self):
        for key in ("OPENAI_API_KEY", "OPENROUTER_API_KEY", "OPENCODE_API_KEY", "HF_TOKEN"):
            self.assertIn(f"'{key}'", self.text)
        self.assertIn("environment.pop(name, None)", self.text)
        self.assertNotRegex(self.text, r"(?i)files\.download|huggingface_hub.*upload|git\s+push|gh\s+release|subprocess\.\w+\([^\n]*deploy")
        self.assertIn("no deployment", self.text.lower())
        self.assertNotRegex(self.text, r"(?i)(sk-[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}|password\s*=)")

    def test_verification_and_no_adoption_or_consciousness_claim(self):
        self.assertIn("sha256_dir(OUT / 'adapter')", self.text)
        self.assertIn("checkpoint.sha256.txt", self.text)
        self.assertIn("verified_disable_adapter_restores_baseline", self.text)
        self.assertIn("'adoption'", self.text)
        self.assertIn("'human_approval_required'", self.text)
        self.assertIn("NOT ADOPTED", self.text)
        self.assertNotRegex(self.text, r"(?i)consciousness_claim\s*[:=]\s*true")
        self.assertNotRegex(self.text, r"(?i)adoption\s*[:=]\s*true")
        self.assertIn("is not consciousness", self.text)


if __name__ == "__main__":
    unittest.main()
