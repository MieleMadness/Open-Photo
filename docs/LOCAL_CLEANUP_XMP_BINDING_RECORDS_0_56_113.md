# Local recorded XMP recovery/binding references — 0.56.113

Branch `feature/cleanup-xmp-recovery-bindings-0.56.113` stacks on `2d7b9fd80a53f44ebc3661b3a3d226a63a4d3376` in cleanup-review-source. Earlier worktrees/branches remain preserved. This extends journal-record inspection without adding filesystem traversal, write commands or execution authorization.

## Stored fields and compatibility

Cleanup now includes recorded XMP recovery filenames, source/folder/sidecar identities and source/decision hashes in its bounded journal fingerprint. Unsafe or cross-operation recovery names and inconsistent recovery references fail the read-only review. Legacy missing fields remain explicitly unchecked rather than being migrated or invented.

The scanner checks availability of six whitelisted columns: identity, source_identity, root_identity, source_hash, decision_hash and backup_name. Availability itself enters the fresh fingerprint. Missing columns project to null and add a limitation; no defaults or migration are written. Missing values in existing columns remain distinct from missing columns. Values are bound/extracted only through the existing bounded row query; no database-controlled column name enters SQL.

Present identity text is nonempty, control-free and at most 256 bytes. Present source/decision hashes have SHA-256 shape; they are not compared with live files or interpreted as authorization. Recovery names must match the current native recovery reader's operation-bound .openphoto-xmp-original-ID-PID.bak shape, with 1–20 decimal PID characters. This excludes path separators, alternate streams, unrelated operation IDs and malformed suffixes. Shape does not establish the original creating process or ownership. A recorded recovery original also requires a retained original snapshot, whose byte hash is independently checked by the existing scanner.

All available field byte lengths enter the existing combined 2 MiB row and 8 MiB accepted scan budgets, with unchanged record/candidate limits and cancellation. Every scanned row's binding values enter the length-delimited fingerprint, including nonmatching rows. Changes to recorded filenames, opaque IDs, source/decision hashes or column availability therefore invalidate the fresh comparison. Existing path candidates and lifecycle labels remain unchanged; a recovery-name limitation explicitly says the corresponding files were not checked.

## Safety and remaining scope

No recovery/staging path is opened, listed, renamed, restored or removed. No physical identities, live content or ownership are established by these stored strings. The separate xmp_folder_bindings table is not inspected in this increment, and recovery/staging bytes and live folder/source relationships remain unresolved. Native review/apply/restore consent and no-overwrite checks are unchanged. XML meaning/authenticity, other metadata/state owners, cross-process work, historical paths and aliases outside selected entries remain incomplete.

Inventory stays explicitly incomplete; no cleanup execution receipt or Windows recycle/undo operation journal is enabled. Source media and XMP/journal records remain unchanged. Installed/physical-input/hardware acceptance stays deferred pre-V1.

## Verification and storage

592 full native tests passed (9 opt-in/child modes ignored), including 84 focused cleanup cases and 6 new recorded-binding cases. The 103 targeted frontend contract/recovery tests, TypeScript and production build passed. Frontend production code is unchanged; no full frontend rerun was requested (0.56.111 passed 579 across 85 files). Warnings-denied Clippy, combined private-vault/phase-j-preview compilation and Rust formatting passed. Vite retains the existing large-chunk advisory. New fixtures cover valid recorded recovery names without filesystem access, unsafe/cross-operation names even in nonmatching rows, absent retained originals, freshness changes for each field, legacy/schema availability and malformed/oversized values. Frontend production code is unchanged; contract/recovery compatibility is checked separately. Generated Rust/build/temp/browser caches use F:, while source checkouts and audit evidence remain in the workspace.

Synthetic light/dark/800×580 compatibility checks passed without horizontal overflow, including recorded-recovery and missing-field limitation copy plus existing reference/cancellation/editor/form/metadata checks. Commands were mocked and events dispatched; no actual media/XMP writes occurred, and this is not installed/physical-input acceptance. All 68 original mixed-worktree hashes remain unchanged; version/whitespace checks passed and the old large C: target/temp/dist directories remain absent.

No push, PR, remote run, merge or release is part of this increment. Last remote inspection at 0.56.104 found intentionally unmerged drafts #122 (7b9fa55, successful #1437), #123 (c4b1860, successful #1439) and consolidated #124 (ede53f1, successful fast #1440), based on 6f91e5e. These checks do not validate the newer local stack. Requested design guidance was consulted; no controls/styles changed. The master-system PDF remains unavailable in current workspace/chat attachments and has not been consulted.

Next: separate folder-binding metadata and bounded recovery/staging ownership/integrity, remaining state owners, unselected alias references and historical paths. Keep destructive execution gated.
