# Remilia article knowledge stack roadmap

## Program goal

Build a verified article-improvement system that can take every Remilia Wiki article through the same evidence, language, graph, and publication workflow.

The system must preserve exact article bytes, source identity, and publication authority in Wikitool. Parsley supplies deterministic controlled-language findings. SDK Exocore supplies typed notes, quote anchors, relations, context packs, and coverage gaps. rcase contributes citation and quote-integrity patterns for corpora that have a registered source family. The legal-case repository remains independent from Wikitool runtime state.

## Definition of success

The program is complete when all of the following are true.

- Every selected article can produce a revision-bound evidence batch with a stable article identity and source hashes.
- Every batch can pass SDK Exocore schema, relation, and quote-anchor validation before ingestion.
- Every article can run through a configured Parsley controlled-language profile with findings tied to the exact source hash.
- Every successful batch article has a deterministic receipt that points back to its exact source hash and derived rows.
- Every article has a durable coverage record that distinguishes sourced claims, open gaps, contradictions, and language findings.
- A batch of articles can be reviewed and regenerated without changing identities for unchanged bytes.
- Wikitool publication still requires its existing exact-content acceptance path.
- rcase-style citation checks can run against an evidence corpus without importing the Remilia lawsuit database into Wikitool.
- The rollout has reproducible fixtures, golden outputs, migration receipts, and documented failure handling.

## Current baseline

### Wikitool

The current branch `feat/remilia-wiki-knowledge-stack` contains the first vertical slice in commit `5dec934`.

- `article knowledge export` emits SDK-compatible Exocore JSONL.
- `article knowledge batch` applies the existing article selector, writes one combined JSONL file, and records a manifest with per-article ids, hashes, and partial failures.
- Article and URL note ids derive from SHA-256 values.
- The article source path and exact source hash are retained.
- MediaWiki references become URL work notes and quote-anchored `references` relations.
- `article knowledge language` projects article paragraphs into Parsley input and records a hash-bound report.
- `article knowledge check` runs Exocore `type --dry-run` against a temporary or supplied vault.
- `article knowledge evidence` and `article knowledge evidence-verify` produce a portable registry and fail-closed local quote checks.
- `article knowledge packet` assembles a hash-bound review packet, while the full-corpus rollout retains one receipt and one packet-index entry per article.
- Operator documentation and the generated CLI reference are present.

The current slice intentionally leaves claim-level source entailment to future evidence work. Exocore may still report article-level open gaps after a valid export.

### Parsley

Parsley is a standalone Bun package with built-in profiles, deterministic rules, JSON and JSONL output, schema emission, scoring, verification, and extractor routes. The candidate article bridge uses a versioned paragraph contract, the `encyclopedic` profile, source-bound metadata, and a compatibility fixture suite. The profile selection policy uses `encyclopedic` as the ordinary-article default and keeps overrides explicit.

### remilia-sdk Notes and Exocore

The Notes package owns `exocore.note@1`, `exocore.relation@1`, receipts, quote selector resolution, ingestion, checking, querying, packs, and gaps. The current Wikitool bridge has been validated against the real CLI. The candidate consumer contract and future-schema policy are recorded in the compatibility matrix and enforced by capability preflight.

The first compatibility slice is now prepared on the clean SDK branch
`feat/wiki-exocore-compat`. It adds `exocore capabilities --json`, explicit
rejection of unsupported note and relation schema versions, and a checked-in
Wikitool batch fixture covering dry-run, live ingest, idempotent re-ingest,
quote re-check, query, pack, and gaps. Wikitool's `article knowledge check`
probes this contract before invoking `type` and fails closed when the required
schemas or features are absent.

### rcase

rcase owns a separate case-corpus knowledge base. Its useful patterns include registered source families, citation locators, quote verification, confidence grades, relation rows, claim rows, and fail-closed checks. It must remain an optional evidence-corpus adapter. Wikitool must not depend on the legal-case database or assume that a URL alone proves a claim.

