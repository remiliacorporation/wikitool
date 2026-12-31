# Remilia knowledge stack governance

This page turns the program plan into operating rules. The rules preserve the existing authority boundaries and make the review packet useful without making it an automatic publisher.

## Article profile policy

Use Parsley's `encyclopedic` profile for ordinary Remilia articles and drafts that are intended to become encyclopedia prose. Keep profile choice explicit in the language command and in every report. Add a different profile only for a distinct article class with a documented fixture and an owner decision.

The reason for this policy is traceability. One default profile makes corpus comparisons meaningful, while explicit overrides prevent a procedural or technical profile from silently changing the standard applied to an article. I chose this default because the corpus is encyclopedic and the full-corpus run already uses it with a recorded profile digest.

## Evidence status vocabulary

| Status | Meaning | Can support a claim |
| --- | --- | --- |
| `source_lead` | A URL or reference was found, but the source was not inspected locally | No, as a citation record. Contributor material may still support the statement under Remilia policy. |
| `observed` | A source adapter supplied a locator or quote, but exact local verification is incomplete | No |
| `verified` | The declared source hash and exact quote matched the declared locator | Yes, subject to editorial judgment |
| `disputed` | A source or quote conflicts with another evidence row | No until a reviewer resolves it |
| `unproven` | The article makes a claim without a supporting evidence row | No |

The current Wikitool implementation emits `source_lead`, `observed`, and `verified` directly. `disputed` and `unproven` are review vocabulary for packet assembly and future adapters. The distinction is necessary because a citation lead, a fetched observation, and an exact quote are different levels of evidence.

## Review dispositions

- `ready-for-human-review` means the mechanical stages produced no unresolved blocker in the supplied artifacts. It is not publication acceptance.
- `needs-source` means an evidence row needs follow-up before it can be used as verified citation support. It is a research disposition, not an automatic publication block. Remilia accepts uncited contributor-supplied statements when their provenance is recorded and no policy finding contradicts them.
- `needs-prose` means Parsley returned findings that require editorial review.
- `blocked-by-contradiction` means Exocore reported a contradiction that a reviewer must resolve.

The packet always includes the exact article source hash. A reviewer may prepare a Wikitool changeset only after checking the current bytes and the evidence that matters for the proposed change.

Parsley findings are review guidance. Wikitool analyzes normalized prose paragraphs, so a finding identifies an article paragraph id and advisory span within that normalized text. It does not authorize an automatic edit or claim a byte-level source offset. A reviewer must map any accepted rewrite back to the current wikitext and rerun the packet against the new source hash.

The evidence packet is deliberately narrower than Remilia's editorial policy. It tracks citations and quote verification, while contributor notes and provenance lines remain the authority for uncited first-party material. A `source_lead` therefore means "unverified citation lead," not "the article is unsupported." Contradictions, fabricated origins, privacy violations, and unsupported sensitive claims remain blockers.

## Ownership and escalation

| Decision | Owner | Escalate when |
| --- | --- | --- |
| Article bytes, revision identity, and acceptance | Wikitool and its existing human acceptance path | A derived artifact disagrees with the accepted bytes |
| Controlled-language profile and findings | Parsley | A profile digest changes or a finding needs a new rule |
| Typed notes, relations, quote anchors, and gaps | remilia-sdk Exocore | A schema or capability changes |
| Case-corpus source families and quote confidence | rcase | A portable export cannot prove its locator or quote |
| Claim suitability and final prose | Human reviewer | Evidence is disputed, incomplete, or consequential |

No tool may silently turn a finding, gap, or contradiction into an acceptance record. This rule keeps derived knowledge useful while preserving the publication workflow that already protects the wiki.

## Rollback

Rollback deletes only derived files under `.wikitool/knowledge` and disposable Exocore roots. It preserves article files, sync history, and acceptance databases. The prior toolchain JSON, batch manifest, and rollout report remain the comparison baseline. If a schema migration touched durable SDK notes, restore the vault from its own receipt and backup procedure before rerunning Wikitool.
