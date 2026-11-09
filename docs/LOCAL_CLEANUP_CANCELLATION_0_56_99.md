# Local cleanup cancellation — 0.56.99

## Branch and scope

`feature/cleanup-review-cancellation-0.56.99` starts at local review-interface commit `8d3e6914a570a832dba90aa6cb8410aa96f16e64`. It requires that review interface and its `8788690` native foundation, above waveform `1e64be8` and consolidated candidate `ede53f1`. The existing `cleanup-review-source` checkout now holds this focused branch; the 0.56.98 branch/commit remain preserved. No existing worktree or source media was removed.

This implements the next unblocked stage-2 safeguards: cancellable native review work and bounded admission. Complete impact inventory and journaled Windows recycle/restore remain separate. No permission to modify or delete originals is introduced.

## Behavior and ownership

- Opening the dialog remains passive. An explicit check waits for saved workspace settings, obtains a native reservation and submits its ID with the selected workspace/root/path/fingerprint entries.
- An AbortController owns each frontend request. Close/unmount, workspace/folder/selection/snapshot changes and supersession request cancellation. Cancellation while settings are pending prevents reservation; a reservation returned after cancellation is released without starting a source read. Late results from aborted requests cannot become successful visible reports.
- One native slot covers both a pending reservation and its worker. Additional cleanup jobs are not queued. Unclaimed IDs expire after 30 seconds. Native IDs are single-use job ownership, not authorization receipts: saved workspace membership and all existing source checks still govern every review.
- A cancelled active worker retains the slot until its blocking closure exits. New callers receive a retryable busy error. Cancelling an unknown or older ID cannot affect the current job; success, failure and panic unwinding release the matching slot.
- Cancellation checks bracket bounded source reads and occur between selected originals, related-file checks and final delivery. Windows close/destruction also cancels native review work. Errors do not return partial reports or update source/index records.
- Shared fingerprint callers retain the same format, timestamp/content checks and growth limits. Their existing non-cancellable entry points delegate to the same implementation with a no-op checkpoint.

## Practical limits

Cancellation is cooperative. A Windows open/read/metadata operation already blocked on a device cannot be interrupted by these checkpoints. The slot remains occupied until that call returns and the worker observes cancellation; it must never be freed early to permit another worker. Hard time limits, unsupported/slow drives and deeper/larger-file review require separate design and deferred drive acceptance. The existing 20-file, 256 MiB batch budget and 128 KiB hashing buffer remain unchanged.

Frontend cancellation transport is best effort. Even if a cancellation message fails, the aborted reply is rejected locally and native single-worker admission remains enforced. An orphaned unclaimed reservation expires; a running bounded worker eventually releases its slot when it exits. The app does not claim immediate cancellation of a stalled drive.

Source media and XMP are read-only throughout. Project documents, recovery records, ordinary indexes, exports, crypto formats and release feature gates are unchanged. No recycle/restore endpoint exists. Full impact inventory must still cover projects/history, all workspaces/overlapping roots, physical aliases and proven sidecar/Live-image ownership before execution can be considered.

## Verification

Targeted tests exercise reservation races, single-use/expiry, stale/unknown cancellation, keeping the slot after cancellation, window cleanup and panic release. Source-reader tests cancel before opening and between chunks, preserve bytes and compare the unchanged fingerprint format. Review tests require cancellation to return no partial report and leave the index/original unchanged.

Frontend regressions cover close/scope invalidation, pending settings and late reservations, in-flight success races, worker-busy retry, failed review transport, failed cancellation transport, root/fingerprint payloads and existing response validation. Synthetic browser fixtures use mocked commands and dispatched click/Escape events; they are not installed or physical-input acceptance.

Final local results: **439 frontend tests passed across 79 files**, including **27 focused review/App cases**. **528 native tests passed, with 9 explicitly ignored opt-in/child modes**. The full native suite includes the added racing-start case, eight job-lifecycle cases in total, cancellable-reader checks and the no-partial-report review regression. TypeScript, production build, warnings-denied Clippy, Rust formatting and combined `private-vault,phase-j-preview` compilation passed. The production build retains its existing large-chunk advisory.

Rendered light/dark 1220×780 and dark 800×580 checks passed without horizontal overflow. A pending-read fixture verified native cancellation on close, rejection of its late result after reopening and independent ownership of the next request. Source-media/XMP preservation tests passed, and all 68 pre-existing mixed-worktree file hashes were verified unchanged. Versions and workflow naming are synchronized to 0.56.99.

Observed final test totals and local commit are recorded in `../audit-output/cleanup-cancel-handoff.json` relative to the checkout root. Raw logs are `../audit-output/cleanup-cancel-*`; rendered fixtures are `../design-verification/cleanup-cancel-*`. The initial master-PDF availability gap remains recorded in the 0.56.98 checkpoint; no missing product requirements were inferred.

No push, PR mutation, remote CI, baseline merge, personal installation or live application testing is part of this batch. Previously observed exact-head green CI for drafts #122/#123/#124 remains historical candidate evidence and does not validate this local commit. At an authorized publication checkpoint, inspect the latest baseline and obtain new exact-head checks. Hands-on/security/installed/drive/signed-upgrade gates remain deferred until the pre-V1 checkpoint and are not relaxed.

## Next

Complete the read-only cross-workspace/project/recovery/physical-alias/companion impact inventory. Then design native review receipts, serialization, the durable operation journal and exact-item no-overwrite restore before exposing recycle/undo. Do not lift the read budget or infer safe removal from a matching fingerprint or duplicate similarity.
