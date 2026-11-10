# Local creation-record cleanup inventory — 0.56.123

Branch `feature/xmp-stage-record-inventory-0.56.123` stacks on `04102f564741b5aee2271a6e9247af09431544d6`. Existing worktrees and the dependent local stack are preserved.

## Inventory and freshness

Cleanup impact review now scans `xmp_stage_creations` in the same read transaction as saved journal operations and settings. Table presence and every validated record enter the freshness fingerprint, even when no selected path matches. Changes or removal of creation records therefore invalidate the existing two-pass review comparison. Missing tables remain an explicit unchecked format; partial/unsupported schemas fail rather than produce a successful partial report. The scanner creates or modifies no tables or records.

The scanner retains a bounded association of validated journal IDs, owners and selected lexical paths. A creation record adds a separate per-attempt `xmp_stage_creation` candidate only when its operation ID and workspace match that association. Pending, interrupted, completed and retained states are eligible; removed workspaces remain visible without an invented display name. Unmatched owners/operations are fingerprinted with an explicit unresolved-relationship limitation. Recorded paths never become filesystem traversal targets. No source/hash or parent-identity relationship is inferred from the creation metadata.

This is a relationship to the currently saved journal path, not proof of the original historical pathname. A matching operation owner does not establish consistency of the historical intent digest with a later journal state or prove present ownership. Candidate hashes/lengths are syntactically validated intended values, not evidence that bytes were ever written or published. The existing stage creation/publication transaction code is unchanged.

## Bounds and failure behavior

Each row is bounded to 4 KiB of raw field data before its strings are returned to Rust. The query returns at most 1001 rows to detect the shared 1000-record limit. All record metadata is charged to the existing 8 MiB inventory budget, and emitted candidates share the 256-reference cap. Duplicate workspace/operation/name keys, unsupported format versions, unsafe operation-specific filenames, invalid IDs/identity encodings/digests, negative or oversized intended lengths and missing/wrong field types cause refusal. Invalid rows never become successful candidates.

Checks remain cooperative between records and candidate delivery. These limits bound returned data and application processing; they do not guarantee physical database reads, sorting cost or OS-call latency. SQL row sizing avoids returning oversized payloads to Rust but is not a claim about SQLite's internal allocations. Global bounds remain shared with saved snapshots, folder bindings and other formats.

## Review presentation and limits

The existing candidate list labels each record as a saved XMP temporary-file record, displays its validated filename and says `creation recorded; current file and ownership unchecked`. Filename validation mirrors the native PID/operation/u128 timestamp bounds, including strict end-of-name matching. These are lexical journal candidates, so changed/unavailable/unverified originals may still display them; current physical/hash evidence rules for other kinds are unchanged. The response remains read-only and incomplete. No restore/delete button is added.

The scan never opens a recorded stage, reads its contents, checks its current size/identity, proves historical intent or follows a stored path. File IDs may be reused after creator handles close. Protected stage integrity inspection, historical ownership/alias/state-owner coverage and complete cleanup inventory are still required. Recycling, undo, destructive execution and automatic restart recovery remain gated.

## Verification

The full native suite passed 679 cases (9 ignored), including 77 focused cleanup-impact checks and 11 new creation-record fixtures. Coverage includes all journal states, removed owners, multiple retained attempts, unmatched owners/operations, every supported field's freshness effects, table presence/removal, malformed/future/duplicate records, oversized rows, shared record/byte/candidate budgets and cancellation.

The full frontend suite passed 632 tests across 85 files, including 20 new creation-record cases. These cover all source statuses, invalid IDs/filenames/evidence fields, trailing control characters and maximum native numeric bounds. TypeScript, production build, warnings-denied Clippy, combined `private-vault,phase-j-preview` compilation and Rust formatting passed. The build retains the existing large-chunk advisory. Mocked light/dark/narrow browser rendering exercises a long recorded filename and caveat without horizontal overflow; this is not installed or physical-input acceptance. All 68 recorded original mixed-worktree hashes match; no old large C: output directory was recreated.

All native filesystem fixtures elsewhere in the verification suite are disposable; original media/XMP and existing worktrees remain preserved. Generated build/cache/native-temp/browser-profile output uses `D:/ChatGPT Files/Open Photo Generated Files/2026-11-09`; the existing cache root is reused. Prior unavailable F: output is untouched. Installed/physical-input acceptance stays deferred near V1.

No push, PR, new remote CI, merge or release is part of this checkpoint. Last read-only remote inspection at 0.56.104 found intentionally unmerged drafts [#122](https://github.com/MieleMadness/Open-Photo/pull/122) (7b9fa55; successful full #1437), [#123](https://github.com/MieleMadness/Open-Photo/pull/123) (c4b1860; successful full #1439) and [#124](https://github.com/MieleMadness/Open-Photo/pull/124) (ede53f1; successful fast #1440, installer skipped). Those old heads do not validate this stack. Existing design guidance/styles are retained. The master-system PDF remains unavailable in current workspace/attachments and has not been consulted.

Next: bounded protected stage integrity inspection and historical intent/ownership ambiguity handling, then remaining cleanup inventory and release acceptance gates. No destructive implementation before complete verified coverage.
