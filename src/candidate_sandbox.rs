//! Disposable candidate workspace evaluator.
//!
//! The evaluator never promotes a candidate or writes to the repository's
//! `main`. It snapshots the candidate directory, runs locked offline checks,
//! and restores the snapshot when a check fails. The failed workspace is kept
//! beside the artifact directory for diagnosis.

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

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(from).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let source = entry.path();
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
/// `candidate` must be a directory separate from the repository checkout.
pub fn evaluate(candidate: &Path, artifact_dir: &Path) -> Result<SandboxReport, String> {
    if !candidate.is_dir() || !candidate.join("Cargo.toml").is_file() {
        return Err("candidate must be a Rust workspace containing Cargo.toml".into());
    }
    if candidate == Path::new(".")
        || candidate == std::env::current_dir().map_err(|e| e.to_string())?
    {
        return Err("refusing to evaluate the active repository directory".into());
    }
    fs::create_dir_all(artifact_dir).map_err(|e| e.to_string())?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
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
}
