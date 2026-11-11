## Native render admission observation — local 0.56.140

Cleanup now observes preview/export admission before validation, workspace/database reads and worker registration. Transition-export tokens follow blocking reads and remain held through worker handoff, including when callers disappear.

Other native work, persisted recovery state and complete ownership stay outstanding; recycling and undo remain disabled. See [scope and evidence](LOCAL_CLEANUP_RENDER_ADMISSION_0_56_140.md).

## Preview cache-disposal observation — local 0.56.139

Preview jobs now observe generated-directory disposal through the final retained reference, including after worker exit. Unavailable accounting leaves the cache in place; best-effort disposal does not establish that it was removed.

Earlier admission, remaining lifetimes and complete ownership stay outstanding; recycling and undo remain disabled. See [scope and evidence](LOCAL_CLEANUP_PREVIEW_DISPOSAL_0_56_139.md).

## Native render-worker endpoints — local 0.56.138

Cleanup now requires idle native preview/export workers and an unchanged work epoch at both review endpoints. Tokens survive registry replacement, cancellation and terminal status until worker ownership exits.

Later work, other processes, cache disposal and complete ownership remain unresolved; recycling and undo stay disabled. See [scope and evidence](LOCAL_CLEANUP_RENDER_WORKERS_0_56_138.md).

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

## Safe cleanup transition-content inspection — local 0.56.102

Read-only transition base/head/revision inspection and verified-content candidates are implemented on local parent `f72e924`. No historical source folder, physical identity or current authorization is inferred from the immutable documents. This remains partial stage 2; changed earlier content, unresolved locations, unsaved state, aliases and companion/sidecar ownership remain outstanding. No destructive endpoint, publication or release is enabled. See [the local checkpoint](LOCAL_CLEANUP_TRANSITIONS_0_56_102.md).

## Safe cleanup legacy/settings recovery — local 0.56.101

Folder-owned single/multi legacy drafts and history, plus earlier workspace/collection settings, are now read-only inventory candidates on local parent `18566de`. Nullable legacy workspace ownership, unknown historical revisions and unresolved source locations remain explicit. The current/history scans share bounds and fresh-record comparison. This remains partial stage 2; no cleanup execution, publication or release is enabled. See [the local checkpoint](LOCAL_CLEANUP_LEGACY_0_56_101.md).

## Safe cleanup saved-reference candidates — local 0.56.100

Saved workspace-folder, manual-collection, workspace-project and earlier-save candidates are implemented locally on `c9a81d2`. Native reads preserve existing stores and source media; scanned-record changes force refresh. This is partial stage 2, with legacy/transition drafts, unsaved state, physical aliases and proven companion/sidecar ownership still outstanding. No cleanup execution is exposed. See [scope, evidence and next priorities](LOCAL_CLEANUP_IMPACT_0_56_100.md). Local-first development and deferred pre-V1 acceptance remain in force.

## Safe cleanup worker cancellation — local 0.56.99

Native cleanup cancellation and single-worker admission are implemented on local parent `8d3e691`. Pending requests, errors and window shutdown retain correct ownership; a cancelled worker keeps its slot until it exits. Physical-drive blocking remains a deferred acceptance concern, and the byte budget is unchanged. Complete read-only impact inventory remains the next stage-2 task. See [the local cancellation checkpoint](LOCAL_CLEANUP_CANCELLATION_0_56_99.md). No publication, baseline merge, installer or release is part of this increment.

## Safe cleanup review interface — local 0.56.98

Selected-original review, refresh/retry, exact response validation and workspace/folder/selection/snapshot ownership are implemented locally. Native missing fingerprints now report unverified without source reads. Complete impact inventory and native job cancellation remain incomplete in stage 2; no recycle/restore execution is exposed. See [local evidence, dependencies and next priorities](LOCAL_ROADMAP_CHECKPOINT_0_56_98.md). Hands-on acceptance remains deferred and release gates remain closed.

## Safe cleanup stage 1 — local 0.56.97

The read-only native review foundation is implemented, without enabling file movement. Next: complete reference/companion impact inventory and build the review UI; then implement journaled Windows recycle/restore with explicit confirmation and no permanent-delete fallback. See [the three-stage roadmap](RECYCLE_BIN_ROADMAP.md). Preserve the local-first workflow and deferred pre-V1 shell/installer/drive acceptance.

## Local waveform implementation — 0.56.96

