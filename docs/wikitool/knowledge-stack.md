# Knowledge stack

The full cross-repository program plan is in [knowledge-stack-roadmap.md](knowledge-stack-roadmap.md).

Wikitool remains the publication authority for Remilia Wiki. The knowledge commands add an evidence interchange layer around that authority. They do not publish article bytes and they do not turn a parser result into editorial acceptance.

## What is already built

- Revision-bound MediaWiki sync and publication receipts keep remote writes tied to exact bytes.
- Article lint, safe fixes, scouting, ontology checks, interview ledgers and independent prose review cover the existing authoring workflow.
- `article knowledge export` projects one article into deterministic SDK Exocore JSONL. Article and source ids derive from SHA-256 values, the original path and hash are retained, URL references become `work` notes, and reference relations carry verified quote anchors on those URL notes.
- `article knowledge batch` applies the existing article selector to a title, path, title-file, or changed-article set, writes one combined JSONL file, and records a hash-bound manifest with per-article ids and partial failures.
- Each successful batch article also gets a deterministic `wikitool.article-knowledge-receipt@1` sidecar under the manifest's `receipts/` directory. The manifest points to each sidecar so a reviewer can validate one article without rereading the whole batch.
- `article knowledge language` strips presentation markup and sends paragraph items to Parsley. The report records the article hash, profile and invoked command so a controlled-language finding can be reviewed against the exact draft. Wikitool validates Parsley's JSON envelope and paragraph ids before retaining the report.
- `article knowledge check` runs Exocore `type --dry-run` against a temporary or supplied vault. It emits the SDK receipt and leaves the vault unchanged.
- `article knowledge evidence` emits a portable evidence registry. URL-only references are marked `source_lead` until a source adapter verifies a locator and quote.
- `article knowledge evidence-verify` checks local file locators, source hashes, and exact quote text. It returns `verified`, `missing_source`, `stale_source`, or `quote_mismatch` records and fails when any record remains unresolved.
- `article knowledge evidence-import-rcase` consumes a portable `rcase.evidence-export@1` JSON file and writes Wikitool registry rows. The import is read-only with respect to the rcase corpus.
- `article knowledge packet` assembles a hash-bound article improvement packet from language, evidence, verification, and Exocore artifacts. It rejects artifacts with the wrong schema, article id, path, or source hash before deriving a disposition. Its disposition guides review and never creates publication acceptance.
- The report-only full-corpus run stores `full-corpus-packet-index.json` beside the batch artifacts. It gives every article a source-bound disposition and marks unresolved URL evidence as `needs-source` for optional research follow-up. Under the Remilia adapter, that disposition is not a publication block when the statement comes from contributor material and has a recorded provenance line.

## Controlled-language review

Use the Parsley executable directly when it is on `PATH`.

```sh
wikitool article knowledge language wiki_content/Main/Topic.wiki
```

For a Bun checkout, put the script before Parsley arguments with repeated `--command-arg` options.

```sh
wikitool article knowledge language wiki_content/Main/Topic.wiki \
  --command bun \
  --command-arg /path/to/parsley/src/cli.ts \
  --profile encyclopedic
```

The output is advisory prose analysis. It must not replace source review or human acceptance of publication bytes.

## Exocore and the knowledge DAG

Export JSONL for a durable SDK vault.

```sh
wikitool article knowledge export wiki_content/Main/Topic.wiki \
  --output .wikitool/knowledge/Topic.jsonl
exocore type --root /path/to/vault --file .wikitool/knowledge/Topic.jsonl
exocore check --root /path/to/vault
exocore pack --root /path/to/vault --target Topic
exocore gaps --root /path/to/vault
```

Export a selected article set with one manifest.

```sh
wikitool article knowledge batch \
  --titles-file pilot-titles.txt \
  --output .wikitool/knowledge/pilot.jsonl \
  --manifest .wikitool/knowledge/pilot.json
```

The batch command preserves successful rows when one input cannot be read. Its manifest reports `ok`, `partial`, or `failed`, and the command exits nonzero for `partial` or `failed`.

Run the Wikitool check first when the Exocore executable is supplied by a Bun checkout.

```sh
wikitool article knowledge check wiki_content/Main/Topic.wiki \
  --command bun \
  --command-arg /path/to/remilia-sdk/packages/notes/src/adapters/exocore-cli.ts
```

The check is a schema and relation validation step. Exocore contradictions and open gaps remain evidence for review. Wikitool does not use them as a publication decision.

## rcase boundary

`rcase` is a case-corpus truth and citation checker. Its citation registries, quote verification and weak-source reporting are useful patterns for evidence hygiene. Wikitool does not import the legal-case database or make `rcase` a runtime dependency. When an article is backed by a case corpus, run the corpus check separately and keep its report beside the article evidence batch.

This separation keeps four responsibilities explicit.

1. Wikitool owns article bytes, MediaWiki structure, source hashes and publication state.
2. Parsley owns controlled-language findings and profiles.
3. SDK Exocore owns typed notes, quote anchors, relations, packs and gap reports.
4. rcase owns truth and citation checks for the evidence corpus it can actually inspect.
