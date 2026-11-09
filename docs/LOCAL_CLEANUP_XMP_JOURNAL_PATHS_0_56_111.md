# Local saved XMP journal path inventory — 0.56.111

Branch `feature/cleanup-xmp-journal-paths-0.56.111` stacks on `f42d869af63c8444949c0af67f490c79053cce62` in cleanup-review-source. Existing branches/worktrees remain preserved. This adds the first bounded journal-metadata inventory to the existing read-only settings scan.

## Native scope and admission

Cleanup now lists saved XMP journal path candidates for selected originals, including pending proposals, interrupted/completed operations and retained decisions in other or removed workspaces. These are lexical path references, not verified XML, physical identity or sidecar ownership.

The settings transaction now inspects xmp_operations metadata: operation ID, workspace, saved root/source path, lifecycle state and stored candidate hash. All recognized lifecycle states are retained, including decisions and completed operations. Labels group states into pending proposal, interrupted operation, completed operation or retained decision. Workspace names come only from current saved names; missing/removed ownership remains explicit. Matching uses the existing lexical path normalization and exact selected path; it does not open journal source paths or assign historical roots from today's workspace.

IDs must be positive safe integers and unique, workspace labels bounded, roots/paths valid absolute unambiguous lexical paths, and the source path within its recorded root. Stored candidate hashes must have the expected SHA-256 shape; that shape is not payload validation. Unknown states, invalid metadata or partial/unsupported schemas fail rather than hiding rows. Missing tables are an explicit limitation. No journal schema initializer, reconciliation, migration, decision, file operation or native write command is called.

## Bounds and freshness

Metadata rows share the existing 1000-record, 8 MiB accepted settings/record-byte, 2 MiB row and 256-reference budgets with other saved formats. SQL measures metadata bytes and conditionally extracts only bounded fields, with a 1001-row sentinel. Cancellation checks cover rows, hashing and candidate additions. Both existing fresh scan passes include the same metadata, even rows that do not match selected paths. Changes to IDs/paths/roots/state/workspace/hash change the scanned fingerprint and require refresh.

Original/candidate XML columns are deliberately not selected, parsed or hashed. Changes confined to payloads or unscanned identity/staging fields are outside this metadata fingerprint. SQLite internal page reads are not an exact disk-I/O/time bound. This increment therefore makes no XML-integrity, staging-file, backup, folder-identity or complete-sidecar-ownership claim. Large XML payloads do not consume the metadata extraction budget; their integrity remains an independent unresolved inventory requirement.

## Frontend and safety

The xmp_operation reference kind carries its saved operation ID as a numeric string, with no fabricated project revision, history revision or content snapshot. Frontend validation rejects invalid/unsafe operation IDs and revision/history claims; existing exact-item and incomplete-inventory validation remains. The dialog says Saved XMP journal path and shows the controlled lifecycle label, with unchanged zero-count/removal warnings. A reference can be a lexical candidate for a noncurrent original; unlike transition content candidates, it does not assert a content match.

All originals, XMP files, index records and journal decisions remain unchanged. Other metadata/state owners, unscanned journal payload/recovery/staging references, historical source versions/locations, aliases outside selection and proven companion ownership remain unresolved. No cleanup execution receipt, Windows recycling/undo path or operation journal is enabled. Installed/physical-input/hardware acceptance remains deferred pre-V1.

## Verification and handoff

579 frontend tests across 85 files and 581 full native tests passed (9 opt-in/child modes ignored). The final suites include 7 new frontend journal-contract cases and 7 new native journal-inventory cases. An initial targeted native run passed 72 cases before the additional candidate-budget case; the final full suite covers that case too. TypeScript, production build, warnings-denied Clippy, combined private-vault/phase-j-preview compilation and Rust formatting passed. Vite retains its existing large-chunk advisory. Native fixtures cover all recognized states and removed-workspace ownership, unchanged journals, large unselected XML payloads, changed nonmatching metadata, invalid/future data, shared record/candidate bounds, missing/partial schemas and cancellation. Frontend fixtures cover the new label and invalid IDs/revisions. Generated Rust/build/temp/browser cache output uses F:; source checkouts and audit evidence stay in the workspace.

Synthetic light/dark/800×580 fixtures passed without horizontal overflow and displayed the saved XMP proposal path label. Existing alias, cancellation, draft/form and pending-XMP-work checks remained green. Commands were mocked and input/click/Escape events dispatched, not installed/physical-input acceptance; no actual media/XMP writes occurred. All 68 original mixed-worktree hashes remain unchanged. Version and whitespace checks passed; old large C: target/temp/dist folders remain absent.

No push, PR, remote run, merge or release is part of this increment. The last remote inspection at 0.56.104 found intentionally unmerged drafts #122 (7b9fa55, successful #1437), #123 (c4b1860, successful #1439) and consolidated #124 (ede53f1, successful fast #1440), based on 6f91e5e. They do not validate the newer local stack. Requested design guidance was consulted and existing reference presentation is reused. The master-system PDF remains unavailable in current workspace/chat attachments and has not been consulted.

Next priorities: bounded journal payload/recovery/staging reference integrity and ownership, remaining metadata/state owners, alias-to-reference mapping beyond selected entries, historical locations and proven companion ownership. Keep destructive execution gated.
