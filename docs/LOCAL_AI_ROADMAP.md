## Bounded recognizer widths for OCR

Item 9 now passes wider crops through bounded input shapes supported by the pinned recognizer. The independent dense-text fixtures improved from 2/34 to 34/34 labeled terms. The historical OCR benchmark retained 25/26 and the earlier dense control improved from 10/13 to 11/13. Photographed-sign word fusion and small lettering remain the next quality targets. [Results](AI_QUALITY_0_56_166.md)

The distant-sign probe compared the full image with four and nine overlapping tiles. Nine tiles recovered one distant Campton label and took 2.38 seconds median on photos without text. The result leaves automatic tile recovery in evaluation. [Tile comparison](AI_QUALITY_0_56_166.md#december-5-2026--distant-sign-tile-comparison)

## Native People face resolution probe

Item 9 now uses the weak-box confirmation and recovery rule in the local People indexing candidate. The new detector policy makes older People results eligible for reindexing. The SFace embedding key stays compatible with retained boxes. Empty first passes and the cost of background recovery remain open. [Results and remaining acceptance](AI_FACE_RESOLUTION_PROBE.md)

## Wider OCR crops in local 0.56.166

Item 9 extends wide, thin OCR regions vertically while limiting the new margin near neighboring lines. The native comparison improved photographed-sign and dense-line recognition. Face box diagnostics isolated false positives for the next detector pass. [Quality evidence](AI_QUALITY_0_56_166.md)

## OCR word boundaries and People grouping in local 0.56.165

Item 9 corrected the pinned English recognizer's second space class and made automatic People grouping decline competing matches. Matched fixture runs verified the OCR improvement and exposed two photographed-sign errors and an extra face box for follow-up. [Quality evidence](AI_QUALITY_0_56_165.md)

## Workspace checks at AI publication in local 0.56.164

Roadmap item 7 checks the workspace policy revision at direct and manual photo-cache commits and at automatic People grouping commits. Inference and source checks occur before taking the final commit guard. [Scope and verification](AI_WORKSPACE_PUBLICATION_0_56_164.md)

## Generation-gated video AI staging in local 0.56.163

Roadmap item 7 now extends the final publication gate to intermediate video writes. Prepared staging transactions roll back when their generation is obsolete or busy, preserving compatible resumable frames. The direct/manual cache commits and People grouping review are next. [Scope and verification](VIDEO_AI_STAGE_FENCE_0_56_163.md)

## Current manual AI batch policy for local 0.56.162

Checklist item 6 pins the original workspace and rechecks durable authorization after admission. Policy reads are synchronized with in-process preference and exclusion updates. Individual exclusions apply before an image starts. Item 7 covers authorization at publication. [Scope and verification](AI_BATCH_POLICY_0_56_162.md)

## Manual AI batch cancellation for local 0.56.161

Checklist item 5 adds a cancellable native job ID to the Semantic, OCR and People batch commands. Cancellation covers both admission waits and later image units. Each admitted unit keeps its existing model and transaction ownership through completion. [Command contract and verification](AI_BATCH_CANCELLATION_0_56_161.md)

## Explicit ORT compute policy — local 0.56.160

Checklist item 4 sets OCR/People's shared session builder to one intra-op thread, one inter-op thread and sequential execution, retaining independent/non-spinning pools and provider selection. Gemma keeps its existing one-thread shipping policy. Verify the actual linked runtime and bundled synthetic inference; keep provider-owned/OpenMP work and installed throughput/utilization acceptance distinct. See [scope and evidence](AI_COMPUTE_POLICY_0_56_160.md).

Next: checklist item 5, explicit queued/manual-batch cancellation without releasing ownership during active native calls. Exclusion freshness and direct/manual publication remain items 6–7; representative quality, GPU/installed resource and final release gates remain open.

## Retained model-group bound — local 0.56.159

Checklist item 3 now implements one retained service-group slot shared by automatic photo/video indexing and all three manual AI batches. Foreground work keeps its separate existing inference admission, allowing one retained plus one foreground group in audited production paths. Waiting retained owners acquire residency before inference; generation cancellation and destruction ordering release the right owners. See [scope and verification](AI_RETAINED_RESIDENCY_0_56_159.md).

This bounds model-group count, not memory bytes or provider-managed resources. Queued/manual cancellation, exclusion freshness and remaining publication paths remain checklist items 5–7. Next is item 4: explicit active CPU/thread policy and its acceptance limits. Representative quality, GPU/installed resource validation and release gates remain open.

## Numbered execution and background model replacement — local 0.56.158

The [20-item execution checklist](ROADMAP_EXECUTION_CHECKLIST.md) now records forward progress separately from historical increments. Item 1 audits AI resource ownership; item 2 removes old/new background-worker overlap during service replacement, with failure/cancellation leaving an empty slot. Same-service reuse remains. See [scope and verification](AI_WORKER_REPLACEMENT_0_56_158.md).

Next: checklist item 3, retained-session lifetime/count policy across background, manual batches and foreground work. A single coordinator's replacement ordering does not cap all retained models or process memory. Active CPU policy and all representative/installed release gates remain open.

## Shared ORT idle-thread policy — local 0.56.157

Gemma/OCR/People builders now share a session-local policy disabling ORT intra/inter-op spinning, with independent pools so host global-pool settings cannot silently bypass it. Caller thread counts and providers are unchanged. The private native package advances to 0.1.1; the pure numeric core stays 0.1.0. See [scope and verification](AI_IDLE_POOL_0_56_157.md).

Next: retained-session lifetime/count/memory policy and aggregate active CPU/thread-pool acceptance before Offline native-adapter adoption. OCR/People thread counts, execution-provider/library-owned threads, manual-batch cancellation/exclusion freshness and separate grouping/staging writes remain under review. Representative 512/768 quality, GPU parity and installed release gates stay open.

## Per-image AI batch admission — local 0.56.156

Semantic/OCR/People batches now admit model/session/database startup separately, then reacquire a shared lower-priority slot per image through its cache commit. Registered foreground work takes priority at the next unit boundary. Sessions remain retained while waiting; this is not a session-memory cap or active-batch cancellation policy. See [scope and verification](BATCH_AI_ADMISSION_0_56_156.md).

Next: aggregate CPU/host thread-pool/session-memory policy before Offline native-adapter adoption. Review manual-batch cancellation/exclusion freshness, separate People grouping writes and intermediate video staging. Representative 512/768 quality, GPU parity and installed release gates remain open.

## Direct semantic command admission — local 0.56.155

Single-image embedding publication, photo similarity and legacy text search now join the shared foreground queue. Source checks, model work, ranking/cache reads and final direct cache commit remain within the worker-owned admission permit; IPC payloads and existing publication policy are unchanged. See [scope and verification](SEMANTIC_COMMAND_ADMISSION_0_56_155.md).

The subsequent 0.56.156 checkpoint adds per-image batch admission. Aggregate CPU/host thread-pool/session-memory policy remains next before Offline native-adapter adoption. Direct/manual publication remains outside background generation fencing. Separate People grouping/intermediate staging review, representative 512/768 quality and installed release gates remain open.

## One-shot AI command admission — local 0.56.154

Four one-shot inference commands now share foreground FIFO admission with workspace search and retain the inference slot inside their blocking worker through completion. Queued Rust future cancellation removes registration without starting work. Model loading/inference and returned payloads remain unchanged. See [scope and verification](DIRECT_AI_ADMISSION_0_56_154.md).

The subsequent 0.56.155 checkpoint admits direct semantic indexing, photo similarity and legacy text search. Batch scheduling and aggregate CPU/host thread-pool policy remain next before Offline native-adapter adoption. This does not create a process-wide budget across every command. Separate People grouping/intermediate staging review, representative 512/768 quality and installed release gates remain open.

## Cooperative OCR/People cancellation — local 0.56.153

Background OCR/People construction and processing now use cooperative generation callbacks around model-loading stages, detection and individual region/face operations. The shared item collector discards all pending results on invalidation and skips subsequent items; final publication fences remain unchanged. Full model hashing, active native calls and source reads remain non-preemptive. See [scope and verification](OCR_PEOPLE_CHECKPOINTS_0_56_153.md).

The subsequent 0.56.154 checkpoint admits four one-shot inference commands through the shared gate. Batch/direct-index and legacy-search admission plus aggregate CPU/host thread-pool policy remain next before Offline native-adapter adoption. Separate People grouping writes and intermediate video staging remain outside final-cache generation fences. Representative 512/768 quality and installed release gates stay open.

## Generation-fenced background People cache publication — local 0.56.152

Background face-cache commits now use the indexing generation for embeddings, index state and source ledger together. Refused commits roll back and leave work pending; reviewed identity/assignment tables and grouping operations are unchanged. See [scope and verification](PEOPLE_PUBLICATION_0_56_152.md).

The subsequent 0.56.153 checkpoint adds OCR/People model-loading/per-item cancellation. Direct/batch admission and aggregate CPU/host thread-pool policy remain next before Offline native-adapter adoption. Separate People grouping writes and intermediate video staging are outside these final-cache fences. Representative 512/768 quality and installed release gates remain open.

## Generation-fenced background OCR publication — local 0.56.151

Background OCR now gates its final text/regions/model-keys/source-ledger transaction under the indexing generation. Stale/busy control rolls it back and leaves pending work; source verification remains outside the control lock and direct/batch behavior stays unchanged. See [scope and verification](OCR_PUBLICATION_0_56_151.md).

The subsequent 0.56.152 checkpoint fences background People face-cache publication. Remaining direct/batch admission and OCR/People cancellation remain next. Aggregate CPU/host thread-pool policy, Offline native-adapter adoption, representative 512/768 quality and installed release gates remain open.

## Sampled-video Gemma cancellation — local 0.56.150

Video construction and frame inference now use generation-aware shared Gemma callbacks. A single fence drives admission, existing FFmpeg cancellation and final publication; checks also surround source/probe/decode/deduplication/staging work. Active graph calls and source hashing remain non-preemptive. See [scope and verification](VIDEO_GEMMA_CHECKPOINTS_0_56_150.md).

The subsequent 0.56.151 checkpoint fences background OCR publication. People publication and remaining direct/batch admission remain next, followed by aggregate CPU/host thread-pool policy before Offline native-adapter adoption. Intermediate video staging is still cooperatively checked rather than atomically generation-fenced. Representative 512/768 quality and installed release gates remain open.

## Generation-fenced sampled-video publication — local 0.56.149

Both final sampled-video cache-publication paths now admit their SQLite commit under the background indexing generation. Stale/busy control or commit failure rolls back searchable frames, video state, source-version ledger and staging cleanup together. Existing source checks stay outside the control lock; invisible staging remains resumable. See [scope and verification](VIDEO_PUBLICATION_0_56_149.md).

The subsequent 0.56.150 checkpoint connects video loader/inference cancellation. Remaining direct/batch/People/OCR admission/publication and aggregate CPU/host thread-pool policy remain next before Offline native-adapter adoption. Representative 512/768 quality and installed release gates remain open.

## Foreground Gemma search checkpoints — local 0.56.148

Workspace semantic search now connects request cancellation/replacement to shared query loading/read/graph callbacks, checks before semantic index lookup and retains its existing canceled response and permit ownership. Active ONNX calls and provider setup remain non-preemptive. See [scope and verification](GEMMA_SEARCH_CHECKPOINTS_0_56_148.md).

Next: review remaining direct/batch/video admission paths, settle aggregate CPU and host thread-pool policy, then integrate Offline through a pinned native adapter while preserving encrypted/index-space boundaries. Representative 512/768 retrieval quality, remaining publication fences and installed release gates stay open.

## Background Gemma generation checkpoints — local 0.56.147

Background photo indexing now uses shared loader/read/graph checkpoints with its existing generation fence, checks around decoding and retains transactional final publication. Active ONNX calls, decoding and source hashing remain non-preemptive. See [scope and evidence](GEMMA_GENERATION_CHECKPOINTS_0_56_147.md).

The subsequent 0.56.148 checkpoint extends cooperative cancellation to workspace foreground query. Other admission paths and aggregate CPU/host thread-pool policy remain next, followed by Offline's reviewed pinned native adapter. Direct/video/People/OCR publication review, representative 512/768 quality and installed release gates remain open.

## Shared native AI backend — local 0.56.146

Open Photo now consumes `miele-photo-ai-native` 0.1.0 for pinned bundle verification, tokenization and CPU inference over the shared numeric core. The package accepts a host runtime and offers cooperative load/graph-boundary callbacks; active operators remain non-preemptive. See [scope and evidence](SHARED_NATIVE_AI_0_56_146.md).

The subsequent 0.56.147 checkpoint wires background-photo generation checks into the checked API. Foreground/other entry points and aggregate resource policy remain next, followed by Offline's pinned native adapter with encrypted-index migration and independent acceptance. Offline's toolchain declaration was updated separately; its backend remains unchanged. Keep the 512-versus-768 representative quality comparison and installed release gates open.

## Shared Open Photo / Offline AI core — local 0.56.145

Prioritize one common inference implementation before duplicating additional backend work. Open Photo now consumes the dependency-free `miele-photo-ai-core` package for Gemma RGB/query/vector math and shared asset-name rules adapted from Offline. Offline remains on its existing MediaPipe/Ollama paths; its 768-value encrypted indexes cannot be relabeled as native 512-value vectors. See [audited differences and adoption sequence](SHARED_AI_WITH_OFFLINE.md).

The subsequent 0.56.146 checkpoint extracts the native pinned-session/tokenizer/bundle loader. Finish common cancellation/resource behavior before adding Offline's adapter. Keep app-owned archive/source validation and commit/security policy separate. Pending video/People/OCR publication fences and release gates remain tracked below.

## Generation-fenced Gemma image publication — local 0.56.144

Background Gemma photo embeddings now prepare vector/version rows together and admit only their final SQLite commit under the current AI generation. Stale/busy control rolls the transaction back; source verification remains outside the control lock. The queue also checks generation before its post-construction running marker. See [scope and verification](GEMMA_PUBLICATION_0_56_144.md). Active operator cancellation, direct entry points, video/People/OCR cache publication and aggregate CPU policy remain outstanding; shipping Gemma stays at one thread.

## Cancel-aware workspace AI admission — local 0.56.143

Queued searches now observe cancellation at shared/per-window gates, register global priority before scope admission and retain FIFO positions across timeout polling. Background units retry without reserving a mutex position ahead of registered searches; acquired permits remain owned through worker completion. See [scope and verification](AI_ADMISSION_0_56_143.md). Active ONNX cancellation/publication, other entry points and aggregate CPU/resource policy remain outstanding; shipping Gemma stays at one thread.

## Single-admission Gemma inference — local 0.56.142

Direct text search and image-indexing entry points now use the model key from their admitted inference session instead of repeating the complete bundle hash before session construction. Each new session still verifies all ten files; no persistent cache is introduced. Input validation and wire compatibility have regression coverage. See [scope and evidence](GEMMA_ADMISSION_0_56_142.md). Persistent reuse, CPU throughput and release resource/quality gates remain outstanding.

The follow-up [phase probe](GEMMA_PHASE_PROFILE.md) separates verification, graph/tokenizer loading and preprocessing/vision/text stages, comparing ordinary tests with explicitly optimized hot paths before choosing another performance change. These diagnostics do not establish installed release throughput or representative acceptance.

The [CPU thread experiment](GEMMA_CPU_THREAD_PROBE.md) passed at 1/2/4 intra-op threads per graph session across three generated cases, with exact saved-vector parity. Mean image time was 13.418/9.503/5.851 seconds and observed process peak working set remained about 948–950 MiB. Shipping constructors stay at one thread; bounded foreground/background scheduling, pool behavior, cancellation and release resource/quality acceptance remain outstanding before adopting the faster candidate.

## Windows EmbeddingGemma 2 adoption — local 0.56.141

The selected semantic backend is now native Rust EmbeddingGemma 2 q8 on CPU. Photo embeddings, text queries and sampled video frames share its versioned 512-dimensional space. The previous OpenCLIP database remains intact; Gemma builds a separate cache, and cleanup observes both. People and OCR retain their existing model/provider policies.

The former experiment branch was archived and deleted at the user's request. Native model loading, generated text/image equivalence and the complete staged AI bundle passed local checks. See [implementation evidence](WINDOWS_GEMMA2_0_56_141.md). Remaining gates are representative quality/resource validation, Gemma GPU parity, exact-head remote CI at an authorized checkpoint, and near-V1 Windows installer/installed-app acceptance. The model decision does not waive these gates.

The next native resource diagnostic exercises repeated generated images/queries across image/text and text-only session lifetimes, recording timings and Windows memory without opening app databases or personal media. See [bounded reuse/reload scope and evidence](GEMMA_NATIVE_LIFETIME_VALIDATION.md); production budgets and long-running behavior remain unresolved.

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

# Local AI search, duplicate detection and GPU acceleration

## User goals
- Find media by phrases such as "red shirt", "sunset on the beach" or a person's name.
- Detect byte-identical duplicates and visually similar photos/videos.
- Keep models and embeddings entirely on-device unless the user explicitly opts into external services.
- Use GPU acceleration when available, but fall back gracefully to CPU.

## Layered design

### Phase 1: Exact duplicates (no AI/GPU necessary)
Compute streamed SHA-256 fingerprints with an incremental SQLite index; filter by size first; verify hashes before making recommendations. Never automatically delete files or collapse distinct workspace references.

### Phase 2: Perceptual near-duplicates
Compute normalized pHash/dHash for supported photos (and a sampled video frame). Rank suggestions by Hamming distance; allow user review and mark "keep both". Multiple resized/edited versions are not the same as byte-identical duplicates.

### Phase 3: Semantic local search
Use a CLIP-like vision/text embedding model to encode photo thumbnails and user search queries into the same vector space. Add a local vector index scoped to workspaces. Combine semantic relevance with filename, EXIF, GPS, dates and user-entered tags. Results should explain why they matched.

### Phase 4: GPU-optional execution
Probe available acceleration (Windows DirectML, ONNX Runtime CUDA where compatible, CPU fallback). Do not assume a GPU or download large models without permission. Record model version, embedding dimension, provider, and deterministic index migration strategy. GPU helps image embedding generation; exact duplicate detection generally needs no GPU.

### Phase 5: Video + iPhone media
Decode keyframes with a supported media backend (FFmpeg licensing review and shipping strategy needed), honor video rotation and timestamps, and index semantic embeddings for representative frames. Handle HEIC/HEVC and Live Photo image/video pairs.

## Operational constraints
- Background queues must be cancelable, resumable, bounded in memory, and prioritized behind interactive browsing.
- Re-scan based on path/size/modification timestamp and verify hashes when needed.
- Store workspace membership separately from physical file identity.
- Never export face embeddings or precise GPS locations by default.
- No auto-deletion or automatic person merging.
- Ship pinned models and redistribution notices with the installer; verify build downloads and installed assets. Runtime does not download models.

## Test plan
- Hash comparisons across identical and altered fixtures.
- pHash false-positive and false-negative fixtures.
- Text search retrieval examples, including clothing colors and negations.
- CPU-vs-GPU similarity tolerance, cancellation, model change/migration and degraded-mode tests.
- Multi-root workspace isolation, overlap handling, inaccessible folders, missing files and rescan resilience.

## Status

### Implemented
- Exact SHA-256 duplicates and local visual near-duplicate review.
- Native CPU EmbeddingGemma 2 q8 image/text inference with a separate versioned cache; previous OpenCLIP data is preserved.
- Persistent semantic image embeddings and natural-language search.
- Incremental/full-library AI indexing with stale-embedding skips.
- People/OCR retain DirectML-first Automatic execution with CPU fallback; Gemma semantic inference currently uses CPU only.
- Bounded frontend AI batches with visible progress and safe cancellation between batches.
- Installer-bundled, checksum-verified local model storage and an AI on/off switch.
- Backend-derived compatibility metadata and Settings readiness states for Semantic Search, People and OCR.
- Frontend gating so incomplete or incompatible model bundles cannot start AI jobs.
- Phase 3 self-check command/UI for model bundle readiness, DirectML availability and explicit real-world validation status.
- Pinned YuNet 2026may + SFace 2021dec People model contracts.
- Local face detection, five-landmark ArcFace alignment, 128-value SFace embeddings, model-provenance persistence, incremental People indexing and suggested local grouping UI.
- Pinned English PP-OCR detector + recognizer contracts, local OCR region extraction, persistent text indexing and local photo-text search.

### Still required before Phase 3 is fully validated
- Validate the pinned YuNet + SFace People pipeline on representative real libraries and refine grouping thresholds without silently merging identities.
- Validate PP-OCR accuracy and region post-processing on screenshots, signs, receipts and document photos; expand languages only with separately pinned contracts.
- Validate DirectML results against CPU within documented similarity tolerances on representative Windows hardware.
- Add pause/resume and persistent resumable queues if long-running indexing moves beyond the current bounded cancel-between-batches design.
- Exercise the exact pinned Gemma bundle on representative authorized libraries and validate resource budgets before calling the new semantic backend production-ready.

The old architecture-only status below has been superseded by the implemented milestones above.
