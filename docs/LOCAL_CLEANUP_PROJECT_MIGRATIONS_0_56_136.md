# Project migration metadata observation — local 0.56.136

Branch `feature/cleanup-project-migrations-0.56.136` stacks on `f1fac7b6961641793005946819e0bc8731390468`. Existing worktrees and the dependent local stack are preserved.

## Audit finding and implemented scope

`workspace_video_projects` can copy legacy single-asset projects and sequences into workspace-owned projects, preserving their earlier saves and recording `workspace_video_migrations`. The importer consults those mappings to avoid copying the same legacy draft again. Cleanup already inspected current/history documents, legacy documents and transition snapshots, but omitted this separate bookkeeping table. The renderer already observes project-list/migration requests through `workspaceProjects` and `trackProjectWork`; that request path is unchanged.

Cleanup now fingerprints the mapping table's four known fields: workspace, kind, legacy ID and copied-project ID. Both saved-reference passes include the records, even for removed workspaces or mappings without current source/target documents. No current project or legacy document is required to interpret the mapping as opaque metadata. No source/target path is looked up, constructed or opened from an ID; no new file-use candidate is added.

The observer uses only the existing read-only project connection and transaction. It never calls project database initialization, `migrate_legacy`, reconciliation or recovery. Table absence is explicitly recorded and reported as unavailable; creating/dropping an empty table differs from observed absence. Missing required columns, NULL/non-text fields, empty/control-containing or oversized IDs, unknown kinds and duplicate `(workspace, kind, legacy_id)` keys fail the advisory scan without modifying the table. Supported kinds are the writer's `single` and `sequence`. Distinct workspaces/kinds may reuse a legacy ID; several mappings may share a target without asserting target consistency or ownership.

Each ID is limited to **120 UTF-8 bytes**. SQL gates extraction at **368 raw bytes per row** (three IDs plus the longest kind), and at most **1001 rows** are requested so exceeding the shared **1000-record** ceiling fails. Records also consume the shared **8 MiB** metadata/fingerprint budget, including JSON encoding/escaping; the existing **256-candidate** limit is unchanged. Ordering follows logical source mapping keys, so physical reinsertion order alone does not change the fingerprint. Cancellation remains cooperative between bounded reads and fingerprint operations.

These limits bound metadata extracted into the scanner, not whole-database I/O or elapsed time.

All mapping IDs and values stay private to the local fingerprint. The renderer receives generic limits explaining that migration mappings do not establish media paths, source/range ownership, selected-file usage, source/target availability or historical continuity. An ID resembling a selected path is still an opaque ID. `impact.complete` remains false, and a zero candidate count does not mean that an original is unused.

## Remaining limits and next work

This observes four supported metadata columns, not unknown future fields, project-copy relationships, source/target existence, authorization, original folder locations or historical identity. Endpoint comparisons cannot detect every reverted/later change and do not lock all state stores, background actors, windows or processes. Waveform source/range ownership, remaining project/recovery owners, physical aliases, companions and execution policy remain outstanding.

Recycling, undo, destructive cleanup and automatic restart recovery remain disabled. Installer and installed/physical acceptance remain deferred near V1 without weakening release gates. Next: continue auditing remaining persisted project/recovery fields and work lifetimes, then ownership/alias coverage before destructive implementation.

## Verification and publication

Local verification passed:

- **13 new native migration cases** (12 metadata cases and one read-only store-adapter case), all included in the **238 passing cleanup-related native tests**. The separate legacy-copy regression also passed, preserving both legacy formats and their migration-once behavior: **239 distinct native cases** verified.
- **260 focused frontend tests** across three files: cleanup review 193, saved-state guard 52 and video sequences 15. One new renderer case displays private migration limits without inventing file-use candidates.
- TypeScript, production build, all-target Clippy with warnings denied, combined `private-vault,phase-j-preview` compilation and Rust formatting passed. The build retains the existing large-chunk advisory. Versions are aligned at 0.56.136.
- All **68 original mixed-worktree preservation hashes** match; these cover preserved development files, not a user-media hash inventory. Old C: native-target/temp/frontend-dist directories remain absent.

The initial new test assertion crossed a private Rust field boundary; it now inspects the serialized report. The default-symbol single-job test build then hit LLVM's out-of-memory limit. Tests completed with `--jobs 1 --config 'profile.test.package.open-photo.debug=0'`, disabling debug information only for Open-Photo's test package through a command-line override. Dependency caches, system paging settings and repository build profiles were not changed. The completed build exposed two fixture mistakes (missing required workspace settings and an incorrect zero-reference baseline); both were corrected before the final green runs. Diagnostic logs are retained.

Full frontend/native suites were not repeated for this focused metadata-adapter increment. Renderer checks use DOM tests with mocked IPC; no new browser, installed or physical-input acceptance was performed. Native fixtures use disposable synthetic databases and source bytes; user media/XMP are not test inputs. Generated build/cache/temp output reuses `D:/ChatGPT Files/Open Photo Generated Files/2026-11-09`; frontend build is `frontend-build-0.56.136`. Prior unavailable F: output is untouched. The UI retains existing design behavior, with no new styling, animation or execution controls.

Evidence is retained outside the checkout in `audit-output/cleanup-project-migrations-{native-targeted,native-cleanup,native-copy,frontend-targeted,typescript,build,clippy,features,format}.log`, the diagnostic `native-{first,memory,fixture}-attempt.log` files and `audit-output/cleanup-project-migrations-preservation.json`. The local handoff records the exact commit and storage paths.

No push, PR, new remote CI, merge or release is part of this checkpoint. Last remote inspection remains 0.56.104: intentionally unmerged drafts [#122](https://github.com/MieleMadness/Open-Photo/pull/122) (`7b9fa55`; full CI #1437 succeeded), [#123](https://github.com/MieleMadness/Open-Photo/pull/123) (`c4b1860`; full #1439 succeeded) and [#124](https://github.com/MieleMadness/Open-Photo/pull/124) (`ede53f1`; fast #1440 succeeded, installer skipped). Those historical heads do not validate this local stack. The master-system PDF remains unavailable in current workspace/attachments and has not been consulted.
