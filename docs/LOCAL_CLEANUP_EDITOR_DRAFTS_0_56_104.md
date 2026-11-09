# Local cleanup editor-draft observation — 0.56.104

## Dependency and intent

Branch `feature/cleanup-editor-drafts-0.56.104` stacks on `0857c60951e91e436a243e89e674ce6bb905852b` in cleanup-review-source. Earlier branches and worktrees remain preserved. This increment extends current-window observation to work that has not entered a persistence queue. No native functional code changes or execution endpoint are included.

## Numeric field lifecycle

The shared NumberField used for clip gain/brightness/contrast/crop, photo/dip timing and crossfade duration publishes draft intent synchronously from its change handler. Invalid values or a rejected commit stay blocked through blur. A successful commit, exact restoration of the saved text, actual external value replacement (including undo) or unmount releases that field's token. Hidden inspector panels stay mounted and retain their draft/blocker. Observation never calls onCommit, normalizes text, retries saves or discards an edit. Existing validation and external-value synchronization remain intact.

Each field has an independent token. Clearing/unmounting one cannot clear another. A monotonic draft epoch advances on entering/leaving the observed state, so starting and resolving a draft while native review is pending still rejects its late result. Unchanged renders and idle fields do not invalidate reviews. Strict Mode cleanup and observer exceptions cannot retain a blocker or interrupt typing.

## Audio trim lifecycle

A valid pointer gesture registers before previewing local trim values. Pointer release still commits at most one existing history edit. Escape, pointer cancellation, capture loss, window blur, track/source-duration/project-duration or disabled-state changes cancel through existing behavior. Unmount releases only observation, without committing. Keyboard nudges retain their immediate existing commit path. No new native calls or source reads are introduced.

## Cleanup and limits

Cleanup combines project/settings versions with the draft epoch. An active registered draft blocks reservation, and changes during a request trigger existing native cancellation and stale-result checks. Completed reports disappear on draft intent; ending the draft re-enables checks but never refreshes automatically. The dialog and existing focus/theme behavior are reused.

Coverage is limited to registered NumberField components and AudioTrimHandles in the current renderer. Other field types, unmounted field values, organizational drafts, other windows/processes and unregistered callers remain unobserved. Unmount clearing a token does not assert that the application preserved that component's draft. The app-close/save policy is unchanged. Native persisted-record and original-content validation remains authoritative for saved records, and this renderer observation is not a cross-process lock or recycle receipt.

Historical folder locations and changed earlier content, physical aliases and proven companion/XMP ownership remain outstanding. Inventory stays explicitly incomplete; source media, XMP and index records remain unchanged. Shell-only recycling/journaling/no-overwrite restore remain gated; installed/hardware/physical-input acceptance stays deferred until pre-V1.

## Verification and remote queue

- 502 frontend tests across 81 files passed, including 103 focused cases and 21 new field/gesture/cleanup regressions.
- TypeScript and production build passed; the existing Vite large-chunk advisory remains.
- 51 targeted native cleanup tests and Rust formatting passed. Native functional code is unchanged; full native tests, Clippy and feature compilation were not rerun for this frontend-only increment (those checks passed at the 0.56.103 checkpoint).
- Synthetic light/dark/800×580 rendered checks passed without horizontal overflow. An actual NumberField mounted by the fixture proved invalid-draft blocking, old-result removal, independent unmount release and a sixth explicit review without a field commit. Mocked commands included no Sync, XMP write, recycle or delete. This is not installed/physical-input acceptance.
- All 68 original mixed-worktree file hashes remain unchanged. Earlier worktrees/branches are preserved. Version metadata and whitespace checks passed. Exact local commit and log paths are recorded in the external handoff.

Read-only GitHub inspection confirmed the remote base is `6f91e5e965f7510399300a07183b6c03f16adce1`. Intentionally unmerged drafts remain open: [#122](https://github.com/MieleMadness/Open-Photo/pull/122) at `7b9fa55` has successful CI #1437; [#123](https://github.com/MieleMadness/Open-Photo/pull/123) at `c4b1860` has successful #1439 (superseded #1438 was cancelled); [#124](https://github.com/MieleMadness/Open-Photo/pull/124) at `ede53f1` has successful fast CI #1440. #124 remains the overlapping consolidated candidate; separate-candidate full packaging results do not establish integrated packaging acceptance. None covers this local stack. No push, PR, remote run, merge or release is requested for this increment.

The requested design guidance was consulted; no additional animation or visual system was introduced. The master-system PDF is still unavailable in the current workspace/chat attachments and has not been consulted.

## Next priorities

Continue bounded historical/physical/companion inventory and identify remaining field/organizational state owners before claiming complete stage 2. Keep execution authorization and Windows shell/restore work separate from advisory reports.