## Ownership contract

| Surface | Owns | Must not own |
| --- | --- | --- |
| Wikitool | Exact article bytes, MediaWiki structure, revision identity, source hashes, publication state, human acceptance | Truth verdicts, source reliability, hidden corpus imports |
| Parsley | Controlled-language profiles, deterministic findings, rewrite hints, verifier records | Publication approval, source entailment, article identity |
| SDK Exocore | Typed notes, relation rows, quote anchors, contradiction detection, packs, gaps, graph projection | MediaWiki writes, human acceptance, legal-corpus assumptions |
| rcase adapter | Registered source families, citation and quote integrity, confidence and corpus-specific checks | Wikitool runtime authority, generic article publication |
| Agent procedures | Research judgment, source suitability, claim mapping, prose decisions, review dispositions | Silent mutation of durable authority |

## Epics

### Epic A. Wikitool article evidence pipeline

Goal

Turn the current single-article bridge into a batch-safe, revision-aware article evidence pipeline.

Deliverables

- Add batch selection for `wiki_content`, drafts, changed articles, title lists, and scoped paths.
- Preserve export metadata such as revision id and source URL when the input carries a Wikitool export header.
- Emit a stable batch manifest with article count, source hashes, adapter identity, and tool versions.
- Add a durable local receipt for each successful article export and validation run without making Exocore the publication authority.
- Make output paths and temporary stores safe under concurrent runs.
- Add a machine-readable status that distinguishes clean, findings, gaps, contradictions, and external-tool failure.

Acceptance

- Re-exporting unchanged bytes produces the same article and source ids.
- Re-exporting unchanged bytes produces the same JSONL hash, independent of wall-clock time.
- Re-exporting unchanged bytes produces the same receipt path and receipt content.
- Changing one article changes only that article's batch rows and receipt.
- A stale revision or changed accepted file cannot be silently reused.
- Batch selection remains scoped to project-owned paths.
- Publication commands remain unchanged and still require existing acceptance records.

### Epic B. Parsley controlled-language integration

Goal

Make controlled-language review a versioned, explainable stage of article improvement.

Deliverables

- Define a Wikitool-to-Parsley input contract with article id, paragraph id, source hash, profile, lead marker, and source status.
- Add explicit profile configuration with a safe default and site-adapter override only after the contract is stable.
- Record Parsley version, profile digest, command arguments, and report hash.
- Normalize Parsley findings into a Wikitool report while retaining the original finding payload.
- Separate advisory language findings from blocking mechanical checks.
- Add an optional rewrite proposal lane that never edits article bytes automatically.

Acceptance

- Findings can be traced to an exact article hash and paragraph id.
- A profile change invalidates the language receipt without invalidating the article source identity.
- Parsley warnings remain visible when the process exits with advisory findings.
- Malformed or incompatible Parsley output fails closed with a diagnostic.
- No language result can authorize publication.

### Epic C. SDK Exocore interchange and graph projection

Goal

Make Wikitool exports a first-class, versioned Exocore input while keeping schema ownership in the SDK.

Deliverables

- Publish a wiki-origin row contract for article, source, claim, relation, and receipt fields.
- Add schema version negotiation and a clear unsupported-version error.
- Add quote-anchor policy for imported URLs, local source excerpts, and article paragraph evidence.
- Add deterministic deduplication rules for article revisions, source URLs, and relations.
- Add optional relation polarity and provenance fields only when evidence supports them.
- Add a Wikitool fixture vault for `type`, `check`, `query`, `pack`, and `gaps`.
- Add a compatibility test against the SDK CLI and library validator.

Acceptance

- SDK `type --dry-run` accepts every supported Wikitool batch.
- SDK `check` re-verifies every emitted quote anchor.
- Re-ingesting the same batch produces skips instead of duplicate notes or relations.
- Contradictions are surfaced as evidence and never converted into publication approval.
- Schema changes are tested before Wikitool changes land.

