//! Portable evidence registry rows for article references.
//!
//! URL references extracted from an article are useful leads. They become
//! verified evidence only after a separate source adapter supplies a locator
//! and verifies the quoted text.

use serde::Serialize;

use crate::knowledge::extract_reference_urls;
use crate::support::compute_sha256;

pub const EVIDENCE_REGISTRY_SCHEMA: &str = "wikitool.evidence-registry@1";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EvidenceRegistry {
    pub schema: &'static str,
    pub article_id: String,
    pub title: String,
    pub relative_path: String,
    pub article_source_hash: String,
    pub records: Vec<EvidenceRecord>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EvidenceRecord {
    pub id: String,
    pub family: &'static str,
    pub status: &'static str,
    pub locator: EvidenceLocator,
    pub source_hash: String,
    pub quote: String,
    pub notes: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EvidenceLocator {
    pub kind: &'static str,
    pub value: String,
}

pub fn build_evidence_registry(
    title: &str,
    relative_path: &str,
    wikitext: &str,
) -> EvidenceRegistry {
    let article_source_hash = compute_sha256(wikitext);
    let article_id = format!("wikitool:article:{article_source_hash}");
    let records = extract_reference_urls(wikitext)
        .into_iter()
        .map(|url| {
            let source_hash = compute_sha256(&url);
            EvidenceRecord {
                id: format!("wikitool:evidence:{source_hash}"),
                family: "url",
                status: "source_lead",
                locator: EvidenceLocator {
                    kind: "url",
                    value: url.clone(),
                },
                source_hash,
                quote: url,
                notes: "URL extracted from a MediaWiki ref tag; verify the fetched source before treating it as support.",
            }
        })
        .collect();
    EvidenceRegistry {
        schema: EVIDENCE_REGISTRY_SCHEMA,
        article_id,
        title: title.to_string(),
        relative_path: relative_path.to_string(),
        article_source_hash,
        records,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_references_are_source_leads_until_verified() {
        let registry = build_evidence_registry(
            "Topic",
            "wiki_content/Main/Topic.wiki",
            "Topic.<ref>https://example.test/source</ref>",
        );
        assert_eq!(registry.schema, EVIDENCE_REGISTRY_SCHEMA);
        assert_eq!(registry.records.len(), 1);
        assert_eq!(registry.records[0].status, "source_lead");
        assert_eq!(registry.records[0].locator.kind, "url");
    }
}
