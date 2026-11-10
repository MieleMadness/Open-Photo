# Local selected-root observations and XMP folder identity — 0.56.117

Branch `feature/cleanup-xmp-root-observations-0.56.117` stacks on `31c6a95b51600fd907ebdb9ef24378410de30cd9`. Existing source worktrees and the local dependency stack remain preserved.

## Selected-root observation lifetime

Cleanup previously retained source handles across both saved-reference passes but observed roots only as lexical paths. It now also holds one metadata-only Windows directory handle per exact root string of current selected originals, bounded by the existing 20-item selection cap. Unverified/changed/unavailable originals do not cause root opens. Directory observations are captured after the source reads; all accepted roots and sources are checked together before inventory and again after the fresh-record fingerprints agree.

Directory leaf opens use backup semantics and open-reparse-point, reject non-directory/reparse objects, and share read/write/delete access. Held and newly opened current-path handles must retain the same full volume/file identity. Directory link counts and child-entry modifications are not treated as root replacement. No directory is enumerated, no contents are read and no second source hash pass is added. Handles close on completion, errors and cancellation; a blocked OS operation must still return before cancellation completes.

The existing source identity reader retains its original regular-file checks; only its Windows metadata query is factored to support a separately checked directory kind. Other platforms retain source review behavior and provide no comparable selected-root Windows observation. Unavailable Windows root observations fail the advisory review without partial success; stored folder identities are not converted into live observations.

## Recorded folder relationships

The saved-binding scanner remains filesystem-free. A native current-content record may now carry a native-only selected-root identity obtained through the retained directory handle. A binding produces xmp_folder_identity evidence only when its recorded opaque identity matches and its normalized saved root equals that selected entry’s root. Containing parents, other recorded roots and unrelated historical folders are not opened or inferred. Distinct saved case/spelling records remain separate evidence; removed workspace ownership remains explicit.

The renderer labels this Saved XMP folder identity, displays the saved root and states current root observed; historical continuity unproven. Noncurrent originals, invented revision/history/content-snapshot claims and oversized root IDs are rejected. Coverage and identity evidence are separate records, not distinct physical files or proven media use. Existing metadata row/byte/record limits, both snapshot fingerprints and the shared 256-candidate limit remain unchanged.

## Limits and preservation

Full current object IDs retain observation continuity only while held. Recorded legacy IDs can have been reused before observation, and matching them does not establish historical continuity. Ancestor/intermediate directory chains are checked as ordinary paths at checkpoints but are not pinned or protected against concurrent mutation. Current-root observations grant no folder access, source ownership or sidecar ownership, and they must not be used to authorize recovery or future execution.

Folder contents and in-place source edits after hashing are not frozen. Other processes, unselected aliases and historical locations remain unresolved. Recovery/staging contents, integrity and ownership remain unchecked. This prerequisite does not complete Stage 2 or enable receipts, recycling, undo, migration or record repair. Installed/physical-input/drive acceptance remains deferred pre-V1. Source media, existing XMP, index/journal/settings records and prior worktrees remain preserved.

## Verification

612 frontend tests across 85 files and 625 full native tests passed (9 opt-in/child modes ignored), including 135 focused frontend and 117 focused cleanup native cases. This adds 8 frontend cases and 11 native cases. TypeScript, production build, warnings-denied Clippy, combined private-vault/phase-j-preview compilation and Rust formatting (including separately included observation tests) passed. Vite retains the existing large-chunk advisory. Disposable fixtures cover stable directory identity in the writer format, replacement while preserving the same selected source object, child-entry changes, missing/file/junction roots, handle release, per-root deduplication, noncurrent-source exclusion, recorded-binding root scope, current/unknown/mismatched identity admission and shared candidate limits. Frontend fixtures cover root/caveat display and malformed/noncurrent evidence.

Synthetic light/dark/800×580 browser checks passed without horizontal overflow, including the new root/historical-continuity caveat and existing alias, cancellation, editor/form/tag and pending-XMP-work guards. The new root row was visually inspected at the narrow size. Commands were mocked and events dispatched; no actual media/XMP writes or physical-input acceptance occurred. All 68 original mixed-worktree hashes match, versions/whitespace checks passed and old large C: output folders remain absent. Detailed evidence uses audit-output/xmp-root-observations-* and design-verification/xmp-root-observations-results.json / xmp-root-observations-row-small.png.

Generated build/cache/temp output uses D:/ChatGPT Files/Open Photo Generated Files/2026-11-09. Prior unavailable F: output remains untouched. No push, PR, remote run, merge or release is part of this increment. Last remote inspection at 0.56.104 found intentionally unmerged draft PRs [#122](https://github.com/MieleMadness/Open-Photo/pull/122) (7b9fa55; successful #1437), [#123](https://github.com/MieleMadness/Open-Photo/pull/123) (c4b1860; successful #1439) and [#124](https://github.com/MieleMadness/Open-Photo/pull/124) (ede53f1; successful fast #1440). Those older heads do not validate this local stack. Requested design guidance was consulted; existing reference styles are reused. The master-system PDF remains unavailable in current workspace/attachments and has not been consulted.

Next: recovery/staging integrity and ownership behind complete folder/parent protection, remaining state owners and historical/alias coverage. Keep destructive execution gated.