### Epic D. Evidence and citation integrity adapter

Goal

Bring rcase-style source registration and quote verification to wiki evidence without coupling the legal corpus.

Deliverables

- Define a portable evidence registry format with source id, family, locator, source hash, trust metadata, and notes.
- Support citation locators for URLs, Wikitool export revisions, local files, page and line ranges, and quote anchors.
- Add a read-only adapter that can consume rcase-style CSV or JSON exports into Exocore work and claim notes.
- Add a quote verifier that checks exact text at the declared locator when the source is locally available.
- Add confidence levels with an explicit distinction between imported, observed, verified, disputed, and unproven.
- Add reports for missing source registrations, unverified quotes, weak source families, and orphaned claims.

Acceptance

- A URL without fetched or registered evidence is labeled as a source lead, not verified support.
- A quote mismatch fails the evidence check.
- A missing source is reported as a gap with a repair path.
- rcase imports remain read-only and do not write to the lawsuit repository.
- Wikitool can run without rcase installed.

### Epic E. Article improvement workflow

Goal

Run the evidence, language, graph, and editorial checks over an article set with clear dispositions.

Deliverables

- Add a batch command or workflow wrapper that runs mechanical lint, Parsley, Exocore validation, evidence checks, and report assembly.
- Produce one article improvement packet with exact source hash, language findings, evidence rows, Exocore receipt, gaps, and next actions.
- Add a review disposition model for accepted, needs-source, needs-prose, blocked-by-contradiction, and ready-for-human-review.
- Integrate packets with existing Wikitool review and changeset preparation.
- Add a corpus dashboard for coverage, open gaps, stale receipts, and unresolved contradictions.

Acceptance

- Every article in a selected batch has a packet, even when it fails a stage.
- Failed stages identify the exact artifact and repair command.
- A packet cannot be used as a publication acceptance record.
- A human can review a whole changeset while retaining per-article evidence.

### Epic F. Release, operations, and migration

Goal

Make the stack installable, reproducible, observable, and safe to roll out across the article corpus.

Deliverables

- Pin compatible Parsley and SDK versions in a toolchain manifest.
- Add capability discovery for external commands and versions.
- Add offline fixtures for environments without Bun or the SDK CLI.
- Add migration tooling for existing article exports and prior receipts.
- Add operator runbooks, failure recovery, and rollback instructions.
- Add performance budgets for batch export, Parsley review, Exocore validation, and graph packing.

Acceptance

- A clean checkout can run the fixture pipeline without network access.
- Tool incompatibility is detected before article mutation.
- Rollback removes only derived knowledge artifacts and preserves Wikitool authority stores.
- Release artifacts include the required schemas, profiles, and command references.

## Milestones

### M0. Contract freeze and baseline evidence

Exit criteria

- Approve the ownership contract in this roadmap.
- Record current Wikitool, Parsley, SDK, and rcase revisions.
- Add golden fixtures for one plain article, one citation-heavy article, one draft, one export with revision metadata, one malformed article, and one article with conflicting evidence.
- Capture the current Exocore receipt and gap behavior as the baseline.

### M1. Stable interchange contracts

Exit criteria

- Version the Wikitool batch manifest and Parsley report contracts.
- Version the per-article export receipt contract.
- Add schema negotiation and explicit unsupported-version errors.
- Define the evidence registry and locator formats.
- Publish compatibility matrices for supported Parsley and SDK versions.

### M2. Batch article pipeline

Exit criteria

- Export and validate a selected article set in one run.
- Produce per-article receipts and one batch manifest.
- Preserve exact hashes across reruns and partial failures.
- Integrate with existing article lint and review selection.

### M3. Evidence graph and quote integrity

Exit criteria

- Local source excerpts can produce verified quote anchors.
- URL-only references are visibly classified as leads.
- Exocore gaps distinguish untyped article blocks from missing source registrations.
- rcase-style imports can be checked without a legal-corpus dependency.

