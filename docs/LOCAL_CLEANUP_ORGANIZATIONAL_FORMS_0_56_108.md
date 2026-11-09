# Local organizational form observation — 0.56.108

## Dependency and intent

Branch `feature/cleanup-organizational-forms-0.56.108` stacks on `415e02ddbdd66a5eaad974f95904c430fd8794c5` in cleanup-review-source. Earlier branches/worktrees remain preserved. This extends cleanup's current-renderer state barrier to existing workspace/collection/rule/naming TaskForms. It does not add persisted reference formats or native functional changes.

## Form lifetime and pending work

An open form represents unfinished organizational intent, including a pristine/prefilled form whose parent may already hold selected media paths. It therefore owns a draft token from layout mount through unmount, rather than waiting for text changes. Each token is independent of other forms and numeric/title fields. Invalid values and failed submissions remain blocked until explicit retry/close. Existing validation, trimming, optional fields, busy controls, Escape/Cancel restrictions and one-submission-at-a-time behavior remain intact.

The existing work observer wraps the returned onSubmit promise. Its pending token remains alive until the callback resolves/rejects, even if external navigation unmounts the form. Observation never retries, cancels, flushes or discards that work. The form checks its mounted lifetime before closing or updating error/busy state, so a late response cannot affect its replacement. This observes only the returned promise; fire-and-forget work that a callback does not return still needs observation in its owning subsystem.

The shared observer's version changes retain stale-report invalidation even when a form opens and closes while cleanup is waiting on a native reply. A completed report disappears when a form opens. Resolving a form/work blocker never automatically refreshes or restores that report; users explicitly check again. Cleanup copy now covers unfinished forms/fields and pending saves without assuming all such work lives in Edits.

## Preservation and remaining limits

The form token is lifecycle-scoped, not a persisted draft or usage list. Unmount retains existing form behavior and does not promise recovery of discarded input. Native returned submissions continue under their own save/error policy; app-close/project-save policy is unchanged. This does not expand which saved settings the native inventory scans or prove every form's data reached storage atomically. Existing relevant-settings waits, project-save failures and native saved-record snapshots remain independently enforced.

Inline XMP tag drafts, custom organizational inputs outside TaskForm, detached callbacks, other renderers/processes and preview/export serialization remain unobserved or incomplete. Historical folders/earlier content, unselected alias-to-reference coverage and proven companion/XMP ownership remain outstanding. Inventory is explicitly incomplete and no recycle/restore receipt, endpoint or journal is enabled. Originals, sidecars and index records remain unchanged. Installed/physical-input/hardware acceptance stays deferred pre-V1.

## Verification and generated storage

552 frontend tests across 83 files passed, including 120 focused cases and 11 new organizational-form regressions. TypeScript and production build passed; Vite retains the existing large-chunk advisory. The 66 targeted native cleanup tests and Rust formatting passed. Native functional code is unchanged, so full native tests, Clippy and feature compilation were not rerun; the 0.56.106 checkpoint passed 574 full native tests with 9 ignored and those checks. New fixtures cover pristine/invalid/cancelled forms, independent blockers, cleaned single submissions, pending work surviving unmount, stale response suppression, explicit retries, late cleanup rejection, completed-report invalidation and Strict Mode lifecycle behavior.

Rust target/native temporary files, frontend build output and browser caches use F:. Source checkouts and audit evidence stay in the workspace. The old large C: target/temp/dist folders are not recreated.

Synthetic light/dark/800×580 fixtures passed without horizontal overflow, including the actual TaskForm portal. A pristine form invalidated completed results; a pending submission stayed blocked after external unmount, then allowed a seventh explicit review after its response. Existing audio/title, alias, cancellation and settings invalidation checks remained green. Inputs/click/Escape were dispatched fixture events with mocked commands, not installed/physical-input acceptance. No Sync, XMP write, recycle or delete command was issued. All 68 original mixed-worktree hashes remain unchanged. Versions and whitespace checks passed; the old C: target/temp/dist folders remain absent.

## Remote and next priorities

No push, PR, remote CI, merge or release is part of this increment. Last remote inspection at 0.56.104 found intentionally unmerged drafts #122 (7b9fa55, successful #1437), #123 (c4b1860, successful #1439) and consolidated #124 (ede53f1, successful fast #1440), based on 6f91e5e. Their results do not validate the newer local stack. Requested design guidance was consulted; existing modal/field styling is reused. The master-system PDF remains unavailable in current workspace/chat attachments and has not been consulted.

Next priorities: inline metadata and remaining state owners, bounded alias-to-reference mapping beyond selected entries, historical source locations/earlier content and proven companion/XMP ownership. Keep native destructive authorization separate from advisory reports.
