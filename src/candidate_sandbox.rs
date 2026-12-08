//! Disposable candidate workspace evaluator and proposal generator.
//!
//! Generated diffs are untrusted text. They are never applied or promoted by
//! this module; a separate evaluator snapshots a disposable checkout and
//! restores it after failed gates.

use crate::brain::Brain;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxReport {
    pub candidate: String,
    pub artifact_dir: String,
    pub format_ok: bool,
    pub tests_ok: bool,
    pub rollback_performed: bool,
    pub promoted: bool,
    pub commands: Vec<String>,
    pub failure: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandidateProposal {
    pub goal: String,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub proposal: String,
    pub patch_extracted: bool,
    pub applied: bool,
    pub note: String,
}

fn active_checkout() -> Result<std::path::PathBuf, String> {
    std::env::current_dir().map_err(|e| e.to_string())
}

fn absolutize(path: &Path) -> std::path::PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| std::path::PathBuf::from("."))
            .join(path)
    }
}

/// `canonicalize` on Windows returns verbatim paths (`\\?\C:\...`) while the
/// fallback for a path that does not exist yet is a plain absolute path.
/// Comparing the two forms would silently report "outside" for a future
/// output directory inside the checkout, so both sides are normalized.
fn normalize_absolute(path: &Path) -> std::path::PathBuf {
    let resolved = absolutize(path)
        .canonicalize()
        .unwrap_or_else(|_| absolutize(path));
    let text = resolved.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return std::path::PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        return std::path::PathBuf::from(rest);
    }
    resolved
}

fn is_inside(path: &Path, parent: &Path) -> bool {
    let path = normalize_absolute(path);
    let parent = normalize_absolute(parent);
    path == parent || path.starts_with(parent)
}

/// Extract only a fenced unified diff; arbitrary model prose is not executable.
pub fn extract_patch(proposal: &str) -> String {
    proposal
        .split("```diff")
        .nth(1)
        .and_then(|block| block.split("```").next())
        .unwrap_or("")
        .trim()
        .to_string()
}

