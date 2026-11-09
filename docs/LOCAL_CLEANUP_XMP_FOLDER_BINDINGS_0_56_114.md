# Local recorded XMP folder coverage — 0.56.114

Branch `feature/cleanup-xmp-folder-bindings-0.56.114` stacks on `060815347a45888e3e133008894c46595472b705` in cleanup-review-source. Existing worktrees/branches remain preserved. This adds a read-only scan of xmp_folder_bindings in the same settings transaction as other journal metadata.

## Scope and meaning

Cleanup now inspects the separate saved XMP folder-binding table, shows matching recorded roots with their workspace ownership, and includes all binding records in fresh-snapshot comparisons. Recorded coverage is a candidate, not proof that a selected file is used, a folder still exists or access is authorized.

Each row supplies a bounded workspace, absolute unambiguous saved root and nonempty control-free opaque identity. A selected path lexically within that root receives an xmp_folder_binding reference with the exact recorded root as its ID and a controlled label. Names come only from current saved workspace names; removed/unknown workspace ownership remains explicit. Root spelling/case aliases remain separate recorded rows; duplicate exact workspace/root keys fail. Neighboring folder prefixes do not match.

The renderer labels these records Saved XMP folder coverage and displays the saved root. It rejects revision/history/content-snapshot claims and oversized IDs. Folder bindings remain separate from workspace-membership and XMP operation references. Counts are candidate records, not a count of actual media use or physical files. No stored identity is displayed as a token or used as authorization.

## Bounds and freshness

Schema presence, all accepted row metadata and nonmatching roots enter the existing fresh-scan comparison. Row additions/removals or opaque identity changes therefore require refresh. Scanning is independent of xmp_operations presence. Missing tables remain explicit; partial schemas, invalid types/paths/identities, duplicate exact keys and exceeded bounds fail without partial success.

SQL conditionally extracts at most the existing 2 MiB combined row size. Accepted records share the existing 8 MiB scan, 1000-record and 256-candidate budgets with workspace/project/history/transition/journal formats. Row/candidate loops retain cooperative cancellation. SQLite internal reads are not an exact disk-I/O/time bound. No initializer, migration, reconciliation or filesystem traversal is called.

## Limits and safety

Recorded folder coverage does not verify a live folder ID, current workspace access, actual use of a selected original, source content or companion ownership. It is not assigned as a historical identity to an older operation. Native XMP authorization and handle-bound apply/restore protection remain independent and unchanged. Actual recovery/staging files, live folder/source relationships, remaining metadata/state owners, other processes, unselected aliases and historical paths remain unresolved.

Inventory stays incomplete; no cleanup execution receipt or Windows recycle/undo operation journal is enabled. Original media, XMP, index and journal records remain unchanged. Installed/physical-input/hardware acceptance stays deferred pre-V1.

## Verification and storage

584 frontend tests across 85 files and 598 full native tests passed (9 opt-in/child modes ignored), including 90 focused native cleanup cases, 6 new native folder-binding cases and 5 new frontend contract/display cases. TypeScript, production build, warnings-denied Clippy, combined private-vault/phase-j-preview compilation and Rust formatting passed. Vite retains the existing large-chunk advisory. New native fixtures cover removed-workspace roots without filesystem access, folder boundaries/case aliases, changed nonmatching bindings and removal, malformed/duplicate data, shared byte/record/candidate caps, missing/partial schemas and cancellation. Frontend cases cover root display and invalid revision/history/content/size claims. Generated Rust/build/temp/browser caches use F:; source checkouts and audit evidence stay in the workspace.

Synthetic light/dark/800×580 rendered fixtures passed without horizontal overflow and displayed the new recorded-folder label. Existing journal, alias, cancellation, form/editor/tag and pending-XMP-work checks remained green. Commands were mocked and events dispatched; no actual media/XMP writes occurred, and these are not installed/physical-input acceptance. All 68 original mixed-worktree hashes remain unchanged; versions/whitespace checks passed and old large C: target/temp/dist folders remain absent.

No push, PR, remote run, merge or release is part of this increment. Last remote inspection at 0.56.104 found intentionally unmerged drafts #122 (7b9fa55, successful #1437), #123 (c4b1860, successful #1439) and consolidated #124 (ede53f1, successful fast #1440), based on 6f91e5e. Those heads do not validate the newer local stack. Requested design guidance was consulted and existing reference styles are reused. The master-system PDF remains unavailable in current workspace/chat attachments and has not been consulted.

Next: bounded recovery/staging file integrity and ownership, live identity relationships, remaining state owners, unselected alias references and historical paths. Keep destructive execution gated.
