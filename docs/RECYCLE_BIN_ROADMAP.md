## Blocked evidence, companions and cache ownership — local, unreleased

Cleanup now separates evidence it could not collect from its standing limits. Each review has a `blocked` field and a list of `blockers` with a stable code and a plain message, such as `people_store_unreadable`. An optional store that does not exist is only a limit. One that is locked, damaged, empty or unreadable is a blocker. A missing or unreadable settings store or library index still stops the review, with a message that says which case applies.

Same-folder companions are listed by file name: Live Photo pairs under the Library's own pairing rule, RAW and JPEG pairs, AAE files, and an XMP sidecar whose owner is unclear because several files share its name. One pass examines at most 50,000 directory entries; a larger inventory is a blocker. Companions are never opened for reading, selected or changed. Before returning, the review checks the companions and its media-index rows again, and any change requires a new review.

Preview cache pruning now removes only files with generated names. Old video-preview folders are removed only when all their contents are recognised and the process that made them has ended.

Libraries of normal size can now be reviewed; see the scan bounds under Stage 2. A review is refused while this app runs a preview, export, vault import or AI indexing.

A selected original is matched under its given path, its resolved location (which replaces a substituted or mapped drive) and its short name. Letter case is ignored for accented letters too. Other hard links are listed as related files. Recycling one name leaves the others working, so references to them are not checked. If the list cannot be proved complete, the review is blocked with `hard_links_incomplete`. This includes network folders and files with more than 64 links.

### Working with large-library indexing (#159, #160)

- **Every saved store gets a page check.** The first pass runs SQLite's page check on the settings, the library index and each AI and project store up to 16 GiB. A larger store ends the review with a message. Before, stores above 32 MiB were not checked, and damage could hide a reference without a blocker.
- **Skipped files** from **Cancel remaining** are listed as indexing work with the state "skipped". An unknown state still ends the review.
- **Saved pauses** name a workspace and never a file, so the review does not read or compare them, and says so. Pausing or resuming the active workspace still requires a new review, because indexing changed. Damage in that table blocks the whole AI work store.
- **Stopping counts as running.** After Pause or Cancel, a review waits until the worker has left.
- **Sync** no longer writes unchanged files, so a Sync without changes never disturbs a review. A changed, moved or removed row of a selected file requires a new review.
- **Moved and copied photos** can reuse a saved search vector. Each path keeps its own record and is listed only for that path. The record of the old path stays saved.

Going back to a version from before pauses (checked with the queries of `d4ddebc`):

| Saved data | In the older version | After updating again |
| --- | --- | --- |
| Finished results | Kept, not repeated | Kept, not repeated |
| Pause | Ignored: indexing starts again | Still paused |
| Skipped files | Counted as waiting, never processed until the file or model changes | Still skipped. **Index skipped files** works |
| Cleanup review | Refuses while one skipped file is saved, and for any library above its 1,000 records | Works |
| Moved or copied photos | Recognized again | Reused |
| Folders above 40,000 files | Sync no longer updates them | Updated by the next Sync |
| Folders above 100,000 files | Also shown only in part, and indexing stops with an error | Complete |
| The two new indexes | Kept up to date by SQLite | Used as they are |

### How large a library fits

| Per file | Rows | One folder of 250,000 files | Limit |
| --- | ---: | ---: | ---: |
| Photo without faces | 9 | 2,250,000 | 5,000,000 |
| Photo with two named faces | 13 | 3,250,000 | 5,000,000 |
| Photo with five named faces | 19 | 4,750,000 | 5,000,000 |
| Video of 48 seconds or more | 51 | 12,750,000 | 5,000,000 |

A photo has three indexing jobs, and one result and one source version for each of the three searches. Each named face adds two rows. A second workspace with the same folder adds three rows for each photo, and results of the older search model add two. So a review works for about 550,000 photos without faces, 380,000 with two faces each, or 98,000 long videos. Larger libraries are refused with a message, never reviewed in part. Measured with generated records and long paths, 250,000 photos with five faces each hold about 3.3 GiB of saved data, so the row limit is reached long before the 16 GiB limit.

The limit of 256 listed references is reached much sooner. An indexed photo uses 10, plus two for each named face, and a long video uses 52. Twenty photos with one face each fit. With two faces each, 18 fit. Four long videos fit. The message asks for a smaller selection.

### Limits that remain

- Nothing locks other processes. A second Open Photo process, a sync client or another editor can change a file or a store after the check. Two scans and held file handles detect many changes during a review, never after it.
- References saved through a different mapped drive than the selected path, and partly shortened paths, are not resolved.
- While the originals are read, a Sync that has changes to save waits, and fails after five seconds. Sync again after the review. This matters for large videos, because a review can read up to 64 GiB.
- Indexing started by hand, such as rescanning one photo for People, is not held back. If it saves something between the two passes, the review asks to be repeated.
- Hard-link names are listed once. A rename of another link later in the same review is not detected.

### Receipts

