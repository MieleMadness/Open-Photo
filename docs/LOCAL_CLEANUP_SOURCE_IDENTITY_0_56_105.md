# Local cleanup source identity observation — 0.56.105

## Dependency and scope

Branch `feature/cleanup-source-identity-0.56.105` stacks on `7a2b5886658d8599a4a72a4e3d9a0e7ecedd10a0` in cleanup-review-source. Earlier branches and worktrees remain preserved. This addresses physical continuity during an advisory source read and makes observed hard-link ambiguity visible. It does not complete physical alias/reference inventory.

## Physical observation

Cleanup opens a read-only source handle after existing ordinary-path, workspace and saved-index admission. Windows metadata queries obtain the volume serial, 128-bit file ID, number of links and delete/directory status. Missing/unsupported metadata, zero identities/counts, directories and delete-pending files fail verification. The same held handle supplies the existing bounded content hash. After hashing, cleanup rechecks the held handle and compares a newly opened path handle while retaining the original handle. Both physical identity and observed link count must agree.

Microsoft documents [FILE_ID_INFO](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_id_info) for comparing open-handle volume/file identity, and [FILE_STANDARD_INFO](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_standard_info) for link count/delete/directory information. Calls use [GetFileInformationByHandleEx](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getfileinformationbyhandleex). Unix fixture support uses device/inode/link count; Windows remains the product acceptance target. Unsupported Windows volumes/providers may now produce unavailable cleanup verification and require separate review; there is no weaker identity fallback.

The existing source-version reader was factored to accept a freshly opened handle at offset zero. Its public source-v1 format, hashing, timestamp checks, 128 KiB scratch buffer and bounded EOF probe remain intact. Other source-version callers retain their existing behavior; only cleanup adds physical continuity requirements. No new content pass, migration, source write or broad filesystem traversal is introduced.

## Hard links and failure behavior

For a current content match with more than one observed link, the report says: “Original has multiple hard links; alias locations and their references remain unchecked.” It does not expose raw identifiers, enumerate aliases, add aliases to the selected set or label content copies as physical aliases. A single link does not prove complete identity/reference coverage. Changed/unverified/budget-deferred sources do not receive an alias-clear claim.

Identity/read failures produce an unavailable item and conservatively exhaust the shared remaining source-read budget, as existing read failures do. Cancellation brackets the operation and the existing chunk reads. No partial success bypasses native report/source-content admission for transition candidates. Native saved-record snapshots and frontend stability guards remain unchanged.

## Limits and safety

These are observations during the read, not exclusive handles, a cross-process lock, persisted historical identity or an execution receipt. Standard read sharing remains; another process can change a file after the final observation. A same-content replacement completed before observation can still match the saved source-v1 content/timestamp version. Neither handle queries nor link counts locate short-name/mount/hard-link aliases, prove companion/XMP ownership, or map alias paths to saved references.

Full physical/historical/companion inventory and remaining renderer/cross-window draft coverage remain unresolved. Inventory stays explicitly incomplete. Originals, sidecars and index records are unchanged. Shell-only recycle journaling, serialization and no-overwrite undo remain separate gated work. Installed, hardware/drive and physical-input acceptance stays deferred pre-V1.

## Verification

503 frontend tests across 81 files passed, including the new hard-link warning contract case. TypeScript and production build passed (the existing Vite large-chunk advisory remains). The 60 focused native cleanup tests passed; the full native suite passed 568 with 9 opt-in/child modes ignored. Warnings-denied Clippy and combined private-vault/phase-j-preview compilation passed. Rust formatting passed after formatting the strengthened test assertion. The final 8 source-identity cases also passed, including the copy-versus-hard-link assertion that compares physical identifiers independently of link counts. New disposable tests cover stable reads/version compatibility, equal-content copies versus hard links, identical-content/timestamp path replacement, adding/removing links during the read, cancellation, budgets and removed paths. A review regression covers current content plus unresolved aliases and unchanged source/index/alias data. The frontend regression checks visible warnings without expanding selection or adding removal actions.

Synthetic light/dark/800×580 rendered checks passed with no horizontal overflow, retaining hard-link warning display, cancellation ownership, settings/editor invalidation and explicit refresh. They used mocked native commands and dispatched click/Escape events, not installed or physical-input acceptance. No Sync, XMP write, recycle or delete command was issued. All 68 original mixed-worktree file hashes remain unchanged; version metadata is synchronized.

## Remote and handoff

No push, PR, remote CI, merge or release is part of this increment. The latest read-only remote inspection at 0.56.104 found intentionally unmerged drafts #122 at 7b9fa55 (successful #1437), #123 at c4b1860 (successful #1439), and consolidated #124 at ede53f1 (successful fast #1440), all based on 6f91e5e. Those heads do not validate this local stack; separate full packaging results do not establish integrated acceptance. The master-system PDF remains unavailable in current workspace/chat attachments and has not been consulted. The requested design guidance was consulted; existing warning presentation is reused.

Next priorities: bounded physical-alias/reference inventory, historical source locations/earlier content, proven companion/XMP ownership and remaining organizational/cross-window state. Keep destructive execution gated until complete inventory and native authorization are established.