### M4. Controlled-language production review

Exit criteria

- Parsley profiles are selected by explicit policy.
- Language reports are hash-bound and reproducible.
- Advisory findings are incorporated into article review packets.
- Rewrite proposals are review-only and never silently applied.

### M5. Corpus rollout

Exit criteria

- Run the pipeline over a pilot set of 10 articles.
- Repair all fixture and pilot failures.
- Run the full article corpus in report-only mode.
- Classify every article by evidence coverage, language findings, and publication readiness.
- Publish a rollout report and approve the transition from report-only to normal authoring use.

### M6. Maintenance and release gate

Exit criteria

- CI runs contract, compatibility, regression, and performance checks.
- Tool version drift produces an actionable failure.
- Schema and profile changes require migration notes and regenerated fixtures.
- A release can be rolled back without touching publication or acceptance stores.

## Test strategy

### Wikitool Rust tests

- Unit tests for MediaWiki-to-prose projection, reference extraction, heading handling, deterministic ids, and source hashes.
- Contract tests for JSONL, JSON, text, and report schemas.
- Path-boundary tests for article inputs, draft paths, output paths, and temporary Exocore roots.
- Batch tests for unchanged reruns, partial failures, duplicate URLs, and changed revisions.
- External command tests for Parsley and Exocore success, warnings, malformed output, missing executables, nonzero exits, and wrapper arguments.
- Publication-boundary tests proving that language and Exocore results cannot create acceptance records or bypass promotion.
- Golden tests for generated command reference and operator documentation.

### Parsley tests

- JSON input contract tests for article and paragraph ids.
- Profile digest and version reporting tests.
- Golden findings for each supported article profile.
- Exit-status tests for clean, advisory, blocking, usage, and parser-unavailable outcomes.
- Determinism tests across repeated runs and supported Bun versions.
- One-shot schema and verifier compatibility tests.

### SDK Notes and Exocore tests

- JSON Schema and TypeScript decoder tests for every wiki-origin row.
- Ingestion tests for deduplication, relation ordering, quote resolution, contradiction detection, and receipts.
- `check` tests that re-verify every fragment after disk round trips.
- Query, pack, and gaps tests with article and source fixtures.
- Backward compatibility tests for old Wikitool batches and explicit rejection tests for unsupported versions.

### rcase adapter tests

- CSV and JSON import tests for sources, quotes, relations, claims, confidence, and locators.
- Quote verification tests for exact matches, line ranges, page ranges, missing source files, and stale excerpts.
- Integrity tests for orphaned source ids, unregistered quotes, malformed dates, and invalid confidence values.
- Read-only tests proving the adapter never edits the lawsuit repository.

### End-to-end tests

- Wikitool export to SDK Exocore type, check, query, pack, and gaps.
- Wikitool article to Parsley report with a stable hash.
- Wikitool article plus local source excerpt to a verified evidence relation.
- rcase export to the portable evidence registry and then to Exocore.
- Full batch rerun after changing one article, proving incremental behavior.
- Failure recovery after an interrupted external command.

## Required repository work

### Wikitool repository

- Own the orchestration command, source-bound manifests, receipts, selection, publication boundary, and operator workflow.
- Add batch selection and review packet assembly.
- Keep Exocore and Parsley integrations optional and capability-detected.
- Add all Wikitool fixtures and integration tests.

### Parsley repository

- Own the stable article input contract, profile digest, report schema, and compatibility guarantees.
- Add an integration fixture that represents Wikitool paragraph items.
- Document the supported caller contract and exit semantics.
- Keep language findings deterministic and model-free for the normal article path.

### remilia-sdk repository

- Own Exocore schema evolution, validation, quote selector behavior, receipts, graph queries, packs, and gaps.
- Add wiki-origin fixture rows and compatibility tests.
- Expose a supported capability/version query for external callers.
- Land changes from a clean SDK branch based on current `origin/master`. Do not modify the existing heavily changed checkout as part of this work.

