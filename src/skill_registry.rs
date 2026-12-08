//! Append-only skill proposal registry.
//!
//! A proposal records an untrusted suggestion for a future skill. It is
//! never applied by this module: `applied` is always `false`, no skill
//! file (`skills/CORE_SKILLS.md` or otherwise) is created or modified,
//! and adoption remains a separate human decision. Proposals are data
//! for review, in the same spirit as the candidate sandbox.

use crate::organism::now;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

pub const DEFAULT_PATH: &str = "organism/skill_proposals.jsonl";
const MAX_NAME_CHARS: usize = 64;
const MAX_SUMMARY_CHARS: usize = 1_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkillProposal {
    pub id: String,
    pub name: String,
    pub version: u64,
    pub summary: String,
    pub status: String,
    pub applied: bool,
    pub created_at_unix: u64,
    pub note: String,
}

fn validate_name(name: &str) -> Result<(), String> {
    let valid = !name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if valid {
        Ok(())
    } else {
        Err(format!(
            "skill name must be 1..={MAX_NAME_CHARS} chars of [a-z0-9_-]: {name}"
        ))
    }
}

pub fn list_at(path: &Path) -> Result<Vec<SkillProposal>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut proposals = Vec::new();
    for (index, line) in raw.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let proposal: SkillProposal = serde_json::from_str(line)
            .map_err(|error| format!("skill proposal line {}: {error}", index + 1))?;
        proposals.push(proposal);
    }
    Ok(proposals)
}

/// Record a new proposal for `name` at `path`. The version is the count
/// of prior proposals with the same name plus one. Nothing is applied.
pub fn propose_at(
    path: &Path,
    name: &str,
    summary: &str,
    created_at_unix: u64,
) -> Result<SkillProposal, String> {
    validate_name(name)?;
    let summary = summary.trim();
    if summary.is_empty() || summary.chars().count() > MAX_SUMMARY_CHARS {
        return Err(format!(
            "skill summary must be 1..={MAX_SUMMARY_CHARS} characters"
        ));
    }
    let existing = list_at(path)?;
    let version = existing.iter().filter(|item| item.name == name).count() as u64 + 1;
    let proposal = SkillProposal {
        id: format!("{name}-v{version}-{created_at_unix}"),
        name: name.to_string(),
        version,
        summary: summary.to_string(),
        status: "proposed".to_string(),
        applied: false,
        created_at_unix,
        note: "proposal only; never applied automatically; adoption requires human approval"
            .to_string(),
    };
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    file.write_all(
        serde_json::to_string(&proposal)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )
    .map_err(|e| e.to_string())?;
    file.write_all(b"\n").map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
    Ok(proposal)
}

pub fn propose(name: &str, summary: &str) -> Result<SkillProposal, String> {
    propose_at(Path::new(DEFAULT_PATH), name, summary, now())
}

pub fn list() -> Result<Vec<SkillProposal>, String> {
    list_at(Path::new(DEFAULT_PATH))
}

pub fn default_path() -> PathBuf {
    PathBuf::from(DEFAULT_PATH)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "md1-skill-registry-{}-{tag}-{}",
            std::process::id(),
            now()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir.join("skill_proposals.jsonl")
    }

    #[test]
    fn proposals_are_versioned_and_never_applied() {
        let path = temp_path("versions");
        let first =
            propose_at(&path, "web-verification", "check quotes against pages", 100).unwrap();
        let second =
            propose_at(&path, "web-verification", "also check publisher hosts", 200).unwrap();
        assert_eq!(first.version, 1);
        assert_eq!(second.version, 2);
        assert!(!first.applied && !second.applied);
        assert_eq!(second.status, "proposed");
        let listed = list_at(&path).unwrap();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[1].summary, "also check publisher hosts");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn invalid_names_summaries_and_corrupt_lines_are_rejected() {
        let path = temp_path("invalid");
        assert!(propose_at(&path, "../escape", "x", 1).is_err());
        assert!(propose_at(&path, "UPPER", "x", 1).is_err());
        assert!(propose_at(&path, "ok-name", "   ", 1).is_err());
        assert!(list_at(&path).unwrap().is_empty());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{broken\n").unwrap();
        assert!(list_at(&path).is_err());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
