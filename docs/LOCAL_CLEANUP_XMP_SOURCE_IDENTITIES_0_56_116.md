# Local retained source observations and XMP identity evidence — 0.56.116

Branch `feature/cleanup-xmp-source-identities-0.56.116` stacks on `b0fed4f6b1a2416867152b846a2624045c80f3e4`. Existing worktrees and the local dependency stack remain preserved.

## Source observation lifetime

Previously selected handles were retained together for alias grouping, then dropped before the journal/project/reference passes. The native command now owns an ObservedReview containing the report and every accepted source observation through both saved-reference scans. After the fresh-record fingerprints agree, it repeats ordinary-path, vault/supported-media, held/path identity and link-count checks for those selected sources before returning the report. A missing/replaced path, late link-count change or cancellation returns an error; no successful partial report is returned. Handles drop on success, failure and cancellation. A blocked OS call must still return before cooperative cancellation completes.

## Recorded XMP relationships

The existing writer identity reader is shared at crate visibility without changing its format or write/restore authorization. On Windows the current source identity is obtained through the retained handle, without reopening an old journal path. Only currently verified source results can supply it; missing/unavailable identity reads remain an explicit gap. Other platforms supply no comparable Windows identity.

Each accepted XMP operation can produce a separate xmp_source_identity candidate only when its recorded source identity and source SHA-256 both match the current observation. Path and hash candidates remain independent. All retained operation states and removed workspace records remain eligible. Matching stored values do not prove continuity with a historical physical file: older IDs can be reused after deletion. Source byte length is not recorded. Opaque identity values remain native-only, never renderer tokens or authorization grants.

The existing reference UI labels this Saved XMP identity and hash, with recorded values match; historical identity unproven. Noncurrent originals and invalid operation/revision/history/source-snapshot claims are rejected. Candidate counts count evidence records, not physical files or proven use. Existing row/record/byte/candidate bounds, metadata freshness and cancellation remain in force.

## Limits and preservation

Source handles preserve identity observation lifetime; they do not deny other applications write access or freeze file contents. No second content hash pass is added, so the existing 256 MiB source read budget remains unchanged. In-place content writes after hashing are not excluded by the final identity check. This is an advisory point-in-time review, never a future execution receipt. ID reuse before observation, live folder identities/authorization, original historical paths, unselected aliases and other-process state remain unresolved.

No sidecar/recovery/staging contents are opened, no recorded paths are traversed, and no migration, repair, metadata write, recycling or undo endpoint is added. Recovery/staging integrity and ownership remain outstanding; destructive execution stays gated. Installed/physical-input/drive acceptance remains deferred pre-V1.

## Verification

604 frontend tests across 85 files and 614 full native tests passed (9 opt-in/child modes ignored), including 127 focused frontend and 106 focused native cleanup cases. This increment adds 10 frontend cases and 10 native cases. TypeScript and production build passed; Vite retains the existing large-chunk advisory. Warnings-denied Clippy, combined private-vault/phase-j-preview compilation and Rust formatting (including the separately included observation tests) passed. Fixtures cover retained observation lifetime through inventory, byte/timestamp-preserving replacements, late link-count changes, missing paths/scope mismatches, cancellation, missing current observations and Windows handle release on errors. Native integration distinguishes actual selected copies from hard links using the writer identity format. Journal fixtures cover combined identity/hash admission, missing identity fields and shared candidate limits; frontend fixtures cover display and malformed/noncurrent claims.

Synthetic light/dark/800×580 fixtures passed without horizontal overflow. The new identity/history caveat was visually checked at the narrow size; existing alias, cancellation, editor/form/tag and pending-XMP-work guards passed. Commands were mocked and events dispatched; no actual media/XMP writes or physical-input acceptance occurred. All 68 original mixed-worktree hashes match, synchronized versions/whitespace checks passed and old large C: output folders remain absent. Evidence is in audit-output/xmp-source-identities-* and design-verification/xmp-source-identities-results.json / xmp-source-identities-row-small.png.

New generated build/cache/temp output uses D:/ChatGPT Files/Open Photo Generated Files/2026-11-09. Earlier unavailable F: output remains untouched. No push, PR, remote run, merge or release is part of this increment. Last remote inspection at 0.56.104 found intentionally unmerged draft PRs [#122](https://github.com/MieleMadness/Open-Photo/pull/122) (7b9fa55; successful #1437), [#123](https://github.com/MieleMadness/Open-Photo/pull/123) (c4b1860; successful #1439) and [#124](https://github.com/MieleMadness/Open-Photo/pull/124) (ede53f1; successful fast #1440). Those heads do not validate this local stack. Requested design guidance was consulted; existing reference styles are reused. The master-system PDF remains unavailable in current workspace/attachments and has not been consulted.

Next: recovery/staging integrity and ownership, live folder relationships, remaining state owners and historical/alias coverage. Keep destructive execution gated.
