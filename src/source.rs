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
    /// Bounded surrounding page context (already normalized) around the
    /// quote, when the evidence filter captured it. Verifier judgments are
    /// checked for completeness against this context before use.
    #[serde(default)]
    pub page_context: Option<String>,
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

/// Conservative publisher grouping from a host name.
///
/// This is a heuristic, not the Public Suffix List: a two-letter country
/// code after a common generic label (`co.uk`, `com.au`, `co.jp` ...) keeps
/// three labels, everything else keeps two. Shared multi-tenant platforms
/// (`alice.github.io`, `bob.github.io`) therefore collapse to one publisher,
/// which can only make independence harder, never easier. A full PSL and
/// syndication/ownership data remain future work.
pub fn publisher_group(host: &str) -> String {
    let host = host.trim_end_matches('.').to_lowercase();
    let labels: Vec<&str> = host.split('.').filter(|label| !label.is_empty()).collect();
    if labels.len() <= 2 {
        return labels.join(".");
    }
    let tld = labels[labels.len() - 1];
    let second = labels[labels.len() - 2];
    let multi_label_suffix = tld.len() == 2
        && matches!(
            second,
            "co" | "com"
                | "org"
                | "net"
                | "ac"
                | "gov"
                | "edu"
                | "ne"
                | "or"
                | "go"
                | "mil"
                | "sch"
        );
    let take = if multi_label_suffix { 3 } else { 2 };
    labels[labels.len().saturating_sub(take)..].join(".")
}