### Remilia-Lawsuit repository and rcase

- Own the case-corpus source registry, quote registry, confidence vocabulary, and corpus checks.
- Add a read-only export format for portable evidence consumers if needed.
- Keep current watch files and local runtime artifacts out of the adapter contract.
- Land adapter work in an isolated branch because the current checkout has unrelated local changes and is behind its remote.

## Dependencies and sequencing

1. Freeze the cross-repo contracts before adding batch orchestration.
2. Land SDK compatibility fixtures and capability discovery before making Wikitool depend on them.
3. Stabilize Parsley report and profile metadata before storing language receipts.
4. Build the portable evidence registry before implementing rcase imports.
5. Add Wikitool batch orchestration after the external contracts are stable.
6. Run the pilot corpus before enabling any blocking policy.
7. Keep publication and acceptance gates unchanged throughout the rollout.

## Decisions needed before normal authoring use

- Keep the `encyclopedic` profile as the ordinary-article default and define any article-class overrides.
- Keep profile selection explicit in the command until an adapter policy is added.
- Decide whether local source excerpts remain outside Exocore and are referenced by hash and path.
- Adopt the evidence vocabulary in the governance page for future source adapters.
- Turn the candidate SDK and Parsley pins into a release-supported version range.
- Keep the ten-article fixture as the regression pilot and repeat it after every schema or profile change.
- Keep batch language findings advisory unless the existing human review owner explicitly changes that boundary.

## Risks and controls

| Risk | Control |
| --- | --- |
| A citation URL is mistaken for proof | Classify URL-only rows as source leads and require verified locators for support claims |
| Exocore schema drift breaks exports | Capability discovery, version negotiation, and compatibility fixtures |
| Parsley findings are treated as editorial approval | Keep language reports advisory and separate from acceptance records |
| A graph relation overstates source entailment | Require explicit relation provenance and quote anchors before support or contradiction relations |
| Batch failure leaves mixed artifacts | Use per-article receipts, atomic writes, and a batch manifest with retry state |
| Legal-corpus assumptions leak into generic wiki tooling | Keep rcase behind a portable adapter and never import its database directly |
| Large corpus rollout overwhelms the Studio | Run heavy checks through the approved littlemac workflow and monitor memory |
| Existing dirty SDK and lawsuit checkouts contaminate work | Use clean branches or isolated worktrees for changes in those repositories |

## Remaining release slice

The implementation slice is complete in report-only candidate mode. The remaining work is the release and governance gate.

1. Record the final Wikitool, Parsley, and SDK heads in a release receipt.
2. Run the pinned compatibility matrix in CI, including the full workspace test and strict Clippy.
3. Record any article-class overrides to the ordinary-article `encyclopedic` profile policy.
4. Rehearse rollback by deleting only derived knowledge artifacts and restoring any durable SDK vault from its own receipt.
5. Compare the ten-article pilot and full-corpus packet index after every schema or profile change.
6. Approve normal authoring use while leaving Wikitool publication acceptance unchanged.

## Execution board

The work is delivered in dependency order. Each work package has one owning
repository and one artifact that proves the package is complete. A package may
be reviewed independently, but its exit gate must pass before downstream work
uses the new contract.