A review returns no receipt, and its job ID gives no right to change a file. An execution step (#131) must issue its own. Such a receipt must name each file with its content hash, size, file identity and link count, the library snapshot it was checked against, and the files the person confirmed. It must expire after a short time, work once, be valid only in the process that issued it, and never be saved. Every check must be repeated with the file held open directly before the move. Any blocker or difference ends the operation without moving anything.

Recycling and undo remain disabled.

## Native render admission observation — local 0.56.140

Cleanup now observes preview/export admission before validation, workspace/database reads and worker registration. Transition-export tokens follow blocking reads and remain held through worker handoff, including when callers disappear.

Other native work, persisted recovery state and complete ownership stay outstanding; recycling and undo remain disabled. See [scope and evidence](LOCAL_CLEANUP_RENDER_ADMISSION_0_56_140.md).

## Preview cache-disposal observation — local 0.56.139

Preview jobs now observe generated-directory disposal through the final retained reference, including after worker exit. Unavailable accounting leaves the cache in place; best-effort disposal does not establish that it was removed.

Earlier admission, remaining lifetimes and complete ownership stay outstanding; recycling and undo remain disabled. See [scope and evidence](LOCAL_CLEANUP_PREVIEW_DISPOSAL_0_56_139.md).

## Native render-worker endpoints — local 0.56.138

Cleanup now requires idle native preview/export workers and an unchanged work epoch at both review endpoints. Tokens survive registry replacement, cancellation and terminal status until worker ownership exits.

Later work, other processes, cache disposal and complete ownership remain unresolved; recycling and undo stay disabled. See [scope and evidence](LOCAL_CLEANUP_RENDER_WORKERS_0_56_138.md).

# Safe library cleanup — local 0.56.140

## Editor action work observation — local 0.56.137

Sequence/crossfade action runners and direct crossfade-copy IPC now participate in cleanup's pending-work and stale-report guards, retaining observation across chooser replies and unmounts.

Background preview/export worker exit, remaining state/ownership and aliases require further work; recycling and undo stay disabled. See [scope and evidence](LOCAL_CLEANUP_EDITOR_ACTIONS_0_56_137.md).

## Project migration metadata observation — local 0.56.136

Private legacy-to-workspace migration records now participate in both cleanup metadata passes. Unsupported/ambiguous records fail without repair, and source/target existence or file usage is not inferred from opaque IDs.

Remaining project/recovery state, ownership, aliases and execution policy stay outstanding; recycling and undo remain disabled. See [scope and evidence](LOCAL_CLEANUP_PROJECT_MIGRATIONS_0_56_136.md).

## Read-only waveform cache observation — local 0.56.135

Existing waveform peak-cache records now participate in cleanup's bounded read-only endpoint checks. Unknown, busy or linked state fails review without repair, pruning or lease creation; selected-source continuity checks remain required.

This observes supported cache metadata only. Source/range ownership, remaining owners, aliases and execution policy are incomplete; recycling/undo stay disabled. See [scope and evidence](LOCAL_CLEANUP_WAVEFORM_CACHE_0_56_135.md).

## Waveform work observation — local 0.56.134

Cleanup now observes waveform reservation, measurement and cancellation requests through response exit, including after unmount or source replacement. Cancellation acknowledgement cannot release an outstanding measurement, and retries retain separate job ownership.

The cache-owner audit identified that ordinary cache APIs can create or prune entries. Cache-file inventory still needs a dedicated read-only observer; ownership, aliases and execution policy remain unresolved. Recycling and undo remain disabled. See [scope and evidence](LOCAL_CLEANUP_WAVEFORM_WORK_0_56_134.md).

## Smart-filter state observation — local 0.56.133

Cleanup now fingerprints current and retained smart-filter criteria and includes their writes in save/staleness guards. Rule creation/removal queues validated intent before UI publication; mounting the App preserves existing versioned rule settings.

Rules contain criteria, not saved member paths. Their names/IDs remain private and no file-use or ownership candidate is invented. Remaining cache/project/recovery owners, work lifetimes and aliases stay outstanding; recycling and undo remain disabled. See [scope and evidence](LOCAL_CLEANUP_SMART_RULES_0_56_133.md).

## People work and legacy-name observation — local 0.56.132

Cleanup now observes foreground People grouping and naming through their queued work, native responses and compatibility saves. Renderer-local ordering and scope checks prevent stale follow-ups and older foreground grouping from reimporting a name after a later rename. Opening the App preserves existing name preferences.

Current and retained legacy name preferences now participate in private metadata fingerprints and cleanup save guards. Their opaque IDs are not mapped to media owners. Background/cross-process work, remaining owners and aliases stay outstanding; recycling and undo remain disabled. See [scope and evidence](LOCAL_CLEANUP_PEOPLE_WORK_0_56_132.md).

## Saved face/person cache inventory — local 0.56.131

Cleanup review now inspects saved face index records, embeddings, people, assignments and source-version bindings in both read-only passes. It follows exact saved model/vector keys to selected cached paths and discloses unmapped or dangling assignments without inventing owners.

Person names and biometric payloads remain private to the local fingerprint. These are library-wide cache candidates, not current identity or usable-result guarantees. Legacy People preferences/work tracking, remaining owners and aliases stay outstanding; recycling and undo remain disabled. See [scope and evidence](LOCAL_CLEANUP_PEOPLE_CACHE_0_56_131.md).

## Saved text-recognition cache inventory — local 0.56.130

Cleanup review now inspects saved OCR results and source-version bindings in both read-only metadata passes. Recognized text and region contents stay private to the local fingerprint; the dialog shows library-wide saved-cache candidates without claiming current results or ownership.

Bounded region/text validation preserves empty results and pixel-coordinate regions, rejects malformed records, and uses separate OCR binding IDs. Face/person stores, aliases and execution policy remain outstanding. Recycling and undo stay disabled. See [scope and evidence](LOCAL_CLEANUP_OCR_CACHE_0_56_130.md).

## Saved video-search cache inventory — local 0.56.129

Cleanup review now includes saved video-search index records, published frames and intermediate frame work in both read-only cache observations. Each frame/sample remains a separate library-wide path candidate; samples without embeddings are retained without claiming an active worker or current usable result.

Metadata and bounded embedding bytes share the existing scan limits and remain private to the local fingerprint. OCR and people-result stores, alias coverage and execution policy remain outstanding. Recycling and undo stay disabled. See [scope and evidence](LOCAL_CLEANUP_VIDEO_CACHE_0_56_129.md).

## Saved image-search cache inventory — local 0.56.128

Cleanup review now opens the existing image-search cache read-only and includes saved embeddings and published/staged source-version bindings in both freshness passes. These are library-wide lexical candidates; no workspace ownership, current result availability or physical identity is inferred.

Embedding bytes stay within the shared scan budget and are fingerprinted locally. Candidate responses omit vectors, model keys and source versions. Video frame rows/staging, OCR and people results remain unchecked; recycling and undo remain disabled. See [scope and evidence](LOCAL_CLEANUP_IMAGE_CACHE_0_56_128.md).

## Saved local AI work inventory — local 0.56.127

Cleanup review now checks the existing AI work database read-only for saved indexing jobs and folder exclusions. It includes those records in both freshness passes and shows their recorded workspace ownership without claiming current results, live-worker state or media ownership.

AI configuration, exclusion and retry requests now remain observed until their responses exit, including after unmount. Ordinary report polling stays separate. AI preference changes also participate in stale-review protection. No models or cached recognition results are opened by the cleanup scan. See [scope and evidence](LOCAL_CLEANUP_AI_WORK_0_56_127.md).

## Ratings and preferred-copy inventory — local 0.56.126

Cleanup review now includes saved ratings, cleared ratings, preferred-copy choices and comparison membership, together with their retained settings history. These are library-wide saved path annotations; no workspace ownership, physical identity or permission to remove a file is inferred.

Queued rating/preferred-copy saves now participate in cleanup stability checks, and later changes hide or discard stale reports. The scan remains bounded and read-only; malformed or excessive metadata refuses the review without repairing or deleting records. See [scope and evidence](LOCAL_CLEANUP_LIBRARY_ANNOTATIONS_0_56_126.md).

## Preserved temporary-file save details — local 0.56.125

New XMP temporary-file attempts preserve their original save state, recovery filename and confirmation checksum alongside the existing intent digest. Inspection can check those details after later cancellation or restoration, independently of the current file observation. Conflicting intent blocks the staged-file open; older records remain explicitly unknown.

The additive migration never invents missing history. Cleanup freshness includes the new metadata, while consistency of saved data remains separate from historical ownership or permission to recover/delete files. See [scope and evidence](LOCAL_XMP_STAGE_HISTORY_0_56_125.md).

## Explicit temporary XMP checks — local 0.56.124

Saved XMP reviews now offer an explicit read-only check of recorded temporary files. The check retains protected source/folder handles, opens only recorded leaves relative to the retained parent, refuses detected aliases and competing writers, and compares bounded current bytes with the saved proposal.

Results describe the file observed during the check; historical ownership and recovery permission remain unproven. No files are applied, restored or deleted by this action. Reads are capped at 20 records and a 1 MiB staged-content budget, with explicit partial/unavailable results. See [scope and evidence](LOCAL_XMP_STAGE_INSPECTION_0_56_124.md).

## Creation-record cleanup inventory — local 0.56.123

Cleanup review now inventories the bounded XMP temporary-file creation journal and includes every valid record in its freshness check, including records unrelated to the selected files. Saved path candidates require a matching operation and workspace; missing or mismatched journal owners remain explicitly unresolved.

Each displayed record says that creation was recorded while the current file and ownership remain unchecked. The scan reads database metadata only, applies shared record/byte/candidate limits and rejects malformed or unsupported records. It never opens the recorded temporary file or enables recovery/deletion. See [scope and evidence](LOCAL_XMP_STAGE_INVENTORY_0_56_123.md).

## Durable staging creation journal — local 0.56.122

Each new XMP staging file now gets a committed creation record before candidate bytes are written or an existing sidecar is moved. Records bind the workspace/operation, strict stage name, creator and parent identities, intended candidate digest/length and reviewed intent digest. The creator handle remains open across the commit; publication starts only after fresh authorization and unchanged intent/creation-record checks.

Failed journal writes leave an empty stage and preserve the original. Retried saves append records; earlier attempts remain available for future recovery inspection. These are historical creation observations, not proof of current ownership after restart, completed contents or permission to delete. No new UI or destructive cleanup path is enabled. See [scope and evidence](LOCAL_XMP_STAGE_JOURNAL_0_56_122.md).

## Staging creator continuity — local 0.56.121

XMP publication now creates and reopens its new staging file relative to the retained parent-directory handle. A metadata-only creator handle remains alive while the writer closes and the immutable reader opens, keeping the created object identifiable across that handoff. Identity and exact candidate bytes still have to match before no-overwrite publication.

Recovery opens share the same bounded native I/O implementation while keeping their existing read/restore rights. No persisted stage ownership record, cleanup receipt or destructive endpoint is added. See [scope and evidence](LOCAL_XMP_STAGING_CREATOR_0_56_121.md).

## Handle-based staging metadata inventory — local 0.56.120

XMP staging observations now enumerate names, kinds and size metadata through the retained authorized parent-directory handle instead of resolving a directory pathname. The scan does not open staged contents or acquire staged-file sharing locks. Existing 4096-entry/20-match limits are retained, with an added 64-query metadata budget.

This protects the inventory’s directory scope without reading staged bytes or establishing creator identity, content integrity or ownership. Cleanup recovery/staging execution remains disabled. See [scope and evidence](LOCAL_XMP_HANDLE_STAGING_0_56_120.md).

## Parent-relative XMP recovery opens — local 0.56.119

Existing reviewed XMP recovery now opens the recorded backup leaf relative to its retained parent-directory handle. It no longer reconstructs an absolute recovery path for the open. Existing name/operation checks, no-follow behavior, protected sharing, identity/content verification and explicit restore consent remain in force.

This hardens the existing consent-driven recovery path; cleanup does not gain authority to open historical backups or execute removal. Staging ownership, complete cleanup inventory and execution serialization remain unresolved. See [scope and evidence](LOCAL_XMP_RELATIVE_RECOVERY_0_56_119.md).

## Bounded selected-parent observations — local 0.56.118

Cleanup now retains bounded metadata observations for selected originals’ intermediate and ancestor directories through both saved-reference passes. It rechecks those paths before returning results, so a stable original and root no longer hide a replaced parent directory. Parent opens request attributes-only access and share read/write/delete; no directory is enumerated and no extra content is read.

The read-only review now has 20-path/64-parent/128-directory ceilings and cancellation between path-metadata lookups. This observes endpoint identities without locking namespace bindings or excluding changes that are reverted between checkpoints. Stage 2 stays incomplete; recycling/undo stays disabled. See [scope and evidence](LOCAL_CLEANUP_PARENT_OBSERVATIONS_0_56_118.md).

## Selected-root observations and XMP folder identity — local 0.56.117

Cleanup now retains Windows handles for the current roots of verified selected originals through both saved-reference passes. It rejects late folder replacement even if the same original is moved back into its old path, and adds a separate candidate when a saved XMP folder identity matches an exact selected root. Recorded locations are never opened by the metadata scanner.

This supplies a prerequisite for future recovery-file checks, not complete parent-chain protection, historical identity continuity, source/sidecar ownership or access authorization. Stage 2 stays incomplete and recycling/undo stays disabled. See [scope and evidence](LOCAL_CLEANUP_XMP_ROOT_OBSERVATIONS_0_56_117.md).

## Retained source observations and XMP identity evidence — local 0.56.116

Cleanup now retains verified selected-source handles through both saved-reference passes and rechecks their paths and link counts before returning results. Recorded XMP identity-and-hash matches appear as separate candidates, alongside path and hash evidence. Equal-content copies do not receive identity evidence unless their recorded values also match; historical ID reuse remains explicitly unresolved.

This is transient source observation and stored-record comparison, not historical identity continuity, folder authorization, sidecar ownership or recovery/staging verification. Stage 2 remains incomplete; recycling/undo stays disabled. See [scope and evidence](LOCAL_CLEANUP_XMP_SOURCE_IDENTITIES_0_56_116.md).

## Recorded XMP source-hash candidates — local 0.56.115

Cleanup now compares recorded XMP source hashes with currently verified originals, independently of saved paths. A matching digest adds a separate candidate for pending, interrupted, completed or retained operations, including records owned by removed workspaces. Copies can match; this does not prove physical identity, original location or sidecar ownership.

The journal does not retain source byte length, so this is a digest-only candidate rather than a byte-count/content identity check. Recovery/staging ownership, live identities, changed earlier contents and historical paths remain unresolved. Stage 2 stays incomplete and recycling/undo stays disabled. See [scope and evidence](LOCAL_CLEANUP_XMP_SOURCE_HASHES_0_56_115.md).

# Safe library cleanup — local 0.56.114

## Recorded XMP folder coverage — local 0.56.114

Cleanup now inspects the separate saved XMP folder-binding table, shows matching recorded roots with their workspace ownership, and includes all binding records in fresh-snapshot comparisons. Recorded coverage is a candidate, not proof that a selected file is used, a folder still exists or access is authorized.

This completes metadata inspection of that table only. Live identities/access, recovery/staging file ownership, complete alias and historical-source coverage remain unresolved. Stage 2 stays incomplete; recycling/undo stays disabled. See [scope and evidence](LOCAL_CLEANUP_XMP_FOLDER_BINDINGS_0_56_114.md).

## Recorded XMP recovery/binding references — local 0.56.113

Cleanup now includes recorded XMP recovery filenames, source/folder/sidecar identities and source/decision hashes in its bounded journal fingerprint. Unsafe or cross-operation recovery names and inconsistent recovery references fail the read-only review. Legacy missing fields remain explicitly unchecked rather than being migrated or invented.

Actual recovery/staging file inspection, physical identities/ownership, the separate folder-binding table and complete companion coverage remain unresolved. Stage 2 stays incomplete and recycling/undo stays disabled. See [scope and evidence](LOCAL_CLEANUP_XMP_BINDING_RECORDS_0_56_113.md).

## Stored XMP snapshot byte integrity — local 0.56.112

Cleanup now checks stored XMP original/proposal bytes against their saved SHA-256 hashes within the existing inventory budgets. Both matching and nonmatching journal rows are checked, and their bytes enter the fresh-snapshot comparison. Damaged, inconsistent or oversized records fail the advisory review without changing them.

XML semantics/authenticity, folder identities, staging/recovery file ownership and complete alias/historical coverage remain unresolved. Stage 2 stays incomplete; recycling/undo stays disabled. See [scope and evidence](LOCAL_CLEANUP_XMP_SNAPSHOT_HASHES_0_56_112.md).

## Saved XMP journal path candidates — local 0.56.111

Cleanup now lists saved XMP journal path candidates for selected originals, including pending proposals, interrupted/completed operations and retained decisions in other or removed workspaces. These are lexical path references, not verified XML, physical identity or sidecar ownership.

The scanner shares existing limits and two-pass metadata comparison; proposal XML integrity, staging/folder bindings and complete companion/reference coverage remain outside this increment. Stage 2 stays incomplete and recycling/undo stays disabled. See [scope and evidence](LOCAL_CLEANUP_XMP_JOURNAL_PATHS_0_56_111.md).

## XMP review/recovery work observation — local 0.56.110

Open XMP proposal/recovery reviews now invalidate cleanup results and block checks. Page, saved-record and snapshot reads, plus apply/restore/keep/cancel requests, remain observed until their responses exit, including after navigation or unmount. Closing an idle review releases only its review-intent blocker; it does not decide, cancel or alter a proposal.

This is current-renderer observation, not persisted XMP journal inventory or cross-process serialization. Unopened proposals/recovery records, other metadata owners, historical paths, unselected aliases and companion ownership remain incomplete. Stage 2 stays incomplete and recycling/undo stays disabled. See [scope and evidence](LOCAL_CLEANUP_XMP_REVIEW_WORK_0_56_110.md).

## Library inline tag intent and pending batches — local 0.56.109

Retained nonempty Library tag input now participates in cleanup invalidation. Clear tag input releases only that buffer's blocker; a confirmed metadata batch remains observed until its response exits. Older completion cannot clear a newer selection, and existing workspace-generation checks retain ownership. Cleanup never applies, retries or discards metadata.

This covers the Library Add / merge workflow only. Other metadata/state owners, persisted XMP review/recovery records, historical locations, unselected aliases and companion ownership remain incomplete. Stage 2 is not complete; recycling/undo stays disabled. See [scope and evidence](LOCAL_CLEANUP_INLINE_TAG_INTENT_0_56_109.md).

## Organizational form intent and submission guard — local 0.56.108

Open TaskForms now participate in current-renderer cleanup invalidation, even before input changes. Each form retains its own unfinished-intent token; returned asynchronous submission work remains observed after external unmount until completion. Late callbacks do not affect replacement forms. Failed forms retain values for explicit retry, and cleanup requires a fresh explicit check after resolution.

This does not inventory every organizational setting, inline metadata field, detached callback or other window/process. Historical locations, unselected physical aliases and companion ownership remain outstanding. Stage 2 stays incomplete; recycling/undo stays disabled. See [scope and evidence](LOCAL_CLEANUP_ORGANIZATIONAL_FORMS_0_56_108.md).

## Audio/title editor draft coverage — local 0.56.107

Audio numeric controls, title timing and title text now participate in current-renderer cleanup invalidation. Empty/invalid numeric values remain visible with feedback instead of being ignored or saved as zero. Valid edits commit on blur/Enter; title Escape/external replacement and component unmount release their own observation tokens. Other unfinished fields remain blocked independently.

This expands registered editor coverage only. Organizational/cross-window state, historical locations/earlier content, unselected physical aliases and companion ownership remain outstanding. Stage 2 stays incomplete and recycling/undo stays disabled. See [scope and evidence](LOCAL_EDITOR_TRACK_DRAFTS_0_56_107.md).

## Selected physical-alias groups — local 0.56.106

Read-only cleanup now groups current selected entries sharing observed physical identity while retaining their verified handles together and rechecking paths/link counts. The dialog shows other selected paths and library folders; saved-reference counts remain per path. Frontend validation rejects foreign, overlapping, duplicate or noncurrent groups.

This maps aliases only within the existing 20-file selection. Unselected aliases/reference coverage, historical locations, companion ownership and unobserved state remain outstanding. Stage 2 stays incomplete; recycling/undo stays disabled. See [scope and evidence](LOCAL_CLEANUP_SELECTED_ALIASES_0_56_106.md).

## Cleanup source continuity and hard-link warnings — local 0.56.105

Cleanup compares held-handle and freshly opened path identities around its existing bounded hash read, including link counts. Equal-content path replacements during the read and changes to observed hard links cannot publish a stable result. Current originals with multiple links show unresolved-alias warnings. Identity failure prevents verification rather than falling back to timestamps.

These are transient observations only: aliases are not located or mapped to references, no identity is persisted, and a replacement before/after the observation remains outside its continuity claim. Historical locations, physical alias inventory, companion ownership and unobserved state remain outstanding. Stage 2 stays incomplete and recycling/undo stays disabled. See [scope and evidence](LOCAL_CLEANUP_SOURCE_IDENTITY_0_56_105.md).

## Cleanup observes numeric drafts and trim gestures — local 0.56.104

Shared numeric editor fields and audio trim gestures now participate in current-window cleanup invalidation. Unfinished/invalid fields remain blocked while hidden; restoring, committing, replacing or unmounting a field releases its own token. Gesture cancellation/commit releases its token without changing trim history semantics. A draft epoch survives resolution so late reports cannot become current again; explicit refresh is required.

Other field types and windows/processes, historical locations, physical aliases and companion ownership remain unresolved. Stage 2 stays incomplete; no recycling/undo is enabled. See [scope and evidence](LOCAL_CLEANUP_EDITOR_DRAFTS_0_56_104.md).

## Cleanup saved-state guard — local 0.56.103

Current-window workspace/collection save intent and registered project/editor work now invalidate cleanup reports. Relevant settings failures and pending/failed project work block checks; in-flight work stays observed after discard/release until its response exits. Cleanup waits only for existing settings writes and never flushes/retries/discards projects. A fresh review requires an explicit check.

Unregistered field drafts, other windows/processes, historical locations/changed earlier content, physical aliases and companion ownership remain outstanding. Stage 2 remains incomplete; recycling and undo stay disabled. See [scope and evidence](LOCAL_CLEANUP_SAVED_STATE_0_56_103.md).

## 1. Read-only review foundation (implemented locally)

`review_library_recycle` accepts a saved workspace ID and 1–20 selected `(root, path, expected_source_version)` entries. Native saved workspace membership and exact index rows admit candidates. Existing settings and index databases open read-only; review never creates/migrates stores, reconciles the index, or changes source files. A read transaction keeps index rows consistent throughout the review; saved workspace roots are reopened and compared before delivery.

As of 0.56.99, callers first obtain a native job ID with `start_library_recycle_review`, then submit it with the review. This is single-use worker ownership, never a recycle receipt or file-access grant. Exactly one reservation/worker is admitted before blocking work is enqueued; additional requests fail for explicit retry instead of accumulating. Unclaimed reservations expire after 30 seconds. Cancellation keeps a claimed slot occupied until its worker exits, preventing overlapping source reads even when a drive call is slow.

Each result distinguishes `current`, `changed`, `unavailable` and `unverified`. Current means the indexed content/timestamp fingerprint matched during this advisory read, not permission to move the file. Missing fingerprints, stale selections and same-size/same-timestamp content replacements cannot pass as current. Ordinary path components, supported media and vault exclusion are checked before/after reading. Content reads share a 256 MiB budget (plus one EOF probe byte); larger selections remain unverified. Failed reads exhaust the remaining budget conservatively. This bounds bytes, not physical-drive response time; slow/offline-drive acceptance remains deferred.

Live-image identifier matches are bounded to 100 candidates per item and explicitly marked incomplete if truncated. Both `name.xmp` and `name.ext.xmp`, including uppercase suffixes, are listed as candidates. Neither identifier matches nor filenames prove pairing or sidecar ownership. No related file is auto-selected, read as a sidecar, modified or moved. Reports now include saved-path usage candidates, while physical aliases, unscanned draft formats and unindexed companions remain outstanding.

There is no execution endpoint, recycle token, delete button or undo promise in this increment. Reports can become stale and must never be used as a future execution grant. The existing original-media read-only behavior and UI safety copy remain accurate.

## 2. Review UI (implemented locally) and complete impact inventory (next)

- Implemented: **Review cleanup…** in the selected-media toolbar, followed by an explicit **Check selected files**. The native dialog shows exact selected-original counts, all four statuses and preserved related candidates, with refresh/retry and separate Sync guidance. Existing focus/keyboard boundaries and light/dark tokens are reused. Folder-reference removal and unavailable Windows Recycle Bin execution are distinguished. The UI always discloses incomplete inventory; matching a fingerprint never indicates safe removal.
- Implemented in 0.56.100: candidate references from all saved workspace roots, manual collections, `workspace_video_projects` and `workspace_video_history`, including project audio bindings and removed-workspace records. The dialog shows per-original counts, names, workspace labels and saved revisions. All reports remain explicitly incomplete; zero candidates never means unused. Stored path matching is lexical, ASCII case-insensitive and separator/verbatim-prefix aware; it does not open candidate paths or prove physical identity.
- Implemented in 0.56.101: legacy `projects`/`project_history`, `video_sequences`/`video_sequence_history`, and `user_data_history` entries for workspace/collection settings. Legacy records remain folder-owned, not assigned to a workspace. Earlier settings retain recorded names. Older legacy history without revision columns is inspected without migration or fabricated revisions. Orphan-history source folders remain unresolved; history with a parent uses only the parent's currently saved root, not a proven original historical location.
- Implemented in 0.56.102: read-only transition base/head/revision inspection using the native schema/record/timing validators. Immutable base-document hashes and referenced identities are checked, including nonmatching records. Current/saved transition revisions and retained base documents become content candidates only for originals whose native result is `current`, using exact byte count and SHA-256. Current pointers identify stored draft heads, not live editor state or source access. No current workspace/project binding is assigned to an old source snapshot.
- Outstanding: complete transition location/identity coverage, changed earlier file versions, unsaved editor/organizational state, unresolved original historical folders and orphan sources, physical hard-link/short-name/link aliases, proven Live-image pairing and sidecar ownership. Matching copied bytes is not physical identity; absent content matches do not rule out path use or earlier content. Fail closed for incomplete, unavailable, ambiguous or changed inventories before any future execution. Never infer safety from duplicate similarity or “Mark to keep.”
- Implemented: invalidate the dialog on workspace/folder ownership, Sync generation, selection/fingerprint or snapshot changes; discard late replies after close/unmount. Reject malformed, duplicate, foreign or partial reports and wait for saved native workspace settings before checks. Selection lookup stays linear rather than doing one library scan per selected file.
- Implemented in 0.56.99: cancel on dialog close/unmount or scope changes, before/after pending settings and reservation replies, between bounded fingerprint-read chunks, originals/related checks and final delivery. Native window close/destruction cancels the current job. Errors and unwinding release worker ownership; stale IDs cannot claim or cancel newer jobs. Cancellation is cooperative: a currently blocked OS call must return before the worker can stop, and a new job remains blocked until then.
- Implemented reference-scan bounds: at most 1000 saved project/history/settings-recovery/transition/folder-binding/exclusion rows combined, including transition head pointers; 256 reference candidates; 1000 workspace entries; 5000 saved folder references; and 50,000 collection/rating/comparison paths combined across current/earlier settings. Each of two snapshot passes accepts at most 8 MiB of settings/encoded record payloads and at most 2 MiB per bounded project/history/XMP row; current annotation settings use the same 2 MiB cap, while current workspace/collection settings retain the remaining overall budget. AI job/exclusion rows use a 16 KiB cap. Tables that grow with the library or with tag saves (AI jobs, search, text and People caches, XMP operations and creation records) have their own limits: 5,000,000 rows and 16 GiB per pass. Every row is still validated and fingerprinted, one at a time, and only candidates for the selected files are kept. Existing project/transition parsers retain their smaller document limits. SQLite may perform additional internal reads to measure data; these are allocation/work limits, not a disk-I/O or physical-drive timeout guarantee. Missing stores/tables, orphan legacy histories, missing transition heads and unbound sources remain explicit limitations. Partial/unsupported transition schemas, damaged bases/revisions, dangling heads and oversized data fail without partial success. Fresh scans must match the first scanned-record fingerprint across all inspected formats.
- Outstanding: complete the remaining impact inventory and define larger-file/deep-review scheduling before lifting budgets. A review covers at most 20 files and reads at most 64 GiB of originals. It refuses to start while a preview, export, vault import or AI indexing is running, and fails if one ran in between. Other app processes are not covered. Stage 2 is not complete, and there is no destructive execution path.

## 3. Windows Recycle Bin execution and recoverable undo (not implemented)

- Use Windows shell recycle-only operations, with permanent deletion forbidden and no fallback to `remove_file`, app-private trash or cross-volume copies. Verify that the volume supports recoverable recycling; refuse unsupported/network/removable cases until proven safe. Never execute based on a renderer-supplied path or stale review.
- Issue short-lived native review receipts only after complete inventory; require explicit confirmation of concrete files. Reopen native stores and pin/check exact content and physical identities immediately before each operation. Serialize against imports, Sync, sidecar writers, previews/exports and active edits. Resolve the handle-sharing transition to the shell operation explicitly; a path-only check followed by an unlocked shell call is insufficient.
- Persist an operation journal before changes. Record exact per-file shell outcomes and recoverable item identity before updating the index. Handle partial success, cancellation, crash recovery and stale roots without pretending all selected files moved. Preserve ratings, collections and project references for recovery.
- Undo must restore the exact recycled item to its original location without overwriting an occupied path. Missing/emptied/externally restored items need actionable per-file results. Retain the journal until reconciliation completes; never promise Windows Explorer undo history as app-owned recovery.
- Add disposable synthetic fixtures for preview/execution tampering, identity races, unsupported volumes, sidecars/Live pairs, partial shell failure, restart recovery and occupied restore destinations. Actual shell/installer/drive acceptance remains a pre-V1 gate, separate from unit tests. Do not exercise user media to validate this feature.

## Local validation

0.56.127 passed 723 full native tests (9 ignored), including 99 focused cleanup-impact cases and one read-only AI-store adapter check, with 11 new native cases. The full frontend suite passed 722 tests across 86 files, with 31 new cases; 208 focused cases passed. TypeScript/build, warnings-denied Clippy, combined-feature compilation, formatting and mocked light/dark/narrow rendering passed. The rendering fixture uses dispatched clicks after startup work settles; physical/installed acceptance is still deferred. All 68 original mixed-worktree hashes match; generated output remains on D:. Saved AI jobs/exclusions and AI mutation requests now participate in bounded inventory/stability, while cached results, background-worker serialization and complete ownership coverage remain unresolved. See [the saved AI-work checkpoint](LOCAL_CLEANUP_AI_WORK_0_56_127.md).

0.56.126 passed 712 full native tests (9 ignored), including 89 focused cleanup-impact checks and 10 new annotation cases. The full frontend suite passed 691 tests across 86 files, with 29 new cases; 185 focused cases passed. TypeScript/build, warnings-denied Clippy, combined-feature compilation, formatting and mocked light/dark/narrow layouts passed. All 68 original mixed-worktree hashes match; generated output remains on D:. Current/earlier ratings and preferred-copy/comparison metadata now participate in bounded inventory and stale-report protection without inferred workspace ownership or removal permission. See [the saved annotation checkpoint](LOCAL_CLEANUP_LIBRARY_ANNOTATIONS_0_56_126.md).

0.56.125 passed 702 full native tests (9 ignored), including 180 focused XMP checks (1 opt-in case ignored) and 12 new saved-intent cases. The full frontend suite passed 662 tests across 86 files, with 7 new cases; 196 focused cases passed. TypeScript/build, warnings-denied Clippy, combined-feature compilation, formatting and mocked light/dark/narrow layouts passed. All 68 original mixed-worktree hashes match; generated output remains on D:. New attempts retain their original intent fields; legacy rows remain unknown and a conflict blocks the staged-file open. Neither consistency nor current byte matches establish historical ownership. See [the saved creation-intent checkpoint](LOCAL_XMP_STAGE_HISTORY_0_56_125.md).

0.56.124 passed 690 full native tests (9 ignored), including 97 focused transaction/recovery cases (1 opt-in case ignored) and 11 new protected-inspection cases. The full frontend suite passed 655 tests across 86 files, with 23 new cases; 189 focused cases passed. TypeScript/build, warnings-denied Clippy, combined-feature compilation, formatting and mocked light/dark/narrow layout checks passed. All 68 original mixed-worktree hashes match; generated output remains on D:. Explicit stage observations do not prove historical ownership or authorize cleanup. See [the protected temporary-file inspection checkpoint](LOCAL_XMP_STAGE_INSPECTION_0_56_124.md).

0.56.123 passed 679 full native tests (9 ignored), including 77 focused cleanup-impact checks and 11 new creation-record fixtures. The full frontend suite passed 632 tests across 85 files, with 20 new creation-record cases. TypeScript/build, warnings-denied Clippy, combined-feature compilation, formatting and mocked light/dark/narrow layout checks passed. All 68 original mixed-worktree hashes match; generated output remains on D:. Creation metadata now participates in cleanup freshness, while protected staged-file content/ownership inspection remains incomplete. See [the creation-record inventory checkpoint](LOCAL_XMP_STAGE_INVENTORY_0_56_123.md).

0.56.122 passed 668 full native tests (9 ignored), 86 focused transaction/recovery cases (1 opt-in case ignored), and 146 focused frontend recovery/cleanup checks. Nine new native tests cover durable creation observations, real commit failure, journal/authority mutation, legacy blockers, retries and migration; existing process-exit matrices now include the new commit boundary. TypeScript/build, warnings-denied Clippy, combined-feature compilation and formatting passed. Frontend production code is unchanged, so full frontend/browser reruns were not repeated. All 68 original mixed-worktree hashes match; generated output remains on D:. Cleanup still needs bounded inventory/fingerprinting of the creation table. See [the durable creation checkpoint](LOCAL_XMP_STAGE_JOURNAL_0_56_122.md).

0.56.121 passed 659 full native tests (9 ignored), 77 focused transaction/recovery cases (1 opt-in case ignored), and 146 focused frontend recovery/cleanup checks. The increment adds 8 native creator-continuity/refusal cases. TypeScript/build, warnings-denied Clippy, combined-feature compilation, formatting and mocked rendered compatibility passed. Frontend production code is unchanged, so its full suite was not repeated. All 68 original mixed-worktree hashes match; generated build/cache/profile output remains on D:. See [the staging creator checkpoint](LOCAL_XMP_STAGING_CREATOR_0_56_121.md).

0.56.120 passed 651 full native tests (9 ignored), a final 24 staging-focused cases (1 opt-in case ignored), and 146 focused frontend recovery/cleanup checks. The increment adds 10 native handle/decoder fixtures. TypeScript/build, warnings-denied Clippy, combined-feature compilation, formatting and mocked rendered compatibility passed. Frontend production code is unchanged, so its full suite was not repeated. All 68 original hashes match; generated build/cache/profile output remains on D:. See [the handle-based staging checkpoint](LOCAL_XMP_HANDLE_STAGING_0_56_120.md).

0.56.119 passed 641 full native tests (9 ignored), including 69 targeted XMP transaction/recovery cases (1 opt-in case ignored) and 7 new relative-open fixtures, plus 146 focused frontend recovery/cleanup cases. TypeScript/build, warnings-denied Clippy, combined-feature compilation, formatting and mocked rendered compatibility passed. Frontend production code is unchanged; no full frontend rerun was requested. All 68 original hashes match and generated output remains on D:. See [the parent-relative recovery checkpoint](LOCAL_XMP_RELATIVE_RECOVERY_0_56_119.md).

0.56.118 passed 634 full native tests (9 ignored), 126 focused cleanup cases and a final 17 parent-related recheck after lint simplification, plus 135 targeted frontend contract/recovery cases. TypeScript/build, warnings-denied Clippy, combined-feature compilation, formatting and mocked light/dark/narrow limit-layout compatibility passed. Frontend production code is unchanged, so the full frontend suite was not repeated. All 68 original hashes match; generated output remains on D:. See [the parent-observation checkpoint](LOCAL_CLEANUP_PARENT_OBSERVATIONS_0_56_118.md).

0.56.117 passed 612 frontend tests across 85 files, 625 full native tests (9 ignored), 135 focused frontend and 117 focused cleanup native cases, TypeScript/build, warnings-denied Clippy, combined-feature compilation and Rust formatting. Mocked light/dark/narrow root-identity caveats and existing safeguards passed. All 68 original hashes match; generated output remains on D:. See [the selected-root checkpoint](LOCAL_CLEANUP_XMP_ROOT_OBSERVATIONS_0_56_117.md).

0.56.116 passed 604 frontend tests across 85 files, 614 full native tests (9 opt-in/child modes ignored), 127 focused frontend and 106 focused cleanup native cases, TypeScript/build, warnings-denied Clippy, combined-feature compilation and Rust formatting. Synthetic light/dark/narrow identity/history caveat and existing safety guards passed. All 68 original hashes match; generated output uses D:. See [the retained-observation and identity checkpoint](LOCAL_CLEANUP_XMP_SOURCE_IDENTITIES_0_56_116.md).

0.56.115 passed 594 frontend tests across 85 files, 604 full native tests (9 ignored), 96 focused cleanup cases, TypeScript/build, Clippy and formatting. Mocked light/dark/narrow checks and all 68 preservation hashes passed. The initial feature check lost F: (os error 433); the user selected D: and the fresh offline combined-feature check passed there, along with a rebuilt frontend and focused browser-cache/layout check. Future generated output uses D:, with no large target recreated on C:. See [the source-hash checkpoint](LOCAL_CLEANUP_XMP_SOURCE_HASHES_0_56_115.md).

0.56.114 passed 584 frontend tests across 85 files, 598 full native tests (9 opt-in/child modes ignored), 90 focused cleanup cases, TypeScript/build, warnings-denied Clippy, combined feature compilation and Rust formatting. Mocked light/dark/narrow reference and compatibility checks passed. All 68 original mixed-worktree hashes remain unchanged; generated output uses F:. See [the folder-coverage checkpoint](LOCAL_CLEANUP_XMP_FOLDER_BINDINGS_0_56_114.md).

0.56.113 passed 592 full native tests (9 opt-in/child modes ignored), 84 focused cleanup cases, 103 targeted frontend contract/recovery tests, TypeScript/build, warnings-denied Clippy, combined feature compilation and Rust formatting. Frontend production code is unchanged; no full frontend rerun was requested. Mocked rendered compatibility passed; all 68 original mixed-worktree hashes remain unchanged and generated output uses F:. See [the recorded-binding checkpoint](LOCAL_CLEANUP_XMP_BINDING_RECORDS_0_56_113.md).

0.56.112 passed 586 full native tests (9 opt-in/child modes ignored), including 78 focused cleanup cases, 103 targeted frontend contract/recovery tests, TypeScript/build, warnings-denied Clippy, combined feature compilation and Rust formatting. Frontend production code is unchanged; no full frontend rerun was requested. Mocked light/dark/narrow compatibility checks passed. All 68 original mixed-worktree hashes remain unchanged; generated output uses F:. See [the stored-snapshot checkpoint](LOCAL_CLEANUP_XMP_SNAPSHOT_HASHES_0_56_112.md).

0.56.111 passed 579 frontend tests across 85 files and 581 full native tests (9 opt-in/child modes ignored), TypeScript/build, warnings-denied Clippy, combined feature compilation and Rust formatting. Mocked light/dark/narrow fixtures display saved XMP journal paths without implying XML/ownership verification. All 68 original mixed-worktree hashes remain unchanged; generated output uses F:. See [the journal-path checkpoint](LOCAL_CLEANUP_XMP_JOURNAL_PATHS_0_56_111.md).

0.56.110 passed 572 frontend tests across 85 files (61 focused), TypeScript/build, 66 targeted native cleanup tests and Rust formatting. Native functional code is unchanged; no full native/lint/feature rerun was requested. Synthetic fixtures cover the actual XMP review consent/binding and pending apply after unmount, with no actual metadata writes. All 68 original mixed-worktree hashes remain unchanged; generated output uses F:. See [the XMP-work checkpoint](LOCAL_CLEANUP_XMP_REVIEW_WORK_0_56_110.md).

0.56.109 passed 562 frontend tests across 84 files, TypeScript/build, 66 targeted native cleanup tests and Rust formatting. Native functional code is unchanged; no full native/lint/feature rerun was requested. Synthetic rendered checks cover the actual Library tag input/clear action and one mocked confirmed metadata batch, with no actual source/XMP writes or horizontal overflow. All 68 original mixed-worktree hashes remain unchanged; generated build/cache/temp output uses F:. See [the inline-tag checkpoint](LOCAL_CLEANUP_INLINE_TAG_INTENT_0_56_109.md).

0.56.108 passed 552 frontend tests across 83 files (120 focused), TypeScript/build, 66 targeted native cleanup tests and Rust formatting. No native functional code changed, so no full native/lint/feature rerun was requested. Synthetic light/dark/narrow fixtures cover actual pristine forms, pending submissions after external unmount, stale-result invalidation and explicit refresh. All 68 original mixed-worktree hashes remain unchanged; generated build/cache/temp output uses F:. See [the organizational-form checkpoint](LOCAL_CLEANUP_ORGANIZATIONAL_FORMS_0_56_108.md).

0.56.107 passed 541 frontend tests across 82 files, TypeScript/build, 66 targeted native cleanup tests and Rust formatting. Native functional code is unchanged, so no full native/lint/feature rerun was requested. Synthetic light/dark/narrow checks cover actual blank audio/title drafts, independent blockers and explicit refresh. All 68 original mixed-worktree hashes remain unchanged, and generated build/cache/temp output uses F:. See [the track-draft checkpoint](LOCAL_EDITOR_TRACK_DRAFTS_0_56_107.md).

0.56.106 passed 520 frontend tests across 81 files (90 focused), 66 targeted native cleanup tests and 574 full native tests (9 opt-in/child modes ignored), plus TypeScript/build, warnings-denied Clippy, combined feature compilation and Rust formatting. Synthetic light/dark/narrow alias/per-path-reference and cancellation/state fixtures passed; all 68 original mixed-worktree hashes remain unchanged. Groups cover selected current entries only; alias inventory remains incomplete. See [the selected-alias checkpoint](LOCAL_CLEANUP_SELECTED_ALIASES_0_56_106.md).

0.56.105 passed 503 frontend tests across 81 files, 60 focused native cleanup tests and 568 full native tests (9 opt-in/child modes ignored), plus TypeScript/build, warnings-denied Clippy and combined feature compilation. Synthetic light/dark/narrow warning/cancellation/state fixtures passed; all 68 original mixed-worktree hashes remain unchanged. Physical observations remain advisory and alias inventory incomplete. See [the source-identity checkpoint](LOCAL_CLEANUP_SOURCE_IDENTITY_0_56_105.md).

0.56.104 passed 502 frontend tests across 81 files (103 focused; 21 new), TypeScript/build, 51 targeted native cleanup tests and Rust formatting. Synthetic light/dark/narrow checks confirmed actual invalid-field blocking, stale-result removal and explicit refresh; all 68 original mixed-worktree hashes remain unchanged. Native functional code is unchanged and no full native/lint/feature rerun or remote CI was requested. See [the editor-draft checkpoint](LOCAL_CLEANUP_EDITOR_DRAFTS_0_56_104.md).

0.56.103 passed 481 frontend tests across 80 files (95 focused), 51 targeted native cleanup tests, TypeScript/build, warnings-denied Clippy, combined feature compilation and Rust formatting. Mocked-browser saved-state/cancellation checks passed in light/dark/narrow layouts; all 68 original mixed-worktree hashes remain unchanged. No full native rerun or remote CI was requested for this frontend increment. See [the saved-state checkpoint](LOCAL_CLEANUP_SAVED_STATE_0_56_103.md).

0.56.102 passed 464 frontend tests across 79 files (52 focused review/App cases) and 559 native tests (9 opt-in/child modes ignored), including 10 transition-inventory cases and native verified-content admission coverage. The admission case was rechecked after a test-only lint simplification. TypeScript/build, warnings-denied Clippy, formatting and combined feature compilation passed. Synthetic light/dark/narrow expanded-content and close/cancel/reopen checks passed without horizontal overflow; prior mixed-worktree hashes were preserved. See [the transition-content checkpoint](LOCAL_CLEANUP_TRANSITIONS_0_56_102.md).

0.56.101 passed 454 frontend tests across 79 files (42 focused review/App cases) and 548 native tests (9 opt-in/child modes ignored), including 8 new legacy/settings-recovery cases. TypeScript/build, warnings-denied Clippy, formatting and combined feature compilation passed. Synthetic light/dark/narrow expanded-history and close/cancel/reopen checks passed without horizontal overflow; all 68 pre-existing mixed-worktree files retained their hashes. See [the legacy/settings-recovery checkpoint](LOCAL_CLEANUP_LEGACY_0_56_101.md).

0.56.100 passed 449 frontend tests across 79 files, a final 37 focused review/App checks, and 540 native tests (9 opt-in/child modes ignored), including 12 impact-inventory cases. TypeScript/build, warnings-denied Clippy, formatting and combined acceptance-feature compilation passed. Synthetic light/dark/narrow fixtures checked expanded named references, incomplete/zero-count disclosure, close/cancel and fresh-request ownership without horizontal overflow. Prior mixed-worktree hashes were preserved. See [the saved-reference checkpoint](LOCAL_CLEANUP_IMPACT_0_56_100.md).

0.56.99 passed 439 frontend tests across 79 files and 528 native tests (9 opt-in/child modes ignored). The 27 focused frontend cases include reservation/cancellation races and transport failures; native job/source/review cases cover bounded admission, expiry, cancel/claim races and source preservation. TypeScript/build, warnings-denied Clippy, Rust formatting and combined acceptance-feature compilation passed. Synthetic light/dark/narrow rendered checks verified close/cancel, late-result rejection and a new request's independent ownership. See [the cancellation checkpoint](LOCAL_CLEANUP_CANCELLATION_0_56_99.md).

0.56.98 adds 15 frontend review cases plus an App-level cross-folder payload/safety regression; the full frontend suite passed 432 tests. The focused native cleanup suite passed 11 tests; the full native suite passed 517 with 9 opt-in/child modes ignored after rerunning Windows handle/link cases with normal local process access. TypeScript/build, formatting, warnings-denied Clippy and combined acceptance-feature compilation passed. Synthetic light/dark/minimum-window rendered fixtures passed with no horizontal overflow. Browser activation/Escape were dispatched events, not physical keyboard acceptance. See [the local checkpoint](LOCAL_ROADMAP_CHECKPOINT_0_56_98.md) for evidence and limitations.

The earlier 0.56.97 foundation passed 10 focused review tests and the full native suite (516 passed, 9 ignored). Clippy passed with warnings denied. TypeScript, the production build, combined `private-vault,phase-j-preview` compilation, Rust formatting, synchronized-version checks and original mixed-worktree preservation checks passed. The build retains the existing large-chunk advisory. No frontend behavior changed in that foundation increment, so the frontend suite and rendered browser fixtures from the waveform checkpoint were not repeated then.

No GitHub push, installer installation, live application testing, recycling or restoration is part of this local increment. The branch depends on waveform commit `1e64be8` / consolidated parent `ede53f1`; remote checks are required only at an authorized publication checkpoint.
