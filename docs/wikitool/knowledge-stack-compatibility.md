# Remilia knowledge stack compatibility

This document records the candidate toolchain that produced the current fixtures and corpus report. The JSON form is [knowledge-stack-toolchain.json](knowledge-stack-toolchain.json). A release must replace the candidate status with a release receipt after all repository heads and generated artifacts are fixed.

The current release-candidate check record is [knowledge-stack-release-candidate.json](knowledge-stack-release-candidate.json). It records the passing checks while keeping the candidate separate from a released default workflow.

## Compatibility matrix

| Producer | Consumer | Contract | Required capability | Current proof | Known limit |
| --- | --- | --- | --- | --- | --- |
| Wikitool | Parsley | Paragraph JSON with `article_id`, `source_hash`, `source_status`, `profile`, and `id` | `parsley.version/1` and the accepted source-bound fields | Parsley focused suite, 45 passed, plus Wikitool envelope and paragraph-id validation | Findings are advisory and do not prove factual support; normalized paragraphs do not provide safe byte-level edit spans |
| Wikitool | SDK Exocore | JSONL notes and relations | `exocore.note@1`, `exocore.relation@1`, `exocore.receipt@1` | SDK wiki compatibility suite, 5 passed | Unsupported future schemas must fail closed until a matrix update |
| Wikitool | SDK Exocore | Capability preflight | `exocore.capabilities@1` | Capability JSON and Wikitool incompatible-capability test | A binary without the capability command is rejected |
| Wikitool | rcase adapter | `rcase.evidence-export@1` | Portable JSON only | Read-only import test | The lawsuit database is never opened by Wikitool |
| SDK Exocore | Wikitool review | Receipt, check, pack, and gaps JSON | Quote resolution, idempotent deduplication, and coverage ledger | Dry-run, live ingest, check, query, pack, and gaps fixture | Contradictions guide review and cannot change publication state |

## Pinned candidate revisions

- Wikitool uses version `0.12.0` at integration baseline `c56ac1f7129d4b0cd32fa73c2e82ad3676733ae0`.
- Parsley uses the source-bound metadata change at `40da435f56112f4ab1be12dfd070621ca66052a6`.
- Parsley uses the `encyclopedic` profile with SHA-256 `e80fade84e5876f0f97d02ef12a145900383a57f9315efabed8c3df1fb689978`.
- remilia-sdk Notes uses version `0.1.9` at `32265c0029fb3ad4dfaa9881bcb904339585eefd`.
- The optional rcase export was observed from source revision `278e0e37d71ce2faa0b2984b88aeebd8f19a7ee6`. The adapter only consumes the portable export schema.

The revision choice is deliberate. It makes every receipt reproducible while allowing each repository to evolve independently. The integration baseline is recorded separately from the final Wikitool release commit because a documentation-only update changes the latter without changing the tested behavior.

## Gate rules

1. Wikitool runs `exocore capabilities --json` before `type` or `check`. The required schema and feature names must be present.
2. Wikitool rejects malformed Parsley output and packet artifacts whose schema, source hash, article id, path, or required envelope does not match the invocation.
3. A URL-only evidence row remains `source_lead`. It cannot become `verified` without a registered locator and exact quote verification.
4. A quote mismatch, stale source, missing source, or unsupported locator fails the evidence stage and records a repairable gap.
5. Exocore contradictions and gaps affect an article packet disposition. They never create or mutate a Wikitool acceptance record.
6. A changed profile digest invalidates language receipts while retaining the article identity derived from its exact bytes.
7. A failed external command leaves article bytes and acceptance stores untouched.

## Upgrade procedure

1. Create a new compatibility fixture before changing a supported schema or capability.
2. Run the SDK fixture through dry-run, live ingest, repeat ingest, check, query, pack, and gaps.
3. Run the Wikitool knowledge CLI tests and the Parsley caller contract tests against the pinned heads.
4. Regenerate the toolchain JSON and update the matrix with the new hashes and known limits.
5. Run the ten-article pilot and compare unchanged source hashes, packet dispositions, and receipt counts.
6. Run the full corpus in report-only mode. Keep the prior report and derived artifacts for rollback comparison.
7. Only after all gates pass may a release switch the toolchain status from `candidate` to `released`.

## Reproduction commands

```sh
# Wikitool
cargo test -p wikitool --test knowledge_cli

# Parsley
bun test test/cli.test.ts

# SDK
bun test packages/notes/test/wikitool-compat.test.ts packages/notes/test/exocore-cli-conform.test.ts

# Capability receipt
bun packages/notes/src/adapters/exocore-cli.ts capabilities --json
```

The full-corpus report is report-only evidence. It demonstrates that the current candidate ran cleanly over 967 articles, wrote 967 article receipts, and produced a packet index for all 967 articles. The index classifies all 967 as `needs-source` because the current corpus contains citation leads that have not been locally verified. That is a citation follow-up queue, not a claim that the articles cannot be published under Remilia's first-party policy. It does not grant publication authority or replace a human acceptance decision.
