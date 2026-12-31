//! The knowledge bridge keeps exact article bytes in Wikitool while exposing a
//! deterministic Exocore batch and an optional external validation step.

use std::fs;

use serde_json::Value;
use wikitest::harness::Project;

#[test]
fn knowledge_batch_writes_manifest_and_reuses_article_ids() {
    let wt = Project::new(env!("CARGO_BIN_EXE_wikitool"));
    wt.run(&["init", "--no-network"]).assert_code(0);
    fs::create_dir_all(wt.path().join("wiki_content/Main")).expect("content dir");
    fs::create_dir_all(wt.path().join(".wikitool/knowledge")).expect("knowledge dir");
    fs::write(
        wt.path().join("wiki_content/Main/Alpha.wiki"),
        "Alpha has a source.<ref>https://example.test/alpha</ref>\n",
    )
    .expect("alpha");
    fs::write(
        wt.path().join("wiki_content/Main/Beta.wiki"),
        "Beta has a source.<ref>https://example.test/beta</ref>\n",
    )
    .expect("beta");

    let first = wt.run(&[
        "article",
        "knowledge",
        "batch",
        "--path",
        "wiki_content/Main/Alpha.wiki",
        "--path",
        "wiki_content/Main/Beta.wiki",
        "--output",
        ".wikitool/knowledge/pilot.jsonl",
        "--manifest",
        ".wikitool/knowledge/pilot.json",
    ]);
    first
        .assert_code(0)
        .assert_stdout_contains("knowledge batch: status=ok articles=2/2 items=6 failures=0");
    let first_manifest: Value =
        serde_json::from_str(&wt.read(".wikitool/knowledge/pilot.json")).expect("first manifest");
    assert_eq!(first_manifest["status"], "ok");
    assert_eq!(first_manifest["target_count"], 2);
    assert_eq!(first_manifest["article_count"], 2);
    assert_eq!(first_manifest["item_count"], 6);
    assert_eq!(first_manifest["failures"], Value::Array(Vec::new()));
    let receipt_path = first_manifest["articles"][0]["receipt_path"]
        .as_str()
        .expect("article receipt path");
    let receipt: Value = serde_json::from_str(&wt.read(receipt_path)).expect("article receipt");
    assert_eq!(receipt["schema"], "wikitool.article-knowledge-receipt@1");
    assert_eq!(receipt["status"], "ok");
    assert_eq!(
        receipt["source_hash"],
        first_manifest["articles"][0]["source_hash"]
    );
    assert_eq!(receipt["item_count"], 3);
    let receipt_bytes = wt.read(receipt_path);
    assert_eq!(
        wt.read(".wikitool/knowledge/pilot.jsonl").lines().count(),
        6
    );

    let second = wt.run(&[
        "article",
        "knowledge",
        "batch",
        "--path",
        "wiki_content/Main/Alpha.wiki",
        "--path",
        "wiki_content/Main/Beta.wiki",
        "--output",
        ".wikitool/knowledge/pilot.jsonl",
        "--manifest",
        ".wikitool/knowledge/pilot.json",
    ]);
    second.assert_code(0);
    let second_manifest: Value =
        serde_json::from_str(&wt.read(".wikitool/knowledge/pilot.json")).expect("second manifest");
    assert_eq!(
        first_manifest["jsonl_sha256"],
        second_manifest["jsonl_sha256"]
    );
    assert_eq!(first_manifest["articles"], second_manifest["articles"]);
    assert_eq!(wt.read(receipt_path), receipt_bytes);
}

