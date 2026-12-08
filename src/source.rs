use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceRecord {
    pub url: String,
    pub title: String,
    pub publisher: String,
    pub quote: String,
    pub locator: String,
    pub verified: bool,
    pub supports_claim: bool,
    /// Publication date when a provider actually supplies one. `None` means
    /// unknown; it is never inferred from fetch time or page content.
    #[serde(default)]
    pub published_at: Option<String>,
    /// Character offset of the normalized quote inside the normalized
    /// fetched page text, when the evidence filter computed it.
    #[serde(default)]
    pub quote_offset_chars: Option<usize>,
}

pub fn canonical_url(raw: &str) -> Option<String> {
    let parsed = url::Url::parse(raw.trim()).ok()?;
    if parsed.scheme() != "https" || parsed.host_str().is_none() {
        return None;
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return None;
    }
    Some(parsed.to_string())
}

pub fn publisher_from_url(raw: &str) -> String {
    let Some(parsed) = url::Url::parse(raw).ok() else {
        return String::new();
    };
    parsed
        .host_str()
        .unwrap_or_default()
        .trim_start_matches("www.")
        .to_lowercase()
}

pub fn normalize_quote(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn quote_matches_page(quote: &str, page_text: &str) -> bool {
    let q = normalize_quote(quote);
    let p = normalize_quote(page_text);
    q.chars().count() >= 24 && p.contains(&q)
}

pub fn verify_record(record: &mut SourceRecord, page_text: &str) -> bool {
    let ok = canonical_url(&record.url).is_some() && quote_matches_page(&record.quote, page_text);
    record.verified = ok;
    if record.publisher.is_empty() {
        record.publisher = publisher_from_url(&record.url);
    }
    record.locator = canonical_url(&record.url).unwrap_or_else(|| record.url.clone());
    ok
}

pub fn dedupe(records: &mut Vec<SourceRecord>) {
    let mut seen: HashSet<String> = HashSet::new();
    records.retain(|r| {
        let url = canonical_url(&r.url).unwrap_or_default();
        let key = format!("{}|{}", url, normalize_quote(&r.quote));
        if key == "|" || !seen.insert(key) {
            return false;
        }
        true
    });
}

pub fn independent_publishers(records: &[SourceRecord]) -> usize {
    let mut seen: HashSet<String> = HashSet::new();
    for r in records.iter().filter(|r| r.verified) {
        let p = if r.publisher.is_empty() {
            publisher_from_url(&r.url)
        } else {
            r.publisher.to_lowercase()
        };
        if !p.is_empty() {
            seen.insert(p);
        }
    }
    seen.len()
}

/// Conservative lexical claim support: verified quote must share meaningful tokens with claim.
/// This is NOT semantic entailment proof; it is a transparent heuristic.
pub fn lexical_claim_support(claim: &str, quote: &str) -> bool {
    let stop = [
        "the", "and", "for", "with", "that", "this", "from", "are", "was", "were", "have", "has",
        "had", "not", "but", "you", "your", "our", "their", "its", "into", "about", "than", "then",
        "when", "what", "which", "who", "how", "can", "may", "also", "only", "more", "most",
        "such", "other", "some", "any",
    ];
    let claim_tokens: HashSet<String> = normalize_quote(claim)
        .split_whitespace()
        .filter(|t| t.len() >= 4 && !stop.contains(t))
        .map(|t| t.to_string())
        .collect();
    if claim_tokens.is_empty() {
        return false;
    }
    let quote_tokens: HashSet<String> = normalize_quote(quote)
        .split_whitespace()
        .filter(|t| t.len() >= 4)
        .map(|t| t.to_string())
        .collect();
    let overlap = claim_tokens.intersection(&quote_tokens).count();
    let needed = (claim_tokens.len().min(5)).max(1).min(2); // at least 1-2 meaningful tokens
    overlap >= needed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_rejects_non_https_and_userinfo() {
        assert!(canonical_url("http://example.com/a").is_none());
        assert!(canonical_url("https://u:p@example.com/a").is_none());
        assert_eq!(
            canonical_url("https://example.com/a").as_deref(),
            Some("https://example.com/a")
        );
    }

    #[test]
    fn quote_must_match_page() {
        let page = "NASA states the Sun is a G-type main-sequence star and contains most mass.";
        assert!(quote_matches_page(
            "Sun is a G-type main-sequence star",
            page
        ));
        assert!(!quote_matches_page(
            "invented quote not present at all",
            page
        ));
    }

    #[test]
    fn dedupe_and_independence() {
        let mut rs = vec![
            SourceRecord {
                url: "https://a.org/x".into(),
                title: "A".into(),
                publisher: "a.org".into(),
                quote: "same quote long enough here".into(),
                locator: String::new(),
                verified: true,
                supports_claim: true,
                published_at: None,
                quote_offset_chars: None,
            },
            SourceRecord {
                url: "https://a.org/x".into(),
                title: "A2".into(),
                publisher: "a.org".into(),
                quote: "same quote long enough here".into(),
                locator: String::new(),
                verified: true,
                supports_claim: true,
                published_at: None,
                quote_offset_chars: None,
            },
            SourceRecord {
                url: "https://b.org/y".into(),
                title: "B".into(),
                publisher: "b.org".into(),
                quote: "different quote long enough here".into(),
                locator: String::new(),
                verified: true,
                supports_claim: false,
                published_at: None,
                quote_offset_chars: None,
            },
        ];
        dedupe(&mut rs);
        assert_eq!(rs.len(), 2);
        assert_eq!(independent_publishers(&rs), 2);
    }

    #[test]
    fn lexical_claim_support_is_conservative() {
        assert!(lexical_claim_support(
            "rust memory safety ownership",
            "Rust ownership enables memory safety without garbage collection"
        ));
        assert!(!lexical_claim_support(
            "quantum gravity unifies forces",
            "Rust ownership enables memory safety without garbage collection"
        ));
    }
}
