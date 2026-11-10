# Local protected temporary XMP inspection — 0.56.124

Branch `feature/xmp-stage-integrity-inspection-0.56.124` stacks on `182ab8aafe98a12e92d580fb2474067c5b2b8c0c`. Existing worktrees and the dependent local stack remain preserved.

## Explicit read-only action

The saved XMP review offers `Check recorded temporary files` only after the selected record/current snapshot has loaded. Neither opening a review nor the existing advisory filename inventory triggers staged-content reads. The new `xmp_review_stage_inspect` command binds the requested workspace, operation and candidate hash, verifies saved snapshot integrity, authorizes the root, retains the existing source/ancestor guard and requires matching current source identity/hash and root binding. Its immediate transaction spans metadata selection and observations, then rolls back rather than persisting decisions or new root bindings. Existing schema initialization remains shared with other review commands.

The query selects only creation records for that workspace/operation, bounds each returned metadata row to 4 KiB, validates version/name/hash/length fields and rejects duplicate names. It returns at most 20 records, using a 21st row only to signal a partial result. Malformed selected metadata prevents all staged-file observations. Records from other owners are not opened, and no unrecorded filename is searched as a replacement.

## Protected observations

For each record, the current retained parent identity and intended candidate hash/length must match before a stage open. The new native inspection mode uses `FILE_OPEN`, `FILE_GENERIC_READ`, no-follow/non-directory constraints and `FILE_SHARE_READ` only. It requests no data-write or DELETE access. Detected reparse/directory entries, aliases and writers/rename handles incompatible with this sharing policy cause refusal without a weaker fallback.

The opened file identity must match the recorded creator before reading contents. Its current length must equal the intended proposal and remain within the existing 256 KiB sidecar bound. Staged reads share a 1 MiB budget, charged for the bounded bytes plus each EOF probe. Oversized/different-length files are not read. A budget-limited file is reported unchecked; later smaller entries may still fit. This staged-content budget excludes existing original-media hashing and SQLite/metadata processing.

While the inspection handle remains live, the reader compares exact proposal bytes and SHA-256, then rechecks ordinary-file/link-count metadata, identity and length. Results include only names, observation status, size/digest and diagnostic text; raw stage contents are not sent to the frontend. Each leaf handle is closed before the response returns. Existing ordinary Windows sharing assumptions apply; these are observations, not a general namespace lock, absence-of-alias guarantee after a check or power-loss claim.

## Review and authority boundaries

Results distinguish matching identity/bytes, differing contents/length, unavailable files, mismatched creation bindings and files skipped by the read budget. A match is explicitly phrased as observed during this check. The UI retains the historical-ownership caveat and says the check applies/restores/deletes nothing. Long filenames use existing wrapping styles; no animation or new destructive control is introduced.

Starting the action clears earlier confirmation. Its result cannot create Apply/Restore approval, alter their fingerprints or bypass their existing fresh native checks. Errors or invalid/mismatched responses clear the current snapshot. Closing/reopening, paging, refresh and workspace changes discard prior observations; late responses are ignored. Existing tracked project work keeps an in-flight native read visible to cleanup guards even after component unmount.

Historical IDs can be reused after creator handles close. Identity/bytes matching now does not prove historical ownership or the original creation intent. The saved historical intent digest is syntax-checked but is not reconstructed against later journal states. Missing stages can be normal after publication; they are never recreated or located via a guess. Source/root failures block inspection, and old records lacking those bindings remain unverified. Cleanup inventory remains incomplete and does not acquire these stage handles automatically. Recycling, undo, destructive execution and automatic restart recovery remain disabled.

## Verification

The full native suite passed 690 cases (9 ignored), including 97 focused transaction/recovery checks (1 opt-in case ignored). Eleven new native cases cover read-only/no-DELETE rights and sharing, restart observations without decisions or media writes, same-length/length edits, replacements/aliases, active writers, parent/candidate binding mismatches, source/authority/proposal changes, missing/directory stages, malformed metadata, owner/record bounds and cumulative content limits.

The full frontend suite passed 655 tests across 86 files, including 23 new cases; the focused set passed 189. Coverage includes explicit-only invocation, exact request binding, reset confirmation, result statuses and limits, malformed/stale replies, retained saved versions after failures, workspace/close resets and in-flight tracking after unmount. TypeScript, production build, warnings-denied Clippy, combined `private-vault,phase-j-preview` compilation and Rust formatting passed. The build retains its existing large-chunk advisory.

Mocked light/dark/narrow browser checks passed without horizontal overflow. They exercised one explicit inspection request with all statuses, a long filename and no Apply/Restore/decision commands. Native behavior is covered by disposable Rust fixtures, not the browser mock. Installed/physical-input/drive acceptance remains deferred near V1. All 68 recorded original mixed-worktree hashes match; no old large C: output directory was recreated.

Generated build/cache/native-temp/browser-profile output uses `D:/ChatGPT Files/Open Photo Generated Files/2026-11-09`; the existing cache root is reused. Prior unavailable F: output is untouched. Original media/XMP and existing worktrees are preserved.

No push, PR, new remote CI, merge or release is part of this checkpoint. Last read-only remote inspection at 0.56.104 found intentionally unmerged drafts [#122](https://github.com/MieleMadness/Open-Photo/pull/122) (7b9fa55; successful full #1437), [#123](https://github.com/MieleMadness/Open-Photo/pull/123) (c4b1860; successful full #1439) and [#124](https://github.com/MieleMadness/Open-Photo/pull/124) (ede53f1; successful fast #1440, installer skipped). Those older heads do not validate this stack. Existing design guidance/styles are retained. The master-system PDF remains unavailable in current workspace/attachments and has not been consulted.

Next: historical intent/ownership ambiguity handling and remaining alias/state-owner/recovery inventory, before any cleanup execution. Retain strict integration, installer and release acceptance gates.