#[test]
fn knowledge_batch_pilot_fixture_scales_to_ten_articles_and_one_change() {
    let wt = Project::new(env!("CARGO_BIN_EXE_wikitool"));
    wt.run(&["init", "--no-network"]).assert_code(0);
    fs::create_dir_all(wt.path().join("wiki_content/Main")).expect("content dir");
    for index in 0..10 {
        fs::write(
            wt.path()
                .join(format!("wiki_content/Main/Pilot{index}.wiki")),
            format!("Pilot article {index}.<ref>https://example.test/pilot/{index}</ref>\n"),
        )
        .expect("pilot article");
    }
    fs::write(
        wt.path().join("pilot-titles.txt"),
        (0..10)
            .map(|index| format!("Pilot{index}"))
            .collect::<Vec<_>>()
            .join("\n"),
    )
    .expect("pilot titles");

    let first = wt.run(&[
        "article",
        "knowledge",
        "batch",
        "--titles-file",
        "pilot-titles.txt",
        "--output",
        ".wikitool/knowledge/pilot.jsonl",
        "--manifest",
        ".wikitool/knowledge/pilot.json",
    ]);
    first
        .assert_code(0)
        .assert_stdout_contains("knowledge batch: status=ok articles=10/10");
    let first_manifest: Value =
        serde_json::from_str(&wt.read(".wikitool/knowledge/pilot.json")).expect("manifest");
    assert_eq!(first_manifest["article_count"], 10);
    assert_eq!(first_manifest["failure_count"], 0);
    assert_eq!(
        wt.read(".wikitool/knowledge/pilot.jsonl").lines().count(),
        30
    );

    fs::write(
        wt.path().join("wiki_content/Main/Pilot4.wiki"),
        "Pilot article 4 changed.<ref>https://example.test/pilot/4</ref>\n",
    )
    .expect("changed pilot article");
    let second = wt.run(&[
        "article",
        "knowledge",
        "batch",
        "--titles-file",
        "pilot-titles.txt",
        "--output",
        ".wikitool/knowledge/pilot.jsonl",
        "--manifest",
        ".wikitool/knowledge/pilot.json",
    ]);
    second.assert_code(0);
    let second_manifest: Value =
        serde_json::from_str(&wt.read(".wikitool/knowledge/pilot.json")).expect("manifest");
    assert_eq!(second_manifest["article_count"], 10);
    assert_ne!(
        first_manifest["jsonl_sha256"],
        second_manifest["jsonl_sha256"]
    );
    assert_ne!(
        first_manifest["articles"][4]["source_hash"],
        second_manifest["articles"][4]["source_hash"]
    );
    for index in [0, 1, 2, 3, 5, 6, 7, 8, 9] {
        assert_eq!(
            first_manifest["articles"][index]["source_hash"],
            second_manifest["articles"][index]["source_hash"]
        );
    }
}

#[test]
fn knowledge_batch_records_partial_read_failures_and_keeps_good_rows() {
    let wt = Project::new(env!("CARGO_BIN_EXE_wikitool"));
    wt.run(&["init", "--no-network"]).assert_code(0);
    fs::create_dir_all(wt.path().join("wiki_content/Main")).expect("content dir");
    fs::write(
        wt.path().join("wiki_content/Main/Good.wiki"),
        "Good article.<ref>https://example.test/good</ref>\n",
    )
    .expect("good");
    fs::write(
        wt.path().join("wiki_content/Main/Bad.wiki"),
        [0xff, 0xfe, 0xfd, 0x00],
    )
    .expect("bad bytes");

    let result = wt.run(&[
        "article",
        "knowledge",
        "batch",
        "--path",
        "wiki_content/Main/Good.wiki",
        "--path",
        "wiki_content/Main/Bad.wiki",
        "--output",
        ".wikitool/knowledge/partial.jsonl",
        "--manifest",
        ".wikitool/knowledge/partial.json",
    ]);
    result
        .assert_code(1)
        .assert_stdout_contains("knowledge batch: status=partial articles=1/2 items=3 failures=1");
    let manifest: Value = serde_json::from_str(&wt.read(".wikitool/knowledge/partial.json"))
        .expect("partial manifest");
    assert_eq!(manifest["status"], "partial");
    assert_eq!(manifest["failure_count"], 1);
    assert_eq!(manifest["articles"].as_array().expect("articles").len(), 1);
    assert_eq!(
        manifest["failures"][0]["relative_path"],
        "wiki_content/Main/Bad.wiki"
    );
    assert_eq!(
        wt.read(".wikitool/knowledge/partial.jsonl").lines().count(),
        3
    );
}

