# Local stored XMP snapshot hashes — 0.56.112

Branch `feature/cleanup-xmp-snapshot-hashes-0.56.112` stacks on `8a1d02b630a3bef3c163cd66b3cb45cdec39aef1` in cleanup-review-source. Existing branches/worktrees remain preserved. This extends 0.56.111's journal metadata scanner with bounded stored-byte integrity checks; no write or execution path is added.

## Admission, bounds and freshness

Cleanup now checks stored XMP original/proposal bytes against their saved SHA-256 hashes within the existing inventory budgets. Both matching and nonmatching journal rows are checked, and their bytes enter the fresh-snapshot comparison. Damaged, inconsistent or oversized records fail the advisory review without changing them.

SQL measures metadata plus original-hash/original/candidate byte lengths before conditionally extracting fields. The combined row must fit 2 MiB and the remaining shared scan allowance; accepted snapshot bytes count toward the existing 8 MiB scan budget. Record/candidate caps and cancellation remain shared with other formats. Snapshot hashing is bounded by that row allowance, with cancellation checks bracketing it. SQLite internal reads are not an exact disk-I/O/time bound.

Candidate text must match its saved SHA-256 exactly. Original text and original hash must both be absent or agree exactly, matching the existing native review's byte-integrity rule. An empty retained original differs from an absent original. Invalid types, mismatched hashes, unpaired values, missing columns and exceeded budgets fail without partial success or repair. Larger snapshots that other native workflows support can exceed this conservative cleanup allowance; deeper-review scheduling remains required before budgets are lifted.

The length-delimited scan fingerprint includes original-hash identity and both raw snapshot byte strings, plus the existing metadata. Thus a consistent payload/hash change, even outside selected path matches, changes the fresh fingerprint. No schema initializer, journal reconciliation, decision, source/sidecar open, staging scan or filesystem write is called.

## Meaning and limits

This establishes stored byte/hash consistency only. It does not parse XML, identify managed schemas, trust a source, prove authenticity, validate folder/source physical identities or authorize applying a snapshot. Foreign or malformed retained original text is preserved and accepted when its stored byte hash agrees. A changed payload accompanied by a matching new hash can be internally consistent; freshness comparison detects a change between passes but cannot establish provenance.

Reference kinds/labels and their path-only meaning are unchanged. XML semantics, recovery-original/staging file integrity and ownership, other metadata/state owners, cross-process activity, historical source locations/earlier content, aliases outside selected entries and complete companion ownership remain unresolved. Inventory stays incomplete; no cleanup execution receipt or Windows recycle/undo operation journal is enabled. Native XMP review/apply/restore gates remain independent. Installed/physical-input/hardware acceptance remains deferred pre-V1.

## Verification and storage

586 full native tests passed (9 opt-in/child modes ignored), including 78 focused cleanup cases and 5 new snapshot-integrity cases. The 103 targeted frontend contract/recovery tests, TypeScript and production build passed. Frontend production code is unchanged, so the full frontend suite was not repeated; 0.56.111 passed 579 across 85 files. Warnings-denied Clippy, combined private-vault/phase-j-preview compilation and Rust formatting passed. Vite retains its existing large-chunk advisory. Native fixtures cover tampering even in nonmatching rows, optional original/hash consistency, retained foreign/damaged XML, consistent payload/hash changes, combined row/scan bounds and absent-versus-empty originals, alongside existing journal metadata cases. Frontend contracts and existing XMP recovery compatibility are checked separately. Rust/build/temp/browser cache output uses F:; source checkouts and audit evidence remain in the workspace.

Synthetic light/dark/800×580 compatibility fixtures passed without horizontal overflow, including hash-check limitation copy and existing journal/reference, draft/form, cancellation and pending metadata checks. Commands were mocked and events dispatched; no actual media/XMP writes occurred and this is not installed/physical-input acceptance. All 68 original mixed-worktree hashes remain unchanged, versions/whitespace checks passed and the old large C: target/temp/dist directories remain absent.

No push, PR, remote run, merge or release is part of this increment. Last remote inspection at 0.56.104 found intentionally unmerged drafts #122 (7b9fa55, successful #1437), #123 (c4b1860, successful #1439) and consolidated #124 (ede53f1, successful fast #1440), based on 6f91e5e. These heads do not validate the newer local stack. Requested design guidance was consulted; no visual controls/styles changed. The master-system PDF remains unavailable in current workspace/chat attachments and has not been consulted.

Next: recovery/staging reference integrity and ownership, folder/source identity coverage, remaining metadata/state owners, unselected aliases and historical paths. Keep destructive execution gated.
