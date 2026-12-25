## Editing photos and videos · local preview

During steady 4K editing, Open Photo watches for repeated frame loss. When three loss bursts are evenly spaced, the editor can request a short break between AI tasks before the next expected interruption.

In a project preview the playhead, time display and editing controls update without rebuilding the media bin and timeline clips on each playback tick.

When you open, seek or resume a video, background face recognition, text recognition and video indexing can briefly yield to playback. On Windows the app also runs background video frame extraction at lower priority.

For 4K playback, Open Photo briefly gives the decoder priority when less than one second of video is buffered at the current playback speed. Background indexing can continue between recovery requests.

Opening a video from the library resumes the most recently updated single-source project for the same file contents in that workspace. The editor checks for older drafts on open and loads the project list when you open **Project**.

When you edit a video directly from the library, open **Project** to load your saved projects. You can retry that list without leaving the current edit. Opening Edits without a project still shows the project chooser immediately.

During 4K playback, the editor keeps cached thumbnails visible and waits until you pause to generate new ones. Background photo and video indexing can yield between AI processing steps during startup, seeks and playback recovery. Windows uses streaming SHA-256 to verify the full source before reusing edits.

Opening a library video in the editor reuses its thumbnail when the verified file and content match. The preview can appear while playback loads. Background AI keeps working while you edit, and progress totals refresh when you return to the library.

When you choose Edit on a video, the Windows editor can verify the source in a single read. During playback, cached filmstrip frames and media posters stay visible. Pause the video to let missing timeline frames fill in. Search remains available while the editor opens.

When you open a video, Open Photo pauses queued library thumbnails and releases the hover preview. Filmstrip thumbnails still load. On players that report dropped frames, a burst can briefly delay the next background AI task. You can keep searching.

Video opens on a rectangular playback surface with native controls. The viewer dims the library without blurring it while a video opens. During long AI tasks, the dashboard can reuse unchanged counts and still show when playback takes priority.

Opening, resuming or seeking through video briefly gives playback priority over new AI indexing work. Hovering over a library video starts motion after a short pause. When available, the viewer reuses the matching library thumbnail while the first frame loads. Search keeps the last view visible while it updates. Select matching becomes available when results are ready.

Long videos can use a smaller, lower-bitrate compatibility preview to fit the local cache. Export quality stays the same. During photo or video preview generation and export, background indexing finishes its current item and waits before starting more work. It resumes automatically.

Brightness, contrast and hue can show an approximate quick preview while dragging. Release the slider to refine it. Save waits for the full native preview. Video project playback streams the original directly. Use Compatibility view for media the player cannot decode.

Open a supported photo to adjust light and color, crop, rotate or change export size. Click a changed value to reset that control. Use Ctrl+Z and Ctrl+Y inside the photo editor to undo and redo. Show original compares the preview. Save edited copy writes a new file. Unsaved adjustments last only for the current photo.

In Edits, select a clip for rotation, sound and crop tools. Use Titles to insert timed text or a bottom caption. Enter applies the text and Esc cancels typing. Preview project edits renders these changes. Captions use the existing title overlays and are burned into the rendered video.

Focus a rating star and press 1–5 to rate or 0 to clear. For selected library items, type comma-separated tags. Remove unwanted tags from the preview and press Enter in the tag field to review the XMP action.

## Development roadmap

See the [numbered roadmap](docs/ROADMAP_EXECUTION_CHECKLIST.md) for milestone progress and the [project execution pipeline](docs/PROJECT_EXECUTION_PIPELINE.md) for the bug queue, dependencies, acceptance criteria, and agent handoffs.

## Open File Location

In the Windows library, right-click a photo or video in grid or list view and choose **Open File Location** to reveal its original in Explorer. With the item focused, press Shift+F10 or the Menu key to open the same action. Press Escape to return focus to the item. Moving focus elsewhere or filtering the item out closes the menu.

## Indexed People and OCR search

When the same photo needs reindexing, Open Photo keeps reviewed names across small CPU and Automatic differences. The match must be unique and use the same source and embedding model. For group photos, Open Photo checks the position and facial landmarks as well as the overall change in the face vector. A distant group may still need **Rescan for faces**. If a later scan misses a named face on an unchanged photo, Open Photo can keep the saved face and name when the embedding model is unchanged, the new results do not conflict and the photo has room within the 100-face limit. This cannot restore records already lost. [Windows provider checks](docs/WINDOWS_PROVIDER_CHECKS.md)

Native matching follows the search field’s Unicode normalization and preserves stored names and OCR spelling in the results. Indexed search can cancel during folder exclusion setup, and each scope normalizes the saved exclusions once.

## Word spacing on photographed signs

Open Photo can separate words that were previously joined, such as “GARAGE BATH”. The recognizer checks for a repeated space signal between letters in the same pass. Older OCR entries need reindexing before they appear in search again. Original photos stay unchanged.

## Wider OCR recognition for long lines

Long text lines can use a wider input to the pinned OCR recognizer. Ordinary crops keep the 320-pixel input. Longer crops can use up to 960 pixels, which reduces horizontal compression without making a second recognition call. Older OCR results become eligible for reindexing. [Quality evidence](docs/AI_QUALITY_0_56_166.md)

## People face recovery

People runs a second detector pass when a face box has low confidence. Confirmed faces retain their original crop geometry, and the pass can add distinct faces missed at the first resolution. Older People cache entries become eligible for reindexing. [Quality evidence](docs/AI_FACE_RESOLUTION_PROBE.md)

In the photo viewer, choose **Rescan for faces** under **Local AI** after People has indexed the photo. Open Photo can look for distant faces even if it already found some people. The scan can take several seconds. It keeps existing faces and names, and shows new detections in People suggestions.

## People and AI report freshness

People totals require the visible source version to match the face cache ledger. AI failure pages and their totals share the queue’s current-source rule, including Sync failures for sources without a verified version. Failed jobs are retained.

## Native Family Tree groundwork

The test-gated native schema stores separate genealogy dataset and person identities. It verifies the current workspace and reserves the settings writer slot while committing. Family Tree commands and the sidebar entry remain gated.

The native foundation checks the expected genealogy schema before migrating, writing, or copying a store. A verified standalone snapshot can be restored into a new database in its original workspace. If SQLite recovery files are present, restore stops and preserves them. Use the live database backup operation to capture committed records from a write-ahead log. [Storage verification](docs/FAMILY_TREE_NATIVE_FOUNDATION.md)

## Wider OCR crops in local 0.56.166

Wide text regions preserve more vertical context when the ordinary crop would compress the line. The extra margin stops short of neighboring text. [Scope and verification](docs/AI_QUALITY_0_56_166.md)

## OCR word boundaries and People grouping in local 0.56.165

English OCR now decodes both space classes from the pinned model and schedules affected OCR results for reindexing. People keeps new faces separate when multiple groups match. [Scope and verification](docs/AI_QUALITY_0_56_165.md)

## Workspace checks at AI publication in local 0.56.164

Direct and manual photo AI commits require the workspace policy that admitted the image to remain current. People grouping binds its writes to the saved workspace and preserves reviewed identities. [Scope and verification](docs/AI_WORKSPACE_PUBLICATION_0_56_164.md)

## Generation-gated video AI staging in local 0.56.163

Video AI indexing checks generation ownership before committing intermediate frames, so interrupted work can resume without allowing obsolete staging writes. [Scope and verification](docs/VIDEO_AI_STAGE_FENCE_0_56_163.md)

## Current workspace policy for manual AI batches in local 0.56.162

Manual Semantic, OCR and People batches recheck saved workspace policy after admission. Workspace and opt-in changes can stop later work, and new folder exclusions block affected images. [Scope and verification](docs/AI_BATCH_POLICY_0_56_162.md)

## Manual AI batch cancellation for local 0.56.161

Native Semantic, OCR and People batch callers can reserve a job ID and cancel queued work. A batch reports how many images it skipped due to cancellation and preserves prior commits. [Command contract and verification](docs/AI_BATCH_CANCELLATION_0_56_161.md)

## Explicit AI compute policy — local 0.56.160

OCR and People now request one ORT-managed intra-op thread with sequential graph execution, matching Gemma's conservative shipping CPU setting. Automatic mode tries DirectML first. If a verified People or OCR model fails to initialize, the app checks for cancellation and retries that model once on CPU. Explicit CPU mode skips DirectML. Gemma search uses the CPU under both settings. The shared engine builds the tokenizer from the verified bytes. It reads each BPE merge as a pair and releases the JSON before building the lookup tables. Hosts using streamed CPU weights reuse the verified graph bytes and small constants during setup. Each graph still shares one external projection range. An optional host can manage the four-thread CPU vision pool separately from the text pool. Open Photo keeps the single-thread configuration. The decoder expands each matrix when its input is ready. Diagnostic builds report how long each model file takes to check, open, read, hash and close. They also time host callbacks and report how many bytes were saved for setup. These counters contain no local paths. A separate [Windows vision comparison](crates/miele-photo-ai-native/README.md) measures DirectML on generated inputs and limits the number of image patches scored at once to reduce temporary GPU memory. It also checks that large intermediate image calculations stay on the GPU. AI diagnostics describe the selected policy. [Windows provider checks](docs/WINDOWS_PROVIDER_CHECKS.md) record actual execution for controlled runs. The smaller compute pool may reduce throughput and does not cap whole-process CPU use. See [scope and verification](docs/AI_COMPUTE_POLICY_0_56_160.md).

## Retained AI model-group bound — local 0.56.159

Automatic indexing and manual semantic/OCR/People batches now share one retained-model slot, while foreground search keeps its existing admission path. Extra batches wait before loading models, avoiding accumulation of retained groups. This bounds owners rather than RAM bytes; a batch may wait for the current pass to finish or pause. See [scope and verification](docs/AI_RETAINED_RESIDENCY_0_56_159.md) and the [numbered checklist](docs/ROADMAP_EXECUTION_CHECKLIST.md).

## Numbered roadmap and model replacement — local 0.56.158

Track the remaining work in the [20-item execution checklist](docs/ROADMAP_EXECUTION_CHECKLIST.md). The ownership audit identified avoidable model overlap during background service changes; indexing now releases the old worker before loading its replacement. Same-service reuse and source/publication safeguards remain intact. See [scope and verification](docs/AI_WORKER_REPLACEMENT_0_56_158.md).

## Shared idle-thread pool policy — local 0.56.157

Gemma, OCR and People now use one shared helper to disable ORT intra/inter-op busy spinning in independent session pools. Existing thread counts, providers, admission and publication rules stay unchanged. This configures idle workers; resident-memory limits and aggregate resource acceptance remain open. See [scope and verification](docs/AI_IDLE_POOL_0_56_157.md).

## Batch AI admission between images — local 0.56.156

Semantic, OCR and People batches now admit startup separately and acquire a fresh shared permit for every image through its cache commit. Registered searches and one-shot commands can run before the next image starts. Sessions and batch result/error reporting remain reusable; this does not add manual-batch cancellation or a memory cap. See [scope and verification](docs/BATCH_AI_ADMISSION_0_56_156.md).

## Direct semantic command admission — local 0.56.155

Single-image semantic indexing, photo similarity and legacy text search now share foreground admission with workspace search and the four one-shot AI commands. Their admitted blocking worker owns the slot through source checks, inference/cache reads and any cache commit. Batch scheduling remains separate. See [scope and verification](docs/SEMANTIC_COMMAND_ADMISSION_0_56_155.md).

## One-shot AI command admission — local 0.56.154

Text/image embedding, single-photo OCR and face detection commands now share the foreground admission queue with workspace search. Blocking native work owns its permit through completion, even if its Rust caller is dropped. Command names, arguments and response shapes stay unchanged. Batch/direct-index routes remain a separate review. See [scope and verification](docs/DIRECT_AI_ADMISSION_0_56_154.md).

## OCR and People cancellation checkpoints — local 0.56.153

