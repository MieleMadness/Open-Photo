# Local parent-relative XMP recovery opens — 0.56.119

Branch `feature/xmp-relative-recovery-0.56.119` stacks on `b68265a08acf29282631fe21938318b1cc6c7db8`. Existing worktrees and the local dependency stack remain preserved.

## Scope and native open

The existing XMP recovery-original reader previously validated its saved leaf name, reconstructed a pathname beside the current sidecar, then opened that absolute path. It now passes the validated leaf and the native Guard’s retained parent handle to NtCreateFile. The directory path is not resolved again for this recovery open. This applies both to advisory recovery snapshots and to acquisition of the existing owned restore handle; the caller still retains its protected directory/source context.

The helper accepts only positive operation IDs and the existing .openphoto-xmp-original-ID-PID.bak format with 1–20 ASCII PID digits. Absolute paths, separators, streams, NULs, cross-operation names and oversized PID values are rejected before opening anything. It rejects file/reparse parent handles, supplies a bounded counted Unicode name, uses FILE_OPEN (existing only), FILE_NON_DIRECTORY_FILE, FILE_OPEN_REPARSE_POINT and synchronous I/O. No create, overwrite, truncate or delete-on-close mode is used. NT errors become ordinary actionable Windows errors; a successful native handle is owned and closed by Rust.

Inspection requests FILE_GENERIC_READ. The existing explicitly confirmed restore path additionally requests DELETE, matching its prior access rights. Both retain FILE_SHARE_READ, excluding concurrent writers and external renames while the returned handle is held. No data-write access is requested. The Wdk_Foundation binding feature is enabled on the already pinned windows-sys dependency; there is no new downloaded dependency.

The API behavior was checked against [Microsoft’s NtCreateFile documentation](https://learn.microsoft.com/en-us/windows/win32/api/winternl/nf-winternl-ntcreatefile): RootDirectory supplies relative lookup; FILE_OPEN does not create or overwrite; synchronous I/O requires synchronize access, included in FILE_GENERIC_READ. The existing protected parent chain remains a required caller precondition, rather than being replaced by a standalone relative-open authorization grant.

## Preserved protections and remaining gaps

After opening, the existing caller still rejects links/reparse points/directories and multi-link originals, bounds bytes, checks the saved original identity and SHA-256, and derives verified status only when these agree. Source/folder bindings, source content checks, record integrity, snapshot consent, allowed operation states and missing-destination/no-overwrite restoration are unchanged. Other platforms retain unsupported recovery behavior.

This does not turn a filename, parent handle or stored ID into ownership or restore permission. It does not create a new command or bypass explicit restore consent. Original media, sidecars and journal/settings/index records are preserved by advisory reads. Existing restore actions remain confined to their original guarded path and are tested only with disposable synthetic originals here.

Cleanup still does not open recovery/staging contents based on its advisory inventory, and its shared metadata observations remain non-authorizing. Staging ownership, historical aliases, remaining state/process owners and complete cleanup execution protection remain outstanding. Recycling/undo and installed/physical-input/drive acceptance remain gated pre-V1.

## Verification

641 full native tests passed (9 opt-in/child modes ignored), including 69 targeted transaction/recovery cases (1 opt-in case ignored) and 7 new relative-open fixtures. The 146 focused frontend recovery/cleanup checks, TypeScript and production build passed; Vite retains the existing large-chunk advisory. Warnings-denied Clippy, combined private-vault/phase-j-preview compilation and Rust formatting passed. New disposable helper fixtures cover lookup through a retained parent after its old path is replaced, missing files/unsafe names, read-only data rights in both modes, preexisting writers, active read protection and release, invalid parent/directory leaves and junctions. Existing XMP transaction and crash/restore cases cover the actual integrated reader and no-overwrite recovery.

Synthetic light/dark/800×580 rendered compatibility passed without horizontal overflow. The fixture issued one mocked advisory review, not actual recovery I/O or physical-input acceptance. All 68 original mixed-worktree hashes match and old C: target/temp/dist folders remain absent. Evidence uses audit-output/xmp-relative-recovery-* and design-verification/xmp-relative-recovery-results.json.

Frontend production code and response/schema shapes are unchanged; use focused recovery/cleanup contract checks rather than rerunning the full frontend suite. Generated output uses D:/ChatGPT Files/Open Photo Generated Files/2026-11-09; prior unavailable F: output stays untouched. No push, PR, remote run, merge or release is part of this increment. Last remote inspection at 0.56.104 found intentionally unmerged drafts [#122](https://github.com/MieleMadness/Open-Photo/pull/122) (7b9fa55; successful #1437), [#123](https://github.com/MieleMadness/Open-Photo/pull/123) (c4b1860; successful #1439) and [#124](https://github.com/MieleMadness/Open-Photo/pull/124) (ede53f1; successful fast #1440). Those older heads do not validate this stack. Existing design guidance/styles are retained. The master-system PDF remains unavailable in current workspace/attachments and has not been consulted.

Next: bounded protected staging/recovery inventory with explicit ownership gaps, remaining state owners and historical/alias coverage. Keep destructive cleanup gated.
