# Local selected-alias review — 0.56.106

## Dependency and purpose

Branch `feature/cleanup-selected-aliases-0.56.106` stacks on `bc607d95b63d6f3dec6d2bba27af164f3153387a` in cleanup-review-source. Earlier branches/worktrees remain preserved. This increment maps physical aliases within an already admitted selection without opening arbitrary saved-reference paths or scanning a filesystem for more aliases.

## Native lifetime and grouping

Each current, content-verified source observation retains its read-only handle and physical identity from the existing bounded hash read. Handles remain alive together through the selected-batch comparison, preventing comparison of IDs whose original handles have already been released. Original workspace/root admission, ordinary-path/reparse checks and safe-media admission remain in force.

Before grouping each observed entry, cleanup repeats ordinary root/file and safe-media checks, then compares held and newly opened path identities and link counts against that observation. A failed final check aborts the batch rather than publishing groups from a changed path. Sources with changed/unavailable/unverified status or skipped hash work cannot participate. Physical sameness compares volume/file identifiers, not byte hashes or link counts; link-count stability is checked separately.

Groups preserve the order of first selected members and serialize exact root/path pairs. A group contains at least two entries and groups are disjoint. At most 20 source handles are retained for the existing 20-entry limit (temporary path verification opens one additional source handle). No aliases are discovered outside that selection, no extra content pass is added, and cancellation is checked between entries. Handles close before the subsequent saved-record inventory; this is a transient source observation, not a lock held across full report delivery or execution.

## Report and interface contract

The native report now includes mandatory `selected_aliases` groups. The renderer accepts only disjoint groups of 2–20 exact current selected entries and at most ten groups. Missing/non-array groups, unknown paths or roots, duplicate/overlapping membership and noncurrent items fail the whole report. This is an in-memory coordinated frontend/native contract, not a persisted schema migration.

For each grouped result, the dialog lists the other selected paths and their library folders. It tells users to review the saved candidates under each selected path and explicitly leaves other aliases/references unchecked. Counts and named candidates remain attached to the path originally scanned; a zero on one alias does not erase a candidate under another. No alias is auto-selected or added to the native request, no reference is copied and no removal action is introduced. Existing modal/spacing/type behavior is reused; no animation or new visual system is added.

## Limits and preservation

Same bytes in a separate copy do not establish an alias. A group does not prove that all links/short names/mount aliases have been located, nor that current or historical project references use only these selected paths. An empty group list does not establish absence of aliases. Names and link counts are not companion/XMP ownership proofs.

Standard file sharing is unchanged; another process may mutate a path after its final check. The source-v1 content/timestamp format and transient physical checks do not provide persisted historical identity or execution authorization. Unselected aliases, historical locations/changed earlier content, companion ownership, remaining organizational fields and cross-window/process state remain unresolved. Inventory stays incomplete. No recycle/restore endpoint, journal or receipt is enabled, and installed/hardware/physical-input acceptance remains deferred pre-V1.

## Verification

520 frontend tests across 81 files passed, including 90 focused cases and 17 new alias display/validation regressions. The 66 focused native cleanup cases and full native suite passed (574 passed, 9 opt-in/child modes ignored), including 6 new grouping/retained-observation cases. TypeScript, production build, warnings-denied Clippy, combined private-vault/phase-j-preview compilation and Rust formatting passed. The existing Vite large-chunk advisory remains. Native fixtures cover selected hard links versus equal-content copies, unselected aliases, changed/unverified entries, all 20 members, cross-root ownership, retained observations and later identity/link changes. Frontend fixtures cover per-path usage display and rejection of malformed/foreign/duplicate/overlapping/noncurrent claims. All files used by native mutation tests are disposable synthetic fixtures.

Synthetic light/dark/800×580 rendered fixtures passed with no horizontal overflow. Both selected aliases display their other path/library folder while preserving per-path counts of 13 and 0. Existing cancellation, saved-state/draft invalidation and explicit refresh checks also passed; no Sync, XMP write, recycle or delete command was issued. Fixtures used mocked commands and dispatched click/Escape events, not installed/physical-input acceptance. All 68 original mixed-worktree file hashes remain unchanged. Version metadata and whitespace checks passed; the exact local commit and log paths are recorded in the external handoff.

## Remote and next work

No push, PR, remote run, merge or release is part of this increment. The last remote inspection at 0.56.104 found drafts #122 (7b9fa55, successful #1437), #123 (c4b1860, successful #1439) and consolidated #124 (ede53f1, successful fast #1440), based on 6f91e5e. These do not validate the newer local stack; intentionally unmerged drafts remain untouched. The requested design guidance was consulted. The master-system PDF remains unavailable in current workspace/chat attachments and has not been consulted.

Next priorities are bounded alias-to-reference mapping beyond selected entries, historical source locations/earlier content, proven companion/XMP ownership and remaining draft/state owners. Keep destructive execution gated until complete inventory and native authorization exist.
