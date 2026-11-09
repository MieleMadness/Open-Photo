# Local XMP review/recovery work observation — 0.56.110

Branch `feature/cleanup-xmp-review-work-0.56.110` stacks on `cb2d4671c205fea8041cb471c12937a7c4acb06c` in cleanup-review-source. Earlier worktrees/branches remain preserved. This extends the renderer barrier without changing native functional code, saved formats or file-operation authorization.

## Scope and lifetime

Open XMP proposal/recovery reviews now invalidate cleanup results and block checks. Page, saved-record and snapshot reads, plus apply/restore/keep/cancel requests, remain observed until their responses exit, including after navigation or unmount. Closing an idle review releases only its review-intent blocker; it does not decide, cancel or alter a proposal.

A small request wrapper observes each existing returned native promise without modifying its command or arguments. Page loading is also observed conservatively. Only an inspected review owns an intent token; merely listing persisted proposals does not claim they are resolved. Individual intent/work tokens remain independent of tag input, TaskForms and editor drafts. Existing generation checks suppress stale callbacks after workspace changes/unmount.

Apply still requires the existing review consent and exact candidate/fingerprint binding. Restore retains its own explicit saved-original confirmation. Keep/cancel journal decisions retain their existing eligibility/bindings; observation adds no confirmation bypass or new decision. Native no-overwrite, source validation, snapshot preservation and recovery gates remain authoritative. No implicit retries, cancellation, file writes or proposal resolution are introduced by cleanup or observation. A rejected apply keeps the open-review blocker and existing fresh-inspection guidance.

The existing monotonic epochs prevent a late cleanup result from becoming current after a review opened and then closed. Resolving a blocker never automatically refreshes cleanup. Pending returned work stays observable even when its view is gone; this is not a persisted task tracker or cross-process lock.

## Limits

Unopened native proposals/recovery/staging records are still not included in a complete impact inventory. Other metadata operations, detached callbacks, other windows/processes, preview/export serialization, historical source locations/earlier content, aliases outside selected entries and proven companion/XMP ownership remain unresolved. App-close/save policy is unchanged. No cleanup execution receipt or Windows recycle/undo operation journal is enabled. Installed/physical-input/hardware acceptance remains deferred pre-V1.

## Verification

572 frontend tests across 85 files passed, including 61 focused cases and 10 new XMP/cleanup regressions. TypeScript/build, 66 targeted native cleanup tests and Rust formatting passed. Native functional code is unchanged; full native, Clippy and combined feature checks were not rerun (those passed at 0.56.106 with 574 full native tests and 9 ignored). Vite retains the existing large-chunk advisory. New component/service fixtures cover initial loading, settled open reviews, record/snapshot responses after unmount, exact-bound apply/restore/keep/cancel work after unmount, failed apply without retry and late cleanup rejection. Existing XMP recovery eligibility, integrity, consent, paging and staging regressions remain required.

Rust target/temp folders, frontend build and browser caches use F:. Source checkouts and audit evidence remain local in the workspace; the old large C: output directories are not recreated.

Synthetic light/dark/800×580 fixtures passed without horizontal overflow. The actual XmpRecovery panel kept Apply disabled before consent, sent the exact candidate/fingerprint binding, and retained pending apply work after external unmount. Its response allowed a tenth explicit advisory review, without automatic refresh. Existing tag/form/editor/alias/cancellation checks remained green. Native calls were mocked; no actual media/XMP writes, Sync, recycle or delete occurred. Dispatched input/click/Escape events do not establish installed or physical-input acceptance. All 68 original mixed-worktree hashes remain unchanged; versions and whitespace checks passed, and old large C: target/temp/dist directories remain absent.

## Remote and next priorities

No push, PR, remote CI, merge or release is part of this increment. Last remote inspection at 0.56.104 found intentionally unmerged drafts #122 (7b9fa55, successful #1437), #123 (c4b1860, successful #1439) and consolidated #124 (ede53f1, successful fast #1440), based on 6f91e5e. Their checks do not validate the newer local stack. Requested design guidance was consulted; no visual controls or animation were changed. The master-system PDF remains unavailable in current workspace/chat attachments and has not been consulted.

Next: bounded native proposal/recovery reference inventory, remaining metadata/state owners, alias-to-reference mapping beyond selected entries, historical paths and proven companion ownership. Keep destructive authorization separate from advisory reports.