Background OCR/People workers now check their generation during model-loading stages, after detection and around each region/face operation. Cancellation discards the pending results and skips later items; existing final publication fences remain in place. Active native calls remain non-preemptive. See [scope and verification](docs/OCR_PEOPLE_CHECKPOINTS_0_56_153.md).

## Generation-fenced People cache publication — local 0.56.152

Background People indexing now admits its final face-cache transaction under the current indexing generation. Obsolete/busy control rolls back embeddings, index state and source-version publication together, leaving work pending. Reviewed identities and grouping tables are untouched. See [scope and verification](docs/PEOPLE_PUBLICATION_0_56_152.md).

## Generation-fenced OCR publication — local 0.56.151

Background OCR now admits its final text/regions/source-version transaction under the current indexing generation. Obsolete or busy control rolls back the replacement and leaves the job pending, preserving previous recognized text and region data. Direct OCR batches keep their existing behavior. See [scope and verification](docs/OCR_PUBLICATION_0_56_151.md).

## Video Gemma cancellation checkpoints — local 0.56.150

Sampled-video workers now pass their generation fence into Gemma loading and frame inference, with checks before source access and around probe/decode/staging work. Cancellation after vision skips the following text graph; final searchable-cache publication keeps its existing fence. Active ONNX calls remain non-preemptive. See [scope and verification](docs/VIDEO_GEMMA_CHECKPOINTS_0_56_150.md).

## Generation-fenced video publication — local 0.56.149

Sampled-video embeddings now admit their final searchable-cache transaction under the background indexing generation. An obsolete or busy generation rolls back frame replacement, video state, source-version publication and staging cleanup together, leaving the prior cache and resumable staging intact. See [scope and verification](docs/VIDEO_PUBLICATION_0_56_149.md).

## Foreground Gemma search cancellation — local 0.56.148

Workspace semantic search now checks cancellation/request replacement during pinned-model loading and around the query graph. An observed stale request skips semantic index lookup and returns the existing canceled response. Active ONNX calls remain non-preemptive, and inference permits remain held until the worker exits. See [scope and verification](docs/GEMMA_SEARCH_CHECKPOINTS_0_56_148.md).

## Background Gemma cancellation checkpoints — local 0.56.147

Background photo indexing now passes its generation fence into shared Gemma loading and image inference. Pause/exclusion/configuration changes can stop verification or skip later graph stages; active ONNX calls and source decoding remain non-preemptive. The existing final database commit fence remains in place. See [scope and verification](docs/GEMMA_GENERATION_CHECKPOINTS_0_56_147.md).

## Shared CPU photo search

The private native library lets a host skip unused image padding and use a smaller CPU pool for text processing. It keeps the same image resolution and embedding dimensions. The optional Offline adapter decodes compressed weights on demand for text and CPU vision. Its unpadded CPU path uses three groups of feed-forward rows, or nine smaller groups with per-image buffer reuse. The shared library can prepare both CPU graphs and the tokenizer together for eligible foreground searches after bundle verification. For four-thread CPU vision the host can also reuse temporary memory within one photo and release unused buffers after the call. The private library also supports testing larger work blocks in four-thread CPU vision. Open Photo keeps its existing inference defaults.

## Shared native photo-AI backend — local 0.56.146

Open Photo now consumes the private `miele-photo-ai-native` package for pinned Gemma bundle verification, tokenization and CPU sessions. It uses the shared numeric core and a host-supplied runtime, with cooperative cancellation hooks. Open Photo keeps media decoding, source/generation checks and database publication. Offline integration remains pending; shipping vectors remain 512 values and inference stays at one thread. See [scope and verification](docs/SHARED_NATIVE_AI_0_56_146.md).

## Shared photo-AI foundation — local 0.56.145

Gemma tensor preparation, query formatting and vector normalization now live in the dependency-free `miele-photo-ai-core` package, consumed by Open Photo. Offline's AI code was inspected read-only and its asset-name validation rules reused. See [comparison, migration sequence and validation](docs/SHARED_AI_WITH_OFFLINE.md). Offline integration is the next consumer step; its current runtime/index formats remain unchanged.

## Generation-fenced Gemma image publication — local 0.56.144

Background photo embeddings now commit only while their AI generation is current. A stale or busy generation rolls back the prepared vector and source-version ledger together; source verification stays outside the control lock. See [scope, tests and remaining publication gates](docs/GEMMA_PUBLICATION_0_56_144.md).

## Cancel-aware workspace AI admission — local 0.56.143

Queued workspace searches can now observe cancellation while waiting, and registered searches take priority over the next background index unit. Permits stay with active workers through completion; active model runs remain non-preemptive and Gemma stays at one thread. See [behavior, tests and remaining gates](docs/AI_ADMISSION_0_56_143.md).

## Single-admission Gemma inference — local 0.56.142

Direct search and image-indexing startup now use the verified inference session's model key, eliminating a duplicate full-bundle read while retaining complete checks for every new session. Invalid text/device requests fail before model access, and inference response fields stay compatible. See [scope, safeguards and validation](docs/GEMMA_ADMISSION_0_56_142.md).

Test-only [phase profiling](docs/GEMMA_PHASE_PROFILE.md) separates bundle verification, graph/tokenizer startup and vision/text inference. The runner records build overrides and source hashes; selected optimized test paths are not a release benchmark.

The [bounded CPU thread probe](docs/GEMMA_CPU_THREAD_PROBE.md) extends that diagnostic to generated square/landscape/portrait fixtures at 1, 2 and 4 intra-op threads per session. Shipping inference remains at one thread pending parity and resource acceptance.

## EmbeddingGemma 2 Windows search — local 0.56.141

Photo search, text queries and video-frame indexing now use the pinned EmbeddingGemma 2 text/vision models through the native Rust CPU backend. People and OCR keep their existing models. Gemma uses a separate search database, preserving previous OpenCLIP data; cleanup review observes both stores.

The experiment branch was archived and removed, and this work continues from verified Windows 0.56.140. See [migration, verification and remaining release gates](docs/WINDOWS_GEMMA2_0_56_141.md). GPU validation, representative-library checks and installer acceptance remain outstanding.

Native CPU follow-up diagnostics now cover generated image/text session reuse, reloads and Windows process memory. See [reproduction steps and acceptance limits](docs/GEMMA_NATIVE_LIFETIME_VALIDATION.md).

## Native render admission observation — local 0.56.140

Cleanup now observes preview/export admission before validation, workspace/database reads and worker registration. Transition-export tokens follow blocking reads and remain held through worker handoff, including when callers disappear.

Other native work, persisted recovery state and complete ownership stay outstanding; recycling and undo remain disabled. See [scope and evidence](docs/LOCAL_CLEANUP_RENDER_ADMISSION_0_56_140.md).

## Preview cache-disposal observation — local 0.56.139

Preview jobs now observe generated-directory disposal through the final retained reference, including after worker exit. Unavailable accounting leaves the cache in place; best-effort disposal does not establish that it was removed.

Earlier admission, remaining lifetimes and complete ownership stay outstanding; recycling and undo remain disabled. See [scope and evidence](docs/LOCAL_CLEANUP_PREVIEW_DISPOSAL_0_56_139.md).

## Native render-worker endpoints — local 0.56.138

Cleanup now requires idle native preview/export workers and an unchanged work epoch at both review endpoints. Tokens survive registry replacement, cancellation and terminal status until worker ownership exits.

Later work, other processes, cache disposal and complete ownership remain unresolved; recycling and undo stay disabled. See [scope and evidence](docs/LOCAL_CLEANUP_RENDER_WORKERS_0_56_138.md).

## Editor action work observation — local 0.56.137

Cleanup now observes admitted sequence/crossfade editor actions across flushes, file choosers and awaited responses, including after unmount. Direct crossfade-copy writes are observed too; completing or failing a copy still requires a fresh cleanup check.

Native background preview/export worker lifetimes and complete ownership remain unresolved; recycling and undo stay disabled. See [scope and evidence](docs/LOCAL_CLEANUP_EDITOR_ACTIONS_0_56_137.md).

## Project migration metadata observation — local 0.56.136

Cleanup now includes saved legacy-to-workspace project migration mappings in both metadata checks. Mapping IDs remain private and do not become file-use or ownership claims. Unavailable mappings remain explicitly unchecked; unsupported or ambiguous records are preserved for separate review.

Source/target continuity, remaining owners, aliases and execution policy remain incomplete; recycling and undo stay disabled. See [scope and evidence](docs/LOCAL_CLEANUP_PROJECT_MIGRATIONS_0_56_136.md).

## Read-only waveform cache observation — local 0.56.135

Cleanup now observes existing waveform peak records without creating, repairing or pruning the cache. Bounded Windows handle/lease checks and a fresh comparison reject busy, linked or changed cache state before returning results.

Opaque cache keys do not establish media ownership or selected-file usage. Remaining owners, aliases and execution policy stay outstanding; recycling and undo remain disabled. See [scope and evidence](docs/LOCAL_CLEANUP_WAVEFORM_CACHE_0_56_135.md).

## Waveform work observation — local 0.56.134

Cleanup now observes waveform reservation, measurement and cancellation requests through response exit, including after unmount or source replacement. Cancellation acknowledgement cannot release an outstanding measurement, and retries retain separate job ownership.

The cache-owner audit identified that ordinary cache APIs can create or prune entries. Cache-file inventory still needs a dedicated read-only observer; ownership, aliases and execution policy remain unresolved. Recycling and undo remain disabled. See [scope and evidence](docs/LOCAL_CLEANUP_WAVEFORM_WORK_0_56_134.md).

## Smart-filter state observation — local 0.56.133

Cleanup now fingerprints current and retained smart-filter criteria and includes their writes in save/staleness guards. Rule creation/removal queues validated intent before UI publication; mounting the App preserves existing versioned rule settings.

Rules contain criteria, not saved member paths. Their names/IDs remain private and no file-use or ownership candidate is invented. Remaining cache/project/recovery owners, work lifetimes and aliases stay outstanding; recycling and undo remain disabled. See [scope and evidence](docs/LOCAL_CLEANUP_SMART_RULES_0_56_133.md).

## People work and legacy-name observation — local 0.56.132

Cleanup now observes foreground People grouping and naming through their queued work, native responses and compatibility saves. Renderer-local ordering and scope checks prevent stale follow-ups and older foreground grouping from reimporting a name after a later rename. Opening the App preserves existing name preferences.

Current and retained legacy name preferences now participate in private metadata fingerprints and cleanup save guards. Their opaque IDs are not mapped to media owners. Background/cross-process work, remaining owners and aliases stay outstanding; recycling and undo remain disabled. See [scope and evidence](docs/LOCAL_CLEANUP_PEOPLE_WORK_0_56_132.md).

## Saved face/person cache inventory — local 0.56.131

Cleanup review now inspects saved face index records, embeddings, people, assignments and source-version bindings in both read-only passes. It follows exact saved model/vector keys to selected cached paths and discloses unmapped or dangling assignments without inventing owners.

Person names and biometric payloads remain private to the local fingerprint. These are library-wide cache candidates, not current identity or usable-result guarantees. Legacy People preferences/work tracking, remaining owners and aliases stay outstanding; recycling and undo remain disabled. See [scope and evidence](docs/LOCAL_CLEANUP_PEOPLE_CACHE_0_56_131.md).

## Saved text-recognition cache inventory — local 0.56.130

Cleanup review now inspects saved OCR results and source-version bindings in both read-only metadata passes. Recognized text and region contents stay private to the local fingerprint; the dialog shows library-wide saved-cache candidates without claiming current results or ownership.

Bounded region/text validation preserves empty results and pixel-coordinate regions, rejects malformed records, and uses separate OCR binding IDs. Face/person stores, aliases and execution policy remain outstanding. Recycling and undo stay disabled. See [scope and evidence](docs/LOCAL_CLEANUP_OCR_CACHE_0_56_130.md).

