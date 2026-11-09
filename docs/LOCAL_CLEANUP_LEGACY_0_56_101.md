# Local legacy/settings recovery inventory — 0.56.101

## Branch and implementation

`feature/cleanup-legacy-inventory-0.56.101` starts at `18566de4fbc7951bc0caa4e5bc376c5a4249d7b4`, using the existing `cleanup-review-source` checkout. Earlier branches/commits, other worktrees and the original mixed implementation remain preserved. This is the next local stage-2 increment, not a publication or baseline merge.

Read-only inventory now covers `projects`, `project_history`, `video_sequences` and `video_sequence_history`, plus `user_data_history` entries for `openphoto.workspaces` and `openphoto.collections`. Single-source legacy projects use supported v1 documents; sequence drafts/history use supported v2/v3 documents and the existing pure parser/migration logic in memory. No stored document, schema, index, media or sidecar is migrated or rewritten.

Legacy drafts are folder-owned. Their reference objects carry null workspace identity/name, and the frontend rejects a fabricated workspace owner. Current legacy source paths use the saved parent root. Earlier legacy saves use that same currently saved parent root only as a candidate: the history schema does not preserve original source roots, so original historical locations are explicitly unresolved. Orphan history is still validated and fingerprinted, but no source folder or matching path is invented for it. Histories without a revision column retain null revision and are inspected without adding a column.

Earlier workspace snapshots retain their own recorded names without changing the current workspace-name map. Earlier collection names are retained, but workspace names are unknown unless recorded together; the UI does not infer them from a potentially renamed current workspace. Earlier settings and earlier project saves remain distinct candidate kinds with native recovery identity, without fabricated dates or revisions.

## Snapshot, bounds and cancellation

Both existing fresh inventory passes include the inspected legacy rows, parent roots and organizational recovery records. Relevant saved-data changes, including nonmatching records, change the scanned-record fingerprint and force refresh. Table absence/presence is recorded; unsupported, damaged, ambiguous or oversized inputs fail the review without partial success.

The existing limits are shared, not multiplied per history: 1000 saved project/history/settings-recovery records, 1000 workspace entries, 5000 folder references, 50,000 collection paths and 256 matched candidates per pass; up to 8 MiB of accepted settings/encoded record payloads per pass and 2 MiB per record. Two passes remain required. SQL bounds Rust string extraction, but SQLite may perform internal work to inspect data; these are allocation/work budgets, not precise disk-read or physical-drive timeout promises. The separate 20-file/256 MiB source budget is unchanged.

Cancellation checkpoints cover history rows, settings entries, paths, legacy assets and final delivery. The native single-worker slot remains held until a cancelled worker exits. A blocked OS/SQLite call still has to return before cooperative cancellation can be observed.

## Validation

Disposable/in-memory native fixtures cover single-source v1, sequence v2/v3, current/history candidates without invented workspaces, older history lacking revision columns, orphan rows, archived names, parent-root/archive fingerprint changes, malformed/future/oversized rows, shared current/history path limits and cancellation without partial reports. Preservation checks require unchanged saved settings/project rows and no schema migration. Existing original-media/XMP/index tests remain required.

Frontend regressions cover nullable legacy ownership, archived workspace/collection labels, historical-folder candidate wording and rejection of fabricated ownership or absent/invalid recovery identity. Synthetic light/dark/narrow browser fixtures use mocked commands and dispatched click/Escape events, including expanded legacy/history references and close/cancel/reopen behavior. They are not installed, physical-input, screen-reader or real-drive acceptance.

Observed local results: **454 frontend tests passed across 79 files**, including **42 focused review/App cases**. **548 native tests passed, with 9 opt-in/child modes ignored**. The native suite includes **8 new legacy/settings-recovery cases** and the prior 12 impact cases. TypeScript, production build, warnings-denied Clippy, Rust formatting and combined `private-vault,phase-j-preview` compilation passed. Synthetic light/dark 1220×780 and dark 800×580 fixtures passed without horizontal overflow, including expanded historical references, cancellation and rejection of late replies after reopening. All 68 pre-existing mixed-worktree files retained their hashes.

Final observed totals, commit and raw evidence are recorded outside the checkout in `../audit-output/cleanup-legacy-handoff.json` relative to the checkout root. Logs are `../audit-output/cleanup-legacy-*`; rendered results are `../design-verification/cleanup-legacy-*`. The production build retains its existing large-chunk advisory. Version/workflow naming is synchronized to 0.56.101. Prior mixed-worktree hashes are checked before committing.

## Remaining work and publication

The report remains explicitly incomplete and never grants permission to recycle. Still outstanding: transition proposal bases/revisions, unsaved editor/organizational state, unresolved original historical roots and orphan sources, physical hard-link/link/short-name/non-ASCII-case aliases, complete Live-image pairing and proven companion/sidecar ownership. A zero candidate count does not establish that an original is unused.

Transition proposals store immutable source documents and receipts but not independent historical folder bindings. Do not silently assign current workspace/project bindings to these older snapshots. Their inventory needs an explicit conservative location/identity model before it can count as complete coverage.

Continue those read-only gaps before designing native execution receipts, serialization, durable recycle journals and exact-item no-overwrite restore. No push, PR mutation, remote CI, baseline merge, personal installation or live application testing is part of this increment. Earlier CI for drafts #122/#123/#124 remains historical candidate evidence, not validation of this head. Default release gates and the deferred pre-V1 security/installed/hands-on/drive/signed-upgrade acceptance remain unchanged. The unavailable master-PDF requirements gap remains recorded in the earlier checkpoint.
