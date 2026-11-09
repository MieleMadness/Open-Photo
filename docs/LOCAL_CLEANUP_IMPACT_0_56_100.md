# Local saved-reference inventory — 0.56.100

## Dependency and scope

`feature/cleanup-impact-inventory-0.56.100` starts at cancellation checkpoint `c9a81d22742f2f79f82bc30f87c019b4110fcd15`, in the existing `cleanup-review-source` checkout. Earlier branches/commits and other worktrees remain preserved. This continues the local stack above consolidated draft #124; it does not merge any draft or publish an ordinary increment.

The batch inventories saved-path candidates from current workspace settings, manual collections, `workspace_video_projects` and `workspace_video_history`. It includes overlapping roots, other/removed workspaces, saved per-asset bindings and independent audio sources. Each original receives a distinct candidate count, names, workspace labels and saved revisions. Repeated assets in one project/snapshot count as one affected record for that original. Roots and collection references are separate candidate kinds, not inferred project usage.

## Read-only snapshots and bounds

The native endpoint still requires saved workspace admission and source fingerprints. It opens existing settings, index and project stores read-only, never using initialization/migration entry points. Short read transactions stabilize each inventory pass. A second pass opens fresh connections and compares a length-delimited SHA-256 fingerprint of every scanned setting and document/metadata tuple, including records without selected-file matches. Changes force refresh before delivery. This is an advisory snapshot comparison, not cross-database atomicity, file-handle identity or a future execution receipt.

Each pass accepts up to 8 MiB of settings/encoded record payloads, 2 MiB per project row, 1000 current/history records, 1000 workspaces, 5000 saved roots, 50,000 collection paths and 256 total matched candidates. The second pass repeats these limits. SQL gates Rust text extraction for oversized records; SQLite may perform internal work to measure stored values, so these limits do not promise an exact disk-read ceiling or bounded physical-drive response time. Existing native admission reads and the separate 256 MiB source budget retain their previous contracts. The 20-item selection limit, cancellable 128 KiB source reader and single-worker ownership remain unchanged.

Cancellation is checked between settings, roots, collection paths, project records/assets and final handoff. A blocked OS/SQLite call must return before a checkpoint can observe cancellation. The claimed worker slot stays occupied until it exits; additional reviews do not accumulate.

Malformed settings, duplicate identities/bindings, unsupported documents/schemas, invalid paths, mismatched project identity, invalid revisions and exceeded budgets fail the review without partial success. Unknown project binding assets are rejected. Missing/unreadable project stores, missing current/history tables and unbound source locations remain explicit incomplete-inventory notes. The service never creates an absent store to manufacture an empty inventory.

## Meaning of a candidate

Matching is lexical and ASCII case-insensitive, with separator/verbatim drive/UNC normalization and folder-component boundaries. Candidate paths are not opened or canonicalized. A saved reference can remain useful even if its workspace/root is removed or offline. It does not establish that the referenced file is the same physical object, unchanged, currently authorized or safe to remove. Workspace names come from saved settings; unknown names are shown as unavailable/unnamed rather than invented.

The frontend validates exact selected root/path identity, one inventory item per original, candidate kinds and count, revision/history identities and `complete: false`. Missing, duplicate, foreign, malformed or supposedly complete inventories are rejected. Zero candidates explicitly does not mean unused. Existing source-status labels and XMP/Live-image candidates remain separate.

Still unchecked: unsaved editor changes; legacy single/multi-project drafts and their histories; transition proposal bases/revisions; organizational-settings recovery history; hard-link/symlink/junction/short-name/non-ASCII-case aliases; complete Live-image pairing; owned/unindexed companions and sidecars. These omissions remain visible in the incomplete report. Physical identities and all missing formats must be resolved before any execution design can claim complete impact coverage.

## Verification and handoff

Native regressions use disposable/in-memory settings and project stores: workspace overlap and sibling boundaries, removed workspaces, collections, current/history revisions, audio bindings, unknown/duplicate bindings, unsupported/damaged documents, missing stores/tables, cancellation, oversized data, record/candidate counts and scanned-record fingerprint changes. Read-only preservation checks cover original/XMP/index behavior and unchanged settings/project rows. Frontend tests cover named candidates, unknown workspaces, zero-count disclosure and malformed/missing/foreign/duplicate/over-limit inventory responses, while retaining close/cancel and cross-folder source payload checks.

Observed local results: **449 frontend tests passed across 79 files**, plus a final **37 focused review/App tests** after wording refinement. The full native suite passed **540 tests with 9 opt-in/child modes ignored**, including **12 new impact-inventory cases**. TypeScript, production build, warnings-denied Clippy, Rust formatting and combined `private-vault,phase-j-preview` compilation passed. The production build retains its existing large-chunk advisory. Versions/workflow naming are synchronized to 0.56.100; all 68 pre-existing mixed-worktree files retained their hashes.

Synthetic browser fixtures use mocked commands and dispatched activation/Escape events at light/dark 1220×780 and dark 800×580, including expanded reference lists and cancellation/reopening. They are not installed, screen-reader or physical-input acceptance. Final observed counts and the commit are recorded in the external `../audit-output/cleanup-impact-handoff.json` relative to the checkout root. Logs are `../audit-output/cleanup-impact-*`; rendered results are `../design-verification/cleanup-impact-*`.

No push, PR mutation, remote run, baseline merge, installer or live application testing is included. Prior CI for drafts #122/#123/#124 is historical candidate evidence, not validation of this head. Source media, sidecars, all prior mixed-worktree files and default release gates remain preserved. The unavailable master-PDF requirements gap remains recorded in the 0.56.98 checkpoint; no absent requirements are inferred.

## Next priorities

Continue read-only coverage for legacy/transition/project and settings recovery formats, then unsaved state, physical aliases and proven companion/sidecar ownership. Keep incomplete cases closed to execution. Only after complete impact coverage should native review receipts, serialization, durable operation journaling and exact-item no-overwrite restore be designed. Pre-V1 security, installed/hands-on/drive and signed-upgrade acceptance remain deferred, with release gates unchanged.