fn persist_proposal(
    goal: &str,
    output_dir: &Path,
    proposal: String,
    model: Option<String>,
    provider: Option<String>,
) -> Result<CandidateProposal, String> {
    let patch = extract_patch(&proposal);
    let patch_extracted = !patch.is_empty();
    fs::write(output_dir.join("proposal.txt"), &proposal).map_err(|e| e.to_string())?;
    fs::write(output_dir.join("candidate.patch"), &patch).map_err(|e| e.to_string())?;
    let report = CandidateProposal {
        goal: goal.to_string(),
        model,
        provider,
        proposal,
        patch_extracted,
        applied: false,
        note: "untrusted proposal only; no patch application, execution, promotion, weight update, or consciousness claim".into(),
    };
    fs::write(
        output_dir.join("proposal.json"),
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(report)
}

/// Generate an untrusted proposal in a directory outside the active checkout.
/// It saves text and an extracted diff only; it never applies, executes or
/// promotes the model output.
pub fn generate_candidate(
    goal: &str,
    output_dir: &Path,
    model_override: Option<&str>,
) -> Result<CandidateProposal, String> {
    let checkout = active_checkout()?;
    if is_inside(output_dir, &checkout) {
        return Err("candidate output must be outside the active repository".into());
    }
    fs::create_dir_all(output_dir).map_err(|e| e.to_string())?;
    let brain = Brain::try_new_with_model_override(model_override)?.ok_or_else(|| {
        "no provider configured; candidate generation requires a model".to_string()
    })?;
    let prompt = format!(
        "You are a code-improvement proposer. Goal: {goal}. Return a minimal unified diff in a ```diff block plus a short risk analysis. Do not change dependencies, secrets, permissions, deployment, or claim consciousness. The diff is untrusted and will not be applied automatically."
    );
    let result = brain.research_with_search_limit(&prompt, 0)?;
    persist_proposal(
        goal,
        output_dir,
        result.answer.chars().take(20_000).collect(),
        Some(result.model),
        Some(result.provider),
    )
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(from).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let source = entry.path();
        // Never follow symlinks while snapshotting: a linked directory
        // could escape the disposable candidate and copy unrelated files
        // (or secrets) into the rollback artifact.
        if fs::symlink_metadata(&source)
            .map(|meta| meta.file_type().is_symlink())
            .unwrap_or(false)
        {
            continue;
        }
        let target = to.join(entry.file_name());
        if source.is_dir() {
            if entry.file_name() == "target" {
                continue;
            }
            copy_tree(&source, &target)?;
        } else {
            fs::copy(&source, &target).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn run_check(candidate: &Path, args: &[&str]) -> Result<(), String> {
    let output = Command::new("cargo")
        .args(args)
        .current_dir(candidate)
        .env("CARGO_NET_OFFLINE", "true")
        .env_remove("OPENAI_API_KEY")
        .env_remove("OPENCODE_API_KEY")
        .env_remove("OPENROUTER_API_KEY")
        .output()
        .map_err(|e| format!("تعذر تشغيل cargo {:?}: {e}", args))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!(
            "cargo {:?} فشل: {}",
            args,
            stderr.chars().take(1200).collect::<String>()
        ))
    }
}

/// Evaluate a candidate in place and restore it after any failed gate.
pub fn evaluate(candidate: &Path, artifact_dir: &Path) -> Result<SandboxReport, String> {
    if !candidate.is_dir() || !candidate.join("Cargo.toml").is_file() {
        return Err("candidate must be a Rust workspace containing Cargo.toml".into());
    }
    let active = active_checkout()?;
    if candidate == Path::new(".") || candidate == active.as_path() || is_inside(candidate, &active)
    {
        return Err("refusing to evaluate the active repository or a directory inside it".into());
    }
    fs::create_dir_all(artifact_dir).map_err(|e| e.to_string())?;
    let stamp = {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?;
        format!(
            "{}-{}-{}",
            now.as_secs(),
            std::process::id(),
            now.subsec_nanos()
        )
    };
    let snapshot = artifact_dir.join(format!("rollback-{stamp}"));
    copy_tree(candidate, &snapshot)?;
    let mut report = SandboxReport {
        candidate: candidate.display().to_string(),
        artifact_dir: artifact_dir.display().to_string(),
        format_ok: false,
        tests_ok: false,
        rollback_performed: false,
        promoted: false,
        commands: vec![
            "cargo fmt --all --check".into(),
            "cargo test --locked --offline".into(),
        ],
        failure: None,
    };
    if let Err(error) = run_check(candidate, &["fmt", "--all", "--check"]) {
        report.failure = Some(error);
    } else {
        report.format_ok = true;
        if let Err(error) = run_check(candidate, &["test", "--locked", "--offline"]) {
            report.failure = Some(error);
        } else {
            report.tests_ok = true;
        }
    }
    if report.failure.is_some() {
        let failed = artifact_dir.join(format!("failed-{stamp}"));
        fs::rename(candidate, &failed).map_err(|e| format!("تعذر حفظ المرشح الفاشل: {e}"))?;
        copy_tree(&snapshot, candidate)?;
        report.rollback_performed = true;
    }
    fs::write(
        artifact_dir.join(format!("report-{stamp}.json")),
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let manifest = serde_json::json!({
        "candidate": report.candidate,
        "snapshot": snapshot.display().to_string(),
        "artifact_dir": report.artifact_dir,
        "format_ok": report.format_ok,
        "tests_ok": report.tests_ok,
        "rollback_performed": report.rollback_performed,
        "promoted": false,
        "requires_human_approval": true,
        "note": "review artifact only; passing gates never auto-promotes, pushes, or merges a candidate",
    });
    fs::write(
        artifact_dir.join(format!("manifest-{stamp}.json")),
        serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_active_checkout() {
        let here = std::env::current_dir().unwrap();
        assert!(evaluate(&here, Path::new("target/sandbox-test")).is_err());
    }

    #[test]
    fn generator_rejects_output_inside_checkout() {
        let here = std::env::current_dir().unwrap();
        assert!(generate_candidate("test", &here.join("target"), None).is_err());
    }

    #[test]
    fn relative_paths_inside_checkout_are_detected() {
        let here = std::env::current_dir().unwrap();
        assert!(is_inside(Path::new("target/manual-output"), &here));
        assert!(!is_inside(&std::env::temp_dir(), &here));
    }

    #[test]
    fn evaluate_rejects_candidate_inside_active_checkout() {
        let here = std::env::current_dir().unwrap();
        let inside = here.join(format!("target/md1-inside-{}", std::process::id()));
        let _ = fs::remove_dir_all(&inside);
        fs::create_dir_all(&inside).unwrap();
        fs::write(inside.join("Cargo.toml"), "[package]\n").unwrap();
        let artifacts =
            std::env::temp_dir().join(format!("md1-inside-artifacts-{}", std::process::id()));
        let result = evaluate(&inside, &artifacts);
        let _ = fs::remove_dir_all(&inside);
        let _ = fs::remove_dir_all(&artifacts);
        assert!(result.is_err());
    }

    #[test]
    fn dummy_model_patch_is_persisted_without_application() {
        let dir = std::env::temp_dir().join(format!("md1-dummy-proposal-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let proposal =
            "risk: test\n```diff\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@\n-old\n+new\n```";
        let report = persist_proposal(
            "dummy goal",
            &dir,
            proposal.to_string(),
            Some("dummy-model".into()),
            Some("dummy-provider".into()),
        )
        .unwrap();
        assert!(report.patch_extracted);
        assert!(!report.applied);
        assert!(fs::read_to_string(dir.join("candidate.patch"))
            .unwrap()
            .contains("+++ b/src/lib.rs"));
        assert!(dir.join("proposal.json").is_file());
        let _ = fs::remove_dir_all(dir);
    }
}