#[cfg(unix)]
#[test]
fn knowledge_export_and_exocore_check_preserve_source_hashes() {
    use std::os::unix::fs::PermissionsExt;

    let wt = Project::new(env!("CARGO_BIN_EXE_wikitool"));
    wt.run(&["init", "--no-network"]).assert_code(0);
    fs::create_dir_all(wt.path().join("wiki_content/Main")).expect("content dir");
    fs::write(
        wt.path().join("wiki_content/Main/Topic.wiki"),
        "'''Topic''' is [[a subject|a subject]].<ref>https://example.test/source</ref>\n\n== History ==\nThe {{template|x=y}} remains.\n",
    )
    .expect("article");

    let export = wt.run(&[
        "article",
        "knowledge",
        "export",
        "wiki_content/Main/Topic.wiki",
        "--format",
        "json",
    ]);
    export
        .assert_code(0)
        .assert_json("/title", "Topic")
        .assert_json("/relative_path", "wiki_content/Main/Topic.wiki")
        .assert_json_item("/items", "/kind", "article")
        .assert_json_item("/items", "/relation", "references")
        .assert_stdout_contains("https://example.test/source");
    let exported = serde_json::from_str::<Value>(&export.stdout).expect("export JSON");
    let source_hash = exported["source_hash"].as_str().expect("source hash");
    assert_eq!(source_hash.len(), 64);

    let fake = wt.path().join("fake-exocore.sh");
    fs::write(
        &fake,
        r##"#!/bin/sh
if [ "$1" = "capabilities" ]; then
  printf '%s\n' '{"schema":"exocore.capabilities@1","noteSchemas":["exocore.note@1"],"relationSchemas":["exocore.relation@1"],"features":["type.dry-run","type.quote-resolution"]}'
  exit 0
fi
if [ "$1" = "init" ]; then
  mkdir -p "$3"
  exit 0
fi
if [ "$1" = "type" ]; then
  cat >/dev/null
  printf '%s\n' '{"schema":"exocore.receipt@1","command":"type","dryRun":true,"inputsHash":"fixture","addedNotes":["article"],"skippedNotes":[],"addedRelations":["relation"],"skippedRelations":[],"contradictions":[],"warnings":[],"errors":[]}'
  exit 0
fi
exit 2
"##,
    )
    .expect("fake exocore");
    let mut permissions = fs::metadata(&fake).expect("fake metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&fake, permissions).expect("fake permissions");
    let fake = fake.to_string_lossy().into_owned();

    let check = wt.run(&[
        "article",
        "knowledge",
        "check",
        "wiki_content/Main/Topic.wiki",
        "--command",
        &fake,
    ]);
    check
        .assert_code(0)
        .assert_json("/schema", "wikitool.article-knowledge-check@1")
        .assert_json("/content_sha256", source_hash)
        .assert_json("/receipt/schema", "exocore.receipt@1")
        .assert_json("/receipt/dryRun", true)
        .assert_json("/receipt/errors", Value::Array(Vec::new()));

    let fake_parsley = wt.path().join("fake-parsley.sh");
    fs::write(
        &fake_parsley,
        r##"#!/bin/sh
cat >/dev/null
printf '%s\n' '{"findings":[],"profile":"encyclopedic"}'
"##,
    )
    .expect("fake parsley");
    let mut permissions = fs::metadata(&fake_parsley)
        .expect("fake parsley metadata")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&fake_parsley, permissions).expect("fake parsley permissions");
    let fake_parsley = fake_parsley.to_string_lossy().into_owned();
    wt.run(&[
        "article",
        "knowledge",
        "language",
        "wiki_content/Main/Topic.wiki",
        "--command",
        &fake_parsley,
    ])
    .assert_code(0)
    .assert_json("/schema", "wikitool.article-language-report@1")
    .assert_json("/profile", "encyclopedic")
    .assert_json("/article_id", format!("wikitool:article:{source_hash}"))
    .assert_json("/content_sha256", source_hash)
    .assert_json("/source_status", "unknown")
    .assert_json("/findings/findings", Value::Array(Vec::new()));
}

