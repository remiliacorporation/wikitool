//! Stable article-evidence interchange for the SDK Exocore JSON store.
//!
//! This module deliberately emits a small, source-bound batch. It does not decide
//! whether a claim is true or authorize publication. The article note keeps the
//! exact source hash and the reference relations point at URL notes so an agent
//! can hand the batch to the SDK `exocore type` command for validation and graph
//! projection.

use serde::Serialize;
use serde_json::{Value, json};

use crate::support::compute_sha256;

pub const KNOWLEDGE_BATCH_SCHEMA: &str = "wikitool.knowledge-batch@1";
pub const EXOCORE_NOTE_SCHEMA: &str = "exocore.note@1";
pub const EXOCORE_RELATION_SCHEMA: &str = "exocore.relation@1";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct KnowledgeBatch {
    pub schema: &'static str,
    pub article_id: String,
    pub title: String,
    pub relative_path: String,
    pub source_hash: String,
    pub plain_text: String,
    pub items: Vec<Value>,
}

/// Build one SDK-compatible Exocore JSONL batch from an article's exact bytes.
///
/// IDs are deterministic for the article bytes and URLs. This makes rerunning
/// the export safe to deduplicate in Exocore without pretending that an export
/// is a new assertion. The article body is plain text with MediaWiki presentation
/// markup removed, while `sourcePath` and `sourceHash` retain the exact boundary.
pub fn build_exocore_batch(
    title: &str,
    relative_path: &str,
    wikitext: &str,
    asserted_by: &str,
    adapter_id: &str,
) -> KnowledgeBatch {
    let source_hash = compute_sha256(wikitext);
    let article_id = format!("wikitool:article:{source_hash}");
    let plain_text = plain_article_text(wikitext);
    let now = crate::support::now_iso8601_utc();
    let mut items = Vec::new();
    items.push(json!({
        "schema": EXOCORE_NOTE_SCHEMA,
        "id": article_id,
        "kind": "article",
        "title": title,
        "body": plain_text,
        "sourcePath": relative_path,
        "sourceHash": source_hash,
        "tags": ["wiki", adapter_id, "article"],
        "regime": "owner",
        "assertedBy": asserted_by,
        "createdAt": now,
        "updatedAt": now,
    }));

    for (index, url) in extract_reference_urls(wikitext).into_iter().enumerate() {
        let source_hash = compute_sha256(&url);
        let source_id = format!("wikitool:source:{source_hash}");
        items.push(json!({
            "schema": EXOCORE_NOTE_SCHEMA,
            "id": source_id,
            "kind": "work",
            "title": url,
            "body": url,
            "sourcePath": url,
            "sourceHash": source_hash,
            "tags": ["source", "url"],
            "regime": "imported",
            "assertedBy": asserted_by,
            "createdAt": now,
            "updatedAt": now,
        }));
        items.push(json!({
            "schema": EXOCORE_RELATION_SCHEMA,
            "id": format!("wikitool:relation:{article_id}:{index}"),
            "relation": "references",
            "sourceId": article_id,
            "targetId": source_id,
            "quote": {
                "entityId": source_id,
                "exact": url,
            },
            "note": "URL extracted from a MediaWiki ref tag",
            "position": index,
            "regime": "owner",
            "assertedBy": asserted_by,
            "createdAt": now,
        }));
    }

    KnowledgeBatch {
        schema: KNOWLEDGE_BATCH_SCHEMA,
        article_id,
        title: title.to_string(),
        relative_path: relative_path.to_string(),
        source_hash,
        plain_text,
        items,
    }
}

