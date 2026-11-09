# Local Library tag intent and pending writes — 0.56.109

## Dependency and purpose

Branch `feature/cleanup-inline-tag-intent-0.56.109` stacks on `e28c0a68e1b41d29c2ade8eda5716b034ec4d175` in cleanup-review-source. Earlier branches/worktrees remain preserved. This registers the Library's existing reusable tag buffer and confirmed Add / merge batches with the current-renderer cleanup guard. Native metadata and cleanup implementations are unchanged.

## Retained input

Every nonempty raw input value is observed immediately, including whitespace or separator-only values that cannot produce a tag batch. Exact empty text releases that buffer's token. The App's layout synchronization restores observation for its current value without invalidating reports on unrelated renders. If selection/navigation hides the toolbar, the existing App state still retains the text, and its blocker remains until the buffer is explicitly cleared or the App unmounts.

Clear tag input removes only the text buffer. It issues no native command, does not apply/remove tags, cancel a running batch, undo written sidecars or acknowledge pending XMP proposals. Existing reusable-text behavior after successful application is preserved: retained text continues to block cleanup until cleared. Clearing while a batch is running is permitted, but the independent pending-work token remains.

## Confirmed operation and scope

Existing confirmation and tag normalization precede the operation. A synchronous start guard prevents overlapping starts. The existing work observer then spans the returned batched metadata request through completion, including after text clearing or App unmount. Cleanup neither starts nor retries/cancels this workflow. Each request retains the tags, selected paths and library roots captured when it began; later input edits do not alter it.

Existing workspace-generation checks are retained for result delivery and extended to unexpected errors. An old workspace's response does not clear new workspace selection or show its result there. Within a workspace, success clears selection only if its current membership still equals the submitted set; a changed selection remains available. Errors keep the existing retry/input/selection behavior without automatic retry. None of this weakens native source verification, confirmation, no-overwrite sidecar rules or pending-proposal handling.

## Limits and preservation

This is current-App observation, not persisted tag drafts or a complete metadata journal inventory. Explicitly clearing text does not establish that a metadata batch succeeded or all native proposals/recovery items were resolved. Other tag operations, custom state owners, detached callers, other renderers/processes and preview/export serialization still require coverage. Historical source folders/earlier content, aliases outside the selection and proven companion/XMP ownership remain unresolved.

Inventory stays incomplete. No recycle/restore endpoint, receipt or journal is enabled. Original media remains read-only; existing XMP creation/proposal behavior is exercised only through the existing user-confirmed workflow. Cleanup and Clear tag input introduce no metadata writes. Installed/physical-input/hardware acceptance remains deferred pre-V1.

## Verification and generated output

562 frontend tests across 84 files passed. A focused run passed 45 cases before the final App-unmount case was added; the final full suite includes all 10 new App-level tag regressions. They cover normal/blank/separator-only retained text, hidden toolbars, declined confirmation, captured tags, pending work after clearing/unmount, duplicate-start prevention, failed writes without retry, newer selections and superseded-workspace errors.

TypeScript and production build passed; Vite retains its existing large-chunk advisory. The 66 targeted native cleanup tests and Rust formatting passed. Native functional code is unchanged; full native, warnings-denied Clippy and combined-feature checks were not rerun (those passed at 0.56.106, with 574 full native tests and 9 ignored).

Synthetic light/dark/800×580 browser checks passed. The actual Library clear control fits the narrow toolbar without horizontal overflow. Nine explicit advisory reviews cover existing alias/settings/editor/form invalidation and the new retained-input blocker. One mocked confirmed tag batch stayed pending after clearing, retained captured tags and enabled a later explicit check only after its response. No actual media/XMP writes, Sync, recycle or delete occurred. Input/change/click/Escape were dispatched events, not physical-input acceptance.

Rust target/native temporary files, frontend build and browser caches use F:. Source checkouts and audit evidence remain in the workspace. All 68 original mixed-worktree hashes remain unchanged. The old large C: target/temp/dist directories remain absent; version metadata and whitespace checks passed. Exact commit and log paths are recorded in the external handoff.

## Remote and next work

No push, PR, remote run, merge or release is part of this increment. Last remote inspection at 0.56.104 found intentionally unmerged drafts #122 (7b9fa55, successful #1437), #123 (c4b1860, successful #1439) and consolidated #124 (ede53f1, successful fast #1440), based on 6f91e5e. These do not validate the newer local stack. Requested design guidance was consulted and existing toolbar/modal styles are reused. The master-system PDF remains unavailable in current workspace/chat attachments and has not been consulted.

Next: remaining metadata/state owners and native proposal/recovery coverage, bounded alias-to-reference mapping beyond selected entries, historical source locations/earlier content and proven companion/XMP ownership. Keep native destructive authorization separate from advisory reports.
