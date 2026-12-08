"""Bounded LoRA smoke training over the Arabic FAQ SFT dataset.

This proves the training loop end to end on a free GPU (or CPU) with a small,
openly licensed base model. It is NOT a full training run, NOT a scientific
evaluation and NOT evidence of consciousness: 20 optimizer steps cannot produce
a useful adapter. Adoption of any adapter requires human approval after a
held-out evaluation (see docs/TRAINING_PROTOCOL.md).

Usage: python training/train_lora_smoke.py [--max-steps 20]
"""
import argparse
import json
import os
import random
import urllib.request

import torch
from datasets import Dataset
from peft import LoraConfig, get_peft_model
from transformers import (
    AutoModelForCausalLM,
    AutoTokenizer,
    DataCollatorForLanguageModeling,
    Trainer,
    TrainingArguments,
)

DATA_BASE = "https://raw.githubusercontent.com/md1god/MDM1.org/main/training/lora-faq-ar/"
DEFAULT_MODEL = os.environ.get("MD1_BASE_MODEL", "Qwen/Qwen2.5-0.5B-Instruct")


def load_split(split, timeout=60):
    url = DATA_BASE + split + ".jsonl"
    with urllib.request.urlopen(url, timeout=timeout) as response:
        text = response.read().decode("utf-8")
    rows = [json.loads(line) for line in text.splitlines() if line.strip()]
    for row in rows:
        if not row.get("messages") or row["messages"][0]["role"] != "user":
            raise ValueError("unexpected dataset row shape")
    return rows


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--max-steps", type=int, default=20)
    parser.add_argument("--max-length", type=int, default=512)
    parser.add_argument("--out", default="lora-adapter-smoke")
    parser.add_argument("--model", default=DEFAULT_MODEL)
    args = parser.parse_args()

    torch.manual_seed(0)
    random.seed(0)
    has_cuda = torch.cuda.is_available()
    print("cuda_available:", has_cuda, "devices:", torch.cuda.device_count())
    if has_cuda:
        print("gpu:", torch.cuda.get_device_name(0))

    tokenizer = AutoTokenizer.from_pretrained(args.model)
    if tokenizer.pad_token is None:
        tokenizer.pad_token = tokenizer.eos_token
    model = AutoModelForCausalLM.from_pretrained(args.model, torch_dtype=torch.float32)
    model.config.use_cache = False
    lora = LoraConfig(
        r=8,
        lora_alpha=16,
        lora_dropout=0.05,
        bias="none",
        task_type="CAUSAL_LM",
        target_modules=["q_proj", "v_proj"],
    )
    model = get_peft_model(model, lora)
    model.print_trainable_parameters()

    rows = load_split("train")
    print("train_rows:", len(rows))

    def to_text(row):
        return tokenizer.apply_chat_template(
            row["messages"], tokenize=False, add_generation_prompt=False
        )

    dataset = Dataset.from_list([{"text": to_text(row)} for row in rows])
    encoded = dataset.map(
        lambda batch: tokenizer(
            batch["text"], truncation=True, max_length=args.max_length
        ),
        remove_columns=["text"],
    )
    collator = DataCollatorForLanguageModeling(tokenizer, mlm=False)
    training_args = TrainingArguments(
        output_dir=args.out,
        max_steps=args.max_steps,
        per_device_train_batch_size=2,
        gradient_accumulation_steps=2,
        learning_rate=2e-4,
        logging_steps=5,
        save_strategy="no",
        report_to=[],
        fp16=has_cuda,
        use_cpu=not has_cuda,
    )
    trainer = Trainer(
        model=model, args=training_args, train_dataset=encoded, data_collator=collator
    )
    result = trainer.train()
    print("smoke_train_loss:", result.training_loss, "steps:", args.max_steps)
    model.save_pretrained(args.out)
    tokenizer.save_pretrained(args.out)
    print(
        "saved adapter to",
        args.out,
        "(smoke only; not evaluated and not adopted; human approval required)",
    )


if __name__ == "__main__":
    main()