| Package | Owner | Depends on | Deliverable | Exit proof |
| --- | --- | --- | --- | --- |
| A1. SDK capability contract | remilia-sdk Notes | M0 fixture set | `exocore capabilities --json`, schema and feature inventory | CLI JSON fixture and unsupported-capability failure test |
| A2. SDK Wikitool fixture vault | remilia-sdk Notes | A1 | checked-in article/source/relation JSONL fixture | `type --dry-run`, live `type`, repeat ingest, `check`, `query`, `pack`, and `gaps` tests |
| A3. Parsley caller contract | Parsley | M0 profile decision | versioned paragraph input and report envelope | native contract fixture, profile digest, deterministic rerun |
| A4. Wikitool capability preflight | Wikitool | A1, A3 | capability probe and compatibility diagnostic | unavailable command, unsupported schema, and supported-version tests |
| A5. Wikitool evidence receipts | Wikitool | A2, A4 | per-article receipt plus atomic batch manifest | interrupted-run recovery and unchanged-rerun hash tests |
| A6. Portable evidence registry | Wikitool plus rcase adapter | M1 locator decision | source, locator, quote, and confidence JSON schema | URL-lead, local-quote, stale-source, and orphan-claim fixtures |
| A7. Article improvement packets | Wikitool | A3, A5, A6 | one packet per selected article | packet exists for success and every failed stage, with repair command |
| A8. Pilot and rollout | Wikitool operations | A7 | 10-article pilot report and full-corpus report-only receipt | coverage classification, failure inventory, rollback rehearsal, and sign-off record |

### Repository work breakdown

#### Wikitool

1. Freeze the batch, language, evidence, and packet schemas under `@1` names.
2. Add capability preflight before invoking Parsley or Exocore. Report missing
   tools and unsupported versions without mutating article or acceptance stores.
3. Keep exact bytes, revision identity, source hashes, and publication state in
   Wikitool. Derived Exocore and Parsley artifacts go under `.wikitool/knowledge`
   and are disposable.
4. Add atomic per-article receipts, a batch manifest, and retry-safe output
   paths. Preserve successful rows when a sibling article fails.
5. Assemble review packets that link each finding, source lead, verified quote,
   gap, contradiction, and suggested next action to the article hash.
6. Run report-only pilot and corpus rollout. No packet or report can create a
   publication acceptance record.

#### Parsley

1. Own the Wikitool paragraph input contract and the report envelope, including
   profile name, profile digest, parser version, source hash, and exit class.
2. Keep the normal article profile deterministic and model-free. Expose advisory
   findings separately from blocking parser or schema failures.
3. Add golden fixtures for clean prose, advisory findings, malformed input,
   profile drift, and repeated runs.
4. Document supported Bun versions and caller-facing exit semantics.

#### remilia-sdk Notes and Exocore

1. Own schema evolution, capability discovery, typed batch validation, quote
   selector resolution, deduplication, receipts, graph queries, packs, and gaps.
2. Keep Wikitool-origin rows as ordinary Exocore notes and relations. Do not add
   MediaWiki or publication logic to the SDK.
3. Reject explicitly unsupported schema versions before writing. Continue to
   accept schema-less legacy rows where the existing compatibility policy allows.
4. Maintain the Wikitool fixture vault and test it through library and CLI paths.
5. Publish a compatibility matrix for supported Wikitool, Parsley, and SDK
   revisions.

#### rcase and the Remilia-Lawsuit adapter

1. Keep the legal corpus and watch files outside Wikitool runtime state.
2. Define a read-only export containing registered source families, locators,
   quote text or excerpt hashes, confidence, and claim or relation ids.
3. Map exports into the portable evidence registry. Treat unregistered URLs as
   source leads and never as verified support.
4. Add corpus-scoped checks for stale excerpts, orphan ids, invalid confidence,
   and quote mismatch. The adapter must work when rcase is not installed.

## Verification matrix

Every milestone produces machine-readable evidence. The commands below are the
minimum checks. Repository-specific fast checks and CI remain additional gates.

| Surface | Required checks | Evidence retained |
| --- | --- | --- |
| Wikitool Rust | knowledge unit and CLI tests, strict Clippy, docs audit, full workspace tests | test output, manifest fixtures, known unrelated macOS path failure if still present |
| Parsley Bun | `bun test test/cli.test.ts`, contract golden tests, profile and exit-status tests | JSON report fixtures and profile digest |
| SDK Notes | `bun test packages/notes/test/wikitool-compat.test.ts packages/notes/test/exocore-cli-conform.test.ts`, package typecheck, package suite | capability JSON, compatibility fixture receipt, `check` output |
| rcase adapter | import, quote, stale-source, orphan, and read-only tests | registry fixture, verifier report, unchanged-corpus hash |
| End to end | Wikitool export, capability preflight, Parsley report, Exocore dry-run, live ingest, check, pack, gaps, packet assembly | batch manifest, per-article receipts, packet index, pilot report |