## Saved video-search cache inventory — local 0.56.129

Cleanup review now includes saved video-search index records, published frames and intermediate frame work in both read-only cache observations. Each frame/sample remains a separate library-wide path candidate; samples without embeddings are retained without claiming an active worker or current usable result.

Metadata and bounded embedding bytes share the existing scan limits and remain private to the local fingerprint. OCR and people-result stores, alias coverage and execution policy remain outstanding. Recycling and undo stay disabled. See [scope and evidence](docs/LOCAL_CLEANUP_VIDEO_CACHE_0_56_129.md).

## Saved image-search cache inventory — local 0.56.128

Cleanup review now opens the existing image-search cache read-only and includes saved embeddings and published/staged source-version bindings in both freshness passes. These are library-wide lexical candidates; no workspace ownership, current result availability or physical identity is inferred.

Embedding bytes stay within the shared scan budget and are fingerprinted locally. Candidate responses omit vectors, model keys and source versions. Video frame rows/staging, OCR and people results remain unchecked; recycling and undo remain disabled. See [scope and evidence](docs/LOCAL_CLEANUP_IMAGE_CACHE_0_56_128.md).

## Saved local AI work inventory — local 0.56.127

Cleanup review now checks the existing AI work database read-only for saved indexing jobs and folder exclusions. It includes those records in both freshness passes and shows their recorded workspace ownership without claiming current results, live-worker state or media ownership.

AI configuration, exclusion and retry requests now remain observed until their responses exit, including after unmount. Ordinary report polling stays separate. AI preference changes also participate in stale-review protection. No models or cached recognition results are opened by the cleanup scan. See [scope and evidence](docs/LOCAL_CLEANUP_AI_WORK_0_56_127.md).

## Ratings and preferred-copy inventory — local 0.56.126

Cleanup review now includes saved ratings, cleared ratings, preferred-copy choices and comparison membership, together with their retained settings history. These are library-wide saved path annotations; no workspace ownership, physical identity or permission to remove a file is inferred.

Queued rating/preferred-copy saves now participate in cleanup stability checks, and later changes hide or discard stale reports. The scan remains bounded and read-only; malformed or excessive metadata refuses the review without repairing or deleting records. See [scope and evidence](docs/LOCAL_CLEANUP_LIBRARY_ANNOTATIONS_0_56_126.md).

## Preserved temporary-file save details — local 0.56.125

New XMP temporary-file attempts preserve their original save state, recovery filename and confirmation checksum alongside the existing intent digest. Inspection can check those details after later cancellation or restoration, independently of the current file observation. Conflicting intent blocks the staged-file open; older records remain explicitly unknown.

The additive migration never invents missing history. Cleanup freshness includes the new metadata, while consistency of saved data remains separate from historical ownership or permission to recover/delete files. See [scope and evidence](docs/LOCAL_XMP_STAGE_HISTORY_0_56_125.md).

## Explicit temporary XMP checks — local 0.56.124

Saved XMP reviews now offer an explicit read-only check of recorded temporary files. The check retains protected source/folder handles, opens only recorded leaves relative to the retained parent, refuses detected aliases and competing writers, and compares bounded current bytes with the saved proposal.

Results describe the file observed during the check; historical ownership and recovery permission remain unproven. No files are applied, restored or deleted by this action. Reads are capped at 20 records and a 1 MiB staged-content budget, with explicit partial/unavailable results. See [scope and evidence](docs/LOCAL_XMP_STAGE_INSPECTION_0_56_124.md).

## Creation-record cleanup inventory — local 0.56.123

Cleanup review now inventories the bounded XMP temporary-file creation journal and includes every valid record in its freshness check, including records unrelated to the selected files. Saved path candidates require a matching operation and workspace; missing or mismatched journal owners remain explicitly unresolved.

Each displayed record says that creation was recorded while the current file and ownership remain unchecked. The scan reads database metadata only, applies shared record/byte/candidate limits and rejects malformed or unsupported records. It never opens the recorded temporary file or enables recovery/deletion. See [scope and evidence](docs/LOCAL_XMP_STAGE_INVENTORY_0_56_123.md).

## Durable staging creation journal — local 0.56.122

Each new XMP staging file now gets a committed creation record before candidate bytes are written or an existing sidecar is moved. Records bind the workspace/operation, strict stage name, creator and parent identities, intended candidate digest/length and reviewed intent digest. The creator handle remains open across the commit; publication starts only after fresh authorization and unchanged intent/creation-record checks.

Failed journal writes leave an empty stage and preserve the original. Retried saves append records; earlier attempts remain available for future recovery inspection. These are historical creation observations, not proof of current ownership after restart, completed contents or permission to delete. No new UI or destructive cleanup path is enabled. See [scope and evidence](docs/LOCAL_XMP_STAGE_JOURNAL_0_56_122.md).

## Staging creator continuity — local 0.56.121

XMP publication now creates and reopens its new staging file relative to the retained parent-directory handle. A metadata-only creator handle remains alive while the writer closes and the immutable reader opens, keeping the created object identifiable across that handoff. Identity and exact candidate bytes still have to match before no-overwrite publication.

Detected aliases, redirects, replacement objects and active writers cause refusal with originals and saved versions preserved. This is current-process continuity, not persisted ownership of older stages after restart. See [scope and evidence](docs/LOCAL_XMP_STAGING_CREATOR_0_56_121.md).

## Handle-based staging metadata inventory — local 0.56.120

XMP staging observations now enumerate names, kinds and size metadata through the retained authorized parent-directory handle instead of resolving a directory pathname. The scan does not open staged contents or acquire staged-file sharing locks. Existing 4096-entry/20-match limits are retained, with an added 64-query metadata budget.

Metadata remains advisory: sizes may lag active writers, names do not prove ownership, and inventory never authorizes Apply, Restore or cleanup. See [scope and evidence](docs/LOCAL_XMP_HANDLE_STAGING_0_56_120.md).

## Parent-relative XMP recovery opens — local 0.56.119

Existing reviewed XMP recovery now opens the recorded backup leaf relative to its retained parent-directory handle. It no longer reconstructs an absolute recovery path for the open. Existing name/operation checks, no-follow behavior, protected sharing, identity/content verification and explicit restore consent remain in force.

The native open uses existing-file-only behavior, never creates/truncates a backup, and grants no data-write access. Cleanup recovery/staging inventory and recycling remain incomplete. See [scope and evidence](docs/LOCAL_XMP_RELATIVE_RECOVERY_0_56_119.md).

## Bounded selected-parent observations — local 0.56.118

Cleanup now retains bounded metadata observations for selected originals’ intermediate and ancestor directories through both saved-reference passes. It rechecks those paths before returning results, so a stable original and root no longer hide a replaced parent directory. Parent opens request attributes-only access and share read/write/delete; no directory is enumerated and no extra content is read.

Checks are limited to 20 selected paths, 64 parent directories per path and 128 retained directory handles including selected roots. Exceeding a limit requires separate review. Names and contents remain unlocked; recovery/staging ownership and execution protection remain unresolved. See [scope and evidence](docs/LOCAL_CLEANUP_PARENT_OBSERVATIONS_0_56_118.md).

## Selected-root observations and XMP folder identity — local 0.56.117

Cleanup now retains Windows handles for the current roots of verified selected originals through both saved-reference passes. It rejects late folder replacement even if the same original is moved back into its old path, and adds a separate candidate when a saved XMP folder identity matches an exact selected root. Recorded locations are never opened by the metadata scanner.

Folder contents and historical continuity remain unverified; these are advisory observations, not access grants. No directory is enumerated or media bytes reread. Recovery/staging ownership remains outstanding and recycling/undo stays disabled. See [scope and evidence](docs/LOCAL_CLEANUP_XMP_ROOT_OBSERVATIONS_0_56_117.md).

## Retained source observations and XMP identity evidence — local 0.56.116

Cleanup now retains verified selected-source handles through both saved-reference passes and rechecks their paths and link counts before returning results. Recorded XMP identity-and-hash matches appear as separate candidates, alongside path and hash evidence. Equal-content copies do not receive identity evidence unless their recorded values also match; historical ID reuse remains explicitly unresolved.

No original is locked against edits or authorized for removal. Handles are released on completion, error or cancellation; no extra media bytes, sidecar or recovery contents are read. Inventory remains incomplete and recycling/undo stays disabled. See [scope and evidence](docs/LOCAL_CLEANUP_XMP_SOURCE_IDENTITIES_0_56_116.md).

## Recorded XMP source-hash candidates — local 0.56.115

Cleanup now compares recorded XMP source hashes with currently verified originals, independently of saved paths. A matching digest adds a separate candidate for pending, interrupted, completed or retained operations, including records owned by removed workspaces. Copies can match; this does not prove physical identity, original location or sidecar ownership.

Missing source hashes and unverified originals remain explicitly unchecked. Shared inventory budgets, freshness and cancellation remain in force. No additional media, sidecar or recovery files are opened; recycling/undo stays disabled. See [scope and evidence](docs/LOCAL_CLEANUP_XMP_SOURCE_HASHES_0_56_115.md).

## Recorded XMP folder coverage — local 0.56.114

Cleanup now inspects the separate saved XMP folder-binding table, shows matching recorded roots with their workspace ownership, and includes all binding records in fresh-snapshot comparisons. Recorded coverage is a candidate, not proof that a selected file is used, a folder still exists or access is authorized.

The scan stays read-only and shares existing inventory bounds. Missing tables remain explicit; damaged or oversized records fail without repair. No folder is opened or searched. Inventory remains incomplete and recycling/undo stays disabled. See [scope and evidence](docs/LOCAL_CLEANUP_XMP_FOLDER_BINDINGS_0_56_114.md).

## Recorded XMP recovery and binding references — local 0.56.113

Cleanup now includes recorded XMP recovery filenames, source/folder/sidecar identities and source/decision hashes in its bounded journal fingerprint. Unsafe or cross-operation recovery names and inconsistent recovery references fail the read-only review. Legacy missing fields remain explicitly unchecked rather than being migrated or invented.

These are stored-record checks only. Recovery/staging files are not opened or searched, and their existence, bytes and ownership remain unverified. Inventory stays incomplete and recycling/undo stays disabled. See [scope and evidence](docs/LOCAL_CLEANUP_XMP_BINDING_RECORDS_0_56_113.md).

## Stored XMP snapshot byte integrity — local 0.56.112

Cleanup now checks stored XMP original/proposal bytes against their saved SHA-256 hashes within the existing inventory budgets. Both matching and nonmatching journal rows are checked, and their bytes enter the fresh-snapshot comparison. Damaged, inconsistent or oversized records fail the advisory review without changing them.

These checks establish stored byte/hash consistency, not valid XML, trusted metadata, folder identity or sidecar ownership. Foreign/damaged XML can remain a valid retained byte snapshot. Inventory remains incomplete and recycling/undo stays disabled. See [scope and evidence](docs/LOCAL_CLEANUP_XMP_SNAPSHOT_HASHES_0_56_112.md).

## Saved XMP journal paths in cleanup — local 0.56.111

Cleanup now lists saved XMP journal path candidates for selected originals, including pending proposals, interrupted/completed operations and retained decisions in other or removed workspaces. These are lexical path references, not verified XML, physical identity or sidecar ownership.

Inspection is read-only, shares the existing inventory bounds, and compares fresh metadata snapshots before delivery. It never loads proposal XML, initializes the journal or changes files/decisions. Inventory remains incomplete and recycling/undo stays disabled. See [scope and evidence](docs/LOCAL_CLEANUP_XMP_JOURNAL_PATHS_0_56_111.md).

## Cleanup observes XMP review/recovery work — local 0.56.110

Open XMP proposal/recovery reviews now invalidate cleanup results and block checks. Page, saved-record and snapshot reads, plus apply/restore/keep/cancel requests, remain observed until their responses exit, including after navigation or unmount. Closing an idle review releases only its review-intent blocker; it does not decide, cancel or alter a proposal.