pub fn publisher_from_url(raw: &str) -> String {
    let Some(parsed) = url::Url::parse(raw).ok() else {
        return String::new();
    };
    match parsed.host() {
        Some(url::Host::Ipv4(ip)) => return ip.to_string(),
        Some(url::Host::Ipv6(ip)) => return ip.to_string(),
        _ => {}
    }
    publisher_group(parsed.host_str().unwrap_or_default())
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

/// Bounded character window around `quote` inside normalized `page_text`:
/// up to `radius_chars` characters before and after the quote. Returns
/// `None` when the normalized quote is absent (completeness check fails).
/// Operates on chars so multibyte text cannot panic on byte boundaries.
pub fn bounded_context(page_text: &str, quote: &str, radius_chars: usize) -> Option<String> {
    let page = normalize_quote(page_text);
    let needle = normalize_quote(quote);
    if needle.is_empty() {
        return None;
    }
    let start_byte = page.find(&needle)?;
    let page_chars: Vec<char> = page.chars().collect();
    let quote_start = page[..start_byte].chars().count();
    let quote_len = needle.chars().count();
    let from = quote_start.saturating_sub(radius_chars);
    let to = (quote_start + quote_len + radius_chars).min(page_chars.len());
    Some(page_chars[from..to].iter().collect())
}

pub fn verify_record(record: &mut SourceRecord, page_text: &str) -> bool {
    let ok = canonical_url(&record.url).is_some() && quote_matches_page(&record.quote, page_text);
    record.verified = ok;
    // Never trust a publisher label supplied by a model or search snippet.
    // Derive the publisher identity from the canonical URL host instead.
    record.publisher = canonical_url(&record.url)
        .map(|url| publisher_from_url(&url))
        .unwrap_or_default();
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
        // Publisher independence is URL-host based. A model-controlled
        // publisher string must not let two pages on one host masquerade
        // as independent publishers.
        let p = canonical_url(&r.url)
            .map(|url| publisher_from_url(&url))
            .unwrap_or_default();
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
    fn model_supplied_publisher_labels_cannot_forge_independence() {
        let mut same_host_a = SourceRecord {
            url: "https://publisher.example/a".into(),
            title: "A".into(),
            publisher: "Fake Publisher One".into(),
            quote: "verified quote with enough characters".into(),
            locator: String::new(),
            verified: false,
            supports_claim: true,
            published_at: None,
            quote_offset_chars: None,
            page_context: None,
        };
        let mut same_host_b = SourceRecord {
            url: "https://publisher.example/b".into(),
            title: "B".into(),
            publisher: "Fake Publisher Two".into(),
            quote: "another verified quote with enough characters".into(),
            locator: String::new(),
            verified: false,
            supports_claim: true,
            published_at: None,
            quote_offset_chars: None,
            page_context: None,
        };
        let quote_a = same_host_a.quote.clone();
        let quote_b = same_host_b.quote.clone();
        assert!(verify_record(&mut same_host_a, &quote_a));
        assert!(verify_record(&mut same_host_b, &quote_b));
        assert_eq!(same_host_a.publisher, "publisher.example");
        assert_eq!(same_host_b.publisher, "publisher.example");
        assert_eq!(independent_publishers(&[same_host_a, same_host_b]), 1);
    }

    #[test]
    fn distinct_url_hosts_remain_distinct_despite_same_supplied_label() {
        let mut a = SourceRecord {
            url: "https://alpha.example/a".into(),
            title: "A".into(),
            publisher: "Claimed Publisher".into(),
            quote: "verified quote with enough characters".into(),
            locator: String::new(),
            verified: false,
            supports_claim: true,
            published_at: None,
            quote_offset_chars: None,
            page_context: None,
        };
        let mut b = SourceRecord {
            url: "https://beta.example/b".into(),
            title: "B".into(),
            publisher: "Claimed Publisher".into(),
            quote: "another verified quote with enough characters".into(),
            locator: String::new(),
            verified: false,
            supports_claim: true,
            published_at: None,
            quote_offset_chars: None,
            page_context: None,
        };
        let quote_a = a.quote.clone();
        let quote_b = b.quote.clone();
        assert!(verify_record(&mut a, &quote_a));
        assert!(verify_record(&mut b, &quote_b));
        assert_eq!(independent_publishers(&[a, b]), 2);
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
                page_context: None,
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
                page_context: None,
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
                page_context: None,
            },
        ];
        dedupe(&mut rs);
        assert_eq!(rs.len(), 2);
        assert_eq!(independent_publishers(&rs), 2);
    }

    #[test]
    fn publisher_groups_subdomains_and_country_suffixes_conservatively() {
        // Subdomains of one site share a publisher.
        assert_eq!(
            publisher_from_url("https://www.example.com/a"),
            publisher_from_url("https://blog.example.com/b")
        );
        assert_eq!(
            publisher_from_url("https://www.example.com/a"),
            "example.com"
        );
        // Country-code second-level suffixes keep the real registrable domain.
        assert_eq!(publisher_from_url("https://news.bbc.co.uk/x"), "bbc.co.uk");
        assert_eq!(publisher_from_url("https://www.itv.co.uk/y"), "itv.co.uk");
        // Multi-tenant platforms collapse to one publisher: a conservative
        // undercount, never an inflated independence count.
        assert_eq!(
            publisher_from_url("https://alice.github.io/a"),
            publisher_from_url("https://bob.github.io/b")
        );
        // IP hosts are never split by the label heuristic.
        assert_eq!(publisher_from_url("https://127.0.0.1/a"), "127.0.0.1");
        assert_eq!(publisher_from_url("https://[::1]/a"), "::1");
    }

    #[test]
    fn bounded_context_windows_around_quote_and_requires_match() {
        let page = "alpha beta gamma QUOTE HERE delta epsilon zeta";
        let ctx = bounded_context(page, "QUOTE HERE", 10).expect("quote present");
        // bounded_context returns normalized lowercase text.
        assert!(normalize_quote(&ctx).contains("quote here"));
        assert!(ctx.chars().count() <= 10 + "QUOTE HERE".chars().count() + 10);
        // Matching is case-insensitive because page text is normalized first.
        assert_eq!(
            bounded_context(page, "quote here", 10),
            bounded_context(page, "QUOTE HERE", 10)
        );
        assert!(bounded_context(page, "absent text entirely", 10).is_none());
        let arabic = bounded_context("نص عربي طويل قبل الاقتباس وبعده نص آخر", "الاقتباس", 5)
            .expect("arabic quote present");
        assert!(arabic.contains("الاقتباس"));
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
