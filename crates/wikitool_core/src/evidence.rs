//! Portable evidence registry rows for article references.
//!
//! URL references extracted from an article are useful leads. They become
//! verified evidence only after a separate source adapter supplies a locator
//! and verifies the quoted text.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::knowledge::extract_reference_urls;
use crate::support::compute_sha256;

pub const EVIDENCE_REGISTRY_SCHEMA: &str = "wikitool.evidence-registry@1";
pub const RCASE_EXPORT_SCHEMA: &str = "rcase.evidence-export@1";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EvidenceRegistry {
    pub schema: String,
    pub article_id: String,
    pub title: String,
    pub relative_path: String,
    pub article_source_hash: String,
    pub records: Vec<EvidenceRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EvidenceRecord {
    pub id: String,
    pub family: String,
    pub status: String,
    pub locator: EvidenceLocator,
    pub source_hash: String,
    pub quote: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EvidenceLocator {
    pub kind: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EvidenceVerification {
    pub schema: &'static str,
    pub article_id: String,
    pub registry_source_hash: String,
    pub records: Vec<EvidenceVerificationRecord>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EvidenceVerificationRecord {
    pub id: String,
    pub status: &'static str,
    pub detail: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RcaseEvidenceExport {
    pub schema: String,
    pub article_id: String,
    pub title: String,
    pub relative_path: String,
    pub article_source_hash: String,
    pub sources: Vec<RcaseSourceRow>,
    pub quotes: Vec<RcaseQuoteRow>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RcaseSourceRow {
    pub id: String,
    pub family: String,
    pub status: String,
    pub locator: EvidenceLocator,
    pub source_hash: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RcaseQuoteRow {
    pub id: String,
    pub source_id: String,
    pub text: String,
    #[serde(default)]
    pub confidence: String,
    #[serde(default)]
    pub notes: String,
}

pub fn import_rcase_export(export: RcaseEvidenceExport) -> Result<EvidenceRegistry, String> {
    if export.schema != RCASE_EXPORT_SCHEMA {
        return Err(format!(
            "unsupported rcase export schema {:?}; expected {RCASE_EXPORT_SCHEMA}",
            export.schema
        ));
    }
    let sources = export
        .sources
        .into_iter()
        .map(|source| (source.id.clone(), source))
        .collect::<std::collections::HashMap<_, _>>();
    let mut records = Vec::with_capacity(export.quotes.len());
    for quote in export.quotes {
        let source = sources.get(&quote.source_id).ok_or_else(|| {
            format!(
                "quote {} references missing source {}",
                quote.id, quote.source_id
            )
        })?;
        let status = if quote.confidence.eq_ignore_ascii_case("verified") {
            "verified"
        } else {
            "observed"
        };
        records.push(EvidenceRecord {
            id: format!("rcase:quote:{}", quote.id),
            family: source.family.clone(),
            status: status.to_string(),
            locator: source.locator.clone(),
            source_hash: source.source_hash.clone(),
            quote: quote.text,
            notes: if quote.notes.is_empty() {
                source.notes.clone()
            } else {
                quote.notes
            },
        });
    }
    Ok(EvidenceRegistry {
        schema: EVIDENCE_REGISTRY_SCHEMA.to_string(),
        article_id: export.article_id,
        title: export.title,
        relative_path: export.relative_path,
        article_source_hash: export.article_source_hash,
        records,
    })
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
                family: "url".to_string(),
                status: "source_lead".to_string(),
                locator: EvidenceLocator {
                    kind: "url".to_string(),
                    value: url.clone(),
                },
                source_hash,
                quote: url,
                notes: "URL extracted from a MediaWiki ref tag; verify the fetched source before treating it as support.".to_string(),
            }
        })
        .collect();
    EvidenceRegistry {
        schema: EVIDENCE_REGISTRY_SCHEMA.to_string(),
        article_id,
        title: title.to_string(),
        relative_path: relative_path.to_string(),
        article_source_hash,
        records,
    }
}

pub fn verify_evidence_registry(
    registry: &EvidenceRegistry,
    project_root: &Path,
) -> EvidenceVerification {
    let records = registry
        .records
        .iter()
        .map(|record| {
            let (status, detail) = match record.locator.kind.as_str() {
                "url" => (
                    "source_lead",
                    "URL has no locally verified excerpt or fetched source.".to_string(),
                ),
                "file" => {
                    let path = project_root.join(&record.locator.value);
                    match std::fs::read_to_string(&path) {
                        Err(error) => ("missing_source", format!("{}: {error}", path.display())),
                        Ok(content) if compute_sha256(&content) != record.source_hash => (
                            "stale_source",
                            format!("source hash does not match {}", path.display()),
                        ),
                        Ok(content) if !content.contains(&record.quote) => (
                            "quote_mismatch",
                            format!("quote not found in {}", path.display()),
                        ),
                        Ok(_) => ("verified", format!("quote verified in {}", path.display())),
                    }
                }
                kind => (
                    "unsupported_locator",
                    format!("unsupported locator kind {kind:?}"),
                ),
            };
            EvidenceVerificationRecord {
                id: record.id.clone(),
                status,
                detail,
            }
        })
        .collect();
    EvidenceVerification {
        schema: "wikitool.evidence-verification@1",
        article_id: registry.article_id.clone(),
        registry_source_hash: registry.article_source_hash.clone(),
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

    #[test]
    fn local_file_quotes_verify_and_fail_closed_for_stale_or_missing_sources() {
        let root = tempfile_root();
        std::fs::write(root.join("source.txt"), "Verified quote.").expect("source");
        let hash = compute_sha256("Verified quote.");
        let registry = EvidenceRegistry {
            schema: EVIDENCE_REGISTRY_SCHEMA.to_string(),
            article_id: "wikitool:article:test".to_string(),
            title: "Topic".to_string(),
            relative_path: "wiki_content/Main/Topic.wiki".to_string(),
            article_source_hash: "article-hash".to_string(),
            records: vec![
                EvidenceRecord {
                    id: "verified".to_string(),
                    family: "local".to_string(),
                    status: "observed".to_string(),
                    locator: EvidenceLocator {
                        kind: "file".to_string(),
                        value: "source.txt".to_string(),
                    },
                    source_hash: hash,
                    quote: "Verified quote.".to_string(),
                    notes: "fixture".to_string(),
                },
                EvidenceRecord {
                    id: "missing".to_string(),
                    family: "local".to_string(),
                    status: "observed".to_string(),
                    locator: EvidenceLocator {
                        kind: "file".to_string(),
                        value: "missing.txt".to_string(),
                    },
                    source_hash: "missing".to_string(),
                    quote: "Missing".to_string(),
                    notes: "fixture".to_string(),
                },
            ],
        };
        let report = verify_evidence_registry(&registry, &root);
        assert_eq!(report.records[0].status, "verified");
        assert_eq!(report.records[1].status, "missing_source");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn rcase_export_import_is_read_only_and_preserves_quote_confidence() {
        let export = RcaseEvidenceExport {
            schema: RCASE_EXPORT_SCHEMA.to_string(),
            article_id: "wikitool:article:test".to_string(),
            title: "Topic".to_string(),
            relative_path: "wiki_content/Main/Topic.wiki".to_string(),
            article_source_hash: "article-hash".to_string(),
            sources: vec![RcaseSourceRow {
                id: "s:record".to_string(),
                family: "record".to_string(),
                status: "reviewed".to_string(),
                locator: EvidenceLocator {
                    kind: "file".to_string(),
                    value: "source.txt".to_string(),
                },
                source_hash: "source-hash".to_string(),
                notes: "rcase source family".to_string(),
            }],
            quotes: vec![RcaseQuoteRow {
                id: "q:1".to_string(),
                source_id: "s:record".to_string(),
                text: "A quote".to_string(),
                confidence: "verified".to_string(),
                notes: String::new(),
            }],
        };
        let registry = import_rcase_export(export).expect("import");
        assert_eq!(registry.records[0].id, "rcase:quote:q:1");
        assert_eq!(registry.records[0].status, "verified");
        assert_eq!(registry.records[0].family, "record");
    }

    fn tempfile_root() -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("wikitool-evidence-{}", std::process::id()));
        std::fs::create_dir_all(&path).expect("temp root");
        path
    }
}