### Current status

- M0 is complete for the current vertical slice. The ownership contract, Wikitool
  batch manifest behavior, Parsley paragraph fixture, and SDK baseline fixture
  are recorded.
- M1 is complete for the candidate toolchain. SDK capability discovery, explicit
  schema rejection, Wikitool capability preflight, source-bound Parsley metadata,
  the compatibility matrix, and the pinned toolchain receipt are present. The
  `encyclopedic` profile is the fixed default for ordinary Remilia articles.
- M2 is implemented for the current batch path. The batch command now writes a
  deterministic per-article receipt and the ten-article fixture proves that nine
  unchanged source hashes remain stable when one article changes. Formal exit
  remains open until interrupted-run recovery and release CI run on the pinned
  heads.
- M3 and M4 are complete in report-only candidate mode. The evidence registry,
  local quote verifier, read-only `rcase.evidence-export@1` adapter, hash-bound
  Parsley report, and article packets are covered by focused tests. URL-only
  rows remain `source_lead` and language findings remain advisory.
- A report-only run against the real `/Users/soleva/dev/wiki` corpus processed
  967 articles and 5,199 Exocore rows. The SDK dry-run and live check both had
  zero errors and zero contradictions. Parsley reviewed 17,586 paragraph items
  with zero findings under the selected `encyclopedic` profile. The rollout
  report is stored at `.wikitool/knowledge/full-corpus-rollout-report.json` in
  that corpus checkout.
- M5 is complete for report-only evidence. The real corpus run processed 967
  articles, retained the rollout report and hashes, wrote 967 article receipts,
  and produced a packet index for every article. The index places all 967
  articles in `needs-source` because citation leads have not received locally
  verified support. Under the Remilia adapter this is a citation follow-up queue,
  not a publication block for uncited contributor material with recorded
  provenance. Normal authoring use is still gated by a release receipt and
  explicit rollout approval.
- M6 has a release-candidate receipt covering workspace tests, Clippy, Parsley
  caller tests and typecheck, SDK compatibility and typecheck, deterministic
  rerun evidence, and rollback procedure. It remains open for version-drift CI
  on the eventual published heads and normal authoring rollout approval. The
  program is therefore a verified candidate, not a released default workflow.

### Compatibility gates

- A Wikitool release cannot invoke an SDK schema that its capability probe did
  not advertise.
- A Parsley profile digest change invalidates language receipts while preserving
  the article source identity.
- An Exocore quote mismatch, missing source registration, or unsupported schema
  fails the evidence stage and records a repairable gap.
- A contradiction changes review disposition only. It never changes publication
  state automatically.
- A failed external command leaves the last accepted article bytes untouched and
  writes an actionable receipt with the exact retry command.
- A successful batch article has one deterministic `wikitool.article-knowledge-receipt@1`
  sidecar. Receipt content changes when the article bytes, adapter, or derived row
  count changes.

### Rollout sequence

1. Run fixtures offline in a clean checkout.
2. Run the ten-article pilot in report-only mode.
3. Repair tool, schema, and source-registration failures. Do not suppress them
   with a policy change.
4. Run the full corpus in report-only mode and publish coverage, gaps,
   contradictions, language findings, and stale receipts.
5. Enable normal authoring use while keeping publication acceptance unchanged.
6. Re-run the pilot after every schema or profile release and retain the prior
   receipts for rollback comparison.

## Final definition of done

The article corpus has reproducible improvement packets, every packet has exact source identity and explicit evidence status, Parsley review is hash-bound, Exocore validation is clean or visibly failed, rcase-derived checks remain corpus-scoped, and Wikitool publication still requires the existing human acceptance workflow.