/// Render a batch as JSONL accepted by the SDK `exocore type --file` command.
pub fn render_exocore_jsonl(batch: &KnowledgeBatch) -> String {
    batch
        .items
        .iter()
        .map(|item| serde_json::to_string(item).expect("knowledge items are serializable"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// Convert the article's display text to bounded prose for Parsley and Exocore.
pub fn plain_article_text(wikitext: &str) -> String {
    let mut text = String::with_capacity(wikitext.len());
    let mut cursor = 0usize;
    while cursor < wikitext.len() {
        let rest = &wikitext[cursor..];
        if rest.starts_with("<!--") {
            cursor = rest
                .find("-->")
                .map(|end| cursor + end + 3)
                .unwrap_or(wikitext.len());
            text.push(' ');
            continue;
        }
        if rest
            .get(..4)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("<ref"))
            && let Some(close) = rest.find('>')
        {
            let open_end = cursor + close + 1;
            if rest[..=close].trim_end().ends_with("/>") {
                cursor = open_end;
            } else if let Some(end) = wikitext[open_end..].to_ascii_lowercase().find("</ref>") {
                cursor = open_end + end + 6;
            } else {
                cursor = open_end;
            }
            text.push(' ');
            continue;
        }
        if rest.starts_with("{{")
            && let Some(end) = balanced_end(wikitext, cursor, "{{", "}}")
        {
            cursor = end;
            text.push(' ');
            continue;
        }
        if rest.starts_with("[[")
            && let Some(end) = rest.find("]]")
        {
            let inner = &rest[2..end];
            let label = inner
                .rsplit_once('|')
                .map(|(_, label)| label)
                .unwrap_or(inner);
            text.push_str(label);
            cursor += end + 2;
            continue;
        }
        if rest.starts_with('[')
            && !rest.starts_with("[[")
            && let Some(end) = rest.find(']')
        {
            let inner = &rest[1..end];
            let label = inner
                .split_once(char::is_whitespace)
                .map(|(_, label)| label)
                .unwrap_or(inner);
            text.push_str(label);
            cursor += end + 1;
            continue;
        }
        if rest.starts_with('<')
            && let Some(end) = rest.find('>')
        {
            cursor += end + 1;
            text.push(' ');
            continue;
        }
        let ch = rest.chars().next().expect("rest is nonempty");
        cursor += ch.len_utf8();
        if ch == '\n' {
            text.push('\n');
        } else {
            text.push(ch);
        }
    }

    text.lines()
        .map(|line| {
            let line = line.trim();
            let line = if line.starts_with('=') {
                line.trim_start_matches('=').trim_end_matches('=').trim()
            } else {
                line.trim_start_matches(['#', '*', ';', ':', ' '])
            };
            line.replace("'''", "").replace("''", "")
        })
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn balanced_end(input: &str, start: usize, open: &str, close: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut cursor = start;
    while cursor < input.len() {
        let rest = &input[cursor..];
        if rest.starts_with(open) {
            depth += 1;
            cursor += open.len();
            continue;
        }
        if rest.starts_with(close) {
            depth = depth.saturating_sub(1);
            cursor += close.len();
            if depth == 0 {
                return Some(cursor);
            }
            continue;
        }
        cursor += rest.chars().next()?.len_utf8();
    }
    None
}

pub(crate) fn extract_reference_urls(wikitext: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut cursor = 0usize;
    while let Some(offset) = wikitext[cursor..].to_ascii_lowercase().find("<ref") {
        let start = cursor + offset;
        let Some(open_end_rel) = wikitext[start..].find('>') else {
            break;
        };
        let body_start = start + open_end_rel + 1;
        let body_end = wikitext[body_start..]
            .to_ascii_lowercase()
            .find("</ref>")
            .map(|n| body_start + n)
            .unwrap_or(body_start);
        let body = &wikitext[body_start..body_end];
        let mut search = 0usize;
        while let Some(http) = body[search..].find("http") {
            let begin = search + http;
            let end = body[begin..]
                .find(|c: char| c.is_whitespace() || matches!(c, '|' | ']' | '<' | '"'))
                .map(|n| begin + n)
                .unwrap_or(body.len());
            let url = body[begin..end].trim_end_matches(['.', ',', ';', ')']);
            if (url.starts_with("http://") || url.starts_with("https://"))
                && !urls.iter().any(|v| v == url)
            {
                urls.push(url.to_string());
            }
            search = end.max(begin + 4);
            if search >= body.len() {
                break;
            }
        }
        // An unclosed ref has no `</ref>` boundary to advance past. Keep the
        // cursor at the body start so the next search remains on a UTF-8
        // character boundary instead of adding bytes into a multibyte scalar.
        cursor = if body_end > body_start {
            body_end.saturating_add(6)
        } else {
            body_start
        }
        .max(start + 4);
    }
    urls
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_removes_markup_and_keeps_link_labels() {
        let text = plain_article_text(
            "'''Topic''' is [[a subject|a subject]].<ref>{{Cite web|url=https://example.test}}</ref>\n\n== History ==\nThe {{template|x=y}} remains.",
        );
        assert_eq!(text, "Topic is a subject.\n\nHistory\n\nThe remains.");
    }

    #[test]
    fn exocore_batch_is_deterministic_and_has_reference_edges() {
        let batch = build_exocore_batch(
            "Topic",
            "wiki_content/Topic.wiki",
            "Topic.<REF>https://example.test/source</REF>",
            "wikitool",
            "remilia-wiki",
        );
        assert_eq!(batch.items.len(), 3);
        let jsonl = render_exocore_jsonl(&batch);
        assert!(jsonl.contains("\"relation\":\"references\""));
        assert!(jsonl.contains("\"quote\":{\"entityId\":\"wikitool:source:"));
        assert_eq!(
            batch.source_hash,
            compute_sha256("Topic.<REF>https://example.test/source</REF>")
        );
    }

    #[test]
    fn unclosed_unicode_reference_does_not_split_a_utf8_scalar() {
        let batch = build_exocore_batch(
            "Unicode",
            "wiki_content/Unicode.wiki",
            "한국어 <ref>https://example.test/unclosed",
            "wikitool",
            "remilia-wiki",
        );
        assert_eq!(batch.items.len(), 1);
    }
}