Existing consent, candidate/fingerprint bindings and native file protections stay intact. Persisted proposals outside the open panel are not a complete inventory; recycling/undo remains disabled. See [scope and evidence](docs/LOCAL_CLEANUP_XMP_REVIEW_WORK_0_56_110.md).

## Cleanup observes retained Library tag input — local 0.56.109

Nonempty Library tag input now blocks cleanup checks and invalidates old reports. The text is still kept for reuse, including after applying tags or hiding the selection toolbar. **Clear tag input** explicitly clears that buffer without writing, removing or changing metadata.

A confirmed Add / merge XMP tags batch stays observed until its response exits, even if the input is cleared or the App unmounts. It keeps its captured tags and paths. Finishing an older batch preserves a newer selection or workspace. Cleanup never applies tags and inventory remains incomplete; recycling/undo stays disabled. See [scope and evidence](docs/LOCAL_CLEANUP_INLINE_TAG_INTENT_0_56_109.md).

## Cleanup observes open organizational forms — local 0.56.108

Open workspace, collection and naming forms now invalidate cleanup reports and block new checks, including before typing. Failed submissions remain available for explicit retry. A submission still running after an external form close remains observed until its response exits, and late responses cannot close or update a replacement form.

Cleanup guidance now covers unfinished forms/fields and pending saves generally. This is current-window observation, not a complete organizational/reference inventory. Inline metadata drafts and other windows/processes remain outside coverage; recycling/undo stays disabled. See [scope and evidence](docs/LOCAL_CLEANUP_ORGANIZATIONAL_FORMS_0_56_108.md).

## Preserve unfinished audio and title edits — local 0.56.107

Audio timing, volume and fades, plus title timing, now preserve unfinished numeric input until blur/Enter. Blank or invalid values show feedback without silently saving zero or reverting to an older value. Valid timing retains fractional precision. Title text also participates in the current-window cleanup guard, including invalid text and IME input.

These drafts invalidate cleanup reports and block checks until resolved or unmounted. Cleanup never saves or discards them. Other organizational/cross-window state and complete impact inventory remain unresolved; recycling/undo stays disabled. See [scope and local evidence](docs/LOCAL_EDITOR_TRACK_DRAFTS_0_56_107.md).

## Selected alias groups in cleanup — local 0.56.106

Cleanup now identifies selected entries observed to refer to the same physical file. Each result lists the other selected paths and library folders, with guidance to review saved-reference candidates under every path. Equal-content copies are not grouped, and saved candidates stay under their recorded paths.

Only current, verified selected entries can join a group. The 20-file limit remains; no other alias locations are searched or selected. Physical identity is a transient observation, inventory stays incomplete and recycling/undo remains disabled. See [scope and evidence](docs/LOCAL_CLEANUP_SELECTED_ALIASES_0_56_106.md).

## Cleanup source identity checks — local 0.56.105

Cleanup now compares the physical identity of the opened original with a newly opened path after its bounded content read. Replacing a path with an identical-size, identical-timestamp copy during that read cannot pass as stable. Current content with multiple hard links carries an explicit warning that alias locations and their references remain unchecked.

This is a transient observation, not a lock or complete alias inventory. Unsupported or unresolved identity information prevents verification. Existing read budgets and original-media/XMP preservation remain; recycling/undo stays disabled. See [scope and local evidence](docs/LOCAL_CLEANUP_SOURCE_IDENTITY_0_56_105.md).

## Cleanup review observes editor drafts — local 0.56.104

Unfinished shared numeric editor fields and audio trim drags now block cleanup checks in the current window. Starting a draft invalidates an earlier report, even if the draft is later restored or cancelled. Hidden inspector fields retain their blockers; successful field commits, external value changes, gesture cancellation and component unmount release their own blockers without saving or discarding other work.

This extends the existing saved-state guard and keeps incomplete-inventory warnings. Other field types, windows/processes, historical locations, physical aliases and companion ownership remain unresolved. Recycling/undo stays disabled. See [the local checkpoint](docs/LOCAL_CLEANUP_EDITOR_DRAFTS_0_56_104.md).

## Cleanup review saved-state guard — local 0.56.103

Cleanup review now waits for already queued workspace/collection settings and blocks while observed project saves or editor operations are pending or failed. Changes to relevant saved work hide an old report and require an explicit fresh check. Cleanup never retries, flushes or discards project edits.

This covers registered work in the current window, including operations still running after an editor session is released or discarded. Unregistered field drafts, other windows/processes, historical source locations, physical aliases and companion ownership remain unresolved. Inventory stays incomplete and recycling/undo stays disabled. See [scope and local evidence](docs/LOCAL_CLEANUP_SAVED_STATE_0_56_103.md).

## Transition-draft content candidates — local 0.56.102

Cleanup review now checks stored transition source snapshots, current-draft pointers and saved revisions. Candidates require the selected original to pass the native content check and match saved byte count/SHA-256. They are labeled as content matches with original folders unrecorded; a matching copy is not proof of the same physical file or current access.

Stored schema, snapshot hashes, record identities and transition timing are validated read-only. Missing/damaged references fail the review; unresolved current pointers and unavailable original fingerprints remain explicit. Historical locations, changed earlier file versions, unsaved state, physical aliases and companion ownership still prevent complete inventory. Recycling/undo remains disabled. See [the local checkpoint](docs/LOCAL_CLEANUP_TRANSITIONS_0_56_102.md).

## Legacy and earlier-settings references — local 0.56.101

Cleanup review now also lists folder-owned legacy projects/sequences, their earlier saves, and earlier workspace-folder/collection settings. Legacy drafts keep their folder ownership rather than receiving an invented workspace. Earlier legacy saves use the parent's current saved folder as a candidate; missing parents and original historical locations remain unresolved.

All checks stay read-only and explicitly incomplete. Current/history scans share the existing limits, cancellation and fresh-snapshot comparison. Transition proposals, unsaved state, physical aliases and proven companion/sidecar ownership remain outstanding; recycling/undo stays disabled. See [scope and local evidence](docs/LOCAL_CLEANUP_LEGACY_0_56_101.md).

## Saved-reference review — local 0.56.100

Cleanup review now lists saved workspace-folder, manual-collection, project and earlier-save references for each selected original, including references in other or removed workspaces. Names and saved revisions help you inspect usage. A zero count does not establish that a file is unused.

This is still an incomplete, read-only inventory. Older drafts, transition proposals, unsaved edits, physical aliases and unindexed companions remain unchecked. Recycling/undo stays disabled. Saved-data changes during review require refresh; damaged or oversized inventories produce a useful failure instead of a partial success. See [scope, limits and local evidence](docs/LOCAL_CLEANUP_IMPACT_0_56_100.md).

## Cancellable cleanup checks — local 0.56.99

Closing a cleanup review, changing its workspace/selection or refreshing its library snapshot now requests cancellation of the native check. Only one cleanup worker can run at a time; a new check offers retry while an old one finishes. Cancellation takes effect between reads and cannot interrupt a drive call already in progress. Originals, sidecars and library records stay unchanged.

The 20-file/256 MiB review limits remain. Complete impact inventory and Windows recycle/restore are still unavailable. See [the local cancellation checkpoint](docs/LOCAL_CLEANUP_CANCELLATION_0_56_99.md).

## Selected-file cleanup review — local 0.56.98

Select 1–20 files in Library, choose **Review cleanup…**, then **Check selected files**. Review each original's saved-snapshot status and any preserved XMP/Live-image candidates. **Refresh review** repeats the advisory check; use **Folders → Sync now** separately when the snapshot needs updating. Changing the workspace, source folders, selection or library snapshot closes the review and discards late results.

The impact inventory is explicitly incomplete. Matching files are not declared safe to remove. Recycling, deleting and undo remain unavailable. The initial 0.56.98 implementation discarded closed reviews' replies; 0.56.99 adds native cancellation as described above. Original files, sidecars and library records stay unchanged. See the [initial local checkpoint and evidence](docs/LOCAL_ROADMAP_CHECKPOINT_0_56_98.md).

## Read-only cleanup review foundation — local 0.56.97

A native review service now checks selected library files against saved workspace membership and content fingerprints, with bounded reads and explicit changed/unavailable/unverified results. It reports Live-image and XMP candidates without altering them. This is groundwork for safe cleanup: no Recycle Bin action or undo UI is enabled, and originals remain read-only.

See the [three-stage Recycle Bin and undo roadmap](docs/RECYCLE_BIN_ROADMAP.md). Local automated checks are separate from deferred pre-V1 Windows shell, installer and drive acceptance. No push or release is part of this increment.

## Full selected-track waveforms — local 0.56.96

The editor now measures the entire selected standalone imported audio track, up to the existing two-hour project limit, and caches verified peak data. Reopening an unchanged selection avoids decoding it again. Switching tracks or closing the editor cancels native work; missing or changed originals still require relinking. Waveform seeking covers the full selection and keeps the shared project playhead. Waveforms show source audio, before gain/fades/mixing.

Measurement streams bounded PCM chunks into a 64-column envelope instead of retaining all decoded audio. The disposable cache is limited to 128 verified records, keyed to source content/location, stream, selection and bundled engine. Source bytes and workspace/project admission are verified even on cache hits. No original media is rewritten and no PCM/media file is cached.

This increment is local only, with automated synthetic-fixture checks. No GitHub push, installer or hands-on/live testing is requested. See [implementation, limits and local evidence](docs/WAVEFORM_CACHE.md).

## Consolidated development candidate — 0.56.95

Library reliability/XMP safety, Phase J editor integration and the account-bound private vault now share one review branch. The merge preserves both native services, sidebar entry, recovery surfaces, styles and acceptance feature flags. Default release rendering/vault access remain gated.

Hands-on/live application testing is deferred until closer to V1 at the user's request. Development continues with automated tests, mocked browser checks and exact-head CI. Earlier separate-branch installer results are historical evidence, not combined-candidate release sign-off. See [the consolidation checkpoint and queue](docs/CONSOLIDATION_0_56_95.md).

## Private vault local preview in 0.56.93

A new account-bound private vault is implemented locally. Triple-click the app version, or focus that control and press Enter/Space, to open setup/unlock. Copy supported photos/videos into encrypted storage, view them through an authenticated no-store media channel, lock automatically, change the PIN/passphrase, and save/restore encrypted backups. Originals outside the vault stay accessible. Recovery requires the same Windows account and PIN/passphrase; there is no forgotten-PIN bypass.

Local hardening binds queued authentication, revocations and lock notifications to native session generations. Locking cancels older requests; delayed responses cannot revoke a newer unlock.

Encrypted backups now authenticate the complete closed staged archive before publication, including its exact header, every copied object/chunk and plaintext digest. Verification remains cancellable and bounded in memory; failed archives are not published.

New image imports use the verified image header for their media type, including renamed files; disguised unsupported image formats are refused. Passphrase length validation now matches the native UTF-8 budget and explains oversized input before submission.

Cold-process recovery tests now cover eleven partial-write/publication boundaries, plus persistent Windows metadata sharing denial. See the [disposable Windows acceptance matrix](docs/PHASE_K_WINDOWS_ACCEPTANCE.md) for the remaining installed checks.

Windows debug and explicit `private-vault` acceptance builds expose the local preview. Default release activation remains gated on security review and disposable installed acceptance. The encrypted vault is retained during normal uninstall and ordinary app-data cleanup. See [the plan, threat model, limits and verification](docs/PHASE_K_VAULT.md). Phase J release validation remains paused; its local changes are retained.

## Local Phase J integration in 0.56.88

The existing video editor now has a **Crossfade proposal** disclosure in Canvas. Proposals save independently of the source timeline with undo/redo, explicit rebase, immutable recovery, and complete portable project copies. Preview and export share the existing player, cancellation queue and no-overwrite output pipeline. Native authorization checks saved workspace ownership, exact document/binding receipts, canonical media roots and verified source handles.