Full selected-track cached waveforms are implemented on the consolidated 0.56.95 parent. The native/UI 120-second limit is removed within the existing two-hour project budget, with source pinning, admission rechecks, bounded streaming and native cancellation. See [local waveform evidence](WAVEFORM_CACHE.md). No push, installer or hands-on testing is part of this increment; manual acceptance remains deferred until closer to V1. Next separate feature: safe library Recycle Bin/undo design.

## Consolidated development candidate — 0.56.95

Library reliability/XMP safety, Phase J editor integration and the account-bound private vault now share one review branch. The merge preserves both native services, sidebar entry, recovery surfaces, styles and acceptance feature flags. Default release rendering/vault access remain gated.

Hands-on/live application testing is deferred until closer to V1 at the user's request. Development continues with automated tests, mocked browser checks and exact-head CI. Earlier separate-branch installer results are historical evidence, not combined-candidate release sign-off. See [the consolidation checkpoint and queue](CONSOLIDATION_0_56_95.md).

Earlier checkpoints below are historical and do not override the current queue/testing policy.

## November 3, 2026 — Active roadmap status (development, not release sign-off)

**Source of truth:** the active development branch (`feature/desktop-v0.1.0`) includes the fast/full Windows CI optimization merged as PR #14. The latest documented application checkpoint is **0.56.63**. Later editor changes remain in draft pull requests; do not label them shipped.

