# Local staging creation journal — 0.56.122

Branch `feature/xmp-stage-creation-journal-0.56.122` stacks on `666dea9ff640a095d4d2199211cb972178091deb`. Existing worktrees and the dependent local stack are preserved.

## Durable creation observations

The additive `xmp_stage_creations` table records each exclusive temporary-file creation: workspace, operation ID, strict operation-specific stage name, format version, creator and retained-parent identities, intended candidate SHA-256/byte length, and a digest of the complete reviewed operation intent. The intent digest explicitly includes internal root and decision bindings that the existing review response skips. It stores no second copy of candidate or original contents. Existing operations gain no invented creator records.

Both new-sidecar saves and explicit reviewed Apply create an empty file through the retained parent handle, insert its record and commit with the exclusive creator handle still alive. Candidate writes and original moves wait for that commit. A fresh immediate transaction rechecks workspace authorization, registered root binding, complete operation intent, the exact creation record and legacy recovery blockers. That transaction stays held through publication and acknowledgement. Source/ancestor/original handles stay retained across the new commit boundary.

Creation records use inserts, not replacement or updates. Successful publication retains the original stage name as a historical observation even though its file has been renamed to the destination; it is not a claim that the old stage still exists. A refused Apply that can safely restore its original can later append another attempt. Earlier records and staged versions remain untouched.

## Failure and crash behavior

If insertion or commit fails, no candidate bytes have been written and no existing XMP has moved. An empty, possibly unrecorded stage may remain. A process exit before the commit can similarly leave an unrecorded empty file; after the commit, the creation observation survives SQLite recovery. A committed record describes intended contents, not proof that bytes were written, flushed, verified, renamed or acknowledged.

After the fresh transaction checks, the existing publication path writes/flushes the candidate, obtains its metadata-only creator pin, closes the writer, reopens immutably relative to the retained parent, and checks identity and exact candidate bytes. Existing refusal handling, retained original backup, explicit restore decisions and no-overwrite outcomes remain unchanged. A competing destination is preserved. A journal/authorization/intent failure before original movement preserves the original in place and retains the empty stage. Ambiguous interrupted Apply still requires inspection rather than automatic continuation.

## Boundaries

The stored identities describe objects observed at creation. File IDs can be reused after handles close; these records do not establish current physical ownership after restart. There is no stage content inspection on restart, automatic recovery, deletion, receipt, recycling or undo endpoint. The advisory inventory and frontend response shapes are unchanged; records do not enter approval fingerprints or replace protected handle/content checks. Cleanup review does not yet inventory/fingerprint this new table and remains incomplete; a complete bounded record inventory is required before destructive cleanup can be considered. No new UI is introduced.

Process-exit fixtures exercise ordinary SQLite recovery, not power-loss durability of directory entries, drive-controller behavior or installed/physical acceptance. A record may outlive a missing stage. Completed writes, identity/alias changes, historical owners and all candidate records still need bounded recovery inspection. Destructive cleanup remains gated.

## Verification

The full native suite passed 668 cases (9 ignored); focused transaction/recovery checks passed 86 (1 opt-in case ignored). Nine new native tests cover durable observations before mutation, journal refusal/rollback including an actual deferred-constraint failure at SQLite commit, altered/deleted record fields, changed intent/authorization/root binding at the new commit gap, newly arrived legacy recovery blockers, both successful save paths, retained retry attempts and additive schema initialization. Existing process-exit matrices now exercise both sides of the creation-record commit for new saves and Apply.

The 146 focused frontend recovery/cleanup checks, TypeScript, production build, warnings-denied Clippy, combined `private-vault,phase-j-preview` compilation and Rust formatting (including both included test files) passed. The build retains the existing large-chunk advisory. Frontend production code, response contracts and styles are unchanged, so the full frontend suite and mocked browser rendering were not repeated. All 68 recorded original mixed-worktree hashes match; no old large C: output directory was recreated.

All writes/restores run on disposable synthetic fixtures. Generated native/build/temp output uses `D:/ChatGPT Files/Open Photo Generated Files/2026-11-09`; prior unavailable F: output is untouched. Original media and existing worktrees are preserved. Installed/physical-input acceptance stays deferred near V1.

This is a local checkpoint with no push, PR, new remote CI, merge or release. Last read-only remote inspection at 0.56.104 found intentionally unmerged drafts [#122](https://github.com/MieleMadness/Open-Photo/pull/122) (7b9fa55; successful full #1437), [#123](https://github.com/MieleMadness/Open-Photo/pull/123) (c4b1860; successful full #1439) and [#124](https://github.com/MieleMadness/Open-Photo/pull/124) (ede53f1; successful fast #1440, installer skipped). Those old heads do not validate this local stack. Existing design guidance/styles remain in use. The master-system PDF remains unavailable in current workspace/attachments and has not been consulted.

Next: bounded creation-record metadata inventory and protected stage integrity inspection; account for file-ID reuse and historical/alias/state-owner ambiguity before classifying restart recovery candidates. Finish the complete cleanup inventory before any destructive implementation.