Crossfade rendering is available in Windows debug builds and explicit `phase-j-preview` acceptance builds. Default release builds keep it disabled pending installed acceptance. Saving/recovering proposals remains available. Local implementation is not release acceptance; see [Phase 3 status, policy and remaining gates](docs/PHASE_J_PRODUCTION_INTEGRATION.md).

## Title editing fixes in 0.56.87

Title text now uses the same Unicode counting and control-character policy as native project validation. Escape cancels a draft without saving it; Enter respects active IME composition. Invalid drafts stay visible with correction feedback and block rendering/export until corrected or canceled.

## Local Phase J production integration (in progress)

The earlier test-only bridge established authoritative workspace admission and per-asset roots for composed visual/title/PCM previews. Version 0.56.88 adds a separate production store and gated editor/render integration; the prototype tables are not production persistence. See [phase 3 progress and remaining gates](docs/PHASE_J_PRODUCTION_INTEGRATION.md).

## Local Phase J titles and audio (test-only)

Phase 2 now renders global titles after transitions and mixes exact 48 kHz stereo windows with linear fades, mute/gain, source pins and clipping reports. See [titles/audio policy](docs/PHASE_J_TITLES_AUDIO.md). Production editor/export parity and installed/listening acceptance remain phase 3 gates; the existing installer is unchanged.

## Earlier Phase J visual checkpoint (test-only)

Phase 1 now composes verified video/photo frames, RGB dissolves and discrete dips with retained source pins and stale-result checks. See [visual composition](docs/PHASE_J_VISUAL_COMPOSITION.md) and the [three-phase plan](docs/PHASE_J_THREE_PHASE_PLAN.md). Phase 1 remains visual-only; the gated phase 2 path now supplies titles/audio. Production editor/export integration remains later work.

## Current local development (unreleased)

Local source **0.56.86** adds content-versioned previews, workspace-bound analysis, exact folder selection, keyboard map browsing, validated settings recovery and bounded HEIC decoding. See the [current capability and acceptance matrix](docs/LIBRARY_RELIABILITY.md). This is a local release candidate; installed acceptance and publication are separate gates.

The retained Phase J **0.56.85** groundwork connects the test-only request coordinator to real Windows video/photo decoding. It verifies and pins selected sources, reuses shared normalization and returns bounded RGB inputs for the requested frames. These inputs are not yet a composed preview: transitions, titles, audio and production playback/export integration remain gated. See [real preview-input decoding](docs/PHASE_J_PREVIEW_DECODE.md), [bounded preview requests](docs/PHASE_J_PREVIEW_REQUESTS.md) and [session seek mapping](docs/PHASE_J_SESSION_SEEK.md).

## Local XMP safety update (unreleased)

Local candidate **0.56.76** consolidates the XMP safety work and final audit. It includes full-source checksums, complete persisted-intent rechecks, background saves, paged reviews, offline stored documents and read-only staging observations. See the [local closeout and acceptance gates](docs/XMP_CLOSEOUT.md) for final evidence and the updated installer handoff. The earlier 0.56.70 handoff is historical; installed-app, uninstall, power-loss and release acceptance remain pending.

Adding tags now creates new sidecars without overwriting a competing file. For existing managed sidecars, proposed merges are saved for review under **Tags → XMP changes to review**. Review the versions, confirm the comparison and choose **Apply reviewed changes**. The previous sidecar is preserved and competing files are never overwritten. Saves can briefly leave the destination name absent; interrupted saves can explicitly restore a verified original into an empty path after fresh review and confirmation. Unverifiable recovery files remain blocked for manual inspection. Completed-save history and journal-only cancellation remain available. [Step 3 validation](docs/XMP_STEP_3_VALIDATION.md) records real ExifTool trials and the remaining installed-app gates. See [local XMP transactions](docs/XMP_LOCAL_TRANSACTIONS.md) for behavior, validation and remaining acceptance gates.

File Details includes a location map below metadata for GPS-tagged photos. The Map view supports JPEG/TIFF/HEIC/HEIF and MOV/MP4 location discovery, media-type and capture-year filters. Map imagery requires internet; coordinates remain visible offline.

> Earlier feature checkpoint: **0.56.67** added automatic local AI indexing with counters/failures/folder exclusions, video-content search with matching times, expanded zoomable previews and a fullscreen library filmstrip. Signed Preview update support is prepared; channel publication and installed upgrade acceptance remain pending.

Turn Local AI on in Settings to index known workspace media automatically; use manual **Sync** to discover new/changed files. **Pause** lasts until you choose **Resume**, also after a restart. **Cancel remaining** skips unfinished files and keeps finished results. The AI dashboard shows progress and failed files, with retries and **Don't index** per folder. Counters count source files (a Live still and motion can count separately). Video sampling can miss brief content; HEIC AI and HDR conversion remain unsupported. See [AI indexing](docs/AUTOMATIC_AI_INDEXING.md).

In File Details, scroll over an image to zoom, drag to pan, or use **+ / − / 0** and **Fit**. **100% preview** refers to the decoded preview, not original resolution. Fullscreen has side navigation and a remembered **Hide filmstrip** control; **Play Live image** uses the shared stage. See [viewer controls](docs/MEDIA_VIEWER.md).

See [update channels](docs/UPDATES.md) for signing/bootstrap requirements and [0.56.23 handoff](docs/LOCAL_HANDOFF_0_56_23.md) for verification and remaining acceptance.





# Open-Photo

**Open-Photo is a privacy-first Windows photo organizer for local photo and video libraries.**

It is designed to work directly with folders you already own, keep original media read-only, store rebuildable indexes locally, and make optional AI features run on the computer instead of sending photos to a cloud recognition service.

> **Development status:** Open-Photo is actively developed as a 0.x project. Many library-management features are working today, while People/face grouping, OCR, GPU validation, full RAW support, and Immich synchronization are still unfinished. Do not use Open-Photo as the only copy of important photos or metadata.

## Interface polish

Open-Photo uses one shared visual system across the photo library, settings, local AI, metadata tools, and video editing:

- Consistent control heights, spacing, corner radii, focus states, and typography hierarchy.
- Primary actions use the filled accent treatment; secondary actions use the same neutral bordered treatment throughout the app.
- Cards, grids, list rows, tags, editor panels, and export surfaces share the same spacing and elevation rules.
- Hover and selected states are intentionally subtle so large photo/video libraries remain easy to scan.
- Drawers and floating panels use short transitions; users who enable **Reduce motion** in Windows receive explicit reduced-motion behavior.
- Keyboard focus uses the same visible accent ring across photo, video, form, and navigation controls.

### Browsing and editing

- The **Media library** opens with thumbnails. Use **Search library** for ranked discovery. Expand **Search and library tools** for duplicate review, organization filters and local indexing controls.
- Select videos and choose **Create video from selection…** to place them in one ordered project. **Open video editor…** reopens saved projects. Projects accept videos across the current workspace’s folders and can preview/export the assembled sequence as one continuous MP4. **Previous saves and recovery** creates a new copy from a retained revision, keeping the current project. Photo clips will use this same timeline in the later mixed-media milestone.
- Select media to reveal tagging actions. **Add to collection…** adds the selected files to a new or existing collection. Folder management is under **Folders & workspaces**; **By date** browses capture months and holds **Memories**. **Go to** above the library jumps to a month when it is sorted by date. **Show photos** in People opens one person's photos.
- **Full-screen viewer** gives media the available window. When viewing a video, choose **Open video editor** to resume a workspace-owned project in the shared timeline. Trim, transform, audio, brightness/contrast, crop, canvas, and one-clip preview/export remain available there.
- Workspace, collection, rule, and person naming use labeled forms with cancellation and validation. Invalid video numeric input remains visible and must be corrected before export.
- Dialogs contain keyboard focus and restore it on close. Export/save notices occupy their own area instead of covering the working surface.
- See [DESIGN.md](DESIGN.md) for the shared visual and interaction contract and [design verification](docs/DESIGN_AUDIT_FIXES.md) for coverage and limits.

## What works today

| Area | Status | Notes |
| --- | --- | --- |
| Windows desktop app | ✅ Working | Tauri 2 + React/TypeScript + Rust |
| Local folder scanning | ✅ Working | Recursive, read-only source scan with path validation |
| Multiple workspace folders | ✅ Working | One workspace can include multiple local roots |
| Persistent media index | ✅ Working | SQLite index under local app data |
| Filesystem discovery | ✅ Manual | Sync discovers changes; automatic watching is disabled |
| Manual sync | ✅ Working | Sync in Library or Sync now in Folders & workspaces; no periodic rescan |
| Grid/list library views | ✅ Working | Unified ranked search, media filters, sorting, thumbnail-size control |
| Local thumbnail cache | ✅ Working | Bounded disk cache; originals are not changed |
| Ratings and favorites | ✅ Working | 1–5 stars stored as local Open-Photo state; 5 stars acts as Favorite |
| Virtual collections | ✅ Working | Workspace-scoped collections without moving files. Add or remove files and rename a collection at any time |
| Smart collections | ✅ Working | Rating, size, media type, recent media, memories, unrated and similar presets |
| Timeline | ✅ Working | Prefers EXIF still-image and QuickTime MOV/MP4/M4V capture dates, falls back to filesystem modified time, and month entries filter the Library |
| Memories | ✅ Working | On This Day view inside By date groups past-year matches by year and links into date-based Library filters |
| GPS map | ✅ Working with privacy note | Reads EXIF GPS locally; map tiles are loaded from OpenStreetMap |
| Full-screen viewer | ✅ Working | Keyboard navigation and larger local preview |
| XMP keyword sidecars | ✅ Working, guarded | Creates/merges Open-Photo-managed keywords, reads them back into a hierarchical Tags browser, and leaves foreign XMP untouched |
| Exact duplicate detection | ✅ Working | SHA-256 based review across workspace roots |
| Visual near-duplicate review | ✅ Working | Local CPU dHash grouping; review only, no automatic deletion |
| Preferred duplicate copy | ✅ Working | User choice is stored locally and does not move/delete files |
| iPhone HEIC/HEIF previews | ✅ Partial | Decoded locally; embedded EXIF capture dates are now indexed when present |
| Live Photo pairing | ✅ Improved | Prefers Apple's shared content identifier; falls back to same-folder + filename stem when metadata is missing |
| Local ONNX inference | ✅ Working foundation | CPU-first ONNX Runtime integration |
| Bundled local AI | ✅ Included | Seven pinned assets installed with the app; one on/off switch; CPU inference contracts verified |
| Persistent semantic image embeddings | ✅ Working | Stored locally in SQLite and model/pipeline-versioned |
| Incremental AI indexing | ✅ Working foundation | Selected or full-library indexing; already-current embeddings are skipped |
| AI photo-to-photo similarity | ✅ Working | Cosine similarity over locally stored embeddings |
| Natural-language semantic search | 🧪 Experimental | Included in the unified Library search with the exact supported OpenCLIP bundle; AI accuracy and installed hardware acceptance remain experimental |
| Face recognition / People | 🧪 Experimental | YuNet detection + SFace embeddings + local suggested groups; manual naming is local-only |
| OCR | 🧪 Experimental | English-first PP-OCR detector + recognizer, local text index and photo-text search |
| GPU acceleration | 🧪 Windows foundation | Automatic mode uses DirectML for People and OCR when available and falls back to CPU. Photo search uses the CPU; a GPU version is [measured](docs/GPU_RECOGNITION_11A.md) and off by default |
| RAW support | 🧪 Partial | NEF/ARW embedded JPEG previews work; DNG/CR2/NEF/ARW plus CR3/RAF/IIQ can be indexed for metadata; full sensor-data development is not implemented |
| Immich synchronization | 🚧 Not implemented | Architecture planning only; no API bridge is active |
| Non-destructive photo editing/export | 🧪 Experimental | Live preview, crop, resize, rotate, flip, brightness and contrast; always saves a new copy |
| Original photo deletion | 🚫 Not implemented | Open-Photo does not delete original media |

