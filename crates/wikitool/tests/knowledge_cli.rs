//! The knowledge bridge keeps exact article bytes in Wikitool while exposing a
//! deterministic Exocore batch and an optional external validation step.

use std::fs;

use serde_json::Value;
use wikitest::harness::Project;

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
    .assert_json("/findings/findings", Value::Array(Vec::new()));
}