| Area | Current state | Next acceptance / milestone |
| --- | --- | --- |
| Core editing (A–D, Phase 6/7) | Shared photo/video hard-cut sequence, nondestructive clips, save/relink, continuous preview/export, global playback volume and appearance choices implemented | Real installed-Windows workflow and compatibility checks |
| Search + local AI (E/F) | Unified ranked search, local AI indexing and bounded sampled-video semantic search implemented experimentally | Real hardware/model quality, signed Preview channel checks |
| Library scale (G) | Grid/list virtualization and bounded caches implemented | **Defer the 10,000-media stress test to pre-1.0** |
| Maps (H) | GPS, location grouping and zoom-aware clustering implemented | Real HEIC/MOV/Live samples and installed Windows map acceptance |
| Social editor (I) | Social presets, timed titles, audio import/mixing, waveform excerpts and seek already present through 0.56.63 | Land and manually accept the next editor integration |
| Draft editor integration | [PR #15](https://github.com/MieleMadness/Open-Photo/pull/15): direct audio trim handles, video-only dip-to-black, editable duration, preview/export parity. Parent increments #1109–#1111 had green Windows workflows. The **reintegrated** PR #15 requires its own exact-head validation and installed-app QA | Validate fast CI, request full Windows CI, test trims, audio, preview/export, persistence, undo |
| Next isolated UX patch | [PR #16](https://github.com/MieleMadness/Open-Photo/pull/16): Previous/Next Cut timeline playhead navigation. Implemented on draft PR #15; not yet merged or independently CI-approved | Test buttons, shared preview playhead and edge cases |
| Music provider (J) | User-imported music is available; an external provider/licensing integration is **not** finished | Provider/legal/licensing decision before online music integration |
| Private vault (K) | Threat model and encryption/PIN workflow remain planned | Security design and review before implementation |
| Release gates | Installer and auto-update signing, full application/hardware checks and physical-drive error cases remain separate from fast PR validation | Signed Preview upgrade test, real Windows acceptance, then pre-1.0 scale/disk/drive gates |

**Active focus:** First finish and integrate PR #15's editor features on the current development baseline; then validate PR #16. Next practical Phase I improvements are precise cut/playhead behavior, smoother timeline interactions, preview/export fidelity and eventually true crossfades. Current dip-to-black is **video-only**, not a crossfade; music-provider integration and 10k-scale tests are not the active development task.

**CI policy:** Every normal PR runs fast frontend and native Rust tests. A PR labeled `full-windows-ci`, a manual workflow dispatch or a main-branch build runs the full Windows installer, export and installed-app lifecycle checks. Full mode was verified in #1116; the isolated CI optimization was verified in #1117 and merged in PR #14. These tests do not replace manual installed-Windows interaction testing.

---

## 0.56.63 — Waveform seeking on the editor playhead

Wire the actual sampled waveform to an accessible range input for click, drag and keyboard scrubbing, synchronized to project time. End at playhead remains the explicit non-destructive trim action. Long-form full-resolution waveforms, waveform caching and drag trim handles remain pending.

## 0.56.62 — Verified audio waveform excerpts

Introduced a source-verified 64-column audio peak measurement pipeline (up to 120-second excerpts), displayed directly beside audio-track trim controls. Source files are read-only and workspace permissions remain enforced. Longer clips show the first 120 seconds only. Future milestones: optimized full-length/cached waveforms, interactive trim handles, video transitions.

## 0.56.61 — Playhead-aligned audio trim controls

Added accessible, non-destructive audio placement and end-trim actions driven by the shared project playhead, with endpoint preview and unit tests. Waveform generation, direct drag gestures and transitions remain outstanding.

## 0.56.60 — Standalone audio verification and relink UX

Added a native standalone-WAV mixer regression test and a compact source-health/relink interface for imported music. Existing source binding and fingerprint protections remain enforced. Run CI and validate audio playback on Windows before marking standalone audio complete.

## 0.56.59 — Phase I standalone audio import and mixing

Integrated registered-workspace audio-only imports (MP3/WAV/FLAC/M4A), durable source bindings, audio-track editor selection and FFmpeg mixing. Native preview and export verify source fingerprints and audio metadata. CI and on-device playback validation remain prerequisites; waveform visualization and video transitions are next.

## 0.56.58 — Standalone audio source project model

Added optional independent source metadata to multi-media sequence documents and mirrored it in TypeScript. The full workspace import-and-bind pipeline and mixer remain pending; unbound audio-only sources are explicitly blocked from rendering.

## 0.56.57 — Source lifecycle integrity

Workspace removal now clears audio layers that refer to the removed source, preserving valid project persistence. Audio-only source binding/import, waveform editing and transitions remain open.

## 0.56.56 — Audio-only inspection groundwork

Native inspection now recognizes validated audio-only files without requiring video metadata. Next steps: workspace-owned audio asset bindings, save/load/relink, actual mixer input mapping, UI import and waveform display. No end-to-end audio-only import yet.

## 0.56.55 — Phase I audio source selection

Audio layering supports choosing a specific video source before insertion and safely adapting duration/fades on source changes. This is an incremental usability and integrity improvement to the 0.56.53 mixer; audio-only import and waveforms remain planned.

## 0.56.54 — Audio lane overview

Added editor audio placement bars synchronized to the project playhead. Audio processing is unchanged from the green 0.56.53 mixer; native audio-only import, waveform decoding and transitions still need implementation.

## 0.56.53 — Phase I layered audio (video sources)

Audio layers may reference verified video sources in the project and are composed with original timeline sound using FFmpeg. The inspector can place, trim, gain and fade those layers. Separate audio-only import, waveform views, transitions, and manual on-device export listening remain open.

## 0.56.52 — Audio-track schema foundation

Added compatible, strictly validated audio-track metadata to multi-media sequence documents with empty defaults for older projects and new projects. Rendering intentionally refuses nonempty track metadata until mixing can be implemented and tested; no misleading "audio supported" claims. Next: independent local audio import with verified file bindings, export/preview mixer, then waveform/fade editing and transitions.

## 0.56.51 — Title editing usability

Title insertion uses the current timeline playhead and explicitly distinguishes raw source from rendered project preview. No change to exported video rendering; this update remains subject to CI and Windows acceptance.

## 0.56.50 — Phase I titles implementation checkpoint

The shared editor now has timed title controls for full-project start/end and screen placement, saved via the existing validated local sequence schema. The normalized native sequence renderer draws them during preview and export, including the single-video-with-titles case. Font and filter support on the bundled Windows FFmpeg, actual output visuals, and installed Windows testing remain acceptance gates. Phase I audio, waveforms and transitions remain open.

## 0.56.49 — Design-engineering polish checkpoint

Applied the project's Emil Kowalski skill to the shared editor: inspector tab focus/hover and deliberately brief transitions, reduced-motion opt-out, and consistent CSS-owned safe-area guide styles. This is a targeted UI pass, not Phase I completion. Title compositing, audio and transitions remain pending.

## 0.56.48 — Phase I: timed-title schema foundation

Added serializable, validated timed titles to the shared project document with backward-compatible defaults and frontend validation. Native preview/export deliberately rejects populated title records until actual title compositing is implemented; this is a foundational increment, not a completed title feature. Next: implement matching native preview/export rendering and accessible title controls, then local audio and tested transitions.

## 0.56.47 — Phase I social framing guide

The shared editor adds an optional preview-only social safe-area frame, alongside 0.56.46's social output presets. This is a framing aid, **not** a rendered text effect or an exact platform UI safe-area guarantee. Titles, timed text, local audio waveforms/mixing and transitions still require end-to-end saved-project and native export support; Phase I remains in progress.

## 0.56.46 — Phase I started: social output presets

The shared editor now offers named social output canvases (16:9, 9:16, 4:5 and 1:1, plus 4K) using the existing persisted output dimensions and validated native export path. Unit tests cover supported even dimensions and unique presets.

**Phase I is not complete.** Remaining implementation: persist and render timed text overlays; safely import/mix local audio on the shared timeline with waveform and fades; preview/export-equivalent basic transitions; social safe-area guides and installed Windows media acceptance. These features require explicit schema migration and native preview/export synchronization and must not be described as shipping until both sides are implemented and verified. Phase J background music is still separate. The 10,000-item and Phase H real-media acceptance gates remain open.

## Current checkpoint — 0.56.45: Phase H implementation complete, acceptance open

Phase H now includes validated JPEG/TIFF/HEIC/HEIF and MOV/MP4 GPS discovery; zoom-dependent Web Mercator clustering; stable map selection, marker cycling and empty states; and photo/video and capture-year filters within the active workspace. The existing Windows Desktop Build 0.56.44 (#906) was green. The 0.56.45 build needs independent validation.

**H is feature-complete for the planned 0.x scope, not signed off for 1.0.** Test actual iPhone HEIC/MOV and Live Photo samples, malformed GPS, dateline/polar coordinates, map privacy/offline behavior and installed-Windows performance. The separate 10,000-item library gate remains mandatory before 1.0, not waived. Next active feature milestone: Phase I text overlays and local audio. Phase J music follows audio; Phase K vault design precedes implementation.

Phase A–D core editing and app foundation: implemented, installed acceptance open. Phase E/F local search, People/OCR and video semantics: implemented experimentally; quality/hardware acceptance open. Phase G: virtualization, thumbnail limits, stale cancellation implemented; real 10,000-item acceptance open. Phase H: implemented, real media acceptance open. Phase I: photo clips implemented; text, local audio, transitions and social layouts remain. Phase J: music import/mixing remains. Phase K: threat model and encrypted vault remain. Signed Preview bootstrap and two-version installed upgrade remain release gates.

## 0.56.37 Phase H zoom-aware clustering

Photo location markers now group in viewport-scale buckets and redraw on zoom changes. Individual photos remain selectable from groups. HEIC/MOV GPS parsing and installed map acceptance remain follow-up work. The real Windows test with 10,000+ items remains a mandatory pre-1.0 acceptance gate.

## 0.56.36 Phase H overlapping-location checkpoint

Photos whose GPS coordinates round to the same approximately metre-scale location use one marker; repeated clicks browse individual photos, with regression coverage. Map-wide clustering and HEIC/MOV extraction remain separate work. Pre-1.0 acceptance still includes real 10k+ Windows library testing.

## 0.56.35 Phase H kickoff — GPS correctness

Phase G source optimizations are checkpointed; user-deferred real-world Windows testing with 10,000+ items is a **required pre-1.0 acceptance gate**, documented in [PRE_1_0_ACCEPTANCE.md](PRE_1_0_ACCEPTANCE.md). Phase H begins with validated map markers and signed/boundary coordinate regression tests. Next: GPS extraction edge cases, larger map marker sets, and media/date/workspace map filters.

# Development phases

## 0.56.34 Phase G deduplication checkpoint

Identical Library thumbnail requests now share one pending or active native decode. Subscribers may unmount independently and unneeded queued work is discarded. Installed 10k+ Windows library acceptance remains open.\n\n## 0.56.33 Phase G preview memory checkpoint

Library preview caching now enforces both an 80-item and a conservative 24 MiB in-memory data URL budget, using LRU recency, with regression coverage. Real 10k+ installed Windows acceptance remains outstanding.\n\n## 0.56.32 Phase G scroll reset checkpoint

Cancel pending scroll frames when Library search, sorting, filtering or view changes reset the virtual viewport. A lifecycle regression now waits for coalesced frame updates. The 0.56.31 frontend CI failure is addressed.\n\n## 0.56.31 Phase G scroll scheduling checkpoint

Grid and list scrolling coalesce virtual-window updates to the latest animation frame, reducing unnecessary React renders during rapid scroll input. Installed large-library acceptance remains outstanding.\n\n## 0.56.30 Phase G virtualization regression checkpoint

Both grid and list virtual windows use a common helper with 10k-row boundary tests. Installed large-library scroll and memory profiling remain outstanding.\n\n## 0.56.29 Phase G list virtualization checkpoint

List mode now renders only viewport-near rows with stable geometry, building on grid virtualization and bounded thumbnail requests. Full large-library profiling and installed acceptance remain.\n\n## 0.56.28 Phase G thumbnail queue checkpoint

Library still/video previews now use a bounded three-request queue, stale queued-item skipping, and an 80-item cache keyed by freshness and thumbnail size. HEIC retains its separate image pipeline. More performance/virtualization acceptance remains.\n\n## 0.56.27 Phase G viewport checkpoint

Library grid virtualization now measures the actual scroll viewport height instead of assuming 700px, while retaining overscan. Further Phase G work remains: thumbnail queueing, list virtualization, large-workspace profiling, and stale-work cancellation.\n\n## 0.56.26 filmstrip scheduling checkpoint

Actual timeline frames now use a shared two-request queue and a short resize/zoom debounce. Obsolete queued jobs are skipped; in-flight native extraction remains bounded and validated.\n\n## 0.56.25 adaptive filmstrip checkpoint

The timeline requests 1–8 representative frames based on clip width, including when zoom changes. Native frame work stays bounded and cached; installed Windows acceptance is still required. The 0.56.24 Rust formatting check is also corrected.\n\n## 0.56.24 timeline filmstrip checkpoint

Real timeline filmstrips sample four distinct timestamps within each trimmed video interval. Native frame extraction reuses validated bounded cached poster infrastructure; preview failures fall back to the source poster. Larger adaptive filmstrips and installed performance checks remain follow-up work.\n\n## 0.56.23 implementation checkpoint

Automatic AI indexing/counters/failures/folder policy (R2), viewer width/zoom/Live controls (R3), fullscreen library filmstrip (R4), and bounded video semantic indexing/search (F) are implemented locally and tested. Signed Preview selection/publication code (R0) is prepared, but signing/bootstrap and a genuine two-version upgrade remain unverified. This source update is pushed for manual review; no release publication is included. See [handoff](LOCAL_HANDOFF_0_56_23.md). The older 0.56.22 descriptions below are historical checkpoints.

Remaining order: installed short-media AI/viewer acceptance and signed upgrade gate; G large-library work; H maps; remaining I text/audio/transitions; J music. Vault R5/R6 remains separately gated on a security/storage design, and is not implemented. Long-form work remains in 1.x and physical-drive checks before v1.0.


Baseline: 0.56.34 source update (latest release baseline 0.56.22). This supersedes conflicting future direction in the older feedback roadmap. Keep the current working library; do not add a dashboard redesign.

## October 30 feedback — implementation checkpoint

0.56.22 implements the focused browsing/search batch: compact Library, Edits navigation, manual Sync with saved-index restoration, independent folder/collection List/Tiles preferences, relocated cleanup/manual AI tools, automatic debounced search and corrected media labels. R2 automatic indexing/counters/exclusions, R3–R4 viewers, R5–R6 vault and R0 signed Preview distribution remain planned. See the [detailed checkpoint](AI_VIEWER_VAULT_ROADMAP.md#implementation-checkpoint--05622).

Collections also gains a remembered **List / Tiles** switch, separate from Browse folders and Library. R0 adds a separate signed **Preview** update channel so future preview releases upgrade the app in place without uninstalling. The existing disabled/major-only updater may require one final signed bootstrap installation. Preserve Stable policy and app data; verify a real signed two-version upgrade before claiming the channel works. No publishing is authorized by this planning update.

Browse folders in Folders & Workspaces gains a remembered **List / Tiles** choice, with the same folder actions in either view and no automatic Sync on switching.

Latest navigation/sync decisions: add **Edits** to the left navigation as the shared editor dashboard entry. Remove Auto sync, including periodic and watcher-triggered reconciliation; use a manual **Sync** button. Restore saved library snapshots on startup. AI still automatically processes known eligible media when enabled, and new changes become eligible after explicit folder import/manual Sync. These navigation/manual-sync changes are implemented in 0.56.22.

Latest Library refinement: remove the permanent Open video editor button, search tips and Search and library tools section; place search where thumbnail zoom currently sits, and place thumbnail zoom immediately above the grid on the right. Move duplicate/similar review to Folders & Workspaces → Library cleanup. Automatic AI indexing is controlled in the AI dashboard, including per-folder **Don't index / Index folder** controls; these do not remove folders from Library. Keep the media grid high and content-focused. See R1/R2 in the linked plan for details.

Before the next feature expansion, follow [AI, viewer and vault roadmap](AI_VIEWER_VAULT_ROADMAP.md): R1 automatic search/layout/media labels; R2 automatic AI indexing with durable counters and inspectable failures; R3 details width, taller padded previews, wheel zoom and simplified Live image playback; R4 fullscreen viewer with hideable library filmstrip; R5–R6 reviewed encrypted PIN vault opened through three clicks on the version. Only the focused R1 browsing/search subset is implemented in 0.56.22; the other groups remain planned. Phase F supplies video semantic coverage to the shared indexing coordinator; keep the remaining F–J work and deferred acceptance gates.

| Phase | Deliverable | Status |
| --- | --- | --- |
| A | Design-system audit and conventions | Documented in DESIGN_SYSTEM_AUDIT.md and DESIGN.md |
| B | Hard-cut timeline: selection, reorder, trim, split, delete/ripple, playhead/zoom, durations, transactional undo/autosave | Implemented for video and supported photo clips; installed GUI acceptance remains |
| C | One workspace-owned project model/editor for one or many assets; legacy migration/recovery/relink | Shared editor, workspace storage/migration/recovery implemented in 0.56.7 |
| D | Assembled preview and validated combined MP4/H.264 export, then project-independent export presets | Continuous output/presets implemented in 0.56.8; installed GUI acceptance remains |
| E | Ranked unified discovery with match reasons and media/timestamp identity | Implemented in 0.56.11; installed GUI/AI quality acceptance remains |
| F | Bounded local video frame sampling, deduplication, embeddings, matching timestamps | Implemented in 0.56.23; installed AI/quality acceptance remains |
| G | Virtualized/lazy results, bounded thumbnail work, stale-work cancellation, scroll/memory checks | Implemented; installed 10k acceptance remains |
| H | Clustered map discovery, counts/empty states, safe phone-media GPS extraction and filters | Implemented; real-media acceptance remains |
| I | Photos, text, local audio, simple tested transitions and social layouts after hard cuts stabilize | Photo clips implemented in 0.56.21; text/music/transitions remain |
| J | Import-your-own music first; provider-neutral source/license/attribution metadata | Planned |
| K | Private encrypted vault with PIN, version triple-click entry, lock/recovery and index isolation | Planned — R5 security/storage design precedes R6 implementation |

## Architecture decisions

Timeline edits operate on ordered clip instances and rational source times. Their commands do not depend on where files or drafts are stored. A split/reorder/trim/delete is one undoable project transaction; original audio stays with its clip.

Projects are owned by the workspace. Local verified bindings resolve each asset within that workspace's registered roots; portable documents carry relative references and fingerprints. Legacy drafts are copied into the shared model, without trusting imported absolute paths or keeping a second editor.

The initial track is gapless: Delete and Ripple delete both close the removed interval. A future gap/track representation needs a versioned migration and tested silence/black semantics. Stable asset/clip identities and separate source versus timeline time leave room for photos, overlays, transitions, and additional audio tracks.

Preview and export must compile from the same sequence. A playlist of independent HTML players is not evidence of continuous output. Presets resolve into an output specification separately from edit decisions. Continue using staged, validated, no-overwrite publication and source revalidation.

## Delivery gate

Every pushed functional patch increments the patch version and updates the npm/Cargo/Tauri versions, changelog, README, milestone/roadmap and relevant user instructions. Run frontend tests, TypeScript/build, native formatting/lint/tests, and inspect the resulting GitHub workflow. Use short fixtures; keep long-form and physical-drive failure gates explicitly deferred.

## 0.56.6 implementation checkpoint

The first timeline increment implements ordered clips, rational trims/splits, drag and button reorder, ripple deletion, repeated instances, playhead/zoom/durations, undo/redo, empty-timeline persistence, and revision-safe autosave. This is a partial B milestone. The player remains an explicitly labeled original-source preview. Next: workspace-owned persistence and the shared editor, then one compiled sequence for preview and export. Photo clips join that editor after continuous hard-cut output is stable.

The workspace dropdown belongs at the top left. There is no separate Video Projects navigation tab. Library selection should create one continuous editing project; one clip and many clips ultimately enter the same workflow.

Validation for 0.56.6 before push: 97 frontend tests passed; TypeScript and production build passed (existing bundle-size warnings remain); native formatting, warnings-as-errors lint, and 115 Rust tests passed, with 6 explicitly ignored acceptance modes. Rendered fixtures passed light/dark and 1220×780 / 800×580 checks, actual drag reorder, button reorder, undo, and persistent top-left workspace geometry. The timeline detector returned no findings. These checks do not claim assembled preview/export or mixed-photo playback. GitHub Actions must be checked against the pushed commit separately.

## 0.56.7 implementation checkpoint

Project ownership is now the workspace ID. The schema-v2 portable edit document is retained, while each asset’s verified source-folder binding is local metadata. Keeping ownership and local path resolution outside the portable document lets a project move without granting arbitrary file access. Native project actions read the registered roots from durable workspace settings. Missing roots affect source readiness, not project identity or edit availability.

Legacy v1/v2 drafts are copied once in one transaction, with migration provenance. Old documents and revisions remain unchanged. Unreadable drafts produce warnings rather than hiding valid projects. Autosave updates use optimistic revisions and backup the prior document/bindings together. Recovery creates a new project, keeps the current draft, and checks workspace/project/history/revision identity. The old single-video controller is removed. Both entry paths now use the same timeline, session, selected-clip inspector and output controls. One-clip preview/export uses an internal compatibility adapter to the proven rendering pipeline, reading the saved workspace revision and authorized source binding. This adapter stores no second draft and owns no editor state. Continuous multi-clip rendering is the next milestone.

Legacy migration also copies up to 20 previous saves per draft. Older revisions with no recorded date or revision keep that information unavailable; no historical dates are invented. Player trim markers update the selected timeline instance, and source-changing operations lock those markers until verification finishes. Reset selected clip restores its source interval/edits; Reset project canvas separately restores the default canvas.

Validation for 0.56.7 before push: 103 frontend tests passed; TypeScript and production build passed with the existing bundle-size warnings; native formatting, warnings-as-errors lint, and 122 Rust tests passed, with 6 explicitly ignored acceptance modes. Native cases include cross-folder short-video import/dedup/rollback, source fingerprints and workspace boundaries, legacy draft/history migration, revision-safe recovery, and resuming/relinking a matching one-source project. Browser fixtures passed shared-editor entry, multi-clip editing, recovery disclosure, light/dark, normal/minimum window geometry, drag/button reorder, and undo. The changed-UI detector returned no findings. GitHub Actions must be verified for this pushed commit separately. Multi-clip output remains gated.

## 0.56.8 implementation checkpoint

Continuous hard-cut preview/export and independent resolution presets are implemented. Both compile one immutable saved sequence, reusing source validation and edit preparation. Each source is decoded in turn into owned temporary parts; final video is stream-copied and audio is encoded once across the sequence. Cumulative frame allocation keeps timeline, preview and export aligned. The stage has one player owner and releases detached decoders. Current verified relinks survive recovery of older edits for the same original.

Short native fixtures cover mixed frame rates/shapes, order/trim, repeated assets, gain/mute/silence, delayed/multiple audio, preview/export agreement, landscape/portrait/square/4K, cancellation, no-space, changed-source and destination-race failures. No long-form footage is used. Photos, text/music/transitions remain in I, after E ranked discovery, F video indexing, G large-library work and H map improvements. Packaged GUI/hardware acceptance and the deferred physical-drive checks remain distinct from these automated checks.

Validation before push: 111 frontend tests in 21 files; TypeScript and production build; native formatting, warnings-as-errors lint, and 131 Rust tests (6 explicit acceptance modes ignored). Existing build chunk-size warnings remain. Real native-produced H.264/AAC preview played and sought in Edge through the assembled stage, with one video element, source restoration/cancellation, light/dark and 1220×780 / 800×580 no-overflow checks. Rendered review also corrected sub-second timeline sizing; StrictMode regression coverage protects ref reattachment from decoder cleanup. The changed-UI detector returned no findings. Pushed GitHub Actions must be verified for the exact commit separately.

## 0.56.10 accessibility checkpoint

0.56.10 completes a small presentation/accessibility follow-up: removal actions for smart collections, manual collections, and library-folder references now use the shared destructive treatment; the details close control has a tooltip; local AI progress is announced as status. These changes do not alter media files, project state, rendering, indexing, or export behavior.

## 0.56.9 UI polish checkpoint

This patch continues the documented design-system cleanup without changing timeline storage, rendering, search indexes, or native media behavior. Remaining main destinations use the shared page-heading structure; timeline commands keep their existing semantics while gaining consistent iconography, clearer selected/empty states, and a dedicated destructive treatment for ripple deletion. Original media remains untouched when a timeline clip is removed. Deeper ranked search, video semantic indexing, large-library optimization, and map metadata work remain separate Codex/native phases.

## 0.56.11 — Phase E unified search

Reviewed the newest 0.56.10 base before implementation; its page/timeline/accessibility polish is preserved. One Library query now combines metadata and native cached evidence through a shared ranked result model. Native providers are workspace-scoped and intersect current media metadata before limits. One query vector serves all roots for an explicitly submitted meaning search. Matches retain source/type/score/reasons and the future video timestamp contract. Request ownership prevents stale results and obsolete cancellation from changing newer work.

See [UNIFIED_SEARCH.md](UNIFIED_SEARCH.md) for user instructions, scoring, limits, local-only behavior and Phase F boundaries; [CODE_REVIEW_0_56_10.md](CODE_REVIEW_0_56_10.md) records the review findings. The earlier local mixed-photo/video follow-up is preserved separately while this requested Phase E increment is completed.

Local validation before push: 123 frontend tests in 23 files passed; TypeScript and production build passed with the existing bundle-size warnings. Native formatting, warnings-as-errors lint and 140 Rust tests passed, with 6 explicit acceptance modes ignored. Tests cover provider root/model/current-media scope, read-only Unicode/URI-safe SQLite attachment, cancellation ownership, stale responses, multi-field ranking, facets, match reasons, failure fallback and sort restoration. Rendered Edge fixtures passed combined tag/OCR/meaning results, named People, favorites/ratings, provider failure, and light/dark 1220×780 / 800×580 layouts without horizontal overflow. Changed-UI detection returned no findings. Pushed GitHub Actions and installed WebView2/AI-quality acceptance remain separate gates.

## 0.56.12 — Requested navigation and viewer refinement

Restore compact sidebar rows and green section labels, add persisted menu collapse/expand with top-left workspace selection, and shorten viewer actions. This is a focused usability patch; Phase F video semantic indexing and later phases remain pending.

## 0.56.13 — Desktop editor frame

The approved Clipchamp-inspired layout is implemented over the shared editing model: project bar, searchable media, preview, side inspector and persistent timeline. Follow-up sequence: timeline filmstrips/drag trimming, photo clips, full mixed-media acceptance, then audio/text/transitions according to the existing gates. No additional provider or codec is exposed.

## 0.56.14 — Focused timeline navigation

Adaptive ruler labels, source poster thumbnails, linked-audio labels and explicit before/after reordering are implemented. Real filmstrips, drag trim handles, adjustable pane splits and photos remain follow-up work.

## 0.56.15 — Timeline trim handles

Selected-clip drag trimming and keyboard nudges use the existing rational-time trim command, shared history and revision-safe autosave. Cancelled/stale drafts never publish edits. Next remain real filmstrips, adjustable pane splits and photo clips.

## 0.56.16 — Adjustable editor split

Preview/timeline resizing now has persistent app-level sizing, pointer/keyboard interaction, cancellation and viewport-aware limits. Project history and rendering are unchanged. Filmstrips and photo clips remain next.

## 0.56.20 — CI alignment

Remaining frontend tests were migrated from the removed numeric/player trim UI to the timeline-handle workflow introduced in 0.56.18. Runtime behavior is unchanged.

## 0.56.19 — Playback and appearance preferences

Video playback volume is now a persisted global preference shared by normal video playback and assembled project preview. Library video tiles and Live Photos gain lazy muted hover motion previews. Settings adds five stock accent palettes (Purple, Blue, Teal, Green, Rose) that reuse the existing semantic design tokens in light and dark themes. These changes are presentation/playback preferences only and do not alter project or export semantics.

## 0.56.18 — Timeline-first trimming and preview resizing

Editor trimming is now timeline-only: the selected clip's left/right handles are the source-of-truth UI and duplicate numeric/source-player trim controls are removed. The preview/timeline divider stays live during layout measurement, the preview resizes with the divider, and timeline zoom uses direct out/fit/in controls. Timeline clips show a filmstrip-style repeated poster using the existing bounded poster cache; true sampled frames remain a future native enhancement. Crop controls are surfaced by default in the Clip inspector.

## 0.56.17 — Inspector task clarity

Clip editing and project canvas/export settings now have separate accessible tabs with direct Canvas access. Hidden panels retain drafts, and output validation reveals invalid clip fields. Filmstrips and photos remain follow-ups.


## 0.56.21 — Shared photo/video timeline

The existing typed-media work is now integrated with the newer timeline-only trimming, inspector tabs, native playback controls, persisted volume and accent themes. Photos have geometry and an explicit virtual duration, rather than fabricated video stream metadata. Schema 3 migrates v1/v2 video documents at the native boundary. Photos use the existing clip commands and durable session; no second editor was introduced. Continuous rendering normalizes one owned still at a time, with the same geometry filters, cumulative frame clock, cancellation, source verification and safe publication as video.

Local short-fixture coverage checks mixed and photo-only decode, frame allocation, orientation, alpha flattening, silent photo intervals, persistence/recovery/relink and source preservation. Browser fixtures cover duration/undo, original photo display, assembled playback and light/dark/minimum-window layout. Installed Windows interaction/listening acceptance remains separate. Next planned core phase is F (bounded local video semantic indexing); remaining I/J extensions follow in small patches. Long-form work stays deferred to 1.x, and physical-drive failure checks remain a pre-v1.0 gate.