#[cfg(unix)]
#[test]
fn knowledge_check_fails_closed_when_exocore_capabilities_are_incompatible() {
    use std::os::unix::fs::PermissionsExt;

    let wt = Project::new(env!("CARGO_BIN_EXE_wikitool"));
    wt.run(&["init", "--no-network"]).assert_code(0);
    fs::create_dir_all(wt.path().join("wiki_content/Main")).expect("content dir");
    fs::write(
        wt.path().join("wiki_content/Main/Topic.wiki"),
        "Topic has a source.<ref>https://example.test/source</ref>\n",
    )
    .expect("article");

    let fake = wt.path().join("incompatible-exocore.sh");
    fs::write(
        &fake,
        r##"#!/bin/sh
if [ "$1" = "capabilities" ]; then
  printf '%s\n' '{"schema":"exocore.capabilities@0","noteSchemas":["exocore.note@1"],"relationSchemas":["exocore.relation@1"],"features":["type.dry-run"]}'
  exit 0
fi
exit 2
"##,
    )
    .expect("fake exocore");
    let mut permissions = fs::metadata(&fake).expect("fake metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&fake, permissions).expect("fake permissions");

    wt.run(&[
        "article",
        "knowledge",
        "check",
        "wiki_content/Main/Topic.wiki",
        "--command",
        &fake.to_string_lossy(),
    ])
    .assert_code(1)
    .assert_stderr_contains("unsupported Exocore capability schema");
}

#[cfg(unix)]
#[test]
fn knowledge_language_rejects_malformed_parsley_findings() {
    use std::os::unix::fs::PermissionsExt;

    let wt = Project::new(env!("CARGO_BIN_EXE_wikitool"));
    wt.run(&["init", "--no-network"]).assert_code(0);
    fs::create_dir_all(wt.path().join("wiki_content/Main")).expect("content dir");
    fs::write(
        wt.path().join("wiki_content/Main/Topic.wiki"),
        "Topic prose.\n",
    )
    .expect("article");
    let fake = wt.path().join("malformed-parsley.sh");
    fs::write(
        &fake,
        r##"#!/bin/sh
cat >/dev/null
printf '%s\n' '{"findings":{}}'
"##,
    )
    .expect("fake parsley");
    let mut permissions = fs::metadata(&fake).expect("fake metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&fake, permissions).expect("fake permissions");

    wt.run(&[
        "article",
        "knowledge",
        "language",
        "wiki_content/Main/Topic.wiki",
        "--command",
        &fake.to_string_lossy(),
    ])
    .assert_code(1)
    .assert_stderr_contains("missing a findings array");
}

#[test]
fn knowledge_evidence_classifies_urls_as_source_leads() {
    let wt = Project::new(env!("CARGO_BIN_EXE_wikitool"));
    wt.run(&["init", "--no-network"]).assert_code(0);
    fs::create_dir_all(wt.path().join("wiki_content/Main")).expect("content dir");
    fs::write(
        wt.path().join("wiki_content/Main/Topic.wiki"),
        "Topic has a source.<ref>https://example.test/source</ref>\n",
    )
    .expect("article");

    wt.run(&[
        "article",
        "knowledge",
        "evidence",
        "wiki_content/Main/Topic.wiki",
        "--output",
        ".wikitool/knowledge/Topic.evidence.json",
    ])
    .assert_code(0)
    .assert_stdout_contains("knowledge evidence:");
    let registry: Value = serde_json::from_str(&wt.read(".wikitool/knowledge/Topic.evidence.json"))
        .expect("evidence registry");
    assert_eq!(registry["schema"], "wikitool.evidence-registry@1");
    assert_eq!(registry["records"][0]["status"], "source_lead");
    assert_eq!(registry["records"][0]["locator"]["kind"], "url");
}

#[test]
fn knowledge_evidence_verify_reports_local_quote_status() {
    let wt = Project::new(env!("CARGO_BIN_EXE_wikitool"));
    wt.run(&["init", "--no-network"]).assert_code(0);
    fs::create_dir_all(wt.path().join("wiki_content/Main")).expect("content dir");
    fs::create_dir_all(wt.path().join(".wikitool/knowledge")).expect("knowledge dir");
    fs::write(
        wt.path().join("wiki_content/Main/source.txt"),
        "Verified quote.",
    )
    .expect("source");
    let source_hash = wikitool_core::support::compute_sha256("Verified quote.");
    fs::write(
        wt.path().join(".wikitool/knowledge/registry.json"),
        serde_json::json!({
            "schema": "wikitool.evidence-registry@1",
            "article_id": "wikitool:article:test",
            "title": "Topic",
            "relative_path": "wiki_content/Main/Topic.wiki",
            "article_source_hash": "article-hash",
            "records": [{
                "id": "local-source",
                "family": "local",
                "status": "observed",
                "locator": {"kind": "file", "value": "wiki_content/Main/source.txt"},
                "source_hash": source_hash,
                "quote": "Verified quote.",
                "notes": "fixture"
            }]
        })
        .to_string(),
    )
    .expect("registry");

    wt.run(&[
        "article",
        "knowledge",
        "evidence-verify",
        ".wikitool/knowledge/registry.json",
    ])
    .assert_code(0)
    .assert_json("/schema", "wikitool.evidence-verification@1")
    .assert_json_item("/records", "/status", "verified");
}

#[test]
fn knowledge_evidence_import_rcase_is_read_only_and_maps_verified_quotes() {
    let wt = Project::new(env!("CARGO_BIN_EXE_wikitool"));
    wt.run(&["init", "--no-network"]).assert_code(0);
    fs::create_dir_all(wt.path().join(".wikitool/knowledge")).expect("knowledge dir");
    fs::write(
        wt.path().join(".wikitool/knowledge/rcase-export.json"),
        serde_json::json!({
            "schema": "rcase.evidence-export@1",
            "article_id": "wikitool:article:test",
            "title": "Topic",
            "relative_path": "wiki_content/Main/Topic.wiki",
            "article_source_hash": "article-hash",
            "sources": [{
                "id": "s:record",
                "family": "record",
                "status": "reviewed",
                "locator": {"kind": "file", "value": "record/source.txt"},
                "source_hash": "source-hash",
                "notes": "read-only fixture"
            }],
            "quotes": [{
                "id": "q:1",
                "source_id": "s:record",
                "text": "A verified quote",
                "confidence": "verified",
                "notes": ""
            }]
        })
        .to_string(),
    )
    .expect("rcase export");

    wt.run(&[
        "article",
        "knowledge",
        "evidence-import-rcase",
        ".wikitool/knowledge/rcase-export.json",
        "--output",
        ".wikitool/knowledge/imported.json",
    ])
    .assert_code(0);
    let imported: Value = serde_json::from_str(&wt.read(".wikitool/knowledge/imported.json"))
        .expect("imported registry");
    assert_eq!(imported["schema"], "wikitool.evidence-registry@1");
    assert_eq!(imported["records"][0]["id"], "rcase:quote:q:1");
    assert_eq!(imported["records"][0]["status"], "verified");
}

#[test]
fn knowledge_packet_binds_artifacts_and_derives_review_disposition() {
    let wt = Project::new(env!("CARGO_BIN_EXE_wikitool"));
    wt.run(&["init", "--no-network"]).assert_code(0);
    fs::create_dir_all(wt.path().join("wiki_content/Main")).expect("content dir");
    fs::create_dir_all(wt.path().join(".wikitool/knowledge")).expect("knowledge dir");
    fs::write(
        wt.path().join("wiki_content/Main/Topic.wiki"),
        "Topic prose.\n",
    )
    .expect("article");
    let source_hash = wikitool_core::support::compute_sha256("Topic prose.\n");
    let article_id = format!("wikitool:article:{source_hash}");
    let relative_path = "wiki_content/Main/Topic.wiki";
    fs::write(
        wt.path().join(".wikitool/knowledge/language.json"),
        serde_json::json!({
            "schema": "wikitool.article-language-report@1",
            "title": "Topic",
            "relative_path": relative_path,
            "article_id": article_id,
            "content_sha256": source_hash,
            "source_status": "unknown",
            "profile": "encyclopedic",
            "findings": {"findings": [{"rule": "passive-rate"}]}
        })
        .to_string(),
    )
    .expect("language");
    fs::write(
        wt.path().join(".wikitool/knowledge/evidence-check.json"),
        serde_json::json!({
            "schema": "wikitool.evidence-verification@1",
            "article_id": article_id,
            "registry_source_hash": source_hash,
            "records": [{"status": "source_lead"}]
        })
        .to_string(),
    )
    .expect("evidence");
    fs::write(
        wt.path().join(".wikitool/knowledge/exocore.json"),
        serde_json::json!({
            "schema": "wikitool.article-knowledge-check@1",
            "title": "Topic",
            "relative_path": relative_path,
            "article_id": article_id,
            "content_sha256": source_hash,
            "receipt": {"contradictions": [{"id": "c1"}]}
        })
        .to_string(),
    )
    .expect("exocore");

    wt.run(&[
        "article",
        "knowledge",
        "packet",
        "wiki_content/Main/Topic.wiki",
        "--language-report",
        ".wikitool/knowledge/language.json",
        "--evidence-verification",
        ".wikitool/knowledge/evidence-check.json",
        "--exocore",
        ".wikitool/knowledge/exocore.json",
        "--output",
        ".wikitool/knowledge/Topic.packet.json",
    ])
    .assert_code(0);
    let packet: Value =
        serde_json::from_str(&wt.read(".wikitool/knowledge/Topic.packet.json")).expect("packet");
    assert_eq!(packet["schema"], "wikitool.article-improvement-packet@1");
    assert_eq!(packet["disposition"], "blocked-by-contradiction");
    assert!(
        packet["article_id"]
            .as_str()
            .unwrap_or_default()
            .starts_with("wikitool:article:")
    );
    assert!(packet["next_actions"].as_array().map_or(0, Vec::len) > 0);
}

#[test]
fn knowledge_packet_rejects_stale_language_report() {
    let wt = Project::new(env!("CARGO_BIN_EXE_wikitool"));
    wt.run(&["init", "--no-network"]).assert_code(0);
    fs::create_dir_all(wt.path().join("wiki_content/Main")).expect("content dir");
    fs::create_dir_all(wt.path().join(".wikitool/knowledge")).expect("knowledge dir");
    fs::write(
        wt.path().join("wiki_content/Main/Topic.wiki"),
        "Current prose.\n",
    )
    .expect("article");
    let stale_hash = wikitool_core::support::compute_sha256("Old prose.\n");
    let stale_id = format!("wikitool:article:{stale_hash}");
    fs::write(
        wt.path().join(".wikitool/knowledge/language.json"),
        serde_json::json!({
            "schema": "wikitool.article-language-report@1",
            "title": "Topic",
            "relative_path": "wiki_content/Main/Topic.wiki",
            "article_id": stale_id,
            "content_sha256": stale_hash,
            "source_status": "unknown",
            "profile": "encyclopedic",
            "findings": {"findings": []}
        })
        .to_string(),
    )
    .expect("language");

    wt.run(&[
        "article",
        "knowledge",
        "packet",
        "wiki_content/Main/Topic.wiki",
        "--language-report",
        ".wikitool/knowledge/language.json",
    ])
    .assert_code(1)
    .assert_stderr_contains("article_id does not match the current article");
}
