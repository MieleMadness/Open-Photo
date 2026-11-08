# Safe library cleanup — local 0.56.97

## 1. Read-only review foundation (implemented locally)

`review_library_recycle` accepts a saved workspace ID and 1–20 selected `(root, path, expected_source_version)` entries. Native saved workspace membership and exact index rows admit candidates. Existing settings and index databases open read-only; review never creates/migrates stores, reconciles the index, or changes source files. A read transaction keeps index rows consistent throughout the review; saved workspace roots are reopened and compared before delivery.

Each result distinguishes `current`, `changed`, `unavailable` and `unverified`. Current means the indexed content/timestamp fingerprint matched during this advisory read, not permission to move the file. Missing fingerprints, stale selections and same-size/same-timestamp content replacements cannot pass as current. Ordinary path components, supported media and vault exclusion are checked before/after reading. Content reads share a 256 MiB budget (plus one EOF probe byte); larger selections remain unverified. Failed reads exhaust the remaining budget conservatively. This bounds bytes, not physical-drive response time; slow/offline-drive acceptance remains deferred.

Live-image identifier matches are bounded to 100 candidates per item and explicitly marked incomplete if truncated. Both `name.xmp` and `name.ext.xmp`, including uppercase suffixes, are listed as candidates. Neither identifier matches nor filenames prove pairing or sidecar ownership. No related file is auto-selected, read as a sidecar, modified or moved. Reports disclose that other-workspace/project references, hard-link aliases and unindexed companions are not inventoried.

There is no execution endpoint, recycle token, delete button or undo promise in this increment. Reports can become stale and must never be used as a future execution grant. The existing original-media read-only behavior and UI safety copy remain accurate.

## 2. Review UI and complete impact inventory (next)

- Add an explicit selected-media cleanup action and review dialog using the existing compact design, keyboard/focus conventions and light/dark tokens. Distinguish “Remove folder from library” from “Move original files to Windows Recycle Bin.” Keep destructive execution unavailable until stage 3 is complete.
- Inventory current/saved project and recovery-history references, all workspaces/overlapping roots, physical hard-link aliases, Live-image pairing and known sidecar ownership. Fail closed for incomplete, unavailable, ambiguous or changed inventories. Show exact file counts and affected references; never infer safety from duplicate similarity or “Mark to keep.”
- Bind review identity to the selection, workspace and snapshot; cancel superseded work and reject late reports. Offer explicit refresh/Sync rather than hiding changed files. Define large-file/deep-review cancellation before lifting the byte budget.

## 3. Windows Recycle Bin execution and recoverable undo (not implemented)

- Use Windows shell recycle-only operations, with permanent deletion forbidden and no fallback to `remove_file`, app-private trash or cross-volume copies. Verify that the volume supports recoverable recycling; refuse unsupported/network/removable cases until proven safe. Never execute based on a renderer-supplied path or stale review.
- Issue short-lived native review receipts only after complete inventory; require explicit confirmation of concrete files. Reopen native stores and pin/check exact content and physical identities immediately before each operation. Serialize against imports, Sync, sidecar writers, previews/exports and active edits. Resolve the handle-sharing transition to the shell operation explicitly; a path-only check followed by an unlocked shell call is insufficient.
- Persist an operation journal before changes. Record exact per-file shell outcomes and recoverable item identity before updating the index. Handle partial success, cancellation, crash recovery and stale roots without pretending all selected files moved. Preserve ratings, collections and project references for recovery.
- Undo must restore the exact recycled item to its original location without overwriting an occupied path. Missing/emptied/externally restored items need actionable per-file results. Retain the journal until reconciliation completes; never promise Windows Explorer undo history as app-owned recovery.
- Add disposable synthetic fixtures for preview/execution tampering, identity races, unsupported volumes, sidecars/Live pairs, partial shell failure, restart recovery and occupied restore destinations. Actual shell/installer/drive acceptance remains a pre-V1 gate, separate from unit tests. Do not exercise user media to validate this feature.

## Local validation

The 10 focused review tests and full native suite passed (516 passed, 9 ignored). Clippy passed with warnings denied. TypeScript, the production build, combined `private-vault,phase-j-preview` compilation, Rust formatting, synchronized-version checks and original mixed-worktree preservation checks passed. The build retains the existing large-chunk advisory. No frontend behavior changed, so the frontend suite and rendered browser fixtures from the waveform checkpoint were not repeated.

No GitHub push, installer installation, live application testing, recycling or restoration is part of this local increment. The branch depends on waveform commit `1e64be8` / consolidated parent `ede53f1`; remote checks are required only at an authorized publication checkpoint.
