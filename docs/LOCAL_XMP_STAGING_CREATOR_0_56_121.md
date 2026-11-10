# Local staging creator continuity — 0.56.121

Branch `feature/xmp-staging-creator-pins-0.56.121` stacks on `4442cc1dd9791dcdb1341ce0880fea4fefd901ea`. Existing worktrees and the local dependency stack remain preserved.

## Current staging lifecycle

Publication previously created and reopened its temporary file through absolute paths, caching the creator identity but releasing the write handle before acquiring an immutable reader. It now uses a bounded operation-specific staging name relative to the native Guard’s retained parent handle for creation, metadata pinning and reopening. Successful FILE_CREATE is exclusive and cannot open/truncate an existing leaf. No temporary pathname is used for those opens; final publication still renames the owned file handle into the retained parent without overwriting a competing destination.

After flushing its newly created candidate, the writer acquires a metadata-only pin and verifies it is the same object as the still-live creator handle. That pin remains alive while the write handle closes and the immutable reader opens. On the existing fixed local NTFS scope, retaining the object prevents its identity from being reused in this handoff gap. The reader and pin must still match the original creator identity, and the reader’s bounded bytes must exactly match the candidate before publication. Current stage opens reject detected reparse/directory entries and aliases. Writers that prevent denied-write reacquisition cause refusal rather than a weaker reopen.

The pin requests only FILE_READ_ATTRIBUTES and SYNCHRONIZE, shares read/write/delete and cannot read or write staged contents. The initial creator retains its existing read/write/delete rights; immutable reopen retains read/delete rights with denied-write sharing. Root/source authorization, strict operation/PID/timestamp names, candidate bounds, consent fingerprints, original backup handling and no-overwrite outcomes remain independent and unchanged.

## Shared native I/O and recovery

A small internal native opener offers only five bounded modes: recovery inspection, existing explicit recovery restore, exclusive stage creation, metadata-only stage pin, and existing immutable stage reopen. All use a validated single component, retained directory handle, synchronous I/O and no-follow/non-directory constraints. No overwrite, create-if-present or delete-on-close mode exists. Recovery’s original name checks remain separate and its inspection/read and explicit-restore DELETE rights remain unchanged. Dynamic native error context is shared; response/schema shapes and frontend production code are unchanged.

The documented [NtCreateFile relative-name and creation semantics](https://learn.microsoft.com/en-us/windows/win32/api/winternl/nf-winternl-ntcreatefile) underpin the existing native implementation. This helper is not an authorization endpoint and cannot replace the caller’s protected parent/source guard or identity/content checks.

## Limits and preservation

This proves continuity of the object created in the current operation while its native handles are held. It does not persist creator identity, authorize old stages after process exit, establish historical ownership or enable cleanup. Changes after a particular alias check are not a general absence-of-alias guarantee. Staging metadata inventory remains advisory and does not acquire content handles or become part of consent fingerprints. No new database field, migration, UI control, cleanup receipt, recycling or undo path is added.

Errors retain candidate/original journal versions and staged files, including foreign replacements. The existing guarded refusal handler restores the exact original only when the destination remains free; a competing destination still wins. All validation writes/restores use disposable synthetic fixtures, not user media. Installed/physical-input/drive acceptance remains deferred pre-V1.

## Verification

The full native suite passed 659 cases (9 ignored); the focused transaction/recovery suite passed 77 cases (1 opt-in case ignored), including 6 new native helper cases and 2 actual Apply refusal cases. The 146 targeted frontend recovery/cleanup tests passed; the full frontend suite was not repeated because production frontend code is unchanged. Helpers cover exclusive parent-bound creation after path replacement, metadata-pin rights and creator identity, replacement before/during handoff, preexisting writers, unsafe/missing names and aliases. Integrated cases preserve the exact original and both owned/foreign stage versions after aliases or pre-pin replacement.

TypeScript, production build, warnings-denied Clippy, combined `private-vault,phase-j-preview` compilation and Rust formatting (including the included transaction test file) passed. The build retains the existing large-chunk advisory. Mocked browser checks passed in light, dark and narrow layouts without horizontal overflow; they verify compatibility, not native staging I/O or installed/physical-input acceptance. All 68 recorded original mixed-worktree hashes match. No large output directory was recreated on C:.

Generated build/cache/native-temp/browser-profile output uses D:/ChatGPT Files/Open Photo Generated Files/2026-11-09; prior unavailable F: output stays untouched. No push, PR, remote CI, merge or release is part of this increment. Last remote inspection at 0.56.104 found intentionally unmerged drafts [#122](https://github.com/MieleMadness/Open-Photo/pull/122) (7b9fa55; successful #1437), [#123](https://github.com/MieleMadness/Open-Photo/pull/123) (c4b1860; successful #1439) and [#124](https://github.com/MieleMadness/Open-Photo/pull/124) (ede53f1; successful fast #1440). Those older heads do not validate this stack. Existing design guidance/styles are retained. The master-system PDF remains unavailable in current workspace/attachments and has not been consulted.

Next: persisted stage creator/ownership bindings for restart recovery, bounded protected integrity checks for those records, complete cleanup inventory and historical/alias/state-owner coverage. Keep destructive cleanup gated.
