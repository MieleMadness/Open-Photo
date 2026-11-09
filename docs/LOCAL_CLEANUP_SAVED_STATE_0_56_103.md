# Local cleanup saved-state guard — 0.56.103

## Scope and dependency

Branch `feature/cleanup-unsaved-barrier-0.56.103` stacks on `0ae1ce3cd9512d2a39a91a6dd238ee19d7f5757f` in the existing cleanup-review-source checkout. Earlier local branches and the original mixed worktree remain preserved. No publication or integration checkpoint is part of this increment.

This closes a current-window stale-report gap without claiming a complete impact inventory. The native source verification, saved-record snapshot comparison, bounds and cancellation service are unchanged.

## Observed state and review behavior

Workspace and collection settings carry per-key intent versions. Cleanup waits for already queued writes for both keys; existing failure state blocks reservation without a new save attempt. Unrelated settings do not invalidate results. A change during waiting, reservation, native review or final cancellation acknowledgement prevents a successful reply.

Registered project sessions expose a monotonic state version and pending/failed status. Existing autosave drivers, workspace project operations (including listing that may migrate legacy records), transition requests and recovery retain an in-flight token until their response exits. Releasing or discarding a session cannot hide an outstanding operation. Observation does not add native reads or change the app-close/discard policy. Observer failures cannot veto settings writes or strand tracked work.

Cleanup does not flush, retry or discard projects. Users resolve editor/save work through Edits. The dialog disables checks while observed work is pending, aborts and removes stale results on relevant changes, and offers an explicit new check once stable. It never refreshes automatically. Existing modal focus, Escape, theme and narrow-window behavior are retained.

## Limits and safety

This is current-renderer observation of registered operations, not a native lock, atomic cross-process transaction, complete draft inventory or execution receipt. Unregistered field drafts, other windows/processes and direct unregistered callers remain unobserved. Native fresh-record/source checks still govern persisted data; no report authorizes removal.

Historical folder locations, changed earlier content, physical aliases and proven companion/XMP ownership remain unresolved. Inventory remains explicitly incomplete. Original media, XMP and index records stay unchanged; no recycle/restore endpoint is enabled. Live installed-application, shell, drive and installer acceptance remain deferred pre-V1 gates.

## Local verification

- 481 frontend tests across 80 files passed; 95 focused tests include 17 new saved-state cases, report/UI races, project sessions and transition/settings compatibility.
- TypeScript and production build passed. Vite retains the existing large-chunk advisory.
- Targeted native cleanup safety suite: 51 passed. Native functional code is unchanged; the full native suite was not rerun for this increment.
- Warnings-denied Clippy, combined private-vault/phase-j-preview compilation and Rust formatting passed.
- Mocked-command browser fixtures passed in light/dark and 800×580 layouts without horizontal overflow. Five explicit read-only reviews cover cancellation ownership, changed collections, pending editor work and explicit refresh; no Sync, XMP write, recycle or delete command was issued. Click/Escape were dispatched fixture events, not physical-input acceptance.
- All 68 original mixed-worktree file hashes remain unchanged. The exact local commit is recorded in the external handoff. No GitHub CI run was requested; existing intentionally unmerged drafts remain untouched.

## Next priorities

Resolve remaining historical/physical/companion ownership and unobserved-state coverage before complete inventory can be claimed. Keep stage-3 native receipt, serialization, shell-only recycle journal and no-overwrite restoration separate and gated. The master-system PDF remains unavailable in the current workspace/chat attachments; do not infer its contents. The requested design guidance was consulted for the existing modal behavior.