See [CHANGELOG.md](CHANGELOG.md) for the version history.

## Core safety model

Open-Photo treats your source media as protected content.

- Original photos and videos are scanned and previewed read-only.
- File paths are canonicalized before media commands are allowed to read them.
- Commands reject media outside the selected library root.
- Symlink escapes are not followed during normal scanning.
- Deletion and original-media editing are not implemented.
- XMP keyword writing is explicit. Open-Photo creates a new missing sidecar or merges keywords into an existing **Open-Photo-managed** sidecar while retaining unrelated XML metadata; foreign or malformed XMP is not intentionally rewritten. External-editor conflicts and interrupted-write recovery are still being hardened (see [XMP safety gate](docs/AUDIT_XMP_RECOVERY_GATE.md) and [open race/recovery issue](https://github.com/MieleMadness/Open-Photo/issues/90)). Keep a separate backup of important metadata.
- AI models, indexes, embeddings, ratings and other application state live outside the original photo folders unless you explicitly create an XMP sidecar.
- A truncated or inaccessible scan is handled conservatively so an unavailable drive is not treated as a reason to purge source media.

## Getting started as a tester

Open-Photo does not yet have a formal public release channel. **Normal pull requests and pushes run frontend and Rust verification without building a Windows installer.** An installer is produced **only when explicitly requested**, either by setting the `full-windows-ci` label on a PR whose installed behavior needs verification, or by manually running **Windows Desktop Build → Run workflow** with **full_windows** set to `true` (the default is `false`). The opted-in installer job still requires passing frontend/Rust checks and runs release video-export, installed AI, and uninstall acceptance.

For a test build:

1. Find a successful **Windows Desktop Build** run that **explicitly included the full Windows verification job**, rather than a normal green checks-only run.
2. Download its Windows installer artifact, if available.
3. Extract the artifact and run the NSIS installer.
4. Treat 0.x builds as development software and keep normal backups of your photo library.

**Why this is opt-in:** The full Windows run adds roughly 25–30 minutes of installation, export, and lifecycle verification after normal checks. It is appropriate for release candidates, packaging changes, installed-app regressions, and other specifically justified integration gates—not routine docs/test-only updates. A checks-only green run **does not** generate an installer or prove installed-app acceptance. A red workflow means its revision is not verified.

## Basic library workflow

### 1. Create or open a workspace

Use **Open Folder** or **Add folder** from the Library view.

A workspace can contain more than one local folder. Open-Photo records the folder references; it does not import or relocate the files.

### 2. Sync the library

Use **Sync Now** to refresh the local SQLite index.

You can also enable **Auto-sync every 2 minutes**. Open-Photo additionally listens for native filesystem events and applies bounded incremental updates when possible. If an event cannot be handled safely, it falls back to a normal indexed scan.

The sync summary reports added, updated, unchanged and removed index entries. Removing an item from the index is not the same as deleting a source file.

### Capture dates

Open-Photo reads embedded capture time during library scans. JPEG/TIFF-family still images use the existing EXIF path. HEIC/HEIF/AVIF and additional RAW containers (CR3, RAF and IIQ) use a pure-Rust metadata fallback that can read EXIF without decoding image pixels. The preferred order is original capture time, then creation/digitized time, then modified metadata time.

Most EXIF camera timestamps do not include a reliable timezone, so Open-Photo stores the value as a local camera date/time rather than inventing an offset. Timeline, newest/oldest sorting, Last 30 Days, On This Day, and This Month prefer this capture date and fall back to file modified time.

QuickTime MOV/MP4/M4V files now read the movie-header creation timestamp from the local file. QuickTime timestamps use the UTC-based 1904 epoch, so Open-Photo stores them with a UTC `Z` suffix while EXIF camera dates remain timezone-less local camera time. The media details panel explicitly identifies which source is being used for the displayed date.

### 3. Browse and filter

The Library view supports:

- Grid and list views
- Ranked Library search across names, paths, managed XMP tags and ratings, with optional indexed OCR/People/image-content evidence
- Photo / video filtering
- Newest, oldest, name, largest and smallest sorting
- Adjustable thumbnail size
- Folder filters
- Favorites and rated-photo filters
- Smart collection filters

Select a photo to open the details viewer. Use the full-screen control for a larger preview.

The details panel shows the date Open-Photo is actually using and labels its source as **EXIF metadata**, **QuickTime metadata**, or **File modified fallback**. When embedded capture metadata exists, both the embedded capture value and the filesystem modified value are shown so the fallback behavior is visible rather than hidden.

Timeline month entries now open the Library filtered to that exact capture month. The active month is shown above the Library with a **Show all months** control. Timeline month filtering is intentionally cleared when a smart collection, custom smart rule, or virtual collection takes over, so hidden filters do not stack unexpectedly.

### Memories

Memories is the **On This Day** view. Open **By date** and choose **Memories**. It groups matching photos and videos by past year, shows how many years ago each group was captured, and lets you open individual items directly. Use **Open all On This Day** to review every matching item in the Library, or **This month in past years** for a broader date-based view.

Each year group also includes **Browse all media from YEAR**. That opens the Library filtered to the selected capture year. The Library shows a visible **Memory year** chip with a **Show all years** control, and the year filter is cleared when Timeline, smart collections, or virtual collections take over so hidden filters do not stack.

Memories also includes an **All years** browser built from the current workspace index. Every capture year is listed with its media count, so you can jump into any year even when there is no On This Day match.

Each year also shows capture-date coverage: how many items use **EXIF metadata**, **QuickTime metadata**, or the **file modified fallback**. This makes it easier to spot years where organization depends heavily on filesystem dates rather than embedded capture metadata.

Memories uses the same capture-date rules as Timeline: EXIF for supported still images, QuickTime metadata for MOV/MP4/M4V, and filesystem modified time only as a fallback.

### 4. Ratings and favorites

Open a photo and choose 1–5 stars.

Ratings are Open-Photo application state and currently do **not** write into the original file or an XMP sidecar. A 5-star rating is treated as a Favorite by the current Favorites filter.

### 5. Virtual collections

Virtual collections group existing file paths without moving or copying source media.

Collections are workspace-scoped. Workspace/collection metadata can be exported with **Export Workspace JSON** from Settings.

### 6. Smart collections

Open-Photo includes dynamic filters such as:

- Last 30 days
- On This Day
- This month in previous years
- Large media
- Unrated media

You can also create workspace-scoped smart rules based on rating, media type and minimum file size.

Date-based smart filters now prefer embedded EXIF capture dates for supported still images and QuickTime movie-header capture dates for MOV/MP4/M4V, then fall back to filesystem modification time when capture metadata is unavailable.

## Edit & Export

The first Phase 4 editor is intentionally non-destructive.

Open a supported photo and use **Edit & Export** to preview and apply:

- 90° rotation
- Horizontal flip
- Vertical flip
- Brightness from -100 to +100
- Contrast from -100 to +100
- Independent crop from the left, right, top and bottom
- Centered crop presets for Original / Free, 1:1, 4:3 and 16:9
- Resize by width, height, or exact width + height
- Grayscale
- Hue rotation from -180° to +180°
- Blur from 0.0 to 10.0
- Sharpen from 0.0 to 10.0 with threshold 0–100

Use **Show original / Show edits** in the preview to compare the current edit against the source without changing the file.

Choose **Save edited copy** and select a new destination filename.

Safety behavior:

- The source photo is opened read-only.
- The export command rejects a destination that resolves to the original source.
- Existing destination files are never overwritten; choose a new filename instead.
- If encoding or final disk sync fails, the partial output is removed.
- The live preview is generated by the same Rust edit pipeline used for export, so preview and export use the same edit order.
- Crop controls allow 0–45% per edge and always keep at least 10% of the image.
- Crop presets use the decoded source dimensions and current 90° rotation to calculate a centered crop; applying Original / Free clears all crop edges.
- Resize dimensions must be whole numbers from 1–20,000 pixels per side. Invalid, fractional, zero or out-of-range values are rejected before preview/export. Supplying only one dimension preserves aspect ratio.
- Edited output is capped at **100 megapixels** before resize allocation to reduce accidental memory exhaustion.
- The editor shows the calculated final width, height and megapixel count before export.
- Live preview uses the same crop/rotation/resize geometry and adjustment order at a bounded preview resolution, so large export targets do not require equally large preview allocations.
- Hue rotation is limited to -180° through +180°.
- Blur and sharpen strengths are limited to 0.0–10.0. Sharpen threshold is limited to 0–100.
- JPEG exports support an explicit quality setting from 40–100; the default is 92.
- JPEG quality is ignored for PNG, WebP, BMP and TIFF exports.
- Edited copies preserve the source file's modified timestamp by default. Turn **Preserve source modified date** off to use the export time instead.
- Timestamp preservation applies only to the new copy and never changes the source file.
- Photo export is currently limited to JPG/JPEG, PNG, WebP, BMP and TIFF. Video projects have a separate MP4 export workflow.
- The editor currently supports JPG/JPEG, PNG, WebP, TIFF, BMP and AVIF sources. Animated GIF editing is intentionally disabled so Open-Photo does not silently flatten an animation to a single frame.
- HEIC/HEIF and RAW editing remain excluded until dedicated decode/export handling is validated. Video editing uses the separate saved-project workflow. NEF/ARW can now show their camera-embedded JPEG preview in the viewer, but editing still does not operate on RAW sensor data.
- Metadata preservation is not yet guaranteed for edited exports; treat an edited copy as a newly rendered image.

## XMP keyword sidecars

Open-Photo can create keyword sidecars for selected media.

1. Select one or more files.
2. Enter comma-separated tags in the selection toolbar.
3. Choose **Add tags to new sidecars**.

Important behavior:

- Maximum batch: 1,000 selected files.
- Maximum tags per operation: 50.
- Maximum tag length: 128 characters.
- The sidecar is stored next to the source using the source filename plus .xmp.
- New sidecars created by Open-Photo are marked with `xmp:CreatorTool="Open-Photo"`.
- Open-Photo can merge additional keywords into sidecars carrying that ownership marker.
- Existing keywords are preserved and duplicate keywords are matched case-insensitively.
- Foreign or unknown XMP sidecars are skipped and never overwritten.
- Managed sidecar replacement uses a temporary file and rollback backup rather than truncating the existing file in place.
- The original photo/video is never edited.
- Hierarchical tag browsing is supported using `/` as the level separator, for example `People/Family/Marc` or `Places/Florida/Tampa`.
- The Tags view reads only Open-Photo-managed sidecars and builds branch counts from actual tagged media.
- Selecting a tag branch filters the Library to that branch and all descendants.
- Captions, ratings, face regions and full sidecar undo/history are still incomplete.

## Duplicate tools

Open-Photo has two different duplicate systems.

### Exact duplicates

**Find Exact Duplicates** compares local media using SHA-256-backed indexed duplicate detection. It can inspect media across workspace roots.

### Visually similar photos

**Find Similar Photos** uses a local CPU dHash comparison to group likely near-duplicates.

Both tools are review-only:

- Preview each candidate.
- Optionally mark a preferred copy.
- Open-Photo does not automatically delete, move or replace anything.
- The preferred-copy choice is local application state, not embedded metadata.

The newer AI semantic similarity feature is separate from dHash and requires AI embeddings.

## Map and location privacy

The Map view reads GPS metadata from supported photos and displays those points on a Leaflet map.

**Privacy note:** photo files and EXIF data are processed locally, but opening the Map view or File Details for a GPS-tagged photo requests map tiles from **OpenStreetMap** at https://tile.openstreetmap.org. The requested tile coordinates necessarily correspond to the visible map area. If you require a fully offline workflow, disconnect from the internet before viewing maps; coordinates remain available but map imagery may be unavailable until offline tiles are supported.

## iPhone media notes

Open-Photo has partial iPhone compatibility.

### HEIC / HEIF

HEIC/HEIF images can be read from the selected library and decoded locally for preview. Embedded EXIF capture dates are also indexed when present, so iPhone still images can participate in Timeline and Memories without relying only on filesystem modified time.

### Live Photos

Open-Photo now prefers Apple's shared Live Photo content identifier when pairing a still image with its motion clip. The still identifier is read from Apple MakerNote tag 0x0011, while the MOV/MP4/M4V identifier is read from QuickTime metadata key `com.apple.quicktime.content.identifier`.

Some exports and third-party tools strip one side of this metadata. For unmatched files, Open-Photo conservatively falls back to the older rule: same folder, same filename stem, and exactly one still + one MOV candidate.

The Library reports how many pairs were matched by Apple asset ID versus filename fallback. Pairing is presentation-only; the original image and movie remain separate read-only files.

### Motion video

MOV/MP4/M4V motion can be previewed inline when the Windows/WebView2 codec stack supports it. A fallback action opens the video in the default Windows media player.

For Timeline and date sorting, Open-Photo now reads the QuickTime movie-header creation timestamp without decoding the video or loading the entire file into memory. Corrupt or unsupported containers safely fall back to filesystem modified time.

Special limitations:

- Inline iPhone media reads are bounded; very large motion clips may need the external player.
- HEVC playback depends on Windows/WebView2 codec availability.
- HDR/color behavior has not been exhaustively validated.
- RAW + Live Photo combinations are not a finished workflow.

## Local AI

The Windows installer includes the verified image/text search, People, and English OCR models. Open Settings and turn **Local AI** on; no model download or import is required. New installations start with AI off. Models and media stay local.

Choose an indexing action when ready. Turning AI off stops subsequent batches and retains existing indexes and person names; a batch in progress may finish. Diagnostics and the optional CPU setting are under the collapsed AI diagnostics section. See [bundled AI assets and validation](docs/AI_MODEL_BUNDLE.md).

The model contracts below document the assets shipped by the installer. AI results remain experimental until accuracy and GPU behavior have been evaluated on representative libraries.

### Unified search — 0.56.11

Use **Search library** for one ranked result list. Filenames, paths and managed XMP tags filter live. With **Local AI** on, existing OCR text and named People are also searched; press **Search** or **Enter** to add image-content results. Indexing remains a separate explicit action under **Search and library tools**. Results show their strongest reason; File Details shows all reasons. Partial provider failures retain metadata matches and explain unavailable sources.

Examples: `is:favorite`, `rating:>=4`, `type:video`, `tag:family`, `person:"Alex Lee"`, or `path:"C:\Media\Holiday"`. Existing media/folder/collection filters still apply. Relevance is selected when starting a query; clearing it restores the browsing sort. Model inference and all indexes remain local. Video-content sampling and matching timestamps are Phase F, not implemented by this update. See [unified search architecture and limits](docs/UNIFIED_SEARCH.md).

### Supported OCR model bundle

The first OCR milestone is intentionally **English-first** and uses RapidOCR/PaddleOCR-compatible mobile ONNX models:

| Open-Photo slot | Upstream model | Required SHA-256 |
| --- | --- | --- |
| ocr | en_PP-OCRv3_det_mobile.onnx | ea07c15d38ac40cd69da3c493444ec75b44ff23840553ff8ba102c1219ed39c2 |
| ocr_recognizer | en_PP-OCRv4_rec_mobile.onnx | e8770c967605983d1570cdf5352041dfb68fa0c21664f49f47b155abd3e0e318 |

The installer includes both pinned assets. Open-Photo validates their identities before inference.

Current OCR behavior:
- Runs locally on CPU or DirectML using the existing AI processing preference.
- Detects text regions from a PP-OCR probability map.
- Uses conservative rectangular connected components for the first implementation rather than permanently storing unverified polygons.
- Recognizes text with a fixed 48×320 English PP-OCR input pipeline and CTC decoding.
- Stores extracted text and region metadata in `ai-ocr.sqlite` under local app data.
- Skips already-current photos when the source timestamp and model pair are unchanged.
- Lets Library users index the current workspace for OCR and search indexed photo text locally.
- Never writes OCR text into original photos or XMP automatically.

This first OCR pass is experimental. Curved text, rotated text, dense documents, handwriting and non-English languages need later model/post-processing work.

### Supported People model bundle

People indexing uses two pinned OpenCV Zoo models:

| Open-Photo slot | Upstream file | Required SHA-256 | License |
| --- | --- | --- | --- |
| faces | face_detection_yunet_2026may.onnx | ebafce4e3c118d6554634be5c27ab333b4c047a9a8c3faf1d7cf93101c22f0f0 | MIT |
| face_embedder | face_recognition_sface_2021dec.onnx | 0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79 | Apache-2.0 |

The installer includes these exact assets and their licenses. Turn on Local AI in Settings; no separate downloads or imports are needed.

The current pipeline:
- resizes and pads photos locally for YuNet detection;
- decodes bounding boxes and five facial landmarks locally;
- aligns faces to the standard 112×112 ArcFace five-landmark template;
- generates normalized 128-value SFace embeddings;
- stores boxes, embeddings and model provenance in `ai-faces.sqlite` under local app data;
- skips photos that are already current for the same source modification time and model pair;
- creates local suggested People groups by embedding similarity;
- lets the user apply local display names to suggested groups.

Suggested groups are intentionally advisory. Open-Photo does not write face regions or names into original media or XMP yet, and it does not automatically merge identities permanently.

### Supported semantic model bundle

The current semantic pipeline is explicitly built around:

**OpenCLIP ViT-B/32 — LAION-2B, split ONNX export**  
Source: https://huggingface.co/amikos/openclip-vit-b-32-laion2b-s34b-b79k-onnx

The installer includes these exact files:

| Open-Photo slot | Upstream file | Required SHA-256 |
| --- | --- | --- |
| semantic | vision_model.onnx | 7e14f76233d0c840c0621b1ef68f5877efe9357850782b1bbaf0c01693f73b43 |
| semantic_text | text_model.onnx | 252b86e0ef1fc95b22cfd52fbf647142727fdbecc152556ffe0fba0b10a80370 |
| semantic_tokenizer | tokenizer.json | b556ac8c99757ffb677208af34bc8c6721572114111a6e0aaf5fa69ff0b8d842 |

The upstream bundle is roughly 600 MB combined. The installer retains its model card, license, and attribution notices. Semantic search should be considered experimental until it has been tested against representative real-world photo libraries.

### Enabling the semantic bundle

All three semantic assets are installed with Open-Photo. Turn on Local AI in Settings, then choose an indexing or search action. If verification reports missing or incompatible files, repair/reinstall the application. Manual import APIs remain available for legacy developer tooling, but are not part of the standard setup UI.

### Index photos with AI

For one photo:

1. Open the photo details panel.
2. Choose **Index this photo**.

For multiple photos:

1. Select files in the Library.
2. Choose **Index selected with AI**.

For the current workspace:

1. Choose **Index library with AI**.
2. Open-Photo groups photos by workspace root and indexes each root locally.
3. Files whose modification time, model/preprocessing key and 512-value embedding are already current are skipped instead of recomputed.

The backend accepts up to 5,000 photos per batch, and the Library UI chunks larger root groups automatically. One ONNX vision session is reused for each batch rather than reloading the model for every image. The heavy batch command runs off the main UI thread.

The image model creates a normalized 512-value embedding for each supported image. Embeddings are stored locally and are tied to the supported model/preprocessing pipeline so incompatible or older embeddings can be detected as stale.

Current AI-decodable library indexing is limited to JPG/JPEG, PNG, WebP, GIF, TIFF, BMP and AVIF. HEIC/HEIF, RAW formats and video can still exist in the library, but the semantic image pipeline does not currently index them.

Multi-folder workspace semantic text search now queries each workspace root and merges the best local matches. This still needs representative end-to-end runtime testing with the verified model bundle.

### Find AI-similar photos

After photos have current embeddings:

1. Open an indexed photo.
2. Choose **Find AI-similar photos**.
3. Open-Photo compares local 512-value embeddings with cosine similarity.
4. Results are ranked locally. Changing photos or closing the viewer clears the matches and indexing messages.

This is different from the non-AI dHash similar-photo tool.

### Natural-language semantic search

The 0.25.x development line introduced the text-query path, with 0.26.x adding incremental library-scale indexing and multi-root search orchestration. Example queries include:

- dog at the beach
- sunset over water
- birthday cake
- people hiking in the woods

The text encoder and image encoder are validated as one compatible OpenCLIP bundle and produce aligned 512-value embeddings.

**Status:** experimental. The code path still requires a green build and end-to-end testing with the verified bundle before it should be considered a finished user feature.

If the image preprocessing/model contract changes, re-index the affected photos rather than mixing old and new embeddings.

## Local data locations

Open-Photo stores its durable preferences, folder references, ratings, collections, AI indexes, reviewed names, and video drafts in six SQLite databases under `%LOCALAPPDATA%/Open-Photo`. Browser storage is a working cache hydrated from durable preferences before the app opens; clearing browser storage alone does not reset the durable database.

Installed AI assets and notices live under `bundled-ai` in the installation directory. Legacy manually imported copies may remain under the private `ai-models` data folder. Preview caches are app-private and pruned. Original media and exported copies remain in the user-selected locations.

Uninstall retains app data by default. The new uninstaller's **Delete the application data** checkbox also clears the known Open-Photo databases/caches, including local saved edits and organization. Updates always retain data. To hide a source folder without clearing metadata or deleting files, use **Remove from library**. See [application-data behavior and lifecycle acceptance](docs/APPLICATION_DATA.md).

## Supported media

The scanner currently recognizes common desktop, iPhone, RAW and video extensions including:

**Images:** JPG/JPEG, PNG, WebP, GIF, TIFF, BMP, HEIC/HEIF, AVIF, DNG, CR2, NEF, ARW  
**Video:** MOV, MP4, M4V, AVI, MKV, WebM

Recognition by the scanner does not guarantee that every format can be decoded for thumbnails, AI indexing or inline playback. RAW preview support is especially incomplete.

## Library health check

Settings includes a read-only **Library health check**.

It reports indexed, available, missing, inaccessible and modified items without deleting files or index records.

If the selected root itself is offline/unavailable, the command can return an unavailable-root error rather than treating the entire library as deleted. This is intentional safety behavior.

## Features still in development

The following should not be described as finished:

- Face detection and recognition
- People grouping, person merge/review and portable face regions
- OCR and text-in-image search
- GPU / DirectML / CUDA acceleration
- Background AI queue with pause/resume/progress and smart incremental scheduling
- Automatic AI model download/catalog management
- Full EXIF/QuickTime capture-date timeline
- Full RAW rendering and RAW-specific color handling
- Complete hierarchical XMP editing/merging
- Non-destructive photo editing and export presets
- Safe deletion/trash workflows
- Fully offline map tiles
- Metadata-based Apple Live Photo asset pairing
- Immich API synchronization and person mapping

## Development setup

Open-Photo is built with Tauri 2, React 19, TypeScript, Rust and SQLite.

Recommended Windows development environment:

- Windows 10/11
- Node.js 22 (matches CI)
- Rust stable with rustfmt and Clippy
- Tauri 2 Windows prerequisites, including the Microsoft C++ build tools and WebView2 runtime

Clone and install:

~~~powershell
git clone https://github.com/MieleMadness/Open-Photo.git
cd Open-Photo
npm install
npm run tauri dev
~~~

Useful validation commands:

~~~powershell
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build
~~~

The Windows CI runs these gates before publishing the installer artifact.

## Version policy

During 0.x development:

- If the previous build is **green**, feature work advances the **minor** version.
- If the previous build is **red**, the repair advances the **patch** version.
- A major release is reserved for an explicitly approved main release.

The version must match in package.json, src-tauri/Cargo.toml and src-tauri/tauri.conf.json.

## Privacy and network behavior

Open-Photo does not require an account.

Local library scanning, thumbnails, indexes, ratings, duplicate checks and AI inference are designed to stay on the computer.

Known network-sensitive behavior:

- The Map view loads OpenStreetMap tiles when opened.
- AI model files are downloaded manually by the user from their chosen source; Open-Photo does not currently fetch them itself.
- Future Immich integration is not implemented.

## Repository and licensing status

The GitHub repository is currently **private** and GitHub reports **no repository license**. The project is being developed toward an open-source release, but public reuse rights should not be assumed until a license file is deliberately added.

Third-party dependencies and AI model assets retain their own licenses and usage terms.

## Additional documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Historical milestone plan](docs/MILESTONES.md)
- [Contributing](CONTRIBUTING.md)
- [Changelog](CHANGELOG.md)

The Windows installer includes the linked DirectML and Microsoft C++ runtime files beside the app, avoiding a separate runtime setup step. See [bundled AI packaging](docs/AI_MODEL_BUNDLE.md).

### Video release checks in 0.56.2

Updater installation now waits for project saves and refuses to interrupt an active or starting video export. Phase 6 also has a separate full-recording acceptance mode for one continuous hour-scale export, rather than only distant short windows. See [video acceptance](docs/VIDEO_ACCEPTANCE.md) and [update protection](docs/UPDATES.md). These development changes do not publish a public signed updater release.

Workspace activation now clears the prior library’s scan summary and invalidates its pending scan/AI results. The sidebar reads the actual installed version instead of a hard-coded preview label.

Generated video exports and compatible previews now include regular H.264 keyframes so long recordings can seek without decoding from the beginning. Original source files remain unchanged.

### One timeline for one or many videos — 0.56.8

Open a video's **Edit** action, or select several videos in the Library and choose **Create video from selection…**. Both open the same editor. Add videos from any registered folder in the current workspace with **Add videos…**. Each workspace can keep several named editing projects; each project contains one assembled sequence, not separate edits per video. The workspace dropdown stays at the top left.

Select a timeline clip to trim, rotate, flip, crop, adjust brightness/contrast or change its original audio gain/mute. Split at the playhead, drag to reorder (or use Move earlier/later), delete with the gap closed, or append a source again. Undo/redo and revision-safe autosave retain these edits. Previous saves can be recovered as a new copy. Portable project copies reference originals; missing sources require verified relinking.

**Preview project edits** builds one continuous video in the preview stage. Its playback and timeline playhead are linked. **Show original source** returns to source playback. Changing edits invalidates the compiled preview. **Export project MP4…** creates a new H.264 SDR MP4 with linked original audio; silent/muted intervals remain silent. Multi-track sources require explicit first-track acknowledgement for export. Existing files are never overwritten.

One clip preserves source frame timing. Joined clips use 30 or 60 fps. Choose a source/project, landscape, portrait or square canvas and fit/fill, then an independent Project / up to 1080p / up to 4K resolution preset. Presets keep the project shape and do not enlarge a smaller canvas; enlarging a canvas cannot add source detail. HDR/wide-gamut conversion, photos, overlays, music and transitions are not yet available. See [project instructions](docs/VIDEO_PROJECTS.md) and [rendering architecture](docs/VIDEO_SEQUENCE_RENDERING.md).

Development tests now use short media. Hour-scale stress checks remain available only when explicitly requested; further long-form work is deferred to 1.x. Physical drive-removal and actual disk-full checks remain on the pre-v1.0 release checklist.

### Compact navigation and viewer — 0.56.12

Use **Collapse menu** beside the Open-Photo name to switch to an icon rail; **Expand menu** restores labels. Your choice is saved. Workspace selection stays at the top left in both modes; hover or focus navigation icons for labels. On short windows, scroll the navigation list to reach its remaining sections. Rows keep compact spacing on tall windows.

Green labels above page titles identify each section. File Details uses **Edit** to open the shared video editor, **Fullscreen** to enlarge viewing and **Restore** to return. The full filename stays in the summary below the toolbar. Map sizing adapts when menu width changes.

### Desktop editing layout — 0.56.13

Open the Library video editor or choose **Edit** on a video. Import additional videos into the left media panel, search their filenames, select a source and use **Add clip** to append it. Select a timeline clip to trim, rotate, crop or adjust its linked audio in the right inspector. The timeline stays below the preview while panels scroll independently.

Use the two panel buttons near **Export** to show/hide media and clip controls. On narrower windows they open beside/over the preview; the timeline stays visible. **Project** contains project switching, portable copies, previous saves and recovery. Escape or clicking outside closes that menu.

**Source preview** shows the original. **Preview project edits** builds the continuous edited sequence in the same stage. Editing invalidates an older compiled preview. Extra source-player tools remain under expandable sections. **Export** creates a new MP4 using the canvas/export settings in the inspector; invalid drafts are revealed and must be corrected first.

This patch establishes the layout. Timeline filmstrips/trim handles, photo clips, audio waveforms and later social tools remain follow-up work. See [the editor layout guide](docs/EDITOR_LAYOUT.md).

### Timeline navigation — 0.56.14

Drag the time ruler to seek, or focus it and use the arrow keys. Labels adapt to timeline zoom. Clip thumbnails identify original sources; they are poster images, not frame-by-frame filmstrips. Each clip labels linked, muted or silent original audio. Drag onto the left/right half of another clip to insert before/after it; a marker shows the destination. Unchanged drops do not create undo steps. Move earlier/later and numeric trims remain available in the inspector.

### Timeline trim handles — 0.56.15

Select a timeline clip, then drag its left/right edge to change its source start/end. A temporary outline and time readout show the pending range. Releasing commits the trim and closes the sequence gap; one Undo restores the entire gesture. Escape, pointer cancellation, focus loss or a changed project discards the pending trim.

Focus a handle and use Left/Right for small adjustments, Shift+Left/Right for ten steps, or Home/End for the available limits. Source boundaries and the minimum kept duration are enforced. Numeric trim fields remain available for precise entry, particularly for very narrow clips; zoom in to make handles easier to grab. The original media stays unchanged. Preview remains explicitly source versus rendered project output.

### Resize the editor — 0.56.16

Drag the horizontal divider above the timeline upward for more timeline space, or downward for a larger preview. Your preference is saved and adapts to the available window space. Focus the divider and use Up/Down (Shift for larger changes), Home/End for limits, or double-click to reset. Escape cancels an active drag. Window changes and notices keep the areas within the available space. Resizing changes the layout only; it does not modify project edits or undo history.

### Inspector tasks — 0.56.20

Use **Clip** for the selected timeline clip and **Canvas & export** for project shape, fit, frame rate and export resolution. The top **Canvas** button opens and focuses those settings directly. Left/Right and Home/End navigate the tabs. Selecting a timeline clip returns to Clip controls. Switching tabs or hiding controls preserves unfinished numeric entries. Export reveals the Clip tab and focuses any invalid clip entry before proceeding.


### Photos in a continuous video — 0.56.21

JPEG, PNG, BMP and TIFF photos use the same timeline, autosave, history, relinking and safe export as video clips. New photos start at three seconds; select a photo and change **Photo duration (seconds)** or drag its trim handles. Split, reorder, repeat and ripple-delete photos like other clips. Rotate, flip, crop, brightness and contrast apply to stills; photo clips have no original audio controls. **Preview project edits** shows the assembled result. The source stage shows the original photo.

Photo-only and mixed sequences use the project's 30/60 fps clock. Original video audio stays linked to its clip; photo intervals are silent. MP4/H.264 remains the tested output. Transparent pixels render against black and embedded photo orientation is honored. Still clips support 0.04–600 seconds within the existing 50-source/200-clip/two-hour project bounds. Timeline photos are bounded to 250 MB, 50 megapixels and 20,000 pixels per edge. HEIC, GIF, WebP and animated PNG timeline imports are not supported yet; existing Library support is unchanged. Older video projects load through a validated schema migration; portable references and fingerprints remain intact.

Fresh installations now start video playback at normal volume. A deliberately saved zero-volume setting is still honored. Text, music, transitions, real sampled filmstrips and installed Windows acceptance remain future work. Long-form optimization stays deferred to 1.x.


### Browsing and search — 0.56.22

- **Library:** search sits in the compact toolbar; **Filters & sort** contains rating, media-type and sort choices. Thumbnail size is just above the grid on the right. Search tips and the old Search and library tools section are removed. Image / Live image / Video labels stay visible; match reasons remain available on hover and in File Details.
- **Edits:** use the left navigation to create or resume a video project. Select media in Library to reveal **Create video from selection…**; photo/video projects still share one continuous editor.
- **Sync:** startup and workspace switching restore saved index contents without scanning source folders. Click **Sync** in Library or **Sync now** in Folders to discover filesystem changes. Adding a folder explicitly imports it. Automatic sync timers and watcher-driven updates are disabled, including old saved Auto-sync settings. An empty saved index needs a manual Sync. Offline/failed folders retain known media during a partial refresh; no original is changed.
- **Folders / Collections:** use **List / Tiles**. Each section remembers its view per workspace. **Find Exact Duplicates** and **Find Similar Photos** are under Folders → Library cleanup; review never deletes media. Existing manual AI/text indexing tools are under Settings → Local content indexes.
- **Search:** after about 400ms without typing, the full query runs, including local semantic matches when AI is enabled. Enter/Search starts immediately. Previous results stay visible with an updating state until the new query finishes; changing workspace or AI state discards incompatible evidence. **Clear search** restores browsing. Provider failures leave metadata matches available.

Automatic local AI indexing, counters/folder exclusions and expanded viewers are implemented. The account-bound private vault is implemented as a gated local preview; see [Phase K](docs/PHASE_K_VAULT.md). Signed Preview updates still require channel publication and installed upgrade acceptance; see [the feedback roadmap](docs/AI_VIEWER_VAULT_ROADMAP.md).

Close and update installation wait for queued settings as well as project saves. If settings cannot be saved, keep the app open and use **Retry saving**; discarding project edits does not discard settings. Explicit uninstall data removal includes the AI indexing queue and its SQLite companion files.
Embedded NEF/ARW previews use the shared 20,000-pixel edge, 50-megapixel and 256 MB decoder allocation limits, with a 75 MB encoded-preview cap. RAW orientation continues to come from the RAW metadata.

AI source freshness uses one version containing size, precise modification time and a streamed SHA-256 digest. **Sync Now** upgrades older saved libraries; legacy AI results remain hidden until reindexed. Sync reads media content to detect replacements with preserved timestamps, so large libraries can take longer. Hashing uses bounded scratch memory, leaves sources untouched and keeps the previous saved snapshot if a source cannot be read consistently.


Desktop settings load directly from SQLite into the live memory store. Large ratings, collections and workspace settings no longer need to fit in browser storage. Browser storage is used only for legacy migration and a bounded theme/accent cache; failures there do not block native startup or saving. **Retry saving** uses the latest live values.

Map tooltips display filenames as literal text, including ampersands and markup-like characters.

See [0.56.67 audit integration](docs/AUDIT_INTEGRATION_0_56_67.md) for the combined fixes and verification boundaries.

The native XMP safety suite now includes bounded independent-process Windows
replacement experiments. See [sharing characterization](docs/XMP_WINDOWS_SHARING_EXPERIMENT.md)
and [remaining publication gates](docs/XMP_PUBLICATION_PROTOCOL.md). These checks
are development evidence; the production external-editor race remains open.

Additional local Windows XMP experiments cover writer-first process coordination,
hardlink file identities and parent-directory rename/rebinding. The experiment
notes distinguish observed sharing behavior from pending production guarantees.
