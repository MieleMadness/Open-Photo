# Local saved creation-intent consistency — 0.56.125

Branch `feature/xmp-stage-intent-history-0.56.125` stacks on `71d34ac0bba2469c146d63538f9b15b53bab2c67`. Existing worktrees and the dependent local stack remain preserved.

## Persisted original save details

The additive migration adds nullable `intent_state`, `intent_backup_name` and `intent_decision_hash` columns to `xmp_stage_creations`. New format-2 attempts capture these values from the protected prepared/applying intent. They commit in the existing creation-record transaction while the exclusive creator handle is retained, before any candidate write or original move. The subsequent publication transaction compares all three fields, including NULL semantics, alongside the existing record bindings. Earlier attempts are not overwritten.

Format-1 rows retain their exact values and receive NULLs for the new columns. No stage is opened, historical state inferred, hash rewritten or approval invented during migration. Initialization is idempotent. Older metadata-only schemas remain readable by cleanup inventory; a format-2 row without its required fields is refused. Older application versions that only understand format 1 may reject new rows rather than interpret their history.

Shared parsing permits only the two actual creation states: prepared with no backup/confirmation, or applying with a valid confirmation digest and optional recovery original. A recovery filename must correspond to the operation and process component of its stage name. Unsafe IDs/names, unsupported versions and populated intent fields silently labeled format 1 are refused. These checks describe stored data syntax and never establish physical identity.

## Consistency assessment

For a format-2 record, inspection reconstructs the creation-time `Review` using the retained journal's snapshots, hashes, path/root and identities, substituting only the three captured lifecycle fields. It compares the existing intent checksum over `(1, workspace, Review, internal root, internal decision)`. The canonical checksum format remains version 1; creation-record format 2 records the extra inputs needed to reproduce it.

This allows saved details to remain checkable after handled refusal resets the current approval/backup fields, after cancellation replaces the decision, and after explicit restoration records a different approval. The current lifecycle state and decision are neither rewritten nor treated as the original values. Changes to any retained snapshot/binding or captured original field produce inconsistent evidence rather than being normalized away.

Evidence is `consistent`, `different` or `not_recorded`, separately from current file identity/byte observations. A conflicting saved intent returns a record mismatch before that stage is opened. Legacy format-1 records remain `not_recorded`; their existing explicit protected live-byte checks can still run without claiming historical intent. All existing source/root authorization, content bounds, protected relative opens and fresh Apply/Restore checks remain independent.

## Cleanup freshness and presentation

Cleanup inventory fingerprints the new columns' schema presence and bounded values with every creation record, including unrelated or orphan records. New fields share the existing 4 KiB row and global record/byte/candidate budgets. Missing legacy fields remain unknown; malformed, partial format-2 or oversized metadata refuses the scan. Cleanup does not reconstruct the intent digest or open stages automatically and remains explicitly incomplete.

The inspection result now requires an intent-evidence value for each entry. The UI shows original save details as matching the retained journal, conflicting, or unrecorded for an older attempt. A response claiming conflicting intent and matching/read file contents is rejected. Existing generation tracking, reset confirmation, unmount work tracking and historical-ownership wording remain unchanged; no new action or animation is added.

## Authority limits

This checks internal consistency of saved data, not authenticity, authorship, past physical continuity or present file ownership. The digest is not a keyed authentication mechanism; someone able to rewrite the full database can rewrite its checksums too. Historical file IDs may be reused after handles close. A consistent record cannot authorize cleanup, restart recovery or a destructive operation, and the live check is still only a bounded observation while its handles are held.

The migration does not recover missing evidence for old attempts. Complete alias/state-owner/recovery inventory and a defensible ownership policy are still needed. Recycling, undo, destructive cleanup and automatic restart recovery remain disabled. Installer, physical-input and drive acceptance gates remain deferred near V1, with release gates unchanged.

## Verification

The full native suite passed 702 cases (9 ignored), including 180 focused XMP checks (1 opt-in case ignored). Twelve new native fixtures cover valid/invalid/legacy intent metadata, each retained checksum input, durable capture before mutation, checks after automatic publication, reviewed publication, handled refusal/cancellation and explicit restoration, valid-looking digest conflicts preventing stage opens, idempotent legacy migration, and cleanup schema/value freshness/bounds. The existing publication-tampering matrix now covers all three captured fields.

The full frontend suite passed 662 tests across 86 files, with 7 new cases; the focused set passed 196. Frontend cases distinguish all evidence states and refuse missing, unknown or contradictory responses. TypeScript, production build, warnings-denied Clippy, combined `private-vault,phase-j-preview` compilation and Rust formatting (including the included creation-record test file) passed. The build retains the existing large-chunk advisory.

Mocked light/dark/narrow browser checks passed without horizontal overflow and rendered consistent, conflicting and unrecorded intent independently of live file status. The fixture made one explicit inspection request and no Apply/Restore/decision calls. This is not installed/physical acceptance. All 68 recorded original mixed-worktree hashes match; no old large C: output directory was recreated.

All filesystem verification uses disposable synthetic fixtures. Generated build/cache/native-temp/browser-profile output uses `D:/ChatGPT Files/Open Photo Generated Files/2026-11-09`, reusing the existing cache root. Prior unavailable F: output is untouched. Original media/XMP and existing worktrees remain preserved.

No push, PR, new remote CI, merge or release is part of this checkpoint. Last read-only remote inspection at 0.56.104 found intentionally unmerged drafts [#122](https://github.com/MieleMadness/Open-Photo/pull/122) (7b9fa55; successful full #1437), [#123](https://github.com/MieleMadness/Open-Photo/pull/123) (c4b1860; successful full #1439) and [#124](https://github.com/MieleMadness/Open-Photo/pull/124) (ede53f1; successful fast #1440, installer skipped). Those older heads do not validate this stack. Existing design guidance/styles are retained. The master-system PDF remains unavailable in current workspace/attachments and has not been consulted.

Next: remaining alias/state-owner/recovery inventory and ownership-policy gaps, before considering any cleanup execution or integration/release checkpoint.
