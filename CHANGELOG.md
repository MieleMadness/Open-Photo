## Unreleased — Saved settings

- Settings saved by a newer version of Open-Photo are no longer marked as older ones. The app leaves them unchanged and asks for an update.

## Unreleased — Open File Location

- Reveal a saved photo or video in Windows Explorer from the library grid or list. The action is available by right-click and keyboard.
- Close the menu when focus leaves or the item disappears. Switching layouts during a settings save no longer leaves Open File Location disabled.

## Unreleased — Exports

- Remove an unfinished photo or video export that a crash left behind. This happens during later exports to the same folder, and only when a private creation record and the file's identity both match and the file stayed unchanged for a day. Any other file is kept.
- Another program can no longer replace the temporary file of a photo or video export while it is written. Cancelling or finishing an export never deletes or publishes a file that took its name. On drives other than local NTFS, a cancelled or failed export can leave its temporary file, emptied where possible.

## Unreleased — Shared AI

- Answer the first typed search in about 0.4 s, down from 0.54 s, with 10,000 generated photos and no search model loaded. 95% took 493 ms or less on a quiet PC. Typed search also uses about 45 MiB less memory. Every model file is still checked in full before each load. See [measurements](docs/LARGE_LIBRARY_INDEXING_11B.md#compact-tokenizer-reading-ahead-and-reused-query-memory).

- Shorten the first typed search a little more. With 10,000 generated photos, the median fell from about 640 to 550–610 ms with no search model loaded, and from about 270 to 205 ms after pasting text. See [measurements](docs/LARGE_LIBRARY_INDEXING_11B.md#weights-and-photo-index-ready-sooner).

- Answer the first typed search sooner. With 10,000 generated photos and no search model loaded, the median fell from about 1.15 s to 0.63–0.84 s. Searches with the model loaded are usually faster too. Every model file is still checked in full before each load. See [measurements](docs/LARGE_LIBRARY_INDEXING_11B.md#first-search-with-no-model-loaded).

- Answer typed searches while photos are being recognized. A search no longer waits for the current photo, which took about 13 s on the CPU, and the photo is not started again. See [measurements](docs/LARGE_LIBRARY_INDEXING_11B.md#searches-while-photos-are-recognized).

- Answer typed photo searches faster. The search model starts to load while you type and stays ready for two minutes. With 10,000 generated photos and the model loaded, 95% of searches took 406 ms or less. See [measurements](docs/LARGE_LIBRARY_INDEXING_11B.md#typed-searches).

- Show indexing progress, time left and the active processing device in Settings. Pause stays in effect until Resume, also after a restart. **Cancel remaining** skips unfinished files, which can be queued again later. See [the dashboard](docs/INDEXING_DASHBOARD_PROPOSAL.md).

- Read up to 250,000 photos and videos in one library folder, up from 40,000 files. Search all recognized text, named People and video frames instead of the first 50,000 rows of each. Sync writes only changed files to the library.

- Let Stop take effect while the GPU works on a photo, in private library 0.1.25. The GPU build remains off by default.

- Search every indexed photo in large libraries instead of the first 50,000. Keep the indexing queue fast as it grows, reuse recognition for moved, copied or touched photos, and report progress, speed and time left for each AI service. See [measurements](docs/LARGE_LIBRARY_INDEXING_11B.md).

- Add photo search recognition on Windows GPUs behind the `gpu-recognition` build feature, off by default, with CPU fallback. Pause now also interrupts a photo that is already being recognized, on CPU and GPU. See [measurements](docs/GPU_RECOGNITION_11A.md).

- Allow optional hosts to manage helper threads for four-thread CPU vision sessions in private library 0.1.23. Keep Open Photo's default CPU policy.

- Reuse verified graph definitions and constant prefixes during streamed CPU model setup in private library 0.1.22. Avoid four duplicate file opens with both encoders enabled. Report captured byte counts in diagnostics.

- Split diagnostic startup time in private library 0.1.21 into file checks, opening, host callbacks, tokenizer capture and closing, alongside existing read and hash measurements. Retain the original bundle checks.

- Add per-file verification timings to diagnostic startup reports in private library 0.1.20. The counters distinguish read calls, hashing and other work, and identify the longest read by byte offset. Normal builds omit timing collection.

- Reduce tokenizer startup work in private library 0.1.19. Use the verified input once, reserve the vocabulary and read the pinned merge pairs directly. The tokenizers library still builds the BPE model and the text pipeline.

- Speed up streamed CPU vision initialization in private library 0.1.18. Load 65 small constants together and share one external range across 113 projections. Check each final graph before creating the session.

- Reduce initialization work for hosts using streamed text weights in private library 0.1.17. Group the external projection data and read the small text constants together. Verify the resulting graph before creating the session.

- Load the pinned Gemma tokenizer directly as BPE in private library 0.1.16 to reduce startup allocations. Compare the full vocabulary and generated multilingual encodings against the generic loader.

- Add a vision scheduling comparison in private library 0.1.15. Hosts can opt into larger dynamic work blocks on a four-thread CPU vision pool while preserving the text and memory policies.

- Limit growth of the per-image vision allocator in private library 0.1.14 with smaller, separately verified feed-forward groups.

- Add per-image scratch memory reuse for the compact four-thread CPU vision path in private library 0.1.13. Keep the small output independent of temporary storage. Cancellation covers both vision and text.

- Add opt-in concurrent CPU model setup in private library 0.1.12. Keep host admission and result checks on the calling thread. Use runtime-selected AVX2 for streamed Q8 weight decoding on supported x86-64 systems.

- Reduce CPU vision scratch space in private library 0.1.11. Group feed-forward rows, combine rotary calculations and drop the unused mask channels on verified unpadded input. Open Photo defaults and the GPU graph are unchanged.

- Extend on-demand weight decoding to CPU image recognition in private library 0.1.10. The GPU vision graph is unchanged.

- Add optional CPU processing for the pinned Q8 model in private library 0.1.9. Decode one weight matrix at a time for queries and the final image calculation. Open Photo keeps its existing defaults.

- Keep the vision activation on the graphics processor in the private Windows diagnostic 0.1.8. Verify provider placement and transfer sizes alongside reference results.

- Reduce temporary GPU memory in the Windows image recognition diagnostic by processing attention queries in three groups. Check every group against the full image and verify the resulting graph in private library 0.1.7.

- Add a Windows diagnostic for Gemma image recognition with DirectML in the private native library 0.1.6. Check GPU execution, results and CPU fallback while keeping both applications on CPU.

- Let four-thread desktop search sessions use three threads for text calculations while retaining four for vision. The shared library leaves existing host defaults unchanged.

- Add optional variable-length vision inputs to the private native library 0.1.4. Check for trailing padding before shortening the input and compare the resulting vectors against full-length inference.

## Unreleased — Content editing

- Use recent 4K playback timing to request one early recovery window when losses recur at regular intervals. Reset the estimate after seeks, playback-rate changes and interruptions. The editor keeps its existing frame rate and audio timing.

- Keep project preview time updates local to the controls that use them. Reuse clip durations and source lookups when drawing the timeline.

- Give video playback priority between background face and text recognition steps, before probing videos and before sampling frames. Lower Windows process priority for background frame extraction only.

- Give the 4K decoder a short head start when its current buffered range runs low. Account for playback speed, gaps between ranges and the natural end of a clip. Keep recovery requests at least five seconds apart.

- Speed up direct video edits in workspaces with many saved drafts. Match candidates by source hash, verify the saved project and file size, and skip reading completed migrations.

- Load saved projects when the Project menu opens during a direct edit. Keep lookup failures and migration warnings separate from save errors and let users retry the list.
- Skip unchanged volume writes and redundant playback control updates during startup. Native controls use the current video duration for keyboard seeking.
- Reuse unchanged library rows behind the viewer and skip scanning photos for map years when there are no GPS points.

- Keep missing posters queued while 4K footage plays. Resume after pausing or leaving the player. Give the active edit priority over rendering the recent-project menu.
- Give the player a brief recovery window after a dropped 4K frame. Let background photo and video analysis yield at model checkpoints while preserving cancellation and explicit searches.
- Speed up full-file verification of large originals and cached previews with Windows SHA-256. Keep the portable implementation for small files, other platforms and unavailable providers.

- Reuse verified library posters when opening the same video in the editor. Keep queued library work on hold across Edit and avoid a second poster decode in the player, bin and timeline.
- On Windows, verify disk-cached video images with one full read when the source can be held read-only. Retain the full recheck when a writer or uncertain file identity prevents that optimization.
- Skip passive AI progress reports while the video editor is open and retrieve current totals on return. Explicit refreshes and AI indexing remain active.

- Avoid a second full-file hash when the Windows editor holds the same verified video open read-only. Other cases retain full verification and exports still recheck their sources.
- Share poster requests between the timeline and media bin, list saved projects once on direct open and keep AI progress updates from re-rendering an unchanged editor. New timeline samples wait for playback to stop.
- Let video decoding take precedence over active background indexing on Windows by temporarily lowering the indexing thread's scheduling priority. Explicit searches keep their usual priority.

- Stop hidden library thumbnails and hover videos competing with playback. Keep cached previews and visible filmstrip requests available. Let the viewer, source editor and continuous preview request a short pause before the next background AI item when the browser reports repeated frame drops.
- Reuse owned RGB photo data during AI preparation and compare rotated, mirrored and transparent images against the Offline archive worker.

- Reduce dropped frames at video startup by removing rounded clipping on the moving image and skipping backdrop blur and entrance motion in the video viewer.
- Avoid rescanning unchanged AI queue counts on each active poll. Keep manual refreshes and failure searches current.
- Add an opt-in Open Photo CPU comparison against the same synthetic 24 MP input used by the Offline worker.

- Give video startup, seeking and buffering priority over new background tasks. Check the media path off the window thread. Reuse verified library posters and skip decoding video for brief pointer crossings.
- Keep the grid visible during search and prevent bulk selection while results are pending or the query is invalid.

- Fit long compatibility previews to the cache budget. Avoid seeking to the current frame on startup and skip redundant playback updates in the viewer and editor.
- Reuse library dates, paths and selection totals. Skip empty search ranking and defer tag and memory summaries until needed.
- Give previews and exports priority over new background AI work, reduce idle polling and count index status across folders in one pass.

- Show temporary color feedback during photo adjustments and combine drag events into one native render on release. Process 8-bit RGB and RGBA tone changes in place and resize large previews in bounded rows.
- Skip hidden filmstrips in the video editor and viewer. Reuse project metadata and let original playback start while inspection runs.

- Place photo tools alongside the preview with undo, redo, per-setting reset, original comparison and an unsaved edit warning. Serialize preview work and wait for valid settings before saving a copy.
- Correct video crop presets after quarter turns. Add drag controls alongside precise brightness, contrast and volume inputs, quick rotation, and a Titles tab for timed text and bottom captions.
- Preview and remove pending XMP tags and support keyboard ratings. Original files and existing write confirmations stay protected.

## Unreleased — AI diagnostics

- Show which AI tools use the selected processor setting. Search stays on CPU. Automatic mode tries DirectML for People and text recognition when available.

## Unreleased — Windows AI startup

- Retry a People or OCR model once on CPU if Automatic mode fails to initialize it. Cancelling the job stops the retry.

## Unreleased — preserve People names across AI devices

- Keep named faces found by a rescan when a later detector refresh misses their locations on an unchanged photo. Conflicting detections and changes to the face embedding model prevent reuse.
- Preserve reviewed names on unchanged group photos when a few components of an otherwise matching face vector differ between CPU and Automatic. Reject broad drift across the vector.
- Keep reviewed names during reindexing when CPU and Automatic return slightly different numbers for the same face. Existing assignments and original photos stay unchanged.

## Unreleased — OCR word spacing

- Separate joined words on photographed signs when the recognizer repeatedly suggests a space. Existing OCR entries refresh through the indexing queue.

## Unreleased — missing faces in group photos

- **Rescan for faces** can now add missed faces to an indexed photo without replacing earlier detections or reviewed identities. The viewer reports how many new faces it found.

## Unreleased — distant group faces

- Improve **Rescan for faces** on photos previously indexed with zero faces. A second pass checks uncertain detections while preserving high-confidence results. Background indexing stays unchanged.

## Unreleased — photo viewer

- Keep AI similarity results and indexing feedback with the selected photo. Ignore late replies after navigation or closing the viewer.

## Unreleased — Unicode matching and cancellable indexed search

- Match People names and OCR evidence with the frontend Unicode normalization while preserving stored spelling in results.
- Cancel and roll back folder exclusion setup when a search is canceled or replaced. Reuse normalized exclusions and the SQLite insert while preparing the scope.

## Unreleased — rescan a photo for distant faces

- Add a higher-resolution People rescan from the photo viewer for a current photo with a verified zero-face result. Preserve existing nonempty results and reviewed identities.

## Unreleased — preserve long text lines during OCR

- Use one bounded wider recognizer input for text lines that would be compressed at 320 pixels. Update the OCR cache and queue policy so affected results can be reindexed.

## Unreleased — recover distant faces from weak detections

- Run one 640-pixel confirmation and recovery pass for low-confidence 320-pixel results. Preserve retained face geometry and check cancellation before running the extra inference.
- Version the People detector and queue policy so older People results are reindexed. The SFace model and reviewed identity key format remain compatible.

## Unreleased — current People and AI report totals

- Count People results only when their source ledger matches the current visible photo. Retain verified zero-face results.
- Apply the same current-source predicate and SQLite snapshot to AI failure rows and their pagination total. Keep Sync errors for sources that still lack a version.

## Unreleased — test-gated Family Tree storage

- Accept the same Family Tree schema across Windows and Unix line endings. Preserve SQLite recovery files and recheck the workspace and destination before publishing a snapshot.
- Add native SQLite groundwork for workspace-owned datasets and people with independent identities, transactional migrations and a workspace publication check.
- Refuse a pending genealogy write if a separate settings connection changed the workspace or still holds the SQLite writer slot. Require a current schema and foreign-key enforcement before creating records.
- Add test-gated SQLite snapshots and restore into a new destination. Refuse unrecognized schemas, corrupt files, other workspaces, and existing destinations.
- Require the expected versioned SQLite schema before migration and record writes, using the same schema check as snapshots.

## 0.56.166 — improve wide OCR crops (unreleased)

- Expand wide, thin text regions vertically with a bound based on neighboring lines. Reindex OCR produced by earlier crop policies. [Scope and verification](docs/AI_QUALITY_0_56_166.md)

## 0.56.165 — restore OCR spaces and separate ambiguous faces (unreleased)

- Decode both space classes from the pinned English OCR recognizer. Schedule OCR rows made with the prior decoder for reindexing.
- Keep previously unlinked faces separate when multiple People groups pass the similarity cutoff. Preserve reviewed identity links. [Scope and verification](docs/AI_QUALITY_0_56_165.md)

## 0.56.164 — check workspace policy at AI publication (unreleased)

- Guard direct Semantic and manual Semantic, OCR and People cache commits with the workspace policy revision captured at admission.
- Bind People grouping to the saved workspace, read candidates in the grouping transaction and require current policy at commit. Preserve reviewed names and links. [Scope and verification](docs/AI_WORKSPACE_PUBLICATION_0_56_164.md)

## 0.56.163 — generation-gate video AI staging (unreleased)

- Apply the indexing generation gate to staging replacement, stale frame cleanup and frame inserts. Verify that the expected staged source still owns frame inserts and final publication. [Scope and verification](docs/VIDEO_AI_STAGE_FENCE_0_56_163.md)

## 0.56.162 — refresh manual AI batch policy (unreleased)

- Check the saved AI opt-in, workspace, root and exclusions after startup and image admission. Stop a batch whose workspace scope has changed, and reject newly excluded paths before inference or cache access. [Scope and verification](docs/AI_BATCH_POLICY_0_56_162.md)

## 0.56.161 — manual AI batch cancellation (unreleased)

- Add cancellable job IDs for existing Semantic, OCR and People batch commands. Cancel queued startup and later images while allowing an admitted unit to finish. Report cancelled images alongside existing counts. [Command contract and verification](docs/AI_BATCH_CANCELLATION_0_56_161.md)

## 0.56.160 — explicit OCR/People compute policy (unreleased)

- Request one intra-op thread, one inter-op thread and sequential graph execution in the common OCR/People session builder. Preserve shared idle-pool settings, DirectML-first Automatic selection and CPU fallback. Gemma's existing shipping thread setting is unchanged.
- Record actual linked runtime build information and validate bundled CPU inference. This is an ORT-managed compute policy, not a process-wide CPU cap or throughput claim. See [scope and evidence](docs/AI_COMPUTE_POLICY_0_56_160.md).

## 0.56.159 — bound retained AI model groups (unreleased)

- Share one retained-model slot across automatic photo/video indexing and manual semantic/OCR/People batches. Acquire it before inference admission/model loading; release models before the slot on generation changes, completion or failure. Keep foreground work independent of residency waits.
- Add cancellation, partial-load/unwind, detached-worker and foreground-progress regressions. This limits audited model-group owners, not RAM bytes, provider caches or waiting task count. See [scope and evidence](docs/AI_RETAINED_RESIDENCY_0_56_159.md).

## 0.56.158 — numbered roadmap and background model replacement (unreleased)

- Add the owner's numbered 20-item development/acceptance tracker and complete the AI resource-ownership audit.
- Drop the previous background service worker before loading its replacement; cancelled/failed loads leave the slot empty. Preserve same-service reuse, admission and source/publication fences. Add destruction-order and cancellation/retry regression tests. See [scope and evidence](docs/AI_WORKER_REPLACEMENT_0_56_158.md).

## 0.56.157 — shared ORT idle-pool policy (unreleased)

- Add a reusable independent/non-spinning ORT session-pool helper to private `miele-photo-ai-native` 0.1.1; use it in Gemma and Open Photo's OCR/People builders. Preserve caller thread counts, providers, execution mode, vector spaces and host environment lifetime.
- Keep resource-budget/retained-session limits open; verify synthetic Gemma vector parity and real bundled CPU inference under the configured policy. See [scope and evidence](docs/AI_IDLE_POOL_0_56_157.md).

## 0.56.156 — per-image admission for AI batches (unreleased)

- Share lower-priority admission across semantic/OCR/People batch initialization and each complete image unit. Release between images so registered foreground work runs before the next unit; retain admission through existing source checks, inference and publication.
- Preserve session reuse, limits, source/exclusion policy and result/error counts. Validate device preferences before waiting. Add synchronized startup/image/transaction scheduling and detached-worker ownership tests. See [scope and evidence](docs/BATCH_AI_ADMISSION_0_56_156.md).

## 0.56.155 — shared admission for direct semantic commands (unreleased)

- Admit `ai_index_semantic_image`, `ai_find_similar_by_photo` and `ai_search_semantic_text` through the existing foreground gate. Keep source/exclusion checks, inference/ranking and cache publication inside the blocking worker's permit lifetime, without changing IPC success contracts.
- Extend command-level early-validation/queued-drop tests and verify admission ownership through a real SQLite commit. Preserve direct publication/source validation and existing background fences. See [scope and evidence](docs/SEMANTIC_COMMAND_ADMISSION_0_56_155.md).

## 0.56.154 — shared admission for one-shot AI commands (unreleased)

- Admit `ai_run_semantic_text`, `ai_run_semantic_image`, `ai_ocr_photo` and `ai_detect_faces` through the same foreground gate as workspace search; move model/source/native work onto blocking workers that retain admission through completion.
- Preserve wire contracts, input validation, model/provider policy and source protections. Add queue-drop, active-worker ownership, FIFO, failure/panic cleanup and early-validation regressions plus generated-only command acceptance. See [scope and evidence](docs/DIRECT_AI_ADMISSION_0_56_154.md).

## 0.56.153 — cooperative OCR/People cancellation checkpoints (unreleased)

- Pass background generations through OCR/People model loading and processing; check before source access, around detection and before/after each region or face operation. Share the checked item collector so invalidation discards pending results and prevents the next item.
- Preserve direct/batch wrappers, inference/preprocessing/model/provider policy, reviewed identity data and final publication fences. Add generation-aware item/admission regressions and generated-only real-model cancellation/recovery acceptance. See [scope and evidence](docs/OCR_PEOPLE_CHECKPOINTS_0_56_153.md).

## 0.56.152 — generation-fenced background People cache publication (unreleased)

- Prepare face embedding replacement, index state and source-version ledger as one transaction; gate the background worker's final commit on its indexing generation. Refused publication rolls back and leaves work pending for retry.
- Preserve reviewed person IDs/names/face assignments, separate grouping behavior, direct/batch publication, source verification, models and serialization. Add real-SQLite stale/busy/success/failure/source-replacement and no-face-result regressions. See [scope and evidence](docs/PEOPLE_PUBLICATION_0_56_152.md).

## 0.56.151 — generation-fenced background OCR publication (unreleased)

- Prepare OCR text, region JSON, detector/recognizer keys and source-version ledger in one transaction; gate the background worker's final commit on its current indexing generation. Preserve the old result on invalidation, contention or commit failure, and return incomplete work for retry rather than marking it indexed.
- Preserve direct/batch publication, source verification, OCR models and serialization. Add real-SQLite stale/busy/success/failure/source-replacement and valid-empty-result coverage. See [scope and evidence](docs/OCR_PUBLICATION_0_56_151.md).

## 0.56.150 — sampled-video Gemma cancellation checkpoints (unreleased)

- Use the video worker's generation fence for model admission, bounded verification reads, shared frame-inference boundaries and existing FFmpeg cancellation. Reject obsolete work before engine/source access and check around probe, decode, deduplication and staging operations.
- Share the checked dynamic-image adapter between background photos and video frames. Preserve final generation-fenced publication, resumable staging, one-thread CPU execution and the same vector space. Extend generated cancellation/resume acceptance. See [scope and evidence](docs/VIDEO_GEMMA_CHECKPOINTS_0_56_150.md).

## 0.56.149 — generation-fenced sampled-video publication (unreleased)

- Bind both final sampled-video publication paths to the existing background generation fence. Prepare searchable frames, video state, source-version ledger and staging cleanup together; commit only under the current generation, rolling back on invalidation, control contention or SQLite failure.
- Retain source verification outside the control lock, invisible resumable staging, prior cached data, model keys and CPU settings. Add real-transaction cancellation/contention/failure/source-replacement tests and retain generated-video inference/resume acceptance. See [scope and evidence](docs/VIDEO_PUBLICATION_0_56_149.md).

## 0.56.148 — foreground Gemma search checkpoints (unreleased)

- Pass workspace request cancellation/replacement checks into shared Gemma query-only loading, bounded artifact reads and query graph boundaries. Discard a completed vector when canceled, check again before semantic lookup and return the existing canceled response before the final exclusions query when cancellation is observed.
- Preserve validation, token counts, response shapes, admission ownership, one-thread CPU execution and the 512-value model space. Add request-serial/early-cancellation regressions and generated-only text loading/query cancellation acceptance. See [scope and evidence](docs/GEMMA_SEARCH_CHECKPOINTS_0_56_148.md).

## 0.56.147 — background Gemma generation checkpoints (unreleased)

- Wire background photo-indexing generations into the shared Gemma loader, bounded artifact reads and image graph boundaries. Check before/after source decoding and before opening the worker's cache database after loading; skip remaining work when a generation becomes obsolete.
- Preserve final transactional publication fencing, source checks, CPU/one-thread policy, model keys and 512-value vectors. Add early-cancellation regressions and generated-only loading/vision cancellation plus session-reuse acceptance. Direct/batch, foreground query and other services retain their existing cancellation behavior. See [scope and evidence](docs/GEMMA_GENERATION_CHECKPOINTS_0_56_147.md).

## 0.56.146 — shared native photo-AI backend (unreleased)

- Extract pinned Gemma bundle verification, manifest, tokenizer and CPU graph sessions into private `miele-photo-ai-native` 0.1.0; consume it through Open Photo's decoding/runtime adapter and remove the duplicate implementation.
- Add cooperative load/inference checkpoints and generated-only cancellation/reuse coverage. Retain model pins, 512-value space, one-thread shipping policy, app-owned source/generation/publication guards and existing caches. Offline adoption and app wiring of the new checkpoint callbacks remain pending. See [scope and evidence](docs/SHARED_NATIVE_AI_0_56_146.md).

## 0.56.145 — shared photo-AI core foundation (unreleased)

- Extract Gemma RGB preprocessing, query formatting, vector validation/normalization and model-space constants into the private dependency-free `miele-photo-ai-core` 0.1.0 package; make Open Photo use it and remove the local duplicate numeric implementation.
- Reuse Offline's canonical model-pack path rules in a shared helper used by the native manifest verifier. Record the read-only Offline runtime/storage comparison, incompatible vector spaces and a versioned native-adapter migration plan. Keep existing caches, source/privacy checks and one-thread execution. Add standalone consumer/golden tests and fingerprint the shared implementation in profiling invocations. See [scope and evidence](docs/SHARED_AI_WITH_OFFLINE.md).

## 0.56.144 — generation-fenced background Gemma photo publication (unreleased)

- Bind the final background photo-embedding SQLite commit to the AI generation used by pause/exclusion/configuration changes; roll back prepared vectors and source-version ledger changes on invalidation/contention. Keep inference/source hashing outside the control lock and preserve existing verification.
- Fence the queue's running marker after model construction; check background cancellation around processing. Add real-transaction rollback, commit-ordering, source-replacement and poison/failure tests. Direct image/batch, video/People/OCR cache publication and active ONNX cancellation remain outstanding. See [scope and evidence](docs/GEMMA_PUBLICATION_0_56_144.md).

## 0.56.143 — cancel-aware workspace AI admission (unreleased)

- Let queued workspace searches observe cancellation/request replacement at shared and per-window gates; preserve foreground FIFO positions and drop canceled waiters without releasing active work.
- Replace background FIFO reservation with cancellation-aware retries and recheck search priority at admission. Register searches globally before their per-window scope, retaining permits inside blocking workers. Add seven contention/cancellation/order regressions; retain one-thread Gemma execution and outstanding active-inference/resource gates. See [scope and evidence](docs/AI_ADMISSION_0_56_143.md).

## 0.56.142 — single-admission native Gemma inference (unreleased)

- Extend the explicit CPU probe to bounded 1/2/4 intra-op threads per session, three generated aspect/pattern cases, vector parity and Windows phase-memory measurements. Keep shipping inference at one thread and preserve full model checks; see [experiment scope](docs/GEMMA_CPU_THREAD_PROBE.md).
- Add test-only phase profiling and an offline runner for ordinary versus selected optimized test paths, with source hashes, new-report guards and unchanged-vector checks. Shipping inference and app version are unchanged by this diagnostic follow-up. See [scope and results](docs/GEMMA_PHASE_PROFILE.md).
- Remove redundant bundle verification from direct text search, direct image indexing, image batch startup and background image-worker startup by carrying the admitted session's model key. Preserve full pinned-bundle validation for every new session and existing source/publication safeguards.
- Share text inference/token counting between search and the explicit text command; keep internal model keys out of text/image IPC. Reject invalid input/device preferences before model access and add compatibility/early-rejection regressions. See [scope and validation](docs/GEMMA_ADMISSION_0_56_142.md).

## 0.56.141 — native Windows EmbeddingGemma 2 semantic backend (unreleased)

- Add an explicit generated-only native CPU reuse/reload probe with per-phase timing, Windows process memory, fixture/vector fingerprints and no-overwrite reports. This test-only follow-up does not change app behavior or establish resource/quality acceptance. See [diagnostic scope](docs/GEMMA_NATIVE_LIFETIME_VALIDATION.md).
- Replace active OpenCLIP image/text search and sampled-video embeddings with pinned EmbeddingGemma 2 q8 inference in Rust, using CPU execution, matching image preprocessing and normalized 512-value embeddings. Keep People/OCR models unchanged.
- Store Gemma vectors in a separate database and version image/video/model keys without rewriting the previous OpenCLIP index. Observe both cache stores in cleanup's read-only endpoint checks; register the new private database for existing explicit app-data deletion flows.
- Require the complete ten-file Gemma bundle for readiness, stage fourteen total AI artifacts from verified local sources in offline mode, and include Apache-2.0 model notices. Update settings copy and aligned app/workflow versions.
- Preserve verified experiment history in a local archive/tag and delete its branch as requested. Continue on the latest Windows development baseline. See [evidence and limits](docs/WINDOWS_GEMMA2_0_56_141.md).

## 0.56.140 — local native render admission observation (unreleased)

- Observe audited preview/export entry points before admission validation and workspace/database reads, maintaining overlap through worker registration.
- Retain transition-export observation inside blocking admission reads and their returned handoff, including detached callers and error/panic paths. Source and publication safeguards remain unchanged. See [scope and evidence](docs/LOCAL_CLEANUP_RENDER_ADMISSION_0_56_140.md).

## 0.56.139 — local preview cache-disposal observation (unreleased)

- Observe generated preview-directory disposal independently of worker/registry lifetime, including final status references, failure and unwinding.
- Preserve cache directories when accounting is unavailable; retain best-effort removal behavior and source/XMP safeguards. Ownership, earlier admission and other lifetimes remain outstanding. See [scope and evidence](docs/LOCAL_CLEANUP_PREVIEW_DISPOSAL_0_56_139.md).

## 0.56.138 — local native render-worker endpoints (unreleased)

- Track queued/running preview and export workers independently of registry/status lifetimes and reject cleanup when native endpoint epochs differ or workers remain active.
- Keep accounting private and preserve media/source/publication safeguards; add bounded lifecycle tests. Recycling and undo remain disabled. See [scope and evidence](docs/LOCAL_CLEANUP_RENDER_WORKERS_0_56_138.md).

## 0.56.137 — local editor action work observation (unreleased)

- Observe sequence/crossfade asynchronous action runners through flushes, chooser replies and awaited responses, including after unmount; retain existing rapid-action and workspace guards.
- Observe direct crossfade-copy writes independently, preserving success/error propagation and requiring fresh cleanup review after completion or failure.
- Add chooser, copy, history, replacement, retry and cleanup-invalidation coverage. Background preview/export workers, remaining owners, aliases and execution policy stay outstanding; recycling and undo remain disabled. See [scope and evidence](docs/LOCAL_CLEANUP_EDITOR_ACTIONS_0_56_137.md).

## 0.56.136 — local project migration metadata observation (unreleased)

- Include legacy-to-workspace project migration mappings in both private metadata fingerprints, with bounded field extraction, shared record/byte budgets, duplicate-key rejection and cancellation.
- Preserve mappings for removed workspaces or missing project documents without inferring paths, source/target continuity or selected-media usage. Add read-only adapter and renderer coverage; migration/recovery behavior is unchanged.
- Keep ownership, remaining project/recovery state, aliases and execution policy outstanding; recycling and undo stay disabled. See [scope and evidence](docs/LOCAL_CLEANUP_PROJECT_MIGRATIONS_0_56_136.md).

## 0.56.135 — local read-only waveform cache observation (unreleased)

- Add a dedicated noncreating/nonrepairing observer for existing waveform peak records and their lease, with bounded enumeration/reads, retained Windows identities and fresh endpoint comparison.
- Reject busy, linked, malformed, oversized or unsupported cache entries without deleting/pruning them; retain existing source/parent/cancellation checks before publishing cleanup results.
- Keep opaque cache payloads private and report only namespace-observation limits. Source/range ownership, other owners, aliases and execution policy remain unresolved; recycling and undo stay disabled. See [scope and evidence](docs/LOCAL_CLEANUP_WAVEFORM_CACHE_0_56_135.md).

## 0.56.134 — local waveform work observation (unreleased)

- Observe waveform reservation, measurement and cancellation IPC through response exit, retaining pending work after unmount and source replacement; deduplicate cancellation per effect.
- Await both measurement and cancellation lifetimes without treating cancellation acknowledgement as worker completion. Preserve prompt fallback, explicit retry, measured peaks and global-timeline seeking.
- Add native permit-ownership regression coverage and renderer/cleanup lifecycle cases for late reservations, pending/failed cancellations, malformed IDs, retries, StrictMode and scope replacement.
- Record the mutating cache API boundary and leave cache-file inventory, remaining owners, aliases and execution policy outstanding. Recycling, undo and destructive cleanup stay disabled; installed/physical acceptance remains deferred near V1. See [scope and evidence](docs/LOCAL_CLEANUP_WAVEFORM_WORK_0_56_134.md).

## 0.56.133 — local smart-filter state observation (unreleased)

- Add current and retained smart-filter settings to both private, bounded metadata fingerprints and the cleanup save/staleness guard.
- Validate saved versions, identities and criteria without evaluating filters, inventing member paths or returning private rule metadata; retain shared field, record and byte limits.
- Queue explicit rule creation/removal before intended-state publication, preserve rapid updates and synchronous-admission failures, and stop rewriting rule settings on App mount.
- Keep remaining cache/project/recovery owners, work lifetimes, aliases and execution policy outstanding. Destructive cleanup, recycling and undo stay disabled; installed/physical acceptance remains deferred near V1. See [scope and evidence](docs/LOCAL_CLEANUP_SMART_RULES_0_56_133.md).

## 0.56.132 — local People work and legacy-name observation (unreleased)

- Track foreground grouping and naming from queued intent through both native responses and compatibility saves, retaining observation after unmount and suppressing obsolete scope/generation callbacks.
- Order renderer-local People mutations, coalesce superseded queued refreshes, use newly saved names for later grouping and keep retry-to-refresh work continuously observed. Preserve existing names on App mount.
- Add current/retained legacy name preferences to private bounded metadata fingerprints and cleanup save guards; reject malformed/unsupported maps without repair and never treat opaque IDs as media ownership.
- Retain background/cross-process work, remaining owners, aliases and execution policy as outstanding. Recycling, undo and destructive cleanup stay disabled; installed/physical acceptance remains deferred near V1. See [scope and evidence](docs/LOCAL_CLEANUP_PEOPLE_WORK_0_56_132.md).

## 0.56.131 — local face/person cache inventory (unreleased)

- Open the existing People cache read-only in both freshness passes, inspecting saved people, assignments, index records, embeddings and source-version bindings without initializing stores, loading models or opening recorded media.
- Follow exact saved model/vector keys to selected cached paths; expose separate generic assignment candidates and disclose unmapped/dangling records without inventing names, owners or current identity.
- Fingerprint private names and every bounded saved field/payload byte, including unrelated records, within the shared scan limits. Keep person IDs/names, face keys, geometry and biometric payloads out of responses.
- Retain legacy People preferences/foreground work, remaining owners, aliases and execution policy as outstanding. Recycling, undo and destructive cleanup stay disabled; installed/physical acceptance remains deferred near V1. See [scope and evidence](docs/LOCAL_CLEANUP_PEOPLE_CACHE_0_56_131.md).

## 0.56.130 — local text-recognition cache inventory (unreleased)

- Open the existing OCR cache read-only in both freshness passes, inventorying saved recognition rows and source-version bindings without creating/migrating stores, loading models or opening recorded media.
- Bound and validate saved text/region structure, pixel coordinates, confidence and writer-consistent aggregate text; fingerprint every saved field and raw payload byte, including unrelated rows, within the shared scan limits.
- Keep recognized content, model policies and versions out of responses. Give OCR bindings separate store IDs while preserving existing image/video IDs and the library-wide evidence contract.
- Keep face/person inventory, aliases, ownership and execution policy outstanding. Destructive cleanup, recycling and undo remain disabled; installed/physical acceptance remains deferred near V1. See [scope and evidence](docs/LOCAL_CLEANUP_OCR_CACHE_0_56_130.md).

## 0.56.129 — local video-search cache inventory (unreleased)

- Inspect saved video index, published-frame and intermediate sample records within both existing read-only search-cache snapshots; never decode media, resume inference or initialize/migrate a store.
- Fingerprint every bounded saved field and embedding byte, including unrelated rows, skipped samples and table/record changes; retain shared scan limits and reject unsupported/malformed metadata.
- Reuse library-wide saved-cache candidates with distinct frame/sample IDs, readable times and embedding-presence labels; keep vectors, model keys and visual signatures out of responses.
- Leave OCR/people cache inventory, aliases, ownership and execution policy outstanding. Recycling, undo and destructive cleanup stay disabled; installed/physical acceptance remains deferred near V1. See [scope and evidence](docs/LOCAL_CLEANUP_VIDEO_CACHE_0_56_129.md).

## 0.56.128 — local image-search cache inventory (unreleased)

- Inspect existing image-search embeddings and published/staged cache source-version bindings without creating/migrating stores, loading models or opening recorded source paths.
- Include bounded embedding bytes, metadata, table presence and unrelated rows in both saved-reference fingerprints; reject unsupported/malformed/oversized records within the existing shared limits.
- Show library-wide cache candidates with explicit result/ownership caveats; reject fabricated workspace, history, revision and content-match claims.
- Keep video frame/staging, OCR and face/person result inventory and execution policy outstanding. Destructive cleanup, recycling and undo remain disabled; installed/physical acceptance is deferred near V1. See [scope and evidence](docs/LOCAL_CLEANUP_IMAGE_CACHE_0_56_128.md).

## 0.56.127 — saved local AI work inventory (local, unreleased)

- Open the optional ai-work.sqlite store read-only in both cleanup snapshot passes; never call AI initialization, reconciliation or inference from the scan. Include bounded saved jobs, diagnostics/version metadata and folder exclusions in freshness detection.
- Emit lexical saved-job and folder-policy candidates with recorded workspace owners. Preserve removed-owner records and legacy jobs without source_version; disclose missing stores/tables and refuse malformed, duplicate or unsupported metadata.
- Track AI configuration/pause/settings work, explicit exclusion and retry requests across unmount and scope changes. Await all outstanding prerequisites before releasing configuration tracking; keep passive polling separate.
- Observe saved AI enable/device preferences without treating them as file-access grants. Add native/frontend, read-only adapter and layout coverage. No cached OCR/face/vector inspection, destructive endpoint, push or merge.

## 0.56.126 — saved library annotation inventory (local, unreleased)

- Include current and retained ratings, cleared-rating records, preferred-copy choices and saved comparison membership in bounded cleanup reference scans and freshness fingerprints. Keep these records library-wide rather than assigning a current workspace.
- Support bare settings and version-1 envelopes; reject duplicate JSON keys, unsupported shapes/versions, invalid ratings, unsafe paths and inconsistent comparison membership. Share record/byte/candidate/path limits and cooperative cancellation.
- Observe queued rating and duplicate-choice saves in cleanup stability; wait for existing writes, block on failures, discard late reports and invalidate completed reviews on changes. No automatic metadata save retry or repair.
- Label current/earlier choices without implying safe removal, unchanged duplicates, physical identity or media ownership. Original media, XMP and annotation records remain unchanged by review. No execution endpoint, push or merge.

## 0.56.125 — preserved staging creation intent (local, unreleased)

- Add nullable original state/backup/decision fields to staging creation records. New format-2 attempts commit those fields before candidate writes or original moves and recheck them before publication; format-1 records remain unchanged.
- Reconstruct the recorded creation intent from retained journal data and the captured fields using the existing canonical checksum. Report consistent, conflicting or not-recorded evidence independently of live file observations; a conflict prevents opening that stage.
- Include optional intent-field schema presence and values in bounded cleanup freshness. Reject malformed/future versions, unsafe or mismatched recovery names and silently downgraded populated records.
- Add lifecycle, migration, tampering, durability and response-contract coverage. No historical-authorship/ownership proof, automatic recovery, cleanup endpoint, push or merge.

## 0.56.124 — explicit protected temporary XMP inspection (local, unreleased)

- Add an explicit read-only stage-inspection command and review control. Check selected workspace/proposal integrity, current source hash/identity, root binding and recorded parent/candidate metadata before reporting any match.
- Open recorded staging leaves relative to the retained parent with read access only and denied write/delete sharing. Reject detected aliases/reparse entries and competing writers; compare creator identity, length, SHA-256 and exact proposal bytes under a bounded read.
- Limit metadata to 20 records/4 KiB per row and staged reads to 1 MiB including EOF probes; report partial, unavailable, changed and mismatched observations without fallback or file mutation.
- Validate response bindings and names, clear earlier approval, ignore stale replies and retain in-flight inspection tracking after unmount. Preserve independent Apply/Restore checks and incomplete cleanup gates.
- Add native and frontend regression coverage plus mocked light/dark/narrow rendering. No historical ownership proof, automatic recovery, cleanup endpoint, push or merge.

## 0.56.123 — creation-record cleanup inventory (local, unreleased)

- Inventory and fingerprint bounded temporary-file creation records in the same saved-settings snapshot as journal operations. Include orphan/unrelated records in freshness detection; never fabricate their source paths.
- Add per-attempt saved journal-path candidates only for matching operation/workspace owners. Show historical creation wording and an explicit current-file/ownership caveat in cleanup review.
- Reject malformed names, IDs, native identity encodings, hashes, lengths, versions and duplicates. Enforce a 4 KiB creation-row bound and shared 1000-record/8 MiB/256-candidate budgets with cooperative cancellation.
- Validate the frontend contract and long-name layouts. No staged-file opens, historical intent proof, recovery grant, cleanup execution, push or merge.

## 0.56.122 — durable staging creation journal (local, unreleased)

- Commit per-attempt workspace/operation/name, creator/parent identity, intended candidate digest/length and intent digest before candidate writes or original moves. Keep the exclusive creator handle live across the commit.
- Recheck authorization, root binding, complete operation intent, exact creation record and legacy recovery blockers in a fresh write transaction before publication. Preserve denied-write verification and no-overwrite owned-handle publication.
- Retain earlier attempt records and empty/unacknowledged stages on failure; do not infer present ownership or authorize restart-stage cleanup from historical file IDs. Existing databases gain an additive table without backfilling invented creator facts.
- Cover journal refusals, altered bindings, changed authority, retries and abrupt process exits. No frontend wire/UI change, destructive endpoint, push or merge.

## 0.56.121 — parent-relative staging creator continuity (local, unreleased)

- Use retained-parent-relative exclusive creation and immutable reopen for current staging files. Existing files are never opened for data write or overwritten by creation.
- Retain an attributes-only creator pin before releasing the writer; require the pin, creator and reopened identities to agree. Preserve exact candidate-byte comparison under denied-write sharing before owned-handle no-overwrite publication.
- Reject reparse/directory/multi-link staging leaves on open. Test handoff aliases and pre-pin replacement through the actual Apply path, preserving the exact original and both owned/foreign staged versions on refusal.
- Share bounded native leaf I/O modes with recovery while preserving its inspection/restore rights. No frontend/schema change, historical ownership inference, cleanup execution, push or merge.

## 0.56.120 — handle-based staging metadata inventory (local, unreleased)

- Enumerate Windows staging names and metadata using the retained authorized parent handle. Remove path-based directory listing and per-entry path queries from the Windows review snapshot.
- Retain strict operation-name filtering, 4096 scanned entries and 20 matching entries; add 64 bounded 64 KiB directory queries. Reject malformed offsets/lengths and invalid matching-file sizes, with explicit incomplete/error results.
- Restart enumeration for each inventory, continue across buffers, sort results and preserve metadata-only behavior even when staged files have exclusive writers. No staged bytes, file IDs or ownership tokens are exposed.
- Preserve the response shape, approval fingerprints and Apply/Restore decisions. Original media/XMP, journal state and unowned staging files remain unchanged; no cleanup execution, push or merge.

## 0.56.119 — parent-relative XMP recovery opens (local, unreleased)

- Open existing recovery originals with NtCreateFile using the retained parent-directory handle and a bounded, operation-specific leaf name. Remove absolute-path reconstruction for recovery reads and restore-handle acquisition.
- Use FILE_OPEN, synchronous read access, non-directory and open-reparse-point constraints, and the existing read-only sharing policy. Retain DELETE access only for the existing explicit restore path; never request data-write, create, truncate or delete-on-close behavior.
- Preserve original identity/hash/single-link checks, byte limits, source/folder authorization, consent fingerprints and no-overwrite restore outcomes. Add parent-rebinding, invalid-name, sharing, access-rights and junction fixtures.
- No frontend production/schema changes or cleanup recovery execution. Generated output stays on D:; no push, merge or release.

## 0.56.118 — bounded selected-parent observations (local, unreleased)

- Retain current selected-source intermediate/ancestor directory observations across both saved-reference passes; recheck them before returning results alongside existing source/root observations.
- Preflight at most 20 current selected paths, 64 parents per path and 128 directory handles including existing roots. Share common parents and stop without partial success if limits are exceeded.
- Request attributes-only access for parent observations and directory reopens, retain reparse checks and share read/write/delete access. Check cancellation between ancestor metadata lookups. No directory listing or additional content reads.
- Preserve the reference response shape, native write/restore authorization and original media/XMP/database state. Namespace locking, recovery/staging ownership and destructive execution remain gated. Generated output stays on D:; no push or merge.

## 0.56.117 — selected-root observations and XMP folder identity (local, unreleased)

- Retain one metadata-only Windows directory observation per exact root of current selected originals through both saved-reference scans. Compare full held/path object IDs before returning results, including when an original is moved back into a replaced root.
- Use reparse-aware leaf opens and shared read/write/delete access; preserve child-entry edits and release handles on completion, errors and cancellation. No directory enumeration or additional content reads.
- Add bounded XMP folder-identity candidates only for matching recorded values at an exact selected root. Preserve distinct saved case records, current-source admission, candidate budgets and historical/access caveats.
- Preserve native write/restore authorization, original media/XMP and database records. Recovery/staging ownership remains unverified; no recycling, push or merge.

## 0.56.116 — retained source observations and XMP identity evidence (local, unreleased)

- Keep verified selected-source handles alive through both saved-reference passes. Recheck ordinary selected paths, observed identities and link counts before returning the advisory report; release handles on errors and cancellation.
- Compare the native writer’s recorded Windows identity format through those handles and require a matching source digest for new XMP identity candidates. Missing identities remain unchecked; opaque identity values stay native-only.
- Distinguish path, hash and identity-plus-hash evidence without claiming historical ID continuity, current access or sidecar ownership. Keep shared bounds and reject invalid/noncurrent claims in the renderer.
- Preserve source/XMP/index/journal data and disabled recycling/undo. Generated output stays on D:; no push, merge or release.

## 0.56.115 — recorded XMP source-hash candidates (local, unreleased)

- Compare retained journal source hashes with currently verified originals across saved paths and workspaces, including removed workspace records and retained decisions. Keep hash and path evidence separate.
- Label copied-content ambiguity and missing-hash/unverified-source gaps explicitly. Preserve the shared 256-candidate budget, metadata bounds, fresh-snapshot fingerprint and cancellation.
- Reject source-hash claims for changed, unavailable or unverified originals and invalid operation/revision/history/snapshot fields in the renderer.
- No extra filesystem inspection, metadata writes, cleanup execution, push or merge.

## 0.56.114 — recorded XMP folder coverage (local, unreleased)

- Scan bounded xmp_folder_bindings metadata independently of operation rows. Preserve removed-workspace ownership, exact saved roots and case-alias records without claiming physical identity.
- Include all rows, including nonmatching roots, in the shared record/byte/candidate limits and fresh snapshot fingerprint. Reject malformed, duplicate exact keys, partial schemas and exceeded bounds without writing or migration.
- Show saved XMP folder coverage and recorded root paths, with no invented revisions or access grants; validate the new reference contract in the frontend.
- Preserve native authorization, original media/XMP/index/journal records and incomplete inventory. No cleanup execution, push, merge or release is included.

## 0.56.113 — recorded XMP recovery/binding metadata (local, unreleased)

- Inspect available identity/source/root/hash/decision/recovery-name fields without schema initialization or migration. Include column availability, values and bytes in shared bounds and both fresh snapshots, including nonmatching rows.
- Require bounded nonempty identity text and SHA-256-shaped source/decision hashes. Validate recorded recovery filenames against the operation ID and existing numeric PID/suffix shape; require a retained original snapshot.
- Keep legacy missing fields explicit and preserve all records on failure. Do not open recovery files, resolve identities, prove ownership, authorize restores or add write commands.
- Add legacy/schema, unsafe-name, missing-original, changed-field and bounds fixtures. No push, merge or release is included.

## 0.56.112 — bounded stored XMP snapshot hash checks (local, unreleased)

- Extend journal scanning to bounded original/candidate text and original hashes. Require exact candidate digest and original/hash optional-pair consistency without parsing or rewriting XML.
- Charge snapshot bytes against the shared row/scan budgets and include them in both fresh inventory fingerprints, including nonmatching rows. Keep missing/unsupported/damaged stores explicit and preserve all records on failure.
- Retain foreign or malformed original XML when its saved byte hash agrees; never label hash consistency as XML validity, authenticity, access or ownership.
- Add tamper, optional-pair, changed-payload and size-budget fixtures. No new native write commands, cleanup execution, push, merge or release are included.

## 0.56.111 — read-only XMP journal path candidates (local, unreleased)

- Inspect bounded saved XMP operation metadata in the existing settings snapshot, without initializing/migrating stores or selecting XML payloads.
- Label pending, interrupted, completed and retained-decision source-path candidates, preserving removed-workspace ownership and saved operation IDs. Do not treat journal folder names or hashes as current access/ownership proof.
- Share existing record/byte/candidate budgets, cancellation and fresh scanned-metadata fingerprints, including nonmatching rows. Missing journals remain explicit; unsupported/damaged metadata fails the report.
- Validate/display the new reference kind without inventing project revisions or verified-content claims. Preserve media/XMP/index records, incomplete inventory and disabled recycle/undo. No push, merge or release is included.

## 0.56.110 — XMP review intent and returned-operation observation (local, unreleased)

- Observe XMP recovery page/record/snapshot reads and apply/restore/journal decisions through their returned promises, retaining pending work after unmount.
- Register an open inspected review independently of pending requests; closing it releases only that intent. Failed applies remain blocked for explicit review/retry without automatic actions.
- Reuse the cleanup epoch/cancellation guard so a review that opens and closes during a cleanup request still invalidates its late reply.
- Preserve all existing consent, exact candidate/fingerprint bindings, workspace generation checks and native source/XMP protections. No new native commands, inventory formats, push, merge or release are included.

## 0.56.109 — inline tag intent and pending metadata batches (local, unreleased)

- Observe retained nonempty Library tag input immediately, including whitespace/separator-only text. Keep the buffer and its blocker across selection-toolbar visibility changes until explicitly cleared or App unmount.
- Add Clear tag input as a local-only action. Do not auto-clear reusable text, apply tags, undo metadata or acknowledge native XMP proposals.
- Observe confirmed Add / merge tag batches through completion after text clearing or App unmount. Prevent duplicate starts and preserve captured tags/paths, the existing confirmation, native validation and sidecar safety.
- Clear selection after successful completion only when it still matches the submitted batch. Preserve newer selections/input and suppress results/errors from superseded workspace generations.
- Add App-level regressions and mocked rendered checks. No native functional changes, cleanup execution, push, merge or release are included.

## 0.56.108 — observe organizational form intent and pending submissions (local, unreleased)

- Register each open TaskForm as unfinished intent from mount through unmount, including pristine or prefilled workspace, collection, rule and naming forms. Keep independent field/form tokens intact.
- Observe the returned submission promise through completion even after external unmount. Preserve explicit retry and existing close restrictions while working; suppress stale close/error/busy updates after unmount.
- Invalidate old cleanup reports on form lifecycle changes and require explicit refresh. Use guidance that covers forms, fields and pending saves instead of directing all users to Edits.
- Preserve form values, validation, cleaned submissions and existing save policy. Do not add persistence, retries, cancellation or complete-inventory claims. No media/XMP changes, push, merge or release are included.

## 0.56.107 — preserve audio/title drafts and observe cleanup impact (local, unreleased)

- Use shared draft-preserving numeric fields for six audio controls and title start/end. Commit valid values on blur/Enter; retain empty, out-of-range, fade-budget and strict title-order errors with accessible feedback.
- Preserve native-valid fractional timing without centisecond rounding or a new minimum title duration. Accept integer audio gain percentages from 0–200, including values between earlier five-point spinner steps.
- Observe title text immediately while typing; retain invalid/IME drafts, clear on successful commit/restoration/Escape or actual external text replacement, and preserve drafts across unrelated rerenders.
- Keep visible labels and accessible control names. Existing project save/error guards take over after a successful edit; cleanup never flushes/retries/discards drafts. No source-media/XMP changes or cleanup execution are enabled.
- Continue local verification with generated Rust/build/browser temporary output on F:. No publication, merge or release is included.

## 0.56.106 — selected physical-alias groups (local, unreleased)

- Retain verified read-only source handles across the selected batch, recheck ordinary/native-owned paths, identity and link count, and group entries sharing the observed physical file. Bound groups to the existing 20 selected entries; keep equal-content copies distinct.
- Show other selected aliases with their library folders and direct users to each path's own saved-reference candidates. Preserve per-path counts and never automatically expand selection or copy reference claims between paths.
- Validate mandatory alias groups as disjoint sets of at least two current selected entries; reject missing, malformed, foreign, overlapping, duplicate or noncurrent claims.
- Preserve budgets, cancellation, original media/XMP/index records and incomplete-inventory disclosure. No unselected alias search, persisted identity, execution receipt, push, merge or release is included.

## 0.56.105 — cleanup source continuity and hard-link warnings (local, unreleased)

- Bracket cleanup's existing bounded content read with handle-based physical identity and link-count checks. Reject changed identities or link counts, including equal-content/equal-timestamp path swaps during the read.
- On Windows, compare the volume serial and 128-bit file ID and inspect standard link/delete/directory information. Unsupported, zero/unresolved or delete-pending identities fail verification. Preserve source-v1 format and existing source verification for other consumers.
- Warn when a current verified original has multiple hard links, without discovering/selecting alias paths or claiming complete usage inventory. Keep cancellation, read-only handles, source budgets and original/XMP/index safety.
- Add disposable source/alias/race tests and a frontend warning contract regression. No schema migration, recycle receipt, push, merge or release is included.

## 0.56.104 — observe unfinished editor fields and trim gestures (local, unreleased)

- Register shared NumberField drafts immediately on typing; retain invalid or rejected values across blur and hidden inspector panels. Clear observation after successful commit, restoration, external value replacement or unmount without adding saves.
- Observe audio trim gestures until release/cancellation, including Escape, capture loss, window blur, changed source/disabled state and unmount. Preserve one history entry per completed gesture.
- Include draft epochs in cleanup stability checks and cancellation. A draft that starts and ends during a review still makes that reply stale; clearing a blocker never automatically rechecks.
- Preserve original media/XMP and existing save/close behavior. Coverage is current-window and component-scoped, not a complete draft inventory or native execution authorization. No publication, merge or release is included.

## 0.56.103 — cleanup saved-state guard (local, unreleased)

- Wait for already queued workspace and collection settings; a failed relevant setting save blocks native review without retrying it.
- Observe project autosaves and workspace/transition operations, retaining pending work until its response exits even after session release/discard. Block checks during pending/failed registered work without changing editor save policy.
- Cancel or reject reviews when relevant state changes during settings waits, reservation, report delivery or final cancellation acknowledgement. Hide completed reports on change; require explicit refresh. Appearance changes do not invalidate reports.
- Preserve original media/XMP and incomplete-inventory disclosure. Current-window observation is not native execution authorization or complete unsaved-draft coverage. No push, merge or release is included.

## 0.56.102 — transition-draft content candidates (local, unreleased)

- Inspect immutable transition source documents, current-draft pointers and saved revisions without borrowing current project bindings or inventing historical folders.
- Match only originals with a current native-verified content identity against saved asset/audio byte counts and SHA-256. Label content matches and missing historical locations explicitly; retain incomplete inventory and zero-count warnings.
- Reuse native read-only schema, record and timing validators; verify immutable source hashes and referenced base/head identities. Include all scanned rows in fresh-snapshot comparison and shared metadata/candidate limits.
- Reject malformed snapshot IDs, revision claims and content matches for changed/unavailable/unverified originals in the frontend. Preserve source/XMP/store safety, cancellation and release gates. No recycle, push, merge or release is enabled.

## 0.56.101 — legacy and settings-recovery candidates (local, unreleased)

- Inventory folder-owned legacy single/sequence projects and earlier saves, including supported v1/v2/v3 documents. Preserve absent revision information and orphan-history limitations without migrating stores or inventing source folders.
- Inspect earlier workspace and collection settings; retain archived names and separate earlier settings from current references. Keep historical collection workspace names unknown when they were not recorded together.
- Use nullable workspace ownership for legacy candidates and reject fabricated ownership in the frontend. Include scanned legacy/settings history in the existing fresh-snapshot fingerprint comparison.
- Share record, workspace, folder, path, byte and candidate limits across current and historical data. Preserve cancellation and source/XMP/index/store safety; transition drafts, unsaved state, physical aliases and companion ownership remain incomplete. No recycle, push, merge or release is enabled.

## 0.56.100 — saved-reference impact candidates (local, unreleased)

- Add read-only saved workspace-folder, manual-collection, workspace-project and recovery-snapshot reference candidates to cleanup review. Include overlapping roots, other/removed workspaces and standalone audio bindings; display names and saved revisions.
- Read existing stores without creating or migrating them. Bound settings/documents and candidate counts, preserve cancellation and single-worker ownership, and compare fresh snapshots of all scanned records before delivery.
- Reject changed, damaged, ambiguous, unsupported or oversized inventories. Mark unavailable stores, missing tables and unbound sources explicitly; validate exact item identity and incomplete-inventory status in the frontend.
- Preserve original media, XMP and index records. Keep physical aliases, legacy/transition drafts, settings history, unsaved changes and unindexed companions outstanding; never infer safe removal from zero matches. No recycling, undo, push, merge or release is enabled.

## 0.56.99 — cancellable, single-worker cleanup review (local, unreleased)

- Closing or invalidating a review now requests native cancellation, including while workspace settings or a native reservation are still pending. Aborted requests cannot publish a late success.
- Admit one cleanup job at a time before enqueueing native work. Expire abandoned reservations after 30 seconds, reject duplicate/stale claims, and retain the worker slot until a cancelled read actually exits.
- Check cancellation between bounded fingerprint-read chunks, selected originals, related-file checks and final delivery. Cancel on native window close/destruction; release ownership after errors or worker unwinding.
- Preserve fingerprints, read budgets, read-only databases and source/XMP safety. Cancellation is cooperative and cannot interrupt a blocked Windows drive call. Complete impact inventory and recycle/restore remain separate work; no push or release is included.

## 0.56.98 — selected-file cleanup review (local, unreleased)

- Add an explicit selected-originals review dialog with per-file snapshot status, preserved XMP/Live-image candidates, refresh/retry and clear Sync guidance. Retain native dialog focus, Escape dismissal and existing theme/spacing tokens.
- Bind visible reports to workspace/folder ownership, Sync generation, selected paths/fingerprints and the library snapshot. Discard late replies after close or scope changes; reject malformed, duplicate, foreign and partial responses. Wait for saved workspace settings before native review.
- Report missing source fingerprints as unverified without reading originals. Keep changed-source detection and read-only source/index/XMP guarantees intact.
- Keep complete impact inventory, native read cancellation, Windows recycle/restore and all release acceptance gates outstanding. No push, baseline merge, installer or release is included.

## 0.56.97 — read-only library cleanup review foundation (local, unreleased)

- Add a native advisory review endpoint bound to saved workspace membership, exact index entries and selected source fingerprints. Existing databases open read-only; source and index records remain unchanged.
- Detect changed originals including same-size/same-timestamp replacements, stale selections and unavailable files. Bound batches to 20 items and content reads to 256 MiB; report unverified items rather than claiming safety.
- Inventory bounded Live-image identifier matches and both XMP filename conventions as candidates only; preserve sidecars and disclose incomplete impact inventory.
- Document three delivery stages and strict future recycle/restore boundaries. No destructive endpoint, Recycle Bin integration or undo UI is enabled; keep work local and hands-on acceptance deferred.

## 0.56.96 — full-selection cached audio waveforms (local, unreleased)

- Replace the 120-second waveform limit with full selected-track measurement within the existing two-hour project budget. Preserve the 64-column measured envelope and project-time seeking; add retry feedback without blocking audio editing.
- Stream mono PCM into fixed-size buffers, bound samples and decode time, and reuse native process containment/reaping. Native job IDs support cancellation before decode, while queued, on source changes, workspace changes and window/editor closure.
- Cache only small checksummed peak records under `audio-waveforms-v1`, with atomic verified publication, exclusive cache ownership and a 128-record budget. Rebuild damaged records, invalidate by content/location/stream/range/engine, and keep working when caching is unavailable.
- Pin original sources and recheck complete native project/workspace/root/path admission before cached/fresh delivery; reject stale revisions, revoked folders and changed sources. Include the disposable cache in explicit uninstall cleanup and its prepared retention fixture.
- Keep the update local. Existing release gates and pre-V1 hands-on testing deferral remain unchanged.

## 0.56.95 — consolidated library, editor and vault candidate (unreleased)

- Combine the library/XMP/title fixes from PR #122, local Phase J production checkpoint f95bed1 and independent vault PR #123 on development baseline 6f91e5e. Preserve both histories and all existing feature behavior.
- Resolve shared app entry, recovery/vault styles, native command wiring, Windows API features, CSP and synchronized versions. Keep default release gates closed and compile both explicit acceptance features in CI.
- Preserve the vault's automated installed/native/lifecycle checks for opt-in full CI. Defer hands-on/live, hardware/drive and signed-upgrade acceptance until the pre-V1 checkpoint; no merge or release is implied by this consolidation.

## 0.56.94 — independent vault review candidate (unreleased)

- Isolate the gated vault from local Phase J work on development baseline 6f91e5e. Prior 0.56.89–0.56.93 entries below describe local vault development checkpoints, not releases.
- Add explicit acceptance-feature compilation and release-mode native vault tests beside installed DLLs on guarded disposable runners; archive diagnostics and verify vault plus throttle state after each uninstall mode. Independent security and hands-on Windows review remain release gates.

## 0.56.93 — verify staged encrypted backups before publication (unreleased)

- Authenticate the closed staged backup itself before publication: exact header/length, each object's format, authenticated chunks, full plaintext digest and archive EOF. Keep chunk-sized buffers and zeroizing plaintext owners.
- Share sequential object verification between imports, restore and backup validation. Copy ciphertext from pinned source files, then authenticate the resulting archive; retain two streaming passes instead of adding a third source pass.
- Require successful closed-file verification and a final authorization check before no-overwrite publication. Add corruption/truncation/trailing-data/cancellation regressions that verify failed staging cannot be committed and existing backups/sources remain unchanged.
- Preserve the v1 archive format, account-bound recovery and gated release status. No installed acceptance or remote run is included.

## 0.56.92 — vault image typing and Unicode validation (unreleased)

- Derive new photo imports' MIME type from the verified JPEG/PNG/WebP/GIF/BMP header, preserving original filenames and bytes. Reject unsupported image formats disguised with supported extensions before publishing ciphertext/catalog entries.
- Match frontend passphrase limits to the native 256-byte UTF-8 budget, with a useful oversized-input error. Keep Unicode scalar-count minimums and pasted credentials.
- Add renamed-image, malformed/disguised-format, protocol-header, backup/restore metadata and Unicode boundary regressions. Existing catalogs are preserved without automatic rewriting; this fixes new imports.
- Keep default release access gated pending independent review and disposable installed acceptance. Phase J validation remains paused.

## 0.56.91 — vault crash-recovery acceptance coverage (unreleased)

- Add cold-process recovery tests at eleven partial-write/publication boundaries across encrypted import, PIN rewrap, backup and restore. Exit child test processes without Rust destructors; verify complete catalogs, usable PINs, original bytes and unpublished destinations after restart.
- Exercise persistent Windows metadata sharing denial: failed import/PIN publication preserves the original catalog, credential and source, cleans handled staging, and succeeds after releasing the obstruction.
- Confine crash hooks to test builds and marked disposable synthetic fixtures; bound child lifetime. Keep encrypted crash leftovers unadopted and preserved.
- Prepare a concrete installed-Windows acceptance matrix covering lifecycle, media, account-bound recovery, cache inspection, disk-full/sharing errors and installation retention. These checks are not represented as executed; release activation remains gated.

## 0.56.90 — vault cancellation and session-generation hardening (unreleased)

- Capture authentication generations before native worker queuing and cancel frontend authentication still waiting for workspace persistence after Lock/close.
- Give each unlock a unique generation, scope obsolete-response cleanup to its token, and prevent stale workspace/watchdog validation or delayed lock notifications from revoking a replacement session.
- Require structured native lock acknowledgements and use mutable CNG authenticated-cipher metadata with a null empty-AAD pointer.
- Add regression coverage for queued authentication, delayed validation, scoped revocation and frontend lock handling. Keep release access gated; installed acceptance and independent security review remain outstanding.

## 0.56.89 — account-bound private vault local preview (unreleased)

- Plan and implement a native Windows vault using CNG AES-256-GCM, PBKDF2-HMAC-SHA256, current-user DPAPI and zeroizing secret owners. Encrypt private names and per-item keys in a versioned catalog; preserve unsupported formats without reset.
- Add setup/unlock, persisted wrong-PIN throttling, PIN changes, copy-only encrypted imports, authenticated photo/video range viewing and encrypted account-bound backup/restore. Keep originals and refuse existing restore destinations/output collisions.
- Add native inactivity/workspace/Windows-session lock handling, cancellation epochs, process leases and no-store/no-referrer media responses. No plaintext media files, normal preview-cache grants, AI indexing or decrypted export/delete are introduced.
- Add the version triple-click entry and keyboard equivalent, protected-focus dialog, recovery disclosure, private viewing and lock cleanup. Reuse existing tokens and bring password inputs into the shared control styling.
- Retain encrypted vault data during ordinary uninstall/app-data cleanup and prepare disposable installer preservation checks. Default release access stays gated pending security and installed acceptance; no installer or remote checks were run for this local preview.

# XMP experiment verification follow-up

- Require successful Windows replacement to publish staged bytes and consume the staged file; retain full test diagnostics in CI.
- Recognize Windows privilege error 1314 when the symlink fixture cannot be created. This skips only unavailable fixture coverage.

# Windows file sharing experiment (development candidate, PR #115)

- Characterize a held Windows read handle that disallows new write sharing and observe ReplaceFileW behavior on disposable XMP sidecars. This does not guarantee safety against pre-existing external writable handles, aliases, or cross-process successful-publication races.
- No production file-write changes, no installer, no release.

# Recovery-path aliases (native regression candidate, PR #113)

- Add synthetic hardlink backup-alias refusal coverage; check the linked target and original sidecar remain byte-identical.
- Add Windows-only dangling temporary-link refusal coverage where Windows symlink privileges allow the fixture. A privilege-based skip is not a passing Windows junction acceptance test. No production write behavior changed and no installer requested.


# XMP recovery status classification (development candidate, PR #111)

- Internal read-only recovery inspection now distinguishes clear, temporary-only, backup-only, both-present and unexpected filesystem entries, all conservatively. Existing production behavior continues to block all non-clear entries without deleting or restoring files.
- Synthetic tests cover the classification matrix. This is groundwork for a future user-reviewable recovery flow, not a crash-safe state machine, successful-editor-publish CAS fix, or public release. Installer remains opt-in.

# XMP recovery inspection helper (development candidate, PR #110)

- Factor the existing fail-closed `.openphoto.tmp`/`.openphoto.bak` directory-entry checks into an internal, strictly read-only inspection helper, preserving dangling-link and unknown-error behavior.
- Add isolated native tests for missing entries, existing staged/backup versions, directories, and Unix dangling links. No automatic recovery or external-editor concurrency fix is claimed; the production save policy remains unchanged.
- CI is required before merging; full Windows packaging remains opt-in. No public release.

# CI policy — Opt-in Windows installer builds (development)

- Ordinary pull requests and pushes to main run frontend build/tests, Rust formatting/Clippy/native tests, and real-model staging acceptance **without building or uploading a Windows installer**.
- Building the NSIS installer plus release video export, installed AI, and uninstall checks now requires an explicitly applied `full-windows-ci` PR label or `workflow_dispatch` with `full_windows=true` (default false). This retains the full safety gate when needed but avoids ~25–30 minutes of unnecessary packaging on ordinary runs.
- Update tester instructions to distinguish a passing checks-only run from an opted-in installer artifact. No public release and no change to user media handling.

# 0.56.69 — Recovery artifact entry checks (development candidate)

- Refuse already-existing XMP recovery filename entries using symlink-aware metadata, including dangling temporary and backup links that Path::exists() can conceal.
- Add Unix-only synthetic regression checks ensuring dangling links are left untouched and no secondary recovery artifacts are staged; retain the existing create-new guard against ordinary filename collisions.
- External-editor compare-to-publish races, power-loss recovery, and installed Windows junction checks remain unresolved in Issue #90; full Windows CI must pass before merging. No public release.

### 0.56.68 — XMP batch path safety (Windows validation pending)

- Inspect XMP sidecar directory entries without following links before treating a missing sidecar as safe to create; refuse non-file and dangling-linked entries.
- Record an XML preservation failure against the affected item and continue the rest of the bulk-tag operation.
- Expand native regressions for independent batch operations and a Unix dangling-sidecar link; existing mixed managed/foreign XMP preservation tests remain intact.
- Full Windows CI and installed filesystem junction/external-editor acceptance remain separate release gates. No public release.

# 0.56.67 — Literal map filename labels

- Render map tooltips through a text-only DOM element so filenames cannot be interpreted as HTML. Preserve marker selection and clustering.
- Add regression coverage for entity-like and markup-like filenames.

# 0.56.66 — Recover settings without browser-storage quota

- Hydrate desktop settings directly into memory from SQLite and route settings readers through that store. Keep only bounded theme/accent bootstrap mirrors in browser storage.
- Start normally when browser storage is full or unavailable; preserve native-load failures and retry without resetting saved metadata.
- Retry exact latest memory values after persistence failures, including values that never fit in browser storage. Preserve close/update settings barriers.
- Add large native-store, browser-quota, disabled-storage, failed-save/retry and restart regression coverage.

# 0.56.65 — Consistent AI source freshness

- Share a source version containing byte length, precise modification time and SHA-256 across saved media, queued work, semantic/OCR/People results, video staging and content search.
- Requeue changed content even when file size and whole-second timestamps match; reject outdated queue completions and source changes during result publication.
- Publish AI results and their source version in one transaction; invalidate legacy results without deleting reviewed person identities. Sync upgrades old library snapshots before automatic reindexing.
- Add preserved-timestamp replacement, result rollback, queue and search freshness regressions. Full-content hashing increases sync I/O; no large-library performance claim.

# 0.56.64 — Audit data-safety fixes

- Drain queued settings before close or update and block new settings writes during the exit barrier. Settings failures block exit even when project edits are discarded.
- Include the AI work database and SQLite companions in explicit uninstall cleanup; independently check the cleanup inventory against native persistence services.
- Apply shared decode limits to embedded RAW previews before pixel allocation, bound extraction, and preserve RAW orientation.

- Explicitly run the short real-model video staging/resume acceptance test in the prepared Windows native job.

# 0.56.63 — Accessible waveform scrubbing

- Make decoded audio waveforms interactive with a native pointer/keyboard seek control tied to the global project playhead.
- Preserve non-destructive source and track timings: waveform seeking never changes the imported file, track offset, gain or fades; use End at playhead to commit a trim.
- Respect the existing 120-second waveform excerpt limit and display the limitation for longer clips.
- Add waveform navigation and component tests covering project-time mapping, clamping, accessibility and unavailable sources.

# 0.56.62 — Measured standalone audio waveform foundation

- Decode up to 120 seconds of verified local standalone audio to mono 8 kHz PCM and return 64 actual amplitude peaks per audio track. The source file remains untouched.
- Display measured waveform peaks in the audio inspector with clear loading, relink and unavailable states; explicitly label the 120-second visualization limit for longer clips.
- Require current workspace ownership, saved revision, original source fingerprint and bounded audio timing before decoding.
- Add native WAV regression coverage for nonzero decoded waveform peaks and rejected oversized excerpts. CI and installed-app tests remain required before considering waveform rendering fully verified.

# 0.56.61 — Playhead-aligned audio editing

- Add precise non-destructive audio-layer actions: move a track to the current playhead, trim its end to the playhead, and preview near its endpoint.
- Keep source offsets and gain untouched; clamp fades when an audio trim becomes shorter; disable out-of-bounds actions instead of silently creating invalid tracks.
- Add automated tests for timing bounds, trim results, fade clamping, and source preservation.
- Waveform visualization remains an upcoming milestone; these timeline controls do not invent waveform data.

# 0.56.60 — Standalone audio verification and relink controls

- Add native Windows regression coverage for generating a standalone WAV, importing it as verified audio metadata, rendering it through the layered mixer, and rejecting a changed fingerprint.
- Show the readiness of imported standalone audio in the editor, with an explicit Relink action bound to registered workspace source verification.
- Apply Rust formatting fixes after CI #1042 and preserve existing video-only audio bindings during render snapshots.
- CI and installed-app playback validation remain pending; waveform editing and transitions have not started.

# 0.56.59 — Independent audio import and native mixing

- Import MP3, WAV, FLAC and M4A into a workspace project from registered local folders; validate audio metadata, source identity and fingerprint.
- Persist audio source bindings separately from project documents, with transactional import and source removal cleanup.
- Add standalone audio files to existing editor audio tracks, with timeline position, source offset, duration, gain and fades.
- Resolve and revalidate standalone sources before preview/export and mix with the original timeline audio.
- Windows CI and installed-app listening tests are required before considering the feature verified. Waveform display and transitions remain outstanding.

# 0.56.58 — Standalone audio project metadata foundation

- Add optional independent-audio source metadata with validated identities, durations, sample rates and channels; existing projects default to no audio sources.
- Audio tracks may reference independent audio metadata, but native export deliberately rejects audio sources without verified local bindings rather than silently dropping their sound.
- Fix project initialization and frontend model synchronization. Native workspace audio import, source binding, relinking and mixing are still outstanding.

# 0.56.57 — Audio source removal consistency

- When removing an imported source video, automatically remove its dependent audio layers from the same workspace project mutation, preventing orphaned track references and failed saves.
- Continue the audio-only import integration preparation; independent audio-only files remain inspection-only and are not yet attachable to projects.

# 0.56.56 — Dedicated audio-only inspection foundation

- Add a native audio-only FFprobe inspection command for MP3, WAV, FLAC and M4A sources under registered local roots.
- Validate codec, sample rate, channels and duration without inventing a video stream; reject files containing actual video.
- Add regression tests for normal audio and invalid metadata.
- This is an inspection foundation only: audio-only files cannot yet be added to saved projects or mixed on the timeline. Independent import and waveforms remain to be implemented.

# 0.56.55 — Reliable audio source selection

- Allow choosing which imported video's audio is used before adding a track, instead of silently using the first source.
- When changing the source of an existing audio track, clamp trim duration and fades to valid source bounds, preventing invalid saved edits.
- Keep the audio controls aligned with the existing editor's compact spacing and accessibility patterns.
- Independent audio-only MP3/WAV import and waveforms are not yet implemented.

# 0.56.54 — Audio track placement overview

- Add a visual timing overview for layered video-source audio, with one lane per track and a project playhead marker.
- Use existing editor tokens, precise numeric time labels and non-animated playhead feedback. The bars are placement guides, not waveforms, and do not change audio export.
- Independent MP3/WAV import, waveforms and video transitions remain pending.

# 0.56.53 — Layered audio from existing videos

- Add editable timeline audio layers sourced from video assets already imported into the project, including source offset, position, volume, duration and fade-in/out.
- Mix verified source audio with the original timeline during native preview and MP4 export, with bounded source timing and a Windows regression fixture.
- Independent MP3/WAV import, waveforms and clip transitions remain incomplete. Installed Windows output verification is still required.

# 0.56.52 — Phase I audio track persistence groundwork

- Define a bounded optional audio-track array for saved multi-media sequences, with a zero-track default for backward compatibility.
- Validate video-source identity, timeline and source offsets, track duration, volume gain, and fade bounds in Rust and TypeScript.
- Explicitly reject native preview/export when nonempty audio tracks are present until real audio mixing is implemented; source audio on existing video clips remains unaffected.
- This checkpoint does not yet offer local audio import, waveform controls or mixed music output. Those remain Phase I work.

# 0.56.51 — Title placement workflow

- New timed titles begin at the current project playhead instead of always starting at zero.
- The title editor explains that effects appear in rendered project previews and exports, not raw source previews, avoiding confusing preview expectations.
- Phase I local audio tracks, waveforms and transitions remain outstanding; on-device title appearance testing remains recommended.

# 0.56.50 — Phase I timed video titles

- Add an editor inspector for up to 20 timed, positioned titles in the existing mixed-media project format.
- Compose title text with the native FFmpeg preview/export sequence pipeline, using scratch-owned UTF-8 title files rather than interpolating user text into filter expressions.
- Use the same full-project timeline coordinates for title timing across photos and video clips.
- Native Windows rendering, font availability and final preview/export equivalence require CI and installed-app verification; audio tracks and transitions remain planned.

# 0.56.49 — Design-engineering editor polish

- Applied the installed Emil Kowalski design engineering review to editor inspector tabs and preview safe-area controls.
- Added small, property-specific transitions for mouse interaction, a clear keyboard focus indicator, and reduced-motion support; the timeline scrubber remains instant.
- Replaced inline safe-area styling with shared editor classes. No changes to rendering, project data or export semantics.
- Real installed-Windows visual review remains outstanding.

# 0.56.48 — Phase I timed-title persistence groundwork

- Define bounded, persisted timed-title records in the shared sequence schema, defaulting to an empty array for older project files.
- Match native title-validation rules in the frontend project session.
- Explicitly reject native preview/export for projects containing titles until the renderer supports them, preventing a silent text-loss export.
- This release does **not** include a title editor or rendered title effects. Local audio, transitions and music remain unfinished.

# 0.56.47 — Phase I framing guide

- Add a toggleable, non-interactive safe-area overlay in the shared editor preview stage for checking social framing.
- Explicitly keep the guide out of exported video; title rendering, local audio, waveforms and transitions are not yet implemented.
- Preserve the existing canvas presets and read-only source safety.

# 0.56.46 — Phase I begins: social editing canvas presets

- Add named social-video canvas presets for 16:9 landscape, 9:16 vertical, 4:5 portrait feed and 1:1 square, retaining 4K options.
- Reuse existing persisted canvas/output controls and native rendering pipeline; add frontend tests for allowed preset geometry.
- Phase I timed titles, imported audio, waveforms, transitions and social safe-area guidance are not yet implemented.

# 0.56.45 — Phase H map filters and roadmap checkpoint

- Add photo/video and capture-year map filters within the current workspace, with matching-location counts and filtered empty states.
- Finish the planned Phase H feature scope and reconcile the historical roadmap statuses; real iPhone, privacy and installed-Windows performance acceptance remain open before 1.0.
- Next feature phase: I (text overlays and local audio), then J (music); retain K vault design and 10,000-item release testing gates.

# 0.56.44 — Honest map empty state

- When no GPS points are found, show a clear empty state instead of an unrelated default map location.
- Keep map creation conditional on actual GPS results and show scanning feedback while loading.
- Make the internal map fallback neutral at 0°/0° with a world-scale zoom; update the existing component regression test.
- Original media remains untouched. Real iPhone GPS and 10,000-item library acceptance remain open gates.

# 0.56.43 — Stable map interactions

- Keep the current Leaflet map zoom and pan while selecting photos or videos, even when parent UI state changes.
- Use the current selection handler without remounting the map for each render.
- Describe mixed photo and video GPS markers as media items in the map interface.
- Retain 0.56.42 HEIC/HEIF and MOV/MP4 GPS extraction; real iPhone metadata acceptance remains pending.

# 0.56.42 — iPhone GPS map support

- Read GPS from HEIC/HEIF EXIF and MOV/MP4 QuickTime metadata using the existing read-only nom-exif library.
- Include those media formats in map discovery alongside JPEG/TIFF and reject invalid latitude/longitude values.
- Add coordinate validation regression coverage. Real iPhone media and installed Windows map acceptance are still pending.

# 0.56.41 — Strict GPS EXIF validation

- Reject malformed degree-minute-second GPS values where minutes or seconds are 60 or greater, instead of mapping potentially incorrect locations.
- Accept common trailing whitespace padding in EXIF N/S/E/W reference strings without weakening hemisphere validation.
- Add Rust regression tests for invalid component ranges, missing components, zero denominators and padded hemisphere references.
- Keep original media and metadata read-only; HEIC/MOV extraction and real-photo Windows map acceptance remain pending.

# 0.56.40 — Stable GPS cluster centers

- Place grouped map markers at the mean location of their constituent media, rather than the first indexed file.
- Prevent marker positions shifting when media scan order changes; original coordinates, files and selection order remain unchanged.
- Add order-independence and midpoint regression coverage; installed Windows acceptance is still pending.

# 0.56.39 — Polar GPS map bounds

- Clamp valid polar GPS coordinates to Leaflet's supported ±85° display latitude when fitting map bounds and drawing markers.
- Reuse centralized GPS validation for map bounds so malformed paths and coordinates cannot affect the initial view.
- Preserve original GPS metadata, unchanged media files and per-photo marker selection.
- Add regression coverage for both geographic poles; real-media Windows testing remains pending.

# 0.56.38 — Global video volume synchronization

- Keep volume consistent between already-open video players as well as videos opened later, using the existing local preference.
- Ignore invalid non-finite volume updates instead of corrupting the saved preference.
- Add regression tests for live synchronization, clamping and invalid input.
- No source photos, videos or existing edit projects are modified.

# 0.56.37 — Phase H: zoom-aware map clusters

- Group nearby GPS photos into zoom-dependent Web Mercator map buckets, updating markers after zoom without recreating the map.
- At closer zoom levels nearby photos separate into individual markers; grouped markers retain click-to-cycle selection of each photo.
- Add clustering regression tests and update Leaflet tests for the new marker layer.
- Actual Windows acceptance and HEIC/MOV GPS parsing remain outstanding. The 10k+ real library test remains a pre-1.0 gate.

# 0.56.36 — Phase H: overlapping GPS locations

- Group photos at approximately the same GPS coordinates into one map marker, with a larger marker and photo count tooltip.
- Repeated marker clicks cycle through available photos at that location, without hiding them behind overlapping markers.
- Add grouping and malformed-coordinate regression coverage. No original media or GPS metadata is changed.
- Real 10,000+ media Windows acceptance remains mandatory before 1.0.

# 0.56.35 — Phase H: GPS validation and 1.0 gates

- Begin Phase H by validating GPS coordinates before Leaflet marker placement; reject malformed nonfinite and out-of-range points and empty paths.
- Add regression tests for N/S/E/W hemisphere signs and world boundaries.
- Record deferred **real Windows 10,000+ media library testing** as a mandatory pre-1.0 acceptance gate in docs/PRE_1_0_ACCEPTANCE.md; the test is not waived or reported as completed.
- Continue preserving media read-only behavior; map tiles still require network access.

# 0.56.34 — Phase G: shared Library thumbnail requests

- Deduplicate identical in-flight Library thumbnail requests by source metadata, requested size and preview command.
- Fan out successful results to active tiles; skip queued jobs when every subscriber leaves before decoding starts.
- Preserve the three-request scheduler, memory-bounded LRU cache, Live Photo hover preview and read-only media protections.

# 0.56.33 — Phase G: bounded Library thumbnail memory

- Replace count-only preview caching with an LRU cache limited to 80 items and a conservative 24 MiB estimate of in-memory data URL strings.
- Recently used thumbnails remain cached; stale entries are evicted first. Oversized individual previews are not retained in memory.
- Add cache regression tests for eviction, replacement and memory caps. Native read-only source protections and other Library behavior are unchanged.

# 0.56.32 — Phase G: scroll reset regression fix

- Cancel pending animation-frame scroll updates when sort, query, filter or layout changes reset the Library viewport.
- Wait for the scheduled frame in the Library lifecycle regression test rather than asserting against stale rows immediately after a scroll event.
- Retain smooth grid/list scrolling, virtualization, thumbnail limits and media-source safety.

# 0.56.31 — Phase G: animation-frame virtual scrolling

- Coalesce rapid Library grid/list scroll events into at most one virtual-row state update per animation frame.
- Cancel obsolete pending scroll updates to avoid unnecessary React work during fast navigation and unmount.
- Retain both virtualization modes, thumbnail queueing, source safety and existing media behavior.

# 0.56.30 — Phase G: shared virtual-row regression tests

- Extract grid/list visible-row window calculations into one tested helper.
- Cover 10,000-row data, scrolled-to-bottom boundaries, negative offsets and varying viewport heights.
- Maintain bounded overscan and avoid mounting all Library items; source media and exports are unchanged.

# 0.56.29 — Phase G: virtualized Library list view

- List view now renders only rows near the actual scroll viewport (plus overscan) instead of mounting the entire result set.
- Use stable 64px row geometry and preserve row order, media selection, filtering, and thumbnail controls.
- Continue using bounded thumbnail requests from 0.56.28; no original-media or project/export changes.
- Real 10k+ library installed-app profiling and accessibility review remain outstanding.

# 0.56.28 — Phase G: bounded Library thumbnail requests

- Queue normal JPEG/PNG/video Library previews through a shared three-request scheduler instead of starting all visible native jobs together.
- Skip queued previews after their tiles unmount during rapid scrolling, and use an 80-entry cache keyed by source path, file metadata and requested size.
- Preserve existing HEIC handling, Live Photo hover playback, source read-only protections and search behavior.
- Further Phase G work remains: virtualized list mode, persistent thumbnail cache tuning, and installed 10k+ media performance checks.

# 0.56.27 — Phase G: viewport-aware Library rows

- Measure actual Library gallery height alongside width using the existing ResizeObserver.
- Size the rendered virtual row window to the visible gallery viewport rather than an assumed 700px height; retain small overscan for smooth scrolling.
- Reduce unnecessary thumbnail mounts in compact windows and avoid undersized windows in taller layouts.
- Preserve filters, selection, saved snapshots, source files and decoder behavior.

# 0.56.26 — Bounded timeline frame scheduling

- Debounce timeline frame requests while the user rapidly resizes the editor or changes timeline zoom.
- Schedule at most two active frame requests across visible clips; skip queued requests after a clip becomes hidden, changes, or unmounts.
- Reuse cached timestamp-specific frames, preserve still-poster fallback, and avoid changing source media or edit/export semantics.
- Add a regression test for cancelling work before the debounce completes.

# 0.56.25 — Adaptive timeline thumbnail density

- Timeline video frame count follows measured clip width as zoom changes, from 1 to 8 sampled frames; compact clips avoid unnecessary decoding.
- Keep timestamp sampling within each trimmed source interval, cached frames, visibility-based demand, and a still poster fallback.
- Correct Rust formatting failures found in 0.56.24 CI. No changes to project files, original media, or render/export semantics.

# 0.56.24 — Actual timeline video frame previews

- Video timeline clips now display four frames sampled from their actual trimmed source interval instead of four copies of a poster.
- Reuse bounded read-only FFmpeg frame extraction with path verification, source-freshness checks, cache keys that include timestamps and source metadata, and one native library decoder lane.
- Lazy frontend requests stop scheduling after unmount and retain poster fallback for failed/unsupported frames. Photo clips retain their existing still previews.
- No edits to original media, timeline schemas, or render/export behavior.

# 0.56.23 — Automatic AI, video discovery and expanded viewers

- Start/resume durable local AI indexing when enabled; add per-workspace folder exclusions, source-file counters, searchable/paged failures and retry. Keep folder Sync manual, preserve reviewed names, and pause immediately when AI is switched off.
- Reuse existing model sessions and inference services with foreground-search priority, source/generation fences, offline-folder handling and bounded preprocessing.
- Index bounded representative video frames locally with deduplication, resumable private staging and atomic publication. Rank image/video evidence together, retain matching timestamps and project verified Live motion evidence to its still. Add Play near actions.
- Expand File Details and photo editing width, add taller padded previews and display-only wheel zoom/pan. Simplify Live/video viewing to one player with native controls.
- Add a fullscreen library filmstrip with remembered visibility, bounded thumbnail rendering and side navigation.
- Add Stable/Preview selection and a manually dispatched signed Preview publication workflow. Stable stays major-only; signatures, no-downgrade and active-work protections remain. Signing/bootstrap and a real two-version upgrade are still required before claiming Preview distribution works.
- Add queue, search, viewer, updater and short-video regression coverage. Document local verification and outstanding installed-app acceptance. No installer/release publication is included in this source update.

# 0.56.22 — Content-first browsing and automatic search

- Simplify Library, move search into its toolbar, put thumbnail sizing above the grid on the right, and consolidate filters/sort in a dismissible disclosure.
- Add Edits navigation; keep multi-media project creation contextual to Library selection.
- Add independent workspace-persisted List/Tiles views for Browse folders and Collections.
- Move duplicate/similar review into Folders → Library cleanup and manual AI/text tools into Settings; remove search tips and the old tools disclosure.
- Replace automatic folder refresh with manual Sync. Restore saved SQLite media snapshots without scanning folders, disable timers/watchers and ignore old enabled Auto-sync preferences.
- Preserve known media for failed/incomplete roots during a partial refresh; retain source-file safety and stale-work protection.
- Run complete search after 400ms idle, retain the previous completed view during updates, and keep Image / Live image / Video identity distinct from match evidence.
- Add regression coverage for manual sync, offline snapshot restore, view persistence, partial failures, automatic semantic queries and stale-result handling. Record the remaining feedback roadmap without implementing its security/indexing/update-channel expansions.

# 0.56.21 — Photos in the shared timeline

- Add typed photo assets to the shared project/editor with JPEG, PNG, BMP and TIFF import, source previews, adjustable duration, split/reorder/undo and shared crop/transform adjustments.
- Render mixed and photo-only timelines through the same bounded continuous preview/export pipeline, honoring orientation and transparency and preserving linked video audio with silent photo intervals.
- Migrate older video documents to schema 3 while retaining revision-safe saves, history, verified relinking, portable references and non-destructive output protections.
- Fix first-run playback starting silently when no volume preference exists; explicitly saved zero remains valid.
- Add short native rendering, migration, persistence, frontend interaction and stale-preview regressions.
- Add a compact GPS map and coordinates below file metadata with the existing JPEG/TIFF reader.
- Handle missing GPS, unsupported formats, read failures/retry, and stale responses when switching files.
- Disable map wheel zoom in details to preserve panel scrolling.

# 0.56.20 — CI alignment for timeline-only trimming

- Update remaining frontend regression tests that still expected removed numeric/player trim controls.
- Validate rational trim endpoints through timeline handle state instead of deleted spinboxes.
- Validate selected-clip trimming through timeline slider/handle interactions and undo/autosave.
- Keep 0.56.19 global volume, Library hover previews, and accent palettes unchanged.
- No runtime feature, renderer, export, AI, or source-media behavior changes.

# 0.56.19 — Remembered video volume, hover motion previews, and accent colors

- Remember the last video-player volume globally and restore it when switching videos, reopening details, or using the assembled project preview.
- Add lazy muted hover playback for Library video tiles; decoding/playback starts only after hover.
- Add Live Photo hover motion by using the paired motion clip while the still image remains the default tile preview.
- Add five persisted Settings accent choices: Purple, Blue, Teal, Green, and Rose. Accent selection updates buttons, focus states, selected items, and highlights in both light and dark themes.
- Keep hover previews muted so browsing never changes the saved playback volume or surprises users with audio.
- No project schema, renderer, export, or AI-index behavior changes.

# 0.56.18 — Timeline-first trimming and editor resizing

- Remove duplicate source trim controls from the editor preview; trimming now lives on the timeline's left/right clip handles.
- Remove the editor-only custom Play, ±5 second, scrubber, source-details, and playback-options UI while retaining native video playback controls.
- Keep compatibility preview access as a small editor action instead of a separate playback-options section.
- Fix the preview/timeline divider so ResizeObserver updates no longer cancel an active drag and make the divider snap back.
- Let the source preview grow and shrink with the divider instead of being capped at 35vh, and allow a smaller timeline minimum for more preview space.
- Replace the timeline zoom dropdown with direct Zoom out, Fit, and Zoom in controls with a visible zoom level.
- Show filmstrip-style thumbnail bands inside timeline clips using the existing bounded poster cache; true sampled-frame filmstrips remain a later native enhancement.
- Make crop and image-adjustment controls visible by default in the Clip inspector; saved crop remains nondestructive.
- Keep project schema, rendering, export, source safety, and native media behavior unchanged.

# 0.56.17 — Clearer clip and output controls

- Separate Clip and Canvas & export inspector tasks with accessible tabs and keyboard navigation.
- Add a direct Canvas button that opens and focuses project output settings without scrolling through clip controls.
- Keep panels mounted so unfinished numeric drafts survive task changes. Output validation opens the Clip tab and highlights invalid values.
- Preserve shared project state, trim/divider behavior and export safety; add tab/draft regression coverage.

# 0.56.16 — Adjustable preview/timeline divider

- Add a draggable horizontal divider with remembered app-level sizing and a usable preview/timeline range.
- Add keyboard Up/Down, Shift, Home/End, double-click reset and Escape/pointer/focus-loss cancellation.
- Recalculate limits when the window or notice area changes. Preserve the preferred ratio without saving temporary clamped values or repeated unchanged boundary actions.
- Keep resizing outside project state, autosave and undo history. Add gesture/persistence/boundary tests and short-fixture browser checks.
- Filmstrips and photo clips remain follow-up work.

# 0.56.15 — Draggable timeline trimming

- Add start/end handles to the selected timeline clip with a temporary outline/time readout. Freeze the drag scale and commit one shared trim command on release.
- Keep each gesture one undo/autosave transaction. Escape, pointer cancellation, lost capture/focus and project/selection changes discard drafts; stale gestures cannot overwrite a newer edit.
- Support arrow/Shift-arrow and Home/End adjustments, source bounds and minimum duration. Keep numeric trims and original source safety.
- Keep clip captions clear of handles and constrain poster images to the timeline row so their content remains visible.
- Add gesture, cancellation, boundary, shared-save and undo regression coverage. Real filmstrips, adjustable pane splits and photo clips remain follow-ups.

# 0.56.14 — Clearer timeline navigation

- Add zoom-aware ruler labels and native pointer/keyboard seeking, with bounded tick generation.
- Add clip poster thumbnails using the existing lazy bounded cache, plus linked/muted/silent audio labels. These are source posters, not filmstrips or waveforms.
- Show before/after reorder markers, support dropping after the last clip and skip no-op reorder history entries. Keep keyboard/button alternatives.
- Preserve full timeline visibility at minimum window size. Keep project-copy controls disabled during source operations.
- Add ruler-boundary and drag-order/undo regression tests. Photo clips, true filmstrips and drag trim handles remain follow-ups.

# 0.56.13 — Desktop video-editor layout

- Arrange the existing shared editor into media, preview, clip-inspector and persistent-timeline regions inspired by the supplied Clipchamp layout.
- Replace the tall editor page heading with a compact project/save bar and top-right Export. Keep workspace selection and the user's app-menu width.
- Add searchable thumbnail media, lazy poster requests bounded to two native jobs, a small identity-keyed cache, and cancellation of queued obsolete work.
- Add independent media/inspector toggles and narrow-window panels without resetting selection, timeline state or numeric drafts.
- Move clip controls beside the preview using the same timeline commands, session, autosave and history. Keep project switching, portable copies and recovery in a dismissible Project menu.
- Keep one preview/export owner and clear source/edited modes. Expandable source tools preserve playback/trim/compatibility controls; invalid hidden clip drafts are revealed before output.
- Consolidate editor styling in its own stylesheet. Source verification, original media, project schema and export safety are unchanged.
- Filmstrips/trim handles, photo clips and social/audio extensions remain follow-ups; this release does not claim those capabilities.

# 0.56.12 — Compact navigation and clearer viewing

- Restore compact left-menu rows: fixed 42px rows and 4px gaps stop navigation stretching with window height.
- Restore green section labels across the Library, editor, folders, map, collections, date, memories, People, tags and Settings.
- Add an accessible Collapse menu / Expand menu button with a saved preference. Workspace selection remains at the top left; icons retain labels/tooltips and keyboard access.
- Simplify File Details actions to Edit and Fullscreen / Restore; retain previous/next/close and keep long filenames in the summary below.
- Resize the existing map after menu changes and initialize its view once, preventing a lingering startup zoom when navigating away quickly.
- Add regression coverage for remembered menu width, workspace/theme/navigation access, section labels, viewer actions and map resize/teardown. Preserve existing media, AI, search and editing behavior.

# 0.56.11 — Phase E unified ranked search

- Replace disconnected filename/OCR/semantic text searches with one Library search and result model. Combine names, paths, managed XMP keywords, ratings/favorites and optional indexed text, named People and image-content evidence.
- Add relevance ordering, visible match reasons, quoted values and explicit tag/person/path/rating/favorite/type filters. Keep normal Library filters/sort controls and restore the browsing sort after clearing a relevance search.
- Run cached content lookup as you type; run meaning inference only on Search/Enter, with one query vector across workspace roots. Keep current cached matches visible while it runs. Preserve AI opt-in, pinned model verification, local-only operation and explicit indexing.
- Scope native providers to durable workspace roots and join current media metadata before caps so deleted, changed or other-workspace rows cannot crowd out current candidates. Open the attached media index read-only. Reject stale responses and protect new work from obsolete cancellation.
- Fix the legacy OCR query's scope-before-limit behavior and literal backslash/wildcard escaping. Disclose unavailable or bounded providers without hiding valid metadata matches.
- Retain the 0.56.9/0.56.10 UI polish, synchronize workflow naming with all manifests, and repair escaped-newline milestone text. Document the review and architecture. Phase F video frame embeddings remain next; this patch does not claim video semantic indexing.
- Validation: 123 frontend tests, TypeScript/build, native formatting/lint and 140 Rust tests passed (6 acceptance modes ignored). Rendered search fixtures passed light/dark and minimum-window checks. Existing bundle-size warnings remain. Pushed CI and installed-app/AI-quality checks are separate gates.

# 0.56.10 — Accessibility and destructive-action semantics

- Add the missing tooltip to the File Details close control.
- Give smart-collection removal, manual-collection removal, and folder-reference removal the shared destructive treatment so removal actions no longer look like ordinary neutral commands.
- Clarify through tooltips that removing a library folder reference or collection does not delete original media.
- Mark local AI progress text as a status region for assistive technology.
- Keep this patch presentation/accessibility-only; no media, project, renderer, indexing, or export behavior changes.

# 0.56.9 — UI polish and design-system completion

- Standardize Map, By date, Memories, People, Tags, and Settings on the shared page-heading structure so every major destination starts with the same title/subtitle rhythm.
- Improve the Phase 7 timeline action hierarchy with consistent Lucide icons for undo/redo, append, reorder, split, reset, and delete commands without changing timeline semantics.
- Add a dedicated destructive-action style for ripple deletion so project-reference removal is visually distinct from ordinary editing commands while original media remains untouched.
- Refine selected clips, empty timeline presentation, inspector framing, hover/focus behavior, and reduced-motion handling using the existing design tokens.
- Normalize Map, Tags, Settings, Local AI, and video-editor status/error presentation around the existing shared feedback styles.
- Give the reusable placeholder screen the same page-heading structure and improve the Map no-data state without changing GPS behavior.
- Remove dead top-bar, breadcrumb, and retired workspace-create CSS left behind by earlier navigation changes.
- Keep this patch presentation-only: no search-index, renderer, project schema, native media, or export behavior changes.

# 0.56.8 — Continuous multi-video preview and export

- Render one continuous hard-cut sequence from the shared workspace editor, including trims, transforms, crop, color adjustments, mixed source geometry/frame rates, repeated clips and linked original audio.
- Compile preview and export from the same saved revision. Connect assembled playback to the timeline playhead and release the previous decoder when switching sources, avoiding overlapping audio.
- Use a cumulative 30/60 fps clock for joined clips, preserve one-clip source timing, retain audio offsets/gain/mute, and encode one continuous AAC track with silence where required.
- Separate export resolution presets from saved edit decisions: Project, up to 1080p and up to 4K, including portrait/square canvases without preset upscaling.
- Bound decoding to one source at a time; verify space, output streams/frame counts, full decode and unchanged originals before staged no-overwrite publication. Clean temporary parts on failure/cancellation. Recovery retains a current verified relink for the same original.
- Keep the workspace selector at top left and editing entry in the Library. Photo clips and other social editing extensions remain planned for the same editor; no separate Video Projects navigation tab is added.
- Validation: 111 frontend tests and 131 Rust tests passed (6 explicit acceptance modes ignored), plus TypeScript/build, native formatting and warnings-as-errors lint. Short native cases cover audio offsets/mute/gain, repeated cuts, 4K/portrait/square, preview/export agreement, cancellation, unavailable space, changed sources and destination races. Edge played and sought the real native preview; light/dark/minimum-window checks passed. Existing bundle-size warnings remain. Pushed GitHub Actions and installed WebView2 GUI acceptance are separate gates.

# 0.56.7 — Workspace-owned editing projects and recovery

- Store projects under the saved workspace instead of a source folder. Combine videos from different registered folders, and retain editable projects when folders are offline or removed.
- Keep per-asset verified root bindings in local storage; portable project files contain no absolute-path access grants. Relinking and imports require matching original bytes inside registered workspace folders.
- Copy legacy single-video and multi-video drafts and their last 20 previous saves into workspace-owned projects once, transactionally, without modifying the old drafts. Retain unknown historical dates/revisions as unavailable. Report unreadable older drafts while leaving other projects available.
- Add bounded previous-save history and revision-safe recovery into a new project copy; reject cross-workspace, cross-project, and stale recovery attempts.
- Wait for workspace settings to finish saving before native project operations, and route playback through each asset’s own verified folder.
- Route one-video editing and multi-video projects through the same timeline, session, selected-clip inspector, and output controls; remove the separate legacy single-video editor. Resume matching saved source projects, preserving existing trim, transform, crop, brightness/contrast, audio, canvas, preview, and one-clip export.
- Render one-clip projects from an authoritative saved workspace revision through the proven native pipeline. Reject stale revisions and removed source folders; keep global export progress/cancel and staged no-overwrite publication.
- Keep the first hard-cut timeline and top-left workspace navigation. Continuous multi-clip preview/export and photo clips remain upcoming.

# 0.56.6 — First hard-cut timeline and restored workspace navigation

- Document the current design system, remaining inconsistencies, product model, and ordered development phases before further UI work.
- Restore the active workspace dropdown above the left navigation. Remove the separate Video Projects tab; open saved projects or create one from selected Library videos.
- Add an ordered timeline with selected clips, drag reorder and accessible Move earlier/later controls, source-time trims, split at the project playhead, gap-closing deletion, repeated source instances, project/source durations, and horizontal zoom.
- Store each timeline command as one undoable edit in the existing revision-safe autosave queue. Keep linked audio edits and exact shared split ticks. Allow saving an empty timeline without discarding its source bin.
- Share numeric-field validation with the existing editor and preserve invalid drafts when delayed effects run; retain non-destructive source checks in native storage.
- This is an incremental Phase 7 milestone: the player still previews original sources. Shared single/multi editing, workspace ownership, assembled preview/export, photo clips, and extended recovery UI remain upcoming. Long-form work stays deferred to 1.x.

# 0.56.5 — Design audit fixes and editing workspace

- Put media ahead of statistics and maintenance controls. Show tagging after selection, disclose search/index/duplicate tools together, add clear-filter recovery, and use accurate media/count/size/safety wording.
- Remove generic sticky-toolbar behavior that covered adjacent controls. Give the gallery its remaining working space and observe width changes when resizing the app.
- Separate full-screen viewing and video editing from the inspector layout. Keep source/edited-preview labels explicit and group numeric edits by task without changing project documents or export settings.
- Use native modal dialogs with keyboard focus containment/restoration and recoverable workspace, collection, smart-rule, and person-name forms.
- Preserve invalid video numeric drafts, explain valid ranges, and block export until invalid fields are corrected. Accept exact rational trim endpoints, including container durations rounded slightly below the final source tick.
- Separate accent-fill, accent-text, on-accent, and success-text theme colors, consolidate tokens, repair compact navigation branding, distinguish date navigation, and reserve thumbnail captions in shared virtual-row geometry.
- Add reusable error/retry surfaces and styled startup recovery; dock save/export notices so they do not cover library/editor controls. Respect reduced motion per component.
- Add regression coverage for focus, form validation, stale numeric export prevention, and the new workspace-creation flow. Validate layouts with short sample projects, both themes, and normal/minimum window sizes.
- Keep multi-clip timeline editing and combined export for the next Phase 7 milestone. Long-form work remains deferred to 1.x, and drive-failure acceptance remains a separate pre-v1.0 task.

# 0.56.4 — Feedback pass: navigation, folders, viewer, and video controls

- Remove the redundant top breadcrumb bar so page content begins with the page heading; move light/dark controls into the left navigation.
- Move workspace selection and source-folder management to the Folders page. Photo Library now links to Manage folders and focuses on media browsing.
- Reorder the Folders page so its page header appears before all management content and add workspace creation to the workspace selector.
- Add previous/next controls and a compact file summary to the details viewer, widen the standard detail panel, and improve spacing.
- Move technical video details below playback, replace one-second skipping with five-second transport controls, remove Go to time, and rename marker controls to saved trim controls.
- Use compact undo/redo icons in the video project editor and shorten Dismiss export to Dismiss.
- Increase filename/filmstrip bottom spacing and refine folder-management layout.
- Prevent Leaflet world copies and gray over-pan areas by constraining the photo map to one world.
- Add docs/FEEDBACK_ROADMAP.md to separate direct UI work, Codex-scale tasks, and existing Phase 7 scope.

# 0.56.3 — Phase 7 multi-video project media bin

- Add Video projects with folder-scoped multi-video drafts, multi-file import, a selectable media bin, original-source previews, and duplicate detection by verified content hash.
- Add a version-2 document with stable asset/clip identities, rational source times, a shared canvas, and explicit project frame rate. Validate bounds, identities, references, and every source using existing single-video rules.
- Import single-video project files as separate multi-video drafts without changing their original files or saved Phase 6 drafts; retain trims, transforms, audio settings, and canvas.
- Save/reopen projects with revision checks and bounded previous-save storage. Save portable project copies without overwriting existing files; relink each video only to identical original contents; remove project references without deleting media.
- Share the durable save queue and app-close/updater protection across both document types, including save-error retry and unsaved-copy recovery.
- Keep assembled timeline editing/preview and combined export for subsequent Phase 7 updates. This first milestone supports videos inside one selected library folder, including subfolders.
- Use short media for development acceptance. Keep hour-scale regression execution opt-in and defer further long-form work to 1.x. Keep physical drive and disk-full acceptance on the pre-v1.0 checklist.

# 0.56.2 — Protected update installation and continuous-recording acceptance

- Fix automatic update checks being cancelled during channel initialization and React StrictMode replay. Mark the session check only when its timer starts the request; close late update resources and serialize check/download/install operations.
- Configure updater HTTP requests with a 15-second connection timeout and 30-second stalled-read timeout; remove the two-minute total download deadline that could cut off a progressing bundled-AI installer. Preserve Tauri resource ownership and signature verification.
- Route updater installation and normal window closure through one protection boundary: block running or starting video exports, flush pending project saves, and keep a downloaded update ready if installation is blocked or saving fails. Do not discard edits to install an update.
- Fix long-output seekability: request timestamp-based H.264 keyframes about every two seconds in exports and compatible previews. A 64-minute real export exposed only three keyframes under the previous encoder defaults. Validate access-point gaps independently, including flat scenes where automatic scene changes cannot help.
- Add opt-in full-recording acceptance for one continuous hour-scale SDR export, full output decode, independent stream validation, source preservation, and beginning/middle/end decoded timestamp checks against that single output. Keep the existing short-window test distinct.
- Keep rational decoded-frame time bases intact until the final division in acceptance inspection. This prevents a rounded reciprocal from excluding an exact boundary frame in hour-scale media; add a regression without changing export timing or frame-count tolerances.
- Exercise the continuous-export assertions on a short synthetic VFR/audio fixture in regular native tests. Keep real footage and reports local.
- Run the optimized video export gate in the deliberate signed-release workflow before publishing, matching the normal Windows installer checks.
- Fix new/changed workspace activation so previous scans and AI results cannot populate an empty workspace; clear old scan counts/timestamps and display the actual installed version in the sidebar.
- Retain the newer interface and major-only signed updater channel. Align development versioning guidance with the owner's patch-per-update instruction.

# 0.56.1 — Dedicated major-release updater channel

- Move in-app update checks from GitHub's generic latest-release alias to a dedicated `stable-channel` release asset.
- Keep the signed installer on its versioned major release while replacing only `stable-channel/latest.json` when a tested `N.0.0` release is deliberately published from main.
- Prevent unrelated minor, patch, preview, or manual GitHub Releases from disrupting the updater endpoint.
- Preserve the independent app-side major-only comparator and cryptographic signature verification as defense in depth.

# 0.56.0 — Signed major-release in-app updater

- Add the Tauri updater foundation with automatic update checks, download progress, a Settings update card, and a lightweight update-available notification.
- Restrict the stable updater channel to newer major releases only: the app accepts N.0.0 releases and rejects minor/patch releases even if a manifest is published accidentally.
- Keep development, pull-request, preview, and maintenance builds off the stable updater channel. The updater is enabled only in signed public builds compiled with the release public key.
- Require signed-version verification and disallow updater downgrades.
- Add a separate manual stable-release workflow that runs only from main, validates an N.0.0 version, runs the full test/build gates, creates signed updater artifacts, generates latest.json, and publishes the GitHub Release.
- Keep normal CI installers unchanged; updater artifacts are generated only by the deliberate stable-release workflow.
- Add release documentation for the one-time signing-key setup. The private updater key is never committed to the repository.

# 0.55.1 — Final interface rhythm and interaction polish

- Tighten the global spacing rhythm and normalize control heights across buttons, icon buttons, form fields, toolbars, settings, editor controls, and video controls.
- Refine typography hierarchy and readable line lengths while keeping dense metadata and secondary copy visually subordinate.
- Add a restrained active-navigation indicator, clearer keyboard focus treatment, sticky bulk-selection actions, and more consistent selected/hover states.
- Polish gallery tiles, folder rows, chips, settings diagnostics, media details, video transport controls, filmstrips, editor fieldsets, and export status so newer features match the core Library design language.
- Add a subtle page-settle transition, preserve the existing reduced-motion behavior, and keep motion short enough to support navigation rather than decorate it.
- Improve narrow-window behavior for video time controls and action groups.
- Normalize app version metadata to 0.55.1, including the lockfile that had remained on 0.54.12.
- Presentation and interaction only; photo, video, AI, metadata, and project behavior are unchanged.

# 0.55.0 — Interface polish and cohesive design system

- Standardized buttons, selects, inputs, cards, panels, grids, list rows, and navigation around one spacing/radius/control-height system.
- Refined typography hierarchy so page titles, section titles, supporting copy, metadata, and microcopy read consistently across Library, Settings, AI, and video editing.
- Added subtle hover elevation, selected states, press feedback, smoother drawer/export-panel transitions, and polished focus states without introducing distracting motion.
- Added Windows/OS reduced-motion support so animations and smooth scrolling collapse to near-instant transitions when requested.
- Unified newer video/project/AI surfaces with the established Library visual language, including fieldsets, transport controls, folders, export status, and settings cards.
- Improved mobile/narrow-window behavior for action buttons and settings cards.
- Fixed the video player keyboard focus ring to use the shared accent token instead of an undefined style variable.
- This milestone changes presentation and interaction styling only; media, metadata, project, and AI behavior are unchanged.

# 0.54.12 — Library restoration, folder management, and bundled AI

- Restore the saved active workspace and scan its folders on startup, including legacy single-root workspaces. Show a clear source-folder list with Remove from library. Invalidate older scans and AI work when membership changes; removing a folder never deletes its media or saved edits.
- Connect the uninstaller's existing Delete application data checkbox to the known Open-Photo databases and caches. Keep data by default and during updates; never traverse library paths or recursively remove the old app-data parent. Explicit /PURGEAPPDATA=1 supports isolated lifecycle testing.
- Include the linked DirectML and Microsoft C++ runtime DLLs beside the installed app; verify hashes and execute AI acceptance from the install directory with a restricted dependency search path.
- Ship all seven pinned AI assets, model provenance, licenses, and notices in the installer. Verify downloads at build time and installed files in CI. Runtime uses the installed assets without downloads or another per-user copy.
- Replace manual model setup with one Local AI switch; retain diagnostics and CPU selection. Turning off stops subsequent indexing batches while retaining indexes and names.
- Share one process-wide ONNX environment across all AI sessions. Fix repeated/cross-feature inference failing with “only one environment is allowed per process.” Verify every model through synthetic CPU inference.
- Add startup/removal/stale-scan and AI-off integration coverage, bundle/manifest contracts, concurrent runtime reuse, and a hosted Windows installed-model/default-keep/update-keep/explicit-cleanup lifecycle gate. Actual GUI behavior, AI accuracy, and GPU validation remain separate acceptance work.

# 0.54.11 — Video posters and playback fallback

- Automatically load the player when opening a standalone video, without another Play click. Show its poster and controls without starting audio automatically; retain manual Live Photo motion and remember playback intent through codec fallback.
- Route video library thumbnails through a dedicated bundled-video decoder instead of the photo decoder and its 75 MB input limit. Generate bounded, cached PNG posters with source identity checks, library authorization, fixed decoder limits, and separate library/player work slots.
- Show a still before playback and retain it as the player's poster. Allow starting or retrying preview from the still rather than leaving an unexplained blank area.
- Make the explicit Play action request playback after loading, rather than only fetching metadata. Keep native controls available if browser autoplay policy requires another user gesture.
- Automatically attempt one compatible preview after original-format decode/unsupported errors, retaining playback position. Keep streaming errors distinct, disclose conversion, and show media error details if a compatible preview also fails. Preserve HDR rejection and Windows-player fallback.
- Detect loaded media with no decodable video dimensions, covering audio-only browser playback that otherwise shows a blank player without firing a media error.
- Add poster cache invalidation, large-source/source-protection and malformed/out-of-library coverage, plus poster display, automatic fallback, position restoration, no-loop, and streaming-error UI checks.
- Installed WebView playback of the reported files remains a user acceptance check; native extraction and synthetic UI event tests cannot establish that every Windows codec/GPU setup works.

# 0.54.10 — Video brightness and contrast

- Replace intermittent empty FFprobe interval-frame inspection in acceptance tests with strict source decoding and streamed frame CRC timestamps. Preserve original time bases, VFR ordering, preroll, bounded memory, and cancellation; reject incomplete or malformed timestamp records. Keep full reference-frame count/time assertions.
- Add saved brightness and contrast controls, each from -100 to 100, with neutral defaults, undo/redo, autosave, and a dedicated reset that preserves other edits.
- Apply identical full-range RGB lookup tables in edited preview and export before canvas padding. Neutral settings skip the conversion, preserving existing rendering. Use filters supported by the pinned LGPL engine.
- Load older project files, drafts, and history without adjustment fields at neutral settings. Validate integer ranges in both the editor and native backend. New adjustment fields require this version or newer when opening project copies.
- Verify decoded pixels against the adjustment formula at positive/negative settings and extremes, preview/export agreement, frame timing, black borders, source protection, legacy loading, durable storage, and UI reset/undo.
- Installed-app playback, complete long-export/perceptual synchronization, drive-failure, and whole-app performance acceptance remain open. Phase 7 remains planned.

# 0.54.9 — Previous-save recovery for video projects

- Anchor reference-frame inspection between earlier random-access points, with no initial seek when there is insufficient preroll information. Add keyframe-boundary regressions and actionable empty-window diagnostics.
- Freeze completed frame-inspection windows so buffered/partial output during probe termination cannot alter reference counts. Add cancellation-tail regression coverage.
- Update checkout, Node setup, and artifact upload actions to verified Node 24 releases; keep the app build Node version pinned.

- Browse up to 20 prior automatic saves with available save number/time, title, trim range, and canvas dimensions. Open a selected version as a separate recovered draft and return to the previous draft.
- Preserve the current draft and its history. Carry forward the current verified source identity and relink path while recovering historical edit settings. Missing sources remain explicitly unavailable until relinked.
- Check library/project ownership, snapshot identity, and the current save revision inside a write transaction. Reject stale, pruned, oversized, or incompatible snapshots instead of replacing current work.
- Migrate existing history storage atomically and idempotently. Preserve legacy saves with unknown number/time rather than inventing metadata; record those fields for subsequent saves. Keep recovered Unicode titles within editor limits.
- Add migration, retention/reopen, exact edit recovery, relink, conflict/ownership, source protection, UI recovery/return, empty-history, and failure coverage. Preserve editing during pending previews; only recovery locks edit controls.
- Installed-app playback, complete long-export/perceptual synchronization, drive-failure, and whole-app performance acceptance remain open. Phase 7 remains planned.

# 0.54.8 — Long-video navigation and seek acceptance

- Add Go to time for seconds, minutes:seconds, and hours:minutes:seconds with millisecond precision. Validate malformed and out-of-range entries before seeking; keep browser seeking explicitly approximate.
- Add a synthetic hour-scale source test that exports short windows near the beginning, middle, and end, checks decoded frame counts/timestamps against the source, validates independent audio/video spans, fully decodes outputs, and verifies the source hash.
- Extend opt-in real-footage acceptance with -LongRecording, saving three separate test edits, portable projects, and a local report. Stream decoded frame timestamps until the presentation range is complete, preserving buffered B-frames, with timeout and frame/line limits.
- Keep complete hour-long export, perceptual audio/video synchronization, installed-app playback, drive failures, and whole-app performance as separate acceptance gates.

# 0.54.7 — UHD and source-resolution video export

- Add explicit UHD landscape (3840×2160), UHD portrait (2160×3840), and supported source-resolution canvas choices. Preserve ultra-wide source geometry, square-pixel aspect, and source rotation when choosing source resolution; retain imported canvases.
- Scale the target video bitrate from 12 Mbps at 1080p to 48 Mbps at UHD, bounded to that range. Use the same resolution policy for conservative destination-space estimates. Keep the 1080p export limit and smaller-preview policy intact.
- Add actual UHD landscape/portrait/1080p-limit export tests and editor/source-canvas coverage.
- Add opt-in real-footage export acceptance, with source hashes, full decode, publication, separate source-resolution/UHD test files, portable project copies, and local reports. A UHD canvas does not add detail to lower-resolution footage.
- Pin the workflow run name to the source release version so a stale PR title cannot mislabel a build.
- Installed-app/real-media playback, hour-scale synchronization, actual drive failures, and whole-app performance remain acceptance gates.

# 0.54.6 — Repeatable release video acceptance

- Add an opt-in optimized-build acceptance test using an eight-second 1080p/audio fixture, non-frame-grid trimming, crop, rotation, gain, and the real export/publication pipeline.
- Record export wall time, processing rate, stage start times, output properties, and the maximum individual native child peak working set. Memory instrumentation exists only in test builds; this does not measure whole-app memory.
- Save a machine-labeled environment report without personal library paths or host identifiers. Fresh output directories and report creation prevent reuse of stale results.
- Run the acceptance test in the Windows installer job and publish JSON reports alongside the installer. Keep real-media/GUI, hour-scale synchronization, actual drive failures, startup/seek performance, and whole-app memory as open Phase 6 gates.

# 0.54.5 — Phase 6 export hardening

- Validate video and audio spans independently, so longer audio cannot hide truncated video. Preserve legitimately unequal source tracks and omit audio when the kept range has none.
- Inspect packet timing with bounded streaming reads when source containers omit stream durations. Require timing metadata on generated MP4 tracks and cap video timing tolerance at 100 ms.
- Prevent delayed or out-of-order export-status responses from clearing a newly started job or regressing completed progress.
- Add the directory separator required by Windows free-space checks for UNC shares.
- Add timing and status-race regression coverage. Installed-app GUI, real-footage/hardware, and measured performance/memory acceptance remain incomplete.

# 0.54.4 — Phase 6.4: Validated video export

- Export saved single-video edits to a new SDR H.264/AAC MP4 using the same trim/crop/rotation/flip/audio/canvas graph as edited previews. Offer the project canvas or an orientation-aware 1080p limit.
- Export an immutable saved snapshot, with explicit first-audio/stereo policy and confirmation for multiple source tracks. Drop subtitles, chapters, and source metadata intentionally; reject detected HDR until tone mapping is tested.
- Add an app-wide progress/elapsed/cancellation panel. Exports survive editor closure, and normal app closure waits for exports to finish or be cancelled. Serialize native processing with preview jobs.
- Check destination space, stage beside the destination, validate streams/timing/geometry/size, fully decode output, reverify source identity, then publish without overwrite. Cancel/failure cleans only the job's temporary file; racing destination files survive.
- Fix timestamp quantization in compatible previews and edited render/export by carrying source encoder time bases and a finer movie clock. Add jittered-VFR and non-frame-grid trim coverage.
- Add decoded-output, preview/export pixel/timestamp/audio comparisons, a 90-second VFR/audio fixture, portrait 1080p, cancellation/commit race, corrupt-output, changed-source, disk-space, overwrite, and UI lifecycle tests.
- Real-media/hardware/performance acceptance remains required before Phase 6 can be considered complete. HDR tone mapping and waveform UI remain deferred.

# 0.54.3 — Phase 6.3: Saved single-video edits

- Add versioned projects with stable asset/clip IDs, relative source paths, full SHA-256 fingerprints, rational source-time trim ranges, transform/audio settings, and output canvas settings.
- Save drafts in SQLite with revision checks and bounded previous-document history. Serialize/coalesce autosaves, retain pending saves when switching media, block window closure while saving, and surface failure/retry/recovery-copy options.
- Add recent drafts, session undo/redo/reset, non-overwriting portable project copies, strict project-file validation, and fingerprint-verified relinking.
- Persist trim, crop (free and common aspect presets), quarter-turn rotation, flips, mute/gain, and fit/fill canvas choices. Generate cancellable edited previews through a shared validated processing graph, rather than CSS transforms.
- Check source fingerprints before/after rendering. Add decoded-pixel, audio-gain/mute, VFR-trim, persistence/conflict/relink, copy protection, queue recovery, and close-guard tests.
- Correct video details sizing so long player/editor controls scroll instead of being clipped inside a photo preview box.
- Export, HDR tone mapping, waveform UI, and real-media/hardware acceptance remain incomplete Phase 6 work.

# 0.54.2 — Phase 6.2: Playback and compatible previews

- Add play/pause, a scrubber, time display, keyboard seeking, clickable filmstrip frames, and temporary in/out markers with marked-range playback.
- Preserve preview marks as integer source ticks; switching between original and compatible playback retains the selection and playhead. These markers do not yet save or trim a video.
- Add serialized, cancellable background jobs for filmstrips and compatible SDR H.264/AAC previews. Apply rotation and square-pixel scaling while preserving variable frame timing and relative audio offsets.
- Keep original media read-only and stream video bytes. Bound derivative size, duration, dimensions, runtime, and thumbnail output; surface errors while retaining original/Windows playback options.
- Give native video processes Windows job ownership so app exit terminates native work. Clean session-owned derivatives on release and retry abandoned-cache cleanup after a day.
- Prevent seeking shortcuts from navigating to another library item; ignore stale jobs and cancel work on player closure/source changes.
- Add real-media timing/rotation/audio/large-file/source-preservation tests, process ownership and cancellation cleanup tests, and player/marker lifecycle coverage.
- HDR proxy conversion, saved editing projects, undo/redo, and export remain incomplete Phase 6 work.

# 0.54.1 — Phase 6.1: Local video inspection

- Bundle a fixed, checksum-verified LGPL FFmpeg/ffprobe engine and its shared libraries/licenses in the Windows installer.
- Show video duration, dimensions, codec, exact frame rate, rotation, HDR/color information, audio tracks, and inspection warnings alongside existing playback.
- Inspect canonical local media paths in bounded background jobs, with timeout, superseded-job cancellation, bounded diagnostics, and network/playlist input rejection.
- Expose bundled decoder/encoder inventories for subsequent editing milestones.
- Add real-engine MP4/MOV, Unicode-path, audio/silent, rotation, HDR, variable-timing, corrupt-input, and process-lifecycle tests.
- Add a reproducible local check script and persist the user's development instructions in AGENTS.md.
- Video editing controls, proxies, project persistence, and export remain incomplete Phase 6 work.

# 0.54.0 — Library integrity and editing foundations

- Fixed the Tags initialization crash, complete metadata batching, active-filter invalidation, and partial tag-write reporting.
- XMP keyword merges preserve existing XML properties and use namespace-aware parsing. Conflicting external edits are detected before replacement; Windows replacement is atomic with a recovery copy.
- Incomplete scans retain previous index snapshots, with visible read errors.
- Shared image decode normalizes EXIF orientation and applies explicit allocation/pixel limits. Editor jobs run off the UI thread, serialize allocations, and drop superseded queued previews.
- Editor previews use export-scale blur/sharpen semantics and a bounded normalized-source cache. Completed exports publish atomically without overwriting another file.
- Inline video uses scoped range-aware local streaming rather than whole-file base64; decoder-dependent fallback remains available.
- Organizational data migrates into local SQLite with previous-value history; startup load failures do not replace saved data. Settings can export a separate JSON metadata backup.
- People IDs and names persist independently of filenames; named identities are never automatically merged with new suggestions. Existing compatible legacy names migrate when their original group is available.
- Fixed save-dialog permissions and incremental Live Photo metadata loss.
- Added dependency lockfiles, pinned toolchains, frontend regression tests, independent frontend/Rust checks, and gated installer packaging.
- Added an authoritative Phase 6/7 roadmap. Video editing itself remains planned.

# Changelog

This file records the major Open-Photo feature milestones, important add-ons, safety changes, and notable build repairs.

Open-Photo is still in **0.x active development**. During this phase:

- a green predecessor advances to the next **minor** version for feature work;
- a red build is repaired with a **patch** version;
- patch releases often contain formatting, lint, regression, or compatibility fixes rather than new user-facing features.

The detailed Git commit history remains the source of truth for every individual change.

## 0.56.88 — local Phase J production integration (unreleased)

- Add workspace-owned, versioned crossfade proposals with exact project/hash receipts, compare-and-swap saves, immutable revisions and deduplicated full timeline snapshots. Recovery survives expiration of the source timeline's rolling history. Unknown formats are preserved and refused.
- Connect Canvas proposal controls to the existing autosave/undo/close guard, preview player and export owner. Add explicit rebase, portable JSON import/export, historical project copies and shorter read-only preview timing. Invalid drafts remain visible and block stale output.
- Compile bounded RGB overlap handles between separately encoded clip bodies. Preview/export use complementary frame/sample-centered weights, global titles after dips/blends, exact 48 kHz delays/fades and one final audio clamp. No accumulated timeline re-encoding.
- Queue source hashing under the cancellable native video worker. Retain Windows read-only source handles and recheck workspace, complete project/binding receipts and canonical roots before delivery/publication. Preserve originals and no-overwrite output.
- Fix the single-video added-audio render fast path, added-audio-only source revalidation, frame-rate controls for layered single clips and quantized title end boundaries.
- Keep default release crossfade rendering disabled pending installed acceptance; Windows debug and explicit `phase-j-preview` builds expose the validation path. No push, installer run, CI update or release is part of this local increment.

## 0.56.87 — title editing validation and keyboard fixes (unreleased)

- Replace the incorrectly escaped title control-character expressions with one Unicode-aware validator shared by the editor and project validation. Accept ordinary letters, punctuation and up to 100 Unicode scalar values; reject native-incompatible controls and unpaired surrogates.
- Make Escape discard the local draft without a blur commit, preserve the next edit, and keep Enter from ending active IME composition. Retain invalid drafts with accessible correction feedback so the existing output guard blocks stale export. Add component and project-validation regressions.

## Unreleased engineering increment — workspace-bound Phase J previews

- Connect authoritative workspace admission to gated visual/title/PCM preview composition using per-asset source roots, including photos and standalone audio in a second folder.
- Bind the entire selected document to opaque native authorization, retain decoded source pins, recheck access after composition and at consumption, and reject delivery through the legacy authorization-free entry point.
- Cover mid-composition/final workspace revocation, document mismatch and worker-slot cleanup with real-engine regressions. Production storage, editor activation, export parity and installed acceptance remain required; phase 3 is not complete.

## Unreleased engineering increment — Phase J workspace admission

- Start phase 3 with a test-only read-only bridge to native workspace-owned projects, complete stored document/binding receipts and fresh-root/source checks. Cover revoked ownership, multiple roots, stale edits and preservation of unsupported future schemas. Production integration and release gates remain open; see docs/PHASE_J_PRODUCTION_INTEGRATION.md.

## Unreleased engineering increment — Phase J titles and audio

- Add gated post-transition global title rendering and exact 48 kHz stereo PCM windows, with sample-centered linear crossfade/track envelopes, mute/gain and final clipping counters.
- Retain independent audio-source pins, bounded decoding, source-change rejection, cancellation and final stale-result checks. Add real-engine pixel/sample regressions; see docs/PHASE_J_TITLES_AUDIO.md for policies, prototype bounds and phase 3 acceptance gaps. No production activation, installer or release update.

## Unreleased engineering increment — Phase J visual composition

- Connect verified frame decoding to clock-weighted RGB dissolves and discrete dips; retain source ownership, worker-slot lifetime and final stale-delivery checks.
- Add real-frame, dip, supersession and bundled-FFmpeg RGB reference regressions. Full native verification: 429 passed, eight opt-in modes skipped; Clippy passed. Production YUV export policy remains an explicit phase 3 gate. No installer/release update.

## 0.56.86 — local library reliability and accessibility candidate (unreleased)

- Carry source fingerprints through renderer/native preview requests and caches, recheck source identity and reject stale results. Cover preserved-size/timestamp changes for images, HEIC reads and video posters.
- Bind duplicate/similarity/health tasks to their workspace and request; select actual source-root/directory identities, with direct-file scope and a visible reset action.
- Add keyboard map markers, paged/filterable coordinate results, token-based marker styling and linear GPS-year lookup.
- Validate organizational settings at one repository boundary and preserve malformed/future data behind explicit validated recovery. Extract the preview service and scoped task ownership from App.
- Decode HEIC in a bounded dedicated worker with pixel guards, thumbnail-sized output, cancellation/timeout disposal and the production CSP; move native image preview IO off the command thread.
- Preserve the concurrent 0.56.85 Phase J work. See docs/LIBRARY_RELIABILITY.md for verification and release gates; no install, upload or publication is implied.

## 0.56.85 — Phase J gated real preview-input decoder (unreleased)

- Decode actual normalized video/photo frames from verified saved-project sources, pin Windows originals through typed-result ownership and validate exact RGB geometry/byte counts.
- Extract the existing part normalization filter unchanged for reuse by encoded parts and the test-only decoder; reuse source preparation, edits, photo transparency flattening, bounded bundled processes and guarded scratch cleanup.
- Share completion eligibility between opaque test payloads and typed decoded inputs, discard obsolete work and keep final typed-result checks. Limit this experiment to short/bounded inputs; no composed preview, titles, PCM audio or production route is enabled.
- Add seven real-engine regressions for trim/frame positions, overlap inputs, photo alpha, source locking/integrity, mid-decode project changes, cancellation and bounds. Correct the disposable fixture canvas before the passing targeted run.
- Local validation run passed: 420 native tests, 332 frontend tests, TypeScript/Vite build, Clippy with warnings denied, relevant Rust formatting and scoped diff whitespace checks. Eight explicit native acceptance modes were not selected. Concurrent library/HEIC edits in the shared workspace are separate; repository-wide whitespace checks report their App/styles EOF blank lines.
- Remain local with 0.56.84; no new push/remote CI, installer or installation. Preserve the XMP 0.56.76 handoff.

## 0.56.84 — Phase J bounded preview requests and stale-result rejection (unreleased)

- Add a test-only coordinator over verified session seeks, retaining one active worker slot and one latest pending request; coalesce identical frame/session bindings and cooperatively cancel obsolete work without prematurely reusing its worker slot.
- Revalidate native state at admission, start and completion, discard superseded results/errors, bound accepted payloads and expose final consumer checks for changed generation, session, folder/project and document bindings.
- Reject foreign/duplicate completions, preserve newer work on old cancellation, close safely on generation exhaustion and cancel owned tokens during normal or poisoned-state drop.
- Add seven lifecycle regressions including a 500-request burst and a channel-coordinated simulated worker. No actual decoder/executor or production UI/render route is connected.
- Local checks passed: 413 native tests, 332 frontend tests, TypeScript/Vite build, Clippy with warnings denied, Rust formatting and diff whitespace checks. Eight explicit native acceptance modes were not selected.
- This increment remains local; the previously pushed 0.56.83 PR #121 passed fast CI #1434. No new push/remote CI, installer or installation; XMP 0.56.76 handoff preserved.

## 0.56.83 — Phase J resumed-session preview seek mapping (unreleased)

- Add test-only native seek descriptions for working/resumed mixed-layer sessions, revalidating the selected manifest and echoing session/project identity for later delivery checks.
- Map one/two active video/photo parts, exact sample-center video weights, global title ranges and 48 kHz audio windows. Preserve subframe added-track starts/ends, independent gain/fades, silence/mute and video-only dip budgets.
- Define linear sample-centered audio envelopes in the native graph's preliminary direction; document the older TypeScript equal-power proposal and keep physical PCM/listening parity gated.
- Add seven regressions for transition/title endpoints, audio slices/gains, photos/dips, full 30/60 fps timeline coverage, invalid/exclusive-end seeks and read-only stale/corrupt-session handling.
- Local checks passed: 406 native tests, 332 frontend tests, TypeScript/Vite build, Clippy with warnings denied, Rust formatting and diff whitespace checks. Eight explicit native acceptance modes were not selected.
- No production command/UI/decode/render activation, installer, installation, push, upload or remote CI. Preserve the XMP 0.56.76 handoff.

## 0.56.82 — Phase J saved session checkpoints and explicit recovery (unreleased)

- Add test-only append-only session checkpoints binding selection, session revision, undo/redo and recovery provenance to the authoritative project and all referenced manifests.
- Require expected latest receipts, reject conflicting writers, support explicit latest resume and recover a reviewed historical checkpoint into a separate stable session ID without replacing the original.
- Bound payload/history reads, preserve unknown/corrupt/stale data, roll back failed writes and acknowledge committed retries without duplicate records. Keep edit and checkpoint operations explicitly separate.
- Add eight regressions, including three actual checkpoint process-exit boundaries, for resume/history, concurrency, recovery, faults, strict records/schema validation and retained unsaved manifests.
- Local checks passed: 399 native tests, 332 frontend tests, TypeScript/Vite build, Clippy with warnings denied, Rust formatting and diff whitespace checks. Eight explicit native acceptance modes were not selected.
- Remain test-only with no production activation, installer, installation, push, upload or remote CI. Preserve the XMP 0.56.76 handoff.

## 0.56.81 — Phase J gated editor sessions and undo/redo (unreleased)

- Add test-only native sessions over immutable mixed-layer manifests, with explicit selection, adjacent crossfade add/change/remove and undo/redo.
- Require exact session/revision/current-plan receipts, revalidate current and target snapshots, preserve no-op revision/redo state, clear redo on new branches and bound undo to 20 changes without deleting snapshots.
- Commit immutable records before installing session state; roll back pre-commit failures and fence obsolete retries after a lost reply. Session selection/history remain in memory; no durable session recovery claim.
- Add seven regressions for editing, selection, history, invalid/stale/corrupt requests, revision limits, fault/reopen behavior and snapshot retention. Preserve existing video-only draft/recovery and active production behavior.
- Local checks passed: 391 native tests, 332 frontend tests, TypeScript/Vite build, Clippy with warnings denied, Rust formatting and diff whitespace checks. Eight explicit native acceptance modes were not selected.
- No production command/UI/rendering activation, installer, installation, push, upload or remote CI. Preserve the XMP 0.56.76 handoff.

## 0.56.80 — Phase J immutable mixed-layer manifests (unreleased)

- Add strict versioned mixed-layer manifests binding exact saved project JSON, native root/project/revision and canonical boundaries to a recomputed frame/sample plan.
- Persist immutable content-addressed records in a separate disposable test schema. Preserve distinct proposals, canonicalize JSON retries and refuse stale, forged, corrupt, unknown-format or changed-schema records without replacement.
- Add eight regressions covering mixed-layer cold reopens, full metadata binding, input validation, scoped/corrupt/future records, rollback and three actual process-exit boundaries. Keep the video-only draft/recovery format separate.
- Local checks passed: 384 native tests, 332 frontend tests, TypeScript/Vite build, Clippy with warnings denied, Rust formatting and diff whitespace checks. Eight explicit native acceptance modes were not selected.
- Remain test-only: no production migration, editor integration, active crossfade route, installer, installation, push, upload or remote CI. Preserve the XMP 0.56.76 handoff.

## 0.56.79 — Phase J mixed-media and layer timing groundwork (unreleased)

- Add a test-only native planner using actual cumulative clip frames and the overlap clock for video/photo and still-only sequences, with exact 48 kHz project sample spans.
- Keep titles and added audio at absolute project positions, reject shortened-timeline overruns and quantization collapse, and preserve mute/gain/source/fade bounds.
- Reserve dip and crossfade envelopes together with two clear frames; reject both transition types at the same cut. Document the proposed post-transition global-title composition policy for later review.
- Add eight timing/binding regressions and a read-only saved-plan adapter bound to the actual root/project, revision and complete stored JSON hash. Keep the v1 persisted draft adapter's mixed-layer restrictions intact.
- Local checks passed: 376 native tests, 332 frontend tests, build, Clippy with warnings denied, Rust formatting and diff whitespace checks; final targeted rerun passed all 27 adapter tests. Eight explicit acceptance modes were not selected.
- No active crossfade route, production migration, installer, installation, push, upload or remote CI. XMP 0.56.76 handoff preserved.

## 0.56.78 — Phase J gated storage and recovery contract (unreleased)

- Add a component-owned v1 storage contract to the test-only saved-project adapter; preserve and refuse future, unversioned or incomplete schemas without changing production database versions or project JSON.
- Check draft/history/copy payload hashes and project bindings, page retained history and recover a verified selection into a separate copy while preserving the current draft.
- Recheck selection changes atomically and return the same verified copy on committed retries, including after a lost reply. Keep history/copies append-only; production retention and migration remain open gates.
- Add nine tests, including seven abrupt child-process exits, for schema compatibility, corruption, scoped selection, rollback, retry identity and bounded history reads.
- Local checks: 368 native tests and 332 frontend tests passed; frontend build, Clippy with warnings denied, Rust formatting and diff whitespace checks passed. Eight explicit native acceptance modes were not selected. No production crossfade enablement, installer, installation, push, upload or remote CI.

## 0.56.77 — Phase J saved-project binding groundwork (unreleased)

- Connect experimental draft validators to the real native sequence reader/schema and cumulative frame allocation in a test-only adapter.
- Bind detached file-backed drafts to authoritative root/project, stored document hash and revisions; reject stale/corrupt writes and loads, preserve no-op revisions and roll back draft/history changes together.
- Add ten regressions for native binding, cold reopens, independent connections, rollback, unsupported layers/media, legacy v2 reads and safe revision/identity checks.
- Preserve the XMP 0.56.76 handoff and all active editor/render/export behavior. No production migration, active crossfade route, installer, upload or release.
- Local checks passed: 359 native tests, 332 frontend tests, build, Clippy and formatting. Eight explicit acceptance modes were not run in this update; production enablement remains gated.

## 0.56.76 — local XMP audit and closeout candidate (unreleased)

- Reproduce and fix incomplete intent revalidation between SQLite transactions. Compare every recorded binding before new-sidecar publication, reviewed Apply and restoration; recheck the prepared operation's registered-folder identity.
- Add four regressions covering 40 journal/folder mutation variations, retaining the failing pre-fix reproduction as separate audit evidence.
- Consolidate current XMP behavior and roadmap status, preserve historical checkpoints and prepare an updated local installer/source handoff.
- Installed real-media/lifecycle/power-loss acceptance and remote CI remain pending. No personal-profile installation, upload, issue closure or public release.
- Final local checks passed: 349 native tests, 332 frontend tests, real ExifTool matrix, Clippy, formatting, four browser suites and fresh 0.56.76 installer packaging. Seven other explicit acceptance modes remain unrun.

## 0.56.75 — read-only XMP staging observations (unreleased)

- Expose possible retained staging filenames, entry types, sizes and inspection errors during authorized current-file review, with strict operation-name filtering and bounded scans.
- Mark entries as unverified, report incomplete results, avoid reading staged contents or following links, and offer no cleanup/promotion actions.
- Keep advisory observations outside approval fingerprints and write authorization. Verify preservation through handled failures, actual process exit, cold reopen, retry and explicit original restoration.
- Preserve the existing 0.56.70 installer and keep work local; installed acceptance and publication remain pending.
- Local checks passed: 345 native tests, 332 frontend tests, the separately selected real ExifTool matrix, build, Clippy, formatting and light/dark/narrow browser fixtures. Seven other explicit acceptance modes remain unrun.

## 0.56.74 — inspect saved XMP documents while offline (unreleased)

- Load stored originals/proposals before live verification and retain them when the source or folder is unavailable, with a readable verification notice and separate retry states.
- Check stored record identity before live reads, discard old-workspace replies, clear consent on retry and keep file-changing decisions blocked without fresh verification.
- Verify retained documents and journal-only cancellation after root removal, plus denial after workspace deletion. Interrupted saves retain their existing recovery restrictions.
- Local checks passed: 338 native tests, 328 frontend tests, build, Clippy, formatting and light/dark/narrow browser fixtures. Eight explicit acceptance modes remain unrun. No installer change, installation, upload or release.

## 0.56.73 — paged XMP reviews and lazy snapshots (unreleased)

- Browse pending reviews and completed history in 50-summary pages without the former 1,000-record ceiling; load stored XML only when opening an operation.
- Add workspace-scoped page/detail commands and additive ordering indexes, retaining the legacy list command for compatibility.
- Clear approval on page changes, reset paging on refresh/history/workspace changes, ignore late results and retain navigation after page errors.
- Verify 336 native tests, 321 frontend tests, build, Clippy, formatting and light/dark/narrow browser fixtures. Eight explicit acceptance modes remain unrun. No installer change, installation, upload or release.

## 0.56.72 — background XMP verification and saves (unreleased)

- Dispatch all six XMP commands to asynchronous blocking workers, including full-file checksums, SQLite work and save-lock waits.
- Serialize review decisions with tag creation, Apply and restoration so cancellation cannot interleave with new-sidecar publication.
- Preserve confirmed writes when a reply is dropped; report worker failures and require restart/review if a panic poisons the save lock.
- Add disposable native scheduling, dropped-reply, failure/recovery and publication-lock regression tests. No replacement installer, installation, upload or release.
- Local checks passed: 331 native tests, 315 frontend tests, build, Clippy and formatting. Eight explicit acceptance modes were not run in this update; installed-app acceptance remains pending.

## 0.56.71 — XMP source-content binding and local fixtures (unreleased)

- Persist full-source SHA-256 checksums through protected read-only handles and bind fresh comparisons to both recorded and observed content.
- Block Apply/restoration after source-content changes, including same-identity/size/timestamp edits, and block legacy proposals without silently backfilling their checksums.
- Add native restart/migration/restore/streaming/sharing regressions and a new-directory-only synthetic PNG/XMP fixture generator with a checksum verifier.
- Local validation: 326 native and 315 frontend tests, the separately selected real ExifTool matrix, frontend build, Clippy and formatting passed. Seven other explicit acceptance modes remain unrun.
- Keep the 0.56.70 installer/snapshot unchanged. This is local source work; installed-app acceptance, remote CI and release remain pending.

## 0.56.70 — local XMP installer test candidate (unreleased)

- Align application/package/workflow versions for the local Windows installer candidate.
- Prepare an installer handoff with a hashed source snapshot, build evidence and a disposable-Windows acceptance checklist.
- Keep installed WebView2, installed AI/runtime, video export, uninstall and power-loss acceptance explicitly pending. No installation on the personal profile, upload, remote CI or release.

## XMP step 3 — editor and explicit-recovery validation (unreleased)

- Add confirmed restoration of a verified recovery original into a currently empty sidecar path. Bind approval to backup identity/hash and source/folder versions; retain both journal snapshots and refuse any competing file.
- Persist restoration intent/acknowledgement and cover repeated recovery after real Apply/restore process exits. Corrupt, replaced, missing, aliased and unsafe recovery entries remain blocked.
- Activate the existing successful-publication race gate against the runtime protocol, preserving its external-edit interleaving.
- Pass an explicit ExifTool 13.61 source-runtime matrix covering earlier edits, guarded replacement/in-place refusal, Apply-gap winners, later edits and recovery-gap winners.
- Fix temporary test database cleanup and process-ID reuse collisions without deleting failed-run evidence.
- Local checks: 315 frontend tests, 320 default native tests, the separately selected ExifTool matrix, build, lint, formatting and visual fixtures passed. Seven other explicit acceptance modes and installed-Windows/power-loss acceptance remain pending. Nothing uploaded or released.

## Reviewed XMP Apply — local step 2 (unreleased)

- Add explicit reviewed Apply with proposal, source, folder and sidecar identity/version checks. Preserve the old sidecar using its protected handle, then publish the candidate only to a free name; never overwrite a competing editor's file.
- Isolate hash-damaged records, allow journal-only cancellation after media moves/folder removal, and expose completed saves and decisions for inspection.
- Retain ambiguous interruptions and recovery originals. A fresh current-file review can acknowledge an interrupted save without applying it again. The two-phase save can briefly leave a name absent and does not claim power-loss atomicity.
- Verify separate-process writer/replacement refusal and a live junction-conversion attempt at the production boundary, plus fault and cold-restart coverage.
- Local validation: 310 frontend and 313 native tests passed; eight acceptance skips remain. Build, lint, formatting and browser fixtures passed. No upload, installer or release.

## Local XMP transactions and recovery (unreleased)

- Add saved-workspace authorization, Windows file/folder identity checks and refusal for junctions, file aliases, alternate streams and unsupported storage.
- Add a FULL-sync SQLite operation journal containing original/proposed snapshots, hashes, identities and explicit review decisions.
- Create new sidecars through verified staging and handle-relative no-overwrite publication. Existing sidecars receive reviewable proposals instead of automatic replacement.
- Add Tags recovery controls and stale-decision protection. Preserve legacy artifacts and ambiguous interruptions.
- Add fault injection and abrupt-process/cold-restart coverage. Local checks: 304 frontend tests, 295 native tests (eight acceptance skips), build, formatting and Clippy passed. No release or installed acceptance claimed.

# XMP experiment verification follow-up

- Require successful Windows replacement to publish staged bytes and consume the staged file; retain full test diagnostics in CI.
- Recognize Windows privilege error 1314 when the symlink fixture cannot be created. This skips only unavailable fixture coverage.

# Windows file sharing experiment (development candidate, PR #115)

- Characterize a held Windows read handle that disallows new write sharing and observe ReplaceFileW behavior on disposable XMP sidecars. This does not guarantee safety against pre-existing external writable handles, aliases, or cross-process successful-publication races.
- No production file-write changes, no installer, no release.

# Recovery-path aliases (native regression candidate, PR #113)

- Add synthetic hardlink backup-alias refusal coverage; check the linked target and original sidecar remain byte-identical.
- Add Windows-only dangling temporary-link refusal coverage where Windows symlink privileges allow the fixture. A privilege-based skip is not a passing Windows junction acceptance test. No production write behavior changed and no installer requested.


# XMP recovery status classification (development candidate, PR #111)

- Internal read-only recovery inspection now distinguishes clear, temporary-only, backup-only, both-present and unexpected filesystem entries, all conservatively. Existing production behavior continues to block all non-clear entries without deleting or restoring files.
- Synthetic tests cover the classification matrix. This is groundwork for a future user-reviewable recovery flow, not a crash-safe state machine, successful-editor-publish CAS fix, or public release. Installer remains opt-in.

# XMP recovery inspection helper (development candidate, PR #110)

- Factor the existing fail-closed `.openphoto.tmp`/`.openphoto.bak` directory-entry checks into an internal, strictly read-only inspection helper, preserving dangling-link and unknown-error behavior.
- Add isolated native tests for missing entries, existing staged/backup versions, directories, and Unix dangling links. No automatic recovery or external-editor concurrency fix is claimed; the production save policy remains unchanged.
- CI is required before merging; full Windows packaging remains opt-in. No public release.

# CI policy — Opt-in Windows installer builds (development)

- Ordinary pull requests and pushes to main run frontend build/tests, Rust formatting/Clippy/native tests, and real-model staging acceptance **without building or uploading a Windows installer**.
- Building the NSIS installer plus release video export, installed AI, and uninstall checks now requires an explicitly applied `full-windows-ci` PR label or `workflow_dispatch` with `full_windows=true` (default false). This retains the full safety gate when needed but avoids ~25–30 minutes of unnecessary packaging on ordinary runs.
- Update tester instructions to distinguish a passing checks-only run from an opted-in installer artifact. No public release and no change to user media handling.

# 0.56.69 — Recovery artifact entry checks (development candidate)

- Refuse already-existing XMP recovery filename entries using symlink-aware metadata, including dangling temporary and backup links that Path::exists() can conceal.
- Add Unix-only synthetic regression checks ensuring dangling links are left untouched and no secondary recovery artifacts are staged; retain the existing create-new guard against ordinary filename collisions.
- External-editor compare-to-publish races, power-loss recovery, and installed Windows junction checks remain unresolved in Issue #90; full Windows CI must pass before merging. No public release.

### 0.56.68 — XMP batch path safety (Windows validation pending)

- Inspect XMP sidecar directory entries without following links before treating a missing sidecar as safe to create; refuse non-file and dangling-linked entries.
- Record an XML preservation failure against the affected item and continue the rest of the bulk-tag operation.
- Expand native regressions for independent batch operations and a Unix dangling-sidecar link; existing mixed managed/foreign XMP preservation tests remain intact.
- Full Windows CI and installed filesystem junction/external-editor acceptance remain separate release gates. No public release.

# 0.56.67 — Literal map filename labels

- Render map tooltips through a text-only DOM element so filenames cannot be interpreted as HTML. Preserve marker selection and clustering.
- Add regression coverage for entity-like and markup-like filenames.

# 0.56.66 — Recover settings without browser-storage quota

- Hydrate desktop settings directly into memory from SQLite and route settings readers through that store. Keep only bounded theme/accent bootstrap mirrors in browser storage.
- Start normally when browser storage is full or unavailable; preserve native-load failures and retry without resetting saved metadata.
- Retry exact latest memory values after persistence failures, including values that never fit in browser storage. Preserve close/update settings barriers.
- Add large native-store, browser-quota, disabled-storage, failed-save/retry and restart regression coverage.

# 0.56.65 — Consistent AI source freshness

- Share a source version containing byte length, precise modification time and SHA-256 across saved media, queued work, semantic/OCR/People results, video staging and content search.
- Requeue changed content even when file size and whole-second timestamps match; reject outdated queue completions and source changes during result publication.
- Publish AI results and their source version in one transaction; invalidate legacy results without deleting reviewed person identities. Sync upgrades old library snapshots before automatic reindexing.
- Add preserved-timestamp replacement, result rollback, queue and search freshness regressions. Full-content hashing increases sync I/O; no large-library performance claim.

# 0.56.64 — Audit data-safety fixes

- Drain queued settings before close or update and block new settings writes during the exit barrier. Settings failures block exit even when project edits are discarded.
- Include the AI work database and SQLite companions in explicit uninstall cleanup; independently check the cleanup inventory against native persistence services.
- Apply shared decode limits to embedded RAW previews before pixel allocation, bound extraction, and preserve RAW orientation.

- Explicitly run the short real-model video staging/resume acceptance test in the prepared Windows native job.

# 0.56.63 — Accessible waveform scrubbing

- Make decoded audio waveforms interactive with a native pointer/keyboard seek control tied to the global project playhead.
- Preserve non-destructive source and track timings: waveform seeking never changes the imported file, track offset, gain or fades; use End at playhead to commit a trim.
- Respect the existing 120-second waveform excerpt limit and display the limitation for longer clips.
- Add waveform navigation and component tests covering project-time mapping, clamping, accessibility and unavailable sources.

# 0.56.62 — Measured standalone audio waveform foundation

- Decode up to 120 seconds of verified local standalone audio to mono 8 kHz PCM and return 64 actual amplitude peaks per audio track. The source file remains untouched.
- Display measured waveform peaks in the audio inspector with clear loading, relink and unavailable states; explicitly label the 120-second visualization limit for longer clips.
- Require current workspace ownership, saved revision, original source fingerprint and bounded audio timing before decoding.
- Add native WAV regression coverage for nonzero decoded waveform peaks and rejected oversized excerpts. CI and installed-app tests remain required before considering waveform rendering fully verified.

# 0.56.61 — Playhead-aligned audio editing

- Add precise non-destructive audio-layer actions: move a track to the current playhead, trim its end to the playhead, and preview near its endpoint.
- Keep source offsets and gain untouched; clamp fades when an audio trim becomes shorter; disable out-of-bounds actions instead of silently creating invalid tracks.
- Add automated tests for timing bounds, trim results, fade clamping, and source preservation.
- Waveform visualization remains an upcoming milestone; these timeline controls do not invent waveform data.

# 0.56.60 — Standalone audio verification and relink controls

- Add native Windows regression coverage for generating a standalone WAV, importing it as verified audio metadata, rendering it through the layered mixer, and rejecting a changed fingerprint.
- Show the readiness of imported standalone audio in the editor, with an explicit Relink action bound to registered workspace source verification.
- Apply Rust formatting fixes after CI #1042 and preserve existing video-only audio bindings during render snapshots.
- CI and installed-app playback validation remain pending; waveform editing and transitions have not started.

# 0.56.59 — Independent audio import and native mixing

- Import MP3, WAV, FLAC and M4A into a workspace project from registered local folders; validate audio metadata, source identity and fingerprint.
- Persist audio source bindings separately from project documents, with transactional import and source removal cleanup.
- Add standalone audio files to existing editor audio tracks, with timeline position, source offset, duration, gain and fades.
- Resolve and revalidate standalone sources before preview/export and mix with the original timeline audio.
- Windows CI and installed-app listening tests are required before considering the feature verified. Waveform display and transitions remain outstanding.

# 0.56.58 — Standalone audio project metadata foundation

- Add optional independent-audio source metadata with validated identities, durations, sample rates and channels; existing projects default to no audio sources.
- Audio tracks may reference independent audio metadata, but native export deliberately rejects audio sources without verified local bindings rather than silently dropping their sound.
- Fix project initialization and frontend model synchronization. Native workspace audio import, source binding, relinking and mixing are still outstanding.

# 0.56.57 — Audio source removal consistency

- When removing an imported source video, automatically remove its dependent audio layers from the same workspace project mutation, preventing orphaned track references and failed saves.
- Continue the audio-only import integration preparation; independent audio-only files remain inspection-only and are not yet attachable to projects.

# 0.56.56 — Dedicated audio-only inspection foundation

- Add a native audio-only FFprobe inspection command for MP3, WAV, FLAC and M4A sources under registered local roots.
- Validate codec, sample rate, channels and duration without inventing a video stream; reject files containing actual video.
- Add regression tests for normal audio and invalid metadata.
- This is an inspection foundation only: audio-only files cannot yet be added to saved projects or mixed on the timeline. Independent import and waveforms remain to be implemented.

# 0.56.55 — Reliable audio source selection

- Allow choosing which imported video's audio is used before adding a track, instead of silently using the first source.
- When changing the source of an existing audio track, clamp trim duration and fades to valid source bounds, preventing invalid saved edits.
- Keep the audio controls aligned with the existing editor's compact spacing and accessibility patterns.
- Independent audio-only MP3/WAV import and waveforms are not yet implemented.

# 0.56.54 — Audio track placement overview

- Add a visual timing overview for layered video-source audio, with one lane per track and a project playhead marker.
- Use existing editor tokens, precise numeric time labels and non-animated playhead feedback. The bars are placement guides, not waveforms, and do not change audio export.
- Independent MP3/WAV import, waveforms and video transitions remain pending.

# 0.56.53 — Layered audio from existing videos

- Add editable timeline audio layers sourced from video assets already imported into the project, including source offset, position, volume, duration and fade-in/out.
- Mix verified source audio with the original timeline during native preview and MP4 export, with bounded source timing and a Windows regression fixture.
- Independent MP3/WAV import, waveforms and clip transitions remain incomplete. Installed Windows output verification is still required.

# 0.56.52 — Phase I audio track persistence groundwork

- Define a bounded optional audio-track array for saved multi-media sequences, with a zero-track default for backward compatibility.
- Validate video-source identity, timeline and source offsets, track duration, volume gain, and fade bounds in Rust and TypeScript.
- Explicitly reject native preview/export when nonempty audio tracks are present until real audio mixing is implemented; source audio on existing video clips remains unaffected.
- This checkpoint does not yet offer local audio import, waveform controls or mixed music output. Those remain Phase I work.

# 0.56.51 — Title placement workflow

- New timed titles begin at the current project playhead instead of always starting at zero.
- The title editor explains that effects appear in rendered project previews and exports, not raw source previews, avoiding confusing preview expectations.
- Phase I local audio tracks, waveforms and transitions remain outstanding; on-device title appearance testing remains recommended.

# 0.56.50 — Phase I timed video titles

- Add an editor inspector for up to 20 timed, positioned titles in the existing mixed-media project format.
- Compose title text with the native FFmpeg preview/export sequence pipeline, using scratch-owned UTF-8 title files rather than interpolating user text into filter expressions.
- Use the same full-project timeline coordinates for title timing across photos and video clips.
- Native Windows rendering, font availability and final preview/export equivalence require CI and installed-app verification; audio tracks and transitions remain planned.

# 0.56.49 — Design-engineering editor polish

- Applied the installed Emil Kowalski design engineering review to editor inspector tabs and preview safe-area controls.
- Added small, property-specific transitions for mouse interaction, a clear keyboard focus indicator, and reduced-motion support; the timeline scrubber remains instant.
- Replaced inline safe-area styling with shared editor classes. No changes to rendering, project data or export semantics.
- Real installed-Windows visual review remains outstanding.

# 0.56.48 — Phase I timed-title persistence groundwork

- Define bounded, persisted timed-title records in the shared sequence schema, defaulting to an empty array for older project files.
- Match native title-validation rules in the frontend project session.
- Explicitly reject native preview/export for projects containing titles until the renderer supports them, preventing a silent text-loss export.
- This release does **not** include a title editor or rendered title effects. Local audio, transitions and music remain unfinished.

# 0.56.47 — Phase I framing guide

- Add a toggleable, non-interactive safe-area overlay in the shared editor preview stage for checking social framing.
- Explicitly keep the guide out of exported video; title rendering, local audio, waveforms and transitions are not yet implemented.
- Preserve the existing canvas presets and read-only source safety.

# 0.56.46 — Phase I begins: social editing canvas presets

- Add named social-video canvas presets for 16:9 landscape, 9:16 vertical, 4:5 portrait feed and 1:1 square, retaining 4K options.
- Reuse existing persisted canvas/output controls and native rendering pipeline; add frontend tests for allowed preset geometry.
- Phase I timed titles, imported audio, waveforms, transitions and social safe-area guidance are not yet implemented.

# 0.56.45 — Phase H map filters and roadmap checkpoint

- Add photo/video and capture-year map filters within the current workspace, with matching-location counts and filtered empty states.
- Finish the planned Phase H feature scope and reconcile the historical roadmap statuses; real iPhone, privacy and installed-Windows performance acceptance remain open before 1.0.
- Next feature phase: I (text overlays and local audio), then J (music); retain K vault design and 10,000-item release testing gates.

# 0.56.44 — Honest map empty state

- When no GPS points are found, show a clear empty state instead of an unrelated default map location.
- Keep map creation conditional on actual GPS results and show scanning feedback while loading.
- Make the internal map fallback neutral at 0°/0° with a world-scale zoom; update the existing component regression test.
- Original media remains untouched. Real iPhone GPS and 10,000-item library acceptance remain open gates.

# 0.56.43 — Stable map interactions

- Keep the current Leaflet map zoom and pan while selecting photos or videos, even when parent UI state changes.
- Use the current selection handler without remounting the map for each render.
- Describe mixed photo and video GPS markers as media items in the map interface.
- Retain 0.56.42 HEIC/HEIF and MOV/MP4 GPS extraction; real iPhone metadata acceptance remains pending.

# 0.56.42 — iPhone GPS map support

- Read GPS from HEIC/HEIF EXIF and MOV/MP4 QuickTime metadata using the existing read-only nom-exif library.
- Include those media formats in map discovery alongside JPEG/TIFF and reject invalid latitude/longitude values.
- Add coordinate validation regression coverage. Real iPhone media and installed Windows map acceptance are still pending.

# 0.56.41 — Strict GPS EXIF validation

- Reject malformed degree-minute-second GPS values where minutes or seconds are 60 or greater, instead of mapping potentially incorrect locations.
- Accept common trailing whitespace padding in EXIF N/S/E/W reference strings without weakening hemisphere validation.
- Add Rust regression tests for invalid component ranges, missing components, zero denominators and padded hemisphere references.
- Keep original media and metadata read-only; HEIC/MOV extraction and real-photo Windows map acceptance remain pending.

# 0.56.40 — Stable GPS cluster centers

- Place grouped map markers at the mean location of their constituent media, rather than the first indexed file.
- Prevent marker positions shifting when media scan order changes; original coordinates, files and selection order remain unchanged.
- Add order-independence and midpoint regression coverage; installed Windows acceptance is still pending.

# 0.56.39 — Polar GPS map bounds

- Clamp valid polar GPS coordinates to Leaflet's supported ±85° display latitude when fitting map bounds and drawing markers.
- Reuse centralized GPS validation for map bounds so malformed paths and coordinates cannot affect the initial view.
- Preserve original GPS metadata, unchanged media files and per-photo marker selection.
- Add regression coverage for both geographic poles; real-media Windows testing remains pending.

# 0.56.38 — Global video volume synchronization

- Keep volume consistent between already-open video players as well as videos opened later, using the existing local preference.
- Ignore invalid non-finite volume updates instead of corrupting the saved preference.
- Add regression tests for live synchronization, clamping and invalid input.
- No source photos, videos or existing edit projects are modified.

# 0.56.37 — Phase H: zoom-aware map clusters

- Group nearby GPS photos into zoom-dependent Web Mercator map buckets, updating markers after zoom without recreating the map.
- At closer zoom levels nearby photos separate into individual markers; grouped markers retain click-to-cycle selection of each photo.
- Add clustering regression tests and update Leaflet tests for the new marker layer.
- Actual Windows acceptance and HEIC/MOV GPS parsing remain outstanding. The 10k+ real library test remains a pre-1.0 gate.

# 0.56.36 — Phase H: overlapping GPS locations

- Group photos at approximately the same GPS coordinates into one map marker, with a larger marker and photo count tooltip.
- Repeated marker clicks cycle through available photos at that location, without hiding them behind overlapping markers.
- Add grouping and malformed-coordinate regression coverage. No original media or GPS metadata is changed.
- Real 10,000+ media Windows acceptance remains mandatory before 1.0.

# 0.56.35 — Phase H: GPS validation and 1.0 gates

- Begin Phase H by validating GPS coordinates before Leaflet marker placement; reject malformed nonfinite and out-of-range points and empty paths.
- Add regression tests for N/S/E/W hemisphere signs and world boundaries.
- Record deferred **real Windows 10,000+ media library testing** as a mandatory pre-1.0 acceptance gate in docs/PRE_1_0_ACCEPTANCE.md; the test is not waived or reported as completed.
- Continue preserving media read-only behavior; map tiles still require network access.

# 0.56.34 — Phase G: shared Library thumbnail requests

- Deduplicate identical in-flight Library thumbnail requests by source metadata, requested size and preview command.
- Fan out successful results to active tiles; skip queued jobs when every subscriber leaves before decoding starts.
- Preserve the three-request scheduler, memory-bounded LRU cache, Live Photo hover preview and read-only media protections.

# 0.56.33 — Phase G: bounded Library thumbnail memory

- Replace count-only preview caching with an LRU cache limited to 80 items and a conservative 24 MiB estimate of in-memory data URL strings.
- Recently used thumbnails remain cached; stale entries are evicted first. Oversized individual previews are not retained in memory.
- Add cache regression tests for eviction, replacement and memory caps. Native read-only source protections and other Library behavior are unchanged.

# 0.56.32 — Phase G: scroll reset regression fix

- Cancel pending animation-frame scroll updates when sort, query, filter or layout changes reset the Library viewport.
- Wait for the scheduled frame in the Library lifecycle regression test rather than asserting against stale rows immediately after a scroll event.
- Retain smooth grid/list scrolling, virtualization, thumbnail limits and media-source safety.

# 0.56.31 — Phase G: animation-frame virtual scrolling

- Coalesce rapid Library grid/list scroll events into at most one virtual-row state update per animation frame.
- Cancel obsolete pending scroll updates to avoid unnecessary React work during fast navigation and unmount.
- Retain both virtualization modes, thumbnail queueing, source safety and existing media behavior.

# 0.56.30 — Phase G: shared virtual-row regression tests

- Extract grid/list visible-row window calculations into one tested helper.
- Cover 10,000-row data, scrolled-to-bottom boundaries, negative offsets and varying viewport heights.
- Maintain bounded overscan and avoid mounting all Library items; source media and exports are unchanged.

# 0.56.29 — Phase G: virtualized Library list view

- List view now renders only rows near the actual scroll viewport (plus overscan) instead of mounting the entire result set.
- Use stable 64px row geometry and preserve row order, media selection, filtering, and thumbnail controls.
- Continue using bounded thumbnail requests from 0.56.28; no original-media or project/export changes.
- Real 10k+ library installed-app profiling and accessibility review remain outstanding.

# 0.56.28 — Phase G: bounded Library thumbnail requests

- Queue normal JPEG/PNG/video Library previews through a shared three-request scheduler instead of starting all visible native jobs together.
- Skip queued previews after their tiles unmount during rapid scrolling, and use an 80-entry cache keyed by source path, file metadata and requested size.
- Preserve existing HEIC handling, Live Photo hover playback, source read-only protections and search behavior.
- Further Phase G work remains: virtualized list mode, persistent thumbnail cache tuning, and installed 10k+ media performance checks.

# 0.56.27 — Phase G: viewport-aware Library rows

- Measure actual Library gallery height alongside width using the existing ResizeObserver.
- Size the rendered virtual row window to the visible gallery viewport rather than an assumed 700px height; retain small overscan for smooth scrolling.
- Reduce unnecessary thumbnail mounts in compact windows and avoid undersized windows in taller layouts.
- Preserve filters, selection, saved snapshots, source files and decoder behavior.

# 0.56.26 — Bounded timeline frame scheduling

- Debounce timeline frame requests while the user rapidly resizes the editor or changes timeline zoom.
- Schedule at most two active frame requests across visible clips; skip queued requests after a clip becomes hidden, changes, or unmounts.
- Reuse cached timestamp-specific frames, preserve still-poster fallback, and avoid changing source media or edit/export semantics.
- Add a regression test for cancelling work before the debounce completes.

# 0.56.25 — Adaptive timeline thumbnail density

- Timeline video frame count follows measured clip width as zoom changes, from 1 to 8 sampled frames; compact clips avoid unnecessary decoding.
- Keep timestamp sampling within each trimmed source interval, cached frames, visibility-based demand, and a still poster fallback.
- Correct Rust formatting failures found in 0.56.24 CI. No changes to project files, original media, or render/export semantics.

# 0.56.24 — Actual timeline video frame previews

- Video timeline clips now display four frames sampled from their actual trimmed source interval instead of four copies of a poster.
- Reuse bounded read-only FFmpeg frame extraction with path verification, source-freshness checks, cache keys that include timestamps and source metadata, and one native library decoder lane.
- Lazy frontend requests stop scheduling after unmount and retain poster fallback for failed/unsupported frames. Photo clips retain their existing still previews.
- No edits to original media, timeline schemas, or render/export behavior.

# 0.56.23 — Automatic AI, video discovery and expanded viewers

- Start/resume durable local AI indexing when enabled; add per-workspace folder exclusions, source-file counters, searchable/paged failures and retry. Keep folder Sync manual, preserve reviewed names, and pause immediately when AI is switched off.
- Reuse existing model sessions and inference services with foreground-search priority, source/generation fences, offline-folder handling and bounded preprocessing.
- Index bounded representative video frames locally with deduplication, resumable private staging and atomic publication. Rank image/video evidence together, retain matching timestamps and project verified Live motion evidence to its still. Add Play near actions.
- Expand File Details and photo editing width, add taller padded previews and display-only wheel zoom/pan. Simplify Live/video viewing to one player with native controls.
- Add a fullscreen library filmstrip with remembered visibility, bounded thumbnail rendering and side navigation.
- Add Stable/Preview selection and a manually dispatched signed Preview publication workflow. Stable stays major-only; signatures, no-downgrade and active-work protections remain. Signing/bootstrap and a real two-version upgrade are still required before claiming Preview distribution works.
- Add queue, search, viewer, updater and short-video regression coverage. Document local verification and outstanding installed-app acceptance. No installer/release publication is included in this source update.

# 0.56.22 — Content-first browsing and automatic search

- Simplify Library, move search into its toolbar, put thumbnail sizing above the grid on the right, and consolidate filters/sort in a dismissible disclosure.
- Add Edits navigation; keep multi-media project creation contextual to Library selection.
- Add independent workspace-persisted List/Tiles views for Browse folders and Collections.
- Move duplicate/similar review into Folders → Library cleanup and manual AI/text tools into Settings; remove search tips and the old tools disclosure.
- Replace automatic folder refresh with manual Sync. Restore saved SQLite media snapshots without scanning folders, disable timers/watchers and ignore old enabled Auto-sync preferences.
- Preserve known media for failed/incomplete roots during a partial refresh; retain source-file safety and stale-work protection.
- Run complete search after 400ms idle, retain the previous completed view during updates, and keep Image / Live image / Video identity distinct from match evidence.
- Add regression coverage for manual sync, offline snapshot restore, view persistence, partial failures, automatic semantic queries and stale-result handling. Record the remaining feedback roadmap without implementing its security/indexing/update-channel expansions.

# 0.56.21 — Photos in the shared timeline

- Add typed photo assets to the shared project/editor with JPEG, PNG, BMP and TIFF import, source previews, adjustable duration, split/reorder/undo and shared crop/transform adjustments.
- Render mixed and photo-only timelines through the same bounded continuous preview/export pipeline, honoring orientation and transparency and preserving linked video audio with silent photo intervals.
- Migrate older video documents to schema 3 while retaining revision-safe saves, history, verified relinking, portable references and non-destructive output protections.
- Fix first-run playback starting silently when no volume preference exists; explicitly saved zero remains valid.
- Add short native rendering, migration, persistence, frontend interaction and stale-preview regressions.
- Add a compact GPS map and coordinates below file metadata with the existing JPEG/TIFF reader.
- Handle missing GPS, unsupported formats, read failures/retry, and stale responses when switching files.
- Disable map wheel zoom in details to preserve panel scrolling.

# 0.56.20 — CI alignment for timeline-only trimming

- Update remaining frontend regression tests that still expected removed numeric/player trim controls.
- Validate rational trim endpoints through timeline handle state instead of deleted spinboxes.
- Validate selected-clip trimming through timeline slider/handle interactions and undo/autosave.
- Keep 0.56.19 global volume, Library hover previews, and accent palettes unchanged.
- No runtime feature, renderer, export, AI, or source-media behavior changes.

# 0.56.19 — Remembered video volume, hover motion previews, and accent colors

- Remember the last video-player volume globally and restore it when switching videos, reopening details, or using the assembled project preview.
- Add lazy muted hover playback for Library video tiles; decoding/playback starts only after hover.
- Add Live Photo hover motion by using the paired motion clip while the still image remains the default tile preview.
- Add five persisted Settings accent choices: Purple, Blue, Teal, Green, and Rose. Accent selection updates buttons, focus states, selected items, and highlights in both light and dark themes.
- Keep hover previews muted so browsing never changes the saved playback volume or surprises users with audio.
- No project schema, renderer, export, or AI-index behavior changes.

# 0.56.18 — Timeline-first trimming and editor resizing

- Remove duplicate source trim controls from the editor preview; trimming now lives on the timeline's left/right clip handles.
- Remove the editor-only custom Play, ±5 second, scrubber, source-details, and playback-options UI while retaining native video playback controls.
- Keep compatibility preview access as a small editor action instead of a separate playback-options section.
- Fix the preview/timeline divider so ResizeObserver updates no longer cancel an active drag and make the divider snap back.
- Let the source preview grow and shrink with the divider instead of being capped at 35vh, and allow a smaller timeline minimum for more preview space.
- Replace the timeline zoom dropdown with direct Zoom out, Fit, and Zoom in controls with a visible zoom level.
- Show filmstrip-style thumbnail bands inside timeline clips using the existing bounded poster cache; true sampled-frame filmstrips remain a later native enhancement.
- Make crop and image-adjustment controls visible by default in the Clip inspector; saved crop remains nondestructive.
- Keep project schema, rendering, export, source safety, and native media behavior unchanged.

# 0.56.17 — Clearer clip and output controls

- Separate Clip and Canvas & export inspector tasks with accessible tabs and keyboard navigation.
- Add a direct Canvas button that opens and focuses project output settings without scrolling through clip controls.
- Keep panels mounted so unfinished numeric drafts survive task changes. Output validation opens the Clip tab and highlights invalid values.
- Preserve shared project state, trim/divider behavior and export safety; add tab/draft regression coverage.

# 0.56.16 — Adjustable preview/timeline divider

- Add a draggable horizontal divider with remembered app-level sizing and a usable preview/timeline range.
- Add keyboard Up/Down, Shift, Home/End, double-click reset and Escape/pointer/focus-loss cancellation.
- Recalculate limits when the window or notice area changes. Preserve the preferred ratio without saving temporary clamped values or repeated unchanged boundary actions.
- Keep resizing outside project state, autosave and undo history. Add gesture/persistence/boundary tests and short-fixture browser checks.
- Filmstrips and photo clips remain follow-up work.

# 0.56.15 — Draggable timeline trimming

- Add start/end handles to the selected timeline clip with a temporary outline/time readout. Freeze the drag scale and commit one shared trim command on release.
- Keep each gesture one undo/autosave transaction. Escape, pointer cancellation, lost capture/focus and project/selection changes discard drafts; stale gestures cannot overwrite a newer edit.
- Support arrow/Shift-arrow and Home/End adjustments, source bounds and minimum duration. Keep numeric trims and original source safety.
- Keep clip captions clear of handles and constrain poster images to the timeline row so their content remains visible.
- Add gesture, cancellation, boundary, shared-save and undo regression coverage. Real filmstrips, adjustable pane splits and photo clips remain follow-ups.

# 0.56.14 — Clearer timeline navigation

- Add zoom-aware ruler labels and native pointer/keyboard seeking, with bounded tick generation.
- Add clip poster thumbnails using the existing lazy bounded cache, plus linked/muted/silent audio labels. These are source posters, not filmstrips or waveforms.
- Show before/after reorder markers, support dropping after the last clip and skip no-op reorder history entries. Keep keyboard/button alternatives.
- Preserve full timeline visibility at minimum window size. Keep project-copy controls disabled during source operations.
- Add ruler-boundary and drag-order/undo regression tests. Photo clips, true filmstrips and drag trim handles remain follow-ups.

# 0.56.13 — Desktop video-editor layout

- Arrange the existing shared editor into media, preview, clip-inspector and persistent-timeline regions inspired by the supplied Clipchamp layout.
- Replace the tall editor page heading with a compact project/save bar and top-right Export. Keep workspace selection and the user's app-menu width.
- Add searchable thumbnail media, lazy poster requests bounded to two native jobs, a small identity-keyed cache, and cancellation of queued obsolete work.
- Add independent media/inspector toggles and narrow-window panels without resetting selection, timeline state or numeric drafts.
- Move clip controls beside the preview using the same timeline commands, session, autosave and history. Keep project switching, portable copies and recovery in a dismissible Project menu.
- Keep one preview/export owner and clear source/edited modes. Expandable source tools preserve playback/trim/compatibility controls; invalid hidden clip drafts are revealed before output.
- Consolidate editor styling in its own stylesheet. Source verification, original media, project schema and export safety are unchanged.
- Filmstrips/trim handles, photo clips and social/audio extensions remain follow-ups; this release does not claim those capabilities.

# 0.56.12 — Compact navigation and clearer viewing

- Restore compact left-menu rows: fixed 42px rows and 4px gaps stop navigation stretching with window height.
- Restore green section labels across the Library, editor, folders, map, collections, date, memories, People, tags and Settings.
- Add an accessible Collapse menu / Expand menu button with a saved preference. Workspace selection remains at the top left; icons retain labels/tooltips and keyboard access.
- Simplify File Details actions to Edit and Fullscreen / Restore; retain previous/next/close and keep long filenames in the summary below.
- Resize the existing map after menu changes and initialize its view once, preventing a lingering startup zoom when navigating away quickly.
- Add regression coverage for remembered menu width, workspace/theme/navigation access, section labels, viewer actions and map resize/teardown. Preserve existing media, AI, search and editing behavior.

# 0.56.11 — Phase E unified ranked search

- Replace disconnected filename/OCR/semantic text searches with one Library search and result model. Combine names, paths, managed XMP keywords, ratings/favorites and optional indexed text, named People and image-content evidence.
- Add relevance ordering, visible match reasons, quoted values and explicit tag/person/path/rating/favorite/type filters. Keep normal Library filters/sort controls and restore the browsing sort after clearing a relevance search.
- Run cached content lookup as you type; run meaning inference only on Search/Enter, with one query vector across workspace roots. Keep current cached matches visible while it runs. Preserve AI opt-in, pinned model verification, local-only operation and explicit indexing.
- Scope native providers to durable workspace roots and join current media metadata before caps so deleted, changed or other-workspace rows cannot crowd out current candidates. Open the attached media index read-only. Reject stale responses and protect new work from obsolete cancellation.
- Fix the legacy OCR query's scope-before-limit behavior and literal backslash/wildcard escaping. Disclose unavailable or bounded providers without hiding valid metadata matches.
- Retain the 0.56.9/0.56.10 UI polish, synchronize workflow naming with all manifests, and repair escaped-newline milestone text. Document the review and architecture. Phase F video frame embeddings remain next; this patch does not claim video semantic indexing.
- Validation: 123 frontend tests, TypeScript/build, native formatting/lint and 140 Rust tests passed (6 acceptance modes ignored). Rendered search fixtures passed light/dark and minimum-window checks. Existing bundle-size warnings remain. Pushed CI and installed-app/AI-quality checks are separate gates.

# 0.56.10 — Accessibility and destructive-action semantics

- Add the missing tooltip to the File Details close control.
- Give smart-collection removal, manual-collection removal, and folder-reference removal the shared destructive treatment so removal actions no longer look like ordinary neutral commands.
- Clarify through tooltips that removing a library folder reference or collection does not delete original media.
- Mark local AI progress text as a status region for assistive technology.
- Keep this patch presentation/accessibility-only; no media, project, renderer, indexing, or export behavior changes.

# 0.56.9 — UI polish and design-system completion

- Standardize Map, By date, Memories, People, Tags, and Settings on the shared page-heading structure so every major destination starts with the same title/subtitle rhythm.
- Improve the Phase 7 timeline action hierarchy with consistent Lucide icons for undo/redo, append, reorder, split, reset, and delete commands without changing timeline semantics.
- Add a dedicated destructive-action style for ripple deletion so project-reference removal is visually distinct from ordinary editing commands while original media remains untouched.
- Refine selected clips, empty timeline presentation, inspector framing, hover/focus behavior, and reduced-motion handling using the existing design tokens.
- Normalize Map, Tags, Settings, Local AI, and video-editor status/error presentation around the existing shared feedback styles.
- Give the reusable placeholder screen the same page-heading structure and improve the Map no-data state without changing GPS behavior.
- Remove dead top-bar, breadcrumb, and retired workspace-create CSS left behind by earlier navigation changes.
- Keep this patch presentation-only: no search-index, renderer, project schema, native media, or export behavior changes.

# 0.56.8 — Continuous multi-video preview and export

- Render one continuous hard-cut sequence from the shared workspace editor, including trims, transforms, crop, color adjustments, mixed source geometry/frame rates, repeated clips and linked original audio.
- Compile preview and export from the same saved revision. Connect assembled playback to the timeline playhead and release the previous decoder when switching sources, avoiding overlapping audio.
- Use a cumulative 30/60 fps clock for joined clips, preserve one-clip source timing, retain audio offsets/gain/mute, and encode one continuous AAC track with silence where required.
- Separate export resolution presets from saved edit decisions: Project, up to 1080p and up to 4K, including portrait/square canvases without preset upscaling.
- Bound decoding to one source at a time; verify space, output streams/frame counts, full decode and unchanged originals before staged no-overwrite publication. Clean temporary parts on failure/cancellation. Recovery retains a current verified relink for the same original.
- Keep the workspace selector at top left and editing entry in the Library. Photo clips and other social editing extensions remain planned for the same editor; no separate Video Projects navigation tab is added.
- Validation: 111 frontend tests and 131 Rust tests passed (6 explicit acceptance modes ignored), plus TypeScript/build, native formatting and warnings-as-errors lint. Short native cases cover audio offsets/mute/gain, repeated cuts, 4K/portrait/square, preview/export agreement, cancellation, unavailable space, changed sources and destination races. Edge played and sought the real native preview; light/dark/minimum-window checks passed. Existing bundle-size warnings remain. Pushed GitHub Actions and installed WebView2 GUI acceptance are separate gates.

# 0.56.7 — Workspace-owned editing projects and recovery

- Store projects under the saved workspace instead of a source folder. Combine videos from different registered folders, and retain editable projects when folders are offline or removed.
- Keep per-asset verified root bindings in local storage; portable project files contain no absolute-path access grants. Relinking and imports require matching original bytes inside registered workspace folders.
- Copy legacy single-video and multi-video drafts and their last 20 previous saves into workspace-owned projects once, transactionally, without modifying the old drafts. Retain unknown historical dates/revisions as unavailable. Report unreadable older drafts while leaving other projects available.
- Add bounded previous-save history and revision-safe recovery into a new project copy; reject cross-workspace, cross-project, and stale recovery attempts.
- Wait for workspace settings to finish saving before native project operations, and route playback through each asset’s own verified folder.
- Route one-video editing and multi-video projects through the same timeline, session, selected-clip inspector, and output controls; remove the separate legacy single-video editor. Resume matching saved source projects, preserving existing trim, transform, crop, brightness/contrast, audio, canvas, preview, and one-clip export.
- Render one-clip projects from an authoritative saved workspace revision through the proven native pipeline. Reject stale revisions and removed source folders; keep global export progress/cancel and staged no-overwrite publication.
- Keep the first hard-cut timeline and top-left workspace navigation. Continuous multi-clip preview/export and photo clips remain upcoming.

# 0.56.6 — First hard-cut timeline and restored workspace navigation

- Document the current design system, remaining inconsistencies, product model, and ordered development phases before further UI work.
- Restore the active workspace dropdown above the left navigation. Remove the separate Video Projects tab; open saved projects or create one from selected Library videos.
- Add an ordered timeline with selected clips, drag reorder and accessible Move earlier/later controls, source-time trims, split at the project playhead, gap-closing deletion, repeated source instances, project/source durations, and horizontal zoom.
- Store each timeline command as one undoable edit in the existing revision-safe autosave queue. Keep linked audio edits and exact shared split ticks. Allow saving an empty timeline without discarding its source bin.
- Share numeric-field validation with the existing editor and preserve invalid drafts when delayed effects run; retain non-destructive source checks in native storage.
- This is an incremental Phase 7 milestone: the player still previews original sources. Shared single/multi editing, workspace ownership, assembled preview/export, photo clips, and extended recovery UI remain upcoming. Long-form work stays deferred to 1.x.

# 0.56.5 — Design audit fixes and editing workspace

- Put media ahead of statistics and maintenance controls. Show tagging after selection, disclose search/index/duplicate tools together, add clear-filter recovery, and use accurate media/count/size/safety wording.
- Remove generic sticky-toolbar behavior that covered adjacent controls. Give the gallery its remaining working space and observe width changes when resizing the app.
- Separate full-screen viewing and video editing from the inspector layout. Keep source/edited-preview labels explicit and group numeric edits by task without changing project documents or export settings.
- Use native modal dialogs with keyboard focus containment/restoration and recoverable workspace, collection, smart-rule, and person-name forms.
- Preserve invalid video numeric drafts, explain valid ranges, and block export until invalid fields are corrected. Accept exact rational trim endpoints, including container durations rounded slightly below the final source tick.
- Separate accent-fill, accent-text, on-accent, and success-text theme colors, consolidate tokens, repair compact navigation branding, distinguish date navigation, and reserve thumbnail captions in shared virtual-row geometry.
- Add reusable error/retry surfaces and styled startup recovery; dock save/export notices so they do not cover library/editor controls. Respect reduced motion per component.
- Add regression coverage for focus, form validation, stale numeric export prevention, and the new workspace-creation flow. Validate layouts with short sample projects, both themes, and normal/minimum window sizes.
- Keep multi-clip timeline editing and combined export for the next Phase 7 milestone. Long-form work remains deferred to 1.x, and drive-failure acceptance remains a separate pre-v1.0 task.

# 0.56.4 — Feedback pass: navigation, folders, viewer, and video controls

- Remove the redundant top breadcrumb bar so page content begins with the page heading; move light/dark controls into the left navigation.
- Move workspace selection and source-folder management to the Folders page. Photo Library now links to Manage folders and focuses on media browsing.
- Reorder the Folders page so its page header appears before all management content and add workspace creation to the workspace selector.
- Add previous/next controls and a compact file summary to the details viewer, widen the standard detail panel, and improve spacing.
- Move technical video details below playback, replace one-second skipping with five-second transport controls, remove Go to time, and rename marker controls to saved trim controls.
- Use compact undo/redo icons in the video project editor and shorten Dismiss export to Dismiss.
- Increase filename/filmstrip bottom spacing and refine folder-management layout.
- Prevent Leaflet world copies and gray over-pan areas by constraining the photo map to one world.
- Add docs/FEEDBACK_ROADMAP.md to separate direct UI work, Codex-scale tasks, and existing Phase 7 scope.

# 0.56.3 — Phase 7 multi-video project media bin

- Add Video projects with folder-scoped multi-video drafts, multi-file import, a selectable media bin, original-source previews, and duplicate detection by verified content hash.
- Add a version-2 document with stable asset/clip identities, rational source times, a shared canvas, and explicit project frame rate. Validate bounds, identities, references, and every source using existing single-video rules.
- Import single-video project files as separate multi-video drafts without changing their original files or saved Phase 6 drafts; retain trims, transforms, audio settings, and canvas.
- Save/reopen projects with revision checks and bounded previous-save storage. Save portable project copies without overwriting existing files; relink each video only to identical original contents; remove project references without deleting media.
- Share the durable save queue and app-close/updater protection across both document types, including save-error retry and unsaved-copy recovery.
- Keep assembled timeline editing/preview and combined export for subsequent Phase 7 updates. This first milestone supports videos inside one selected library folder, including subfolders.
- Use short media for development acceptance. Keep hour-scale regression execution opt-in and defer further long-form work to 1.x. Keep physical drive and disk-full acceptance on the pre-v1.0 checklist.

# 0.56.2 — Protected update installation and continuous-recording acceptance

- Fix automatic update checks being cancelled during channel initialization and React StrictMode replay. Mark the session check only when its timer starts the request; close late update resources and serialize check/download/install operations.
- Configure updater HTTP requests with a 15-second connection timeout and 30-second stalled-read timeout; remove the two-minute total download deadline that could cut off a progressing bundled-AI installer. Preserve Tauri resource ownership and signature verification.
- Route updater installation and normal window closure through one protection boundary: block running or starting video exports, flush pending project saves, and keep a downloaded update ready if installation is blocked or saving fails. Do not discard edits to install an update.
- Fix long-output seekability: request timestamp-based H.264 keyframes about every two seconds in exports and compatible previews. A 64-minute real export exposed only three keyframes under the previous encoder defaults. Validate access-point gaps independently, including flat scenes where automatic scene changes cannot help.
- Add opt-in full-recording acceptance for one continuous hour-scale SDR export, full output decode, independent stream validation, source preservation, and beginning/middle/end decoded timestamp checks against that single output. Keep the existing short-window test distinct.
- Keep rational decoded-frame time bases intact until the final division in acceptance inspection. This prevents a rounded reciprocal from excluding an exact boundary frame in hour-scale media; add a regression without changing export timing or frame-count tolerances.
- Exercise the continuous-export assertions on a short synthetic VFR/audio fixture in regular native tests. Keep real footage and reports local.
- Run the optimized video export gate in the deliberate signed-release workflow before publishing, matching the normal Windows installer checks.
- Fix new/changed workspace activation so previous scans and AI results cannot populate an empty workspace; clear old scan counts/timestamps and display the actual installed version in the sidebar.
- Retain the newer interface and major-only signed updater channel. Align development versioning guidance with the owner's patch-per-update instruction.

# 0.56.1 — Dedicated major-release updater channel

- Move in-app update checks from GitHub's generic latest-release alias to a dedicated `stable-channel` release asset.
- Keep the signed installer on its versioned major release while replacing only `stable-channel/latest.json` when a tested `N.0.0` release is deliberately published from main.
- Prevent unrelated minor, patch, preview, or manual GitHub Releases from disrupting the updater endpoint.
- Preserve the independent app-side major-only comparator and cryptographic signature verification as defense in depth.

# 0.56.0 — Signed major-release in-app updater

- Add the Tauri updater foundation with automatic update checks, download progress, a Settings update card, and a lightweight update-available notification.
- Restrict the stable updater channel to newer major releases only: the app accepts N.0.0 releases and rejects minor/patch releases even if a manifest is published accidentally.
- Keep development, pull-request, preview, and maintenance builds off the stable updater channel. The updater is enabled only in signed public builds compiled with the release public key.
- Require signed-version verification and disallow updater downgrades.
- Add a separate manual stable-release workflow that runs only from main, validates an N.0.0 version, runs the full test/build gates, creates signed updater artifacts, generates latest.json, and publishes the GitHub Release.
- Keep normal CI installers unchanged; updater artifacts are generated only by the deliberate stable-release workflow.
- Add release documentation for the one-time signing-key setup. The private updater key is never committed to the repository.

# 0.55.1 — Final interface rhythm and interaction polish

- Tighten the global spacing rhythm and normalize control heights across buttons, icon buttons, form fields, toolbars, settings, editor controls, and video controls.
- Refine typography hierarchy and readable line lengths while keeping dense metadata and secondary copy visually subordinate.
- Add a restrained active-navigation indicator, clearer keyboard focus treatment, sticky bulk-selection actions, and more consistent selected/hover states.
- Polish gallery tiles, folder rows, chips, settings diagnostics, media details, video transport controls, filmstrips, editor fieldsets, and export status so newer features match the core Library design language.
- Add a subtle page-settle transition, preserve the existing reduced-motion behavior, and keep motion short enough to support navigation rather than decorate it.
- Improve narrow-window behavior for video time controls and action groups.
- Normalize app version metadata to 0.55.1, including the lockfile that had remained on 0.54.12.
- Presentation and interaction only; photo, video, AI, metadata, and project behavior are unchanged.

# 0.55.0 — Interface polish and cohesive design system

- Standardized buttons, selects, inputs, cards, panels, grids, list rows, and navigation around one spacing/radius/control-height system.
- Refined typography hierarchy so page titles, section titles, supporting copy, metadata, and microcopy read consistently across Library, Settings, AI, and video editing.
- Added subtle hover elevation, selected states, press feedback, smoother drawer/export-panel transitions, and polished focus states without introducing distracting motion.
- Added Windows/OS reduced-motion support so animations and smooth scrolling collapse to near-instant transitions when requested.
- Unified newer video/project/AI surfaces with the established Library visual language, including fieldsets, transport controls, folders, export status, and settings cards.
- Improved mobile/narrow-window behavior for action buttons and settings cards.
- Fixed the video player keyboard focus ring to use the shared accent token instead of an undefined style variable.
- This milestone changes presentation and interaction styling only; media, metadata, project, and AI behavior are unchanged.

# 0.54.12 — Library restoration, folder management, and bundled AI

- Restore the saved active workspace and scan its folders on startup, including legacy single-root workspaces. Show a clear source-folder list with Remove from library. Invalidate older scans and AI work when membership changes; removing a folder never deletes its media or saved edits.
- Connect the uninstaller's existing Delete application data checkbox to the known Open-Photo databases and caches. Keep data by default and during updates; never traverse library paths or recursively remove the old app-data parent. Explicit /PURGEAPPDATA=1 supports isolated lifecycle testing.
- Include the linked DirectML and Microsoft C++ runtime DLLs beside the installed app; verify hashes and execute AI acceptance from the install directory with a restricted dependency search path.
- Ship all seven pinned AI assets, model provenance, licenses, and notices in the installer. Verify downloads at build time and installed files in CI. Runtime uses the installed assets without downloads or another per-user copy.
- Replace manual model setup with one Local AI switch; retain diagnostics and CPU selection. Turning off stops subsequent indexing batches while retaining indexes and names.
- Share one process-wide ONNX environment across all AI sessions. Fix repeated/cross-feature inference failing with “only one environment is allowed per process.” Verify every model through synthetic CPU inference.
- Add startup/removal/stale-scan and AI-off integration coverage, bundle/manifest contracts, concurrent runtime reuse, and a hosted Windows installed-model/default-keep/update-keep/explicit-cleanup lifecycle gate. Actual GUI behavior, AI accuracy, and GPU validation remain separate acceptance work.

# 0.54.11 — Video posters and playback fallback

- Automatically load the player when opening a standalone video, without another Play click. Show its poster and controls without starting audio automatically; retain manual Live Photo motion and remember playback intent through codec fallback.
- Route video library thumbnails through a dedicated bundled-video decoder instead of the photo decoder and its 75 MB input limit. Generate bounded, cached PNG posters with source identity checks, library authorization, fixed decoder limits, and separate library/player work slots.
- Show a still before playback and retain it as the player's poster. Allow starting or retrying preview from the still rather than leaving an unexplained blank area.
- Make the explicit Play action request playback after loading, rather than only fetching metadata. Keep native controls available if browser autoplay policy requires another user gesture.
- Automatically attempt one compatible preview after original-format decode/unsupported errors, retaining playback position. Keep streaming errors distinct, disclose conversion, and show media error details if a compatible preview also fails. Preserve HDR rejection and Windows-player fallback.
- Detect loaded media with no decodable video dimensions, covering audio-only browser playback that otherwise shows a blank player without firing a media error.
- Add poster cache invalidation, large-source/source-protection and malformed/out-of-library coverage, plus poster display, automatic fallback, position restoration, no-loop, and streaming-error UI checks.
- Installed WebView playback of the reported files remains a user acceptance check; native extraction and synthetic UI event tests cannot establish that every Windows codec/GPU setup works.

# 0.54.10 — Video brightness and contrast

- Replace intermittent empty FFprobe interval-frame inspection in acceptance tests with strict source decoding and streamed frame CRC timestamps. Preserve original time bases, VFR ordering, preroll, bounded memory, and cancellation; reject incomplete or malformed timestamp records. Keep full reference-frame count/time assertions.
- Add saved brightness and contrast controls, each from -100 to 100, with neutral defaults, undo/redo, autosave, and a dedicated reset that preserves other edits.
- Apply identical full-range RGB lookup tables in edited preview and export before canvas padding. Neutral settings skip the conversion, preserving existing rendering. Use filters supported by the pinned LGPL engine.
- Load older project files, drafts, and history without adjustment fields at neutral settings. Validate integer ranges in both the editor and native backend. New adjustment fields require this version or newer when opening project copies.
- Verify decoded pixels against the adjustment formula at positive/negative settings and extremes, preview/export agreement, frame timing, black borders, source protection, legacy loading, durable storage, and UI reset/undo.
- Installed-app playback, complete long-export/perceptual synchronization, drive-failure, and whole-app performance acceptance remain open. Phase 7 remains planned.

# 0.54.9 — Previous-save recovery for video projects

- Anchor reference-frame inspection between earlier random-access points, with no initial seek when there is insufficient preroll information. Add keyframe-boundary regressions and actionable empty-window diagnostics.
- Freeze completed frame-inspection windows so buffered/partial output during probe termination cannot alter reference counts. Add cancellation-tail regression coverage.
- Update checkout, Node setup, and artifact upload actions to verified Node 24 releases; keep the app build Node version pinned.

- Browse up to 20 prior automatic saves with available save number/time, title, trim range, and canvas dimensions. Open a selected version as a separate recovered draft and return to the previous draft.
- Preserve the current draft and its history. Carry forward the current verified source identity and relink path while recovering historical edit settings. Missing sources remain explicitly unavailable until relinked.
- Check library/project ownership, snapshot identity, and the current save revision inside a write transaction. Reject stale, pruned, oversized, or incompatible snapshots instead of replacing current work.
- Migrate existing history storage atomically and idempotently. Preserve legacy saves with unknown number/time rather than inventing metadata; record those fields for subsequent saves. Keep recovered Unicode titles within editor limits.
- Add migration, retention/reopen, exact edit recovery, relink, conflict/ownership, source protection, UI recovery/return, empty-history, and failure coverage. Preserve editing during pending previews; only recovery locks edit controls.
- Installed-app playback, complete long-export/perceptual synchronization, drive-failure, and whole-app performance acceptance remain open. Phase 7 remains planned.

# 0.54.8 — Long-video navigation and seek acceptance

- Add Go to time for seconds, minutes:seconds, and hours:minutes:seconds with millisecond precision. Validate malformed and out-of-range entries before seeking; keep browser seeking explicitly approximate.
- Add a synthetic hour-scale source test that exports short windows near the beginning, middle, and end, checks decoded frame counts/timestamps against the source, validates independent audio/video spans, fully decodes outputs, and verifies the source hash.
- Extend opt-in real-footage acceptance with -LongRecording, saving three separate test edits, portable projects, and a local report. Stream decoded frame timestamps until the presentation range is complete, preserving buffered B-frames, with timeout and frame/line limits.
- Keep complete hour-long export, perceptual audio/video synchronization, installed-app playback, drive failures, and whole-app performance as separate acceptance gates.

# 0.54.7 — UHD and source-resolution video export

- Add explicit UHD landscape (3840×2160), UHD portrait (2160×3840), and supported source-resolution canvas choices. Preserve ultra-wide source geometry, square-pixel aspect, and source rotation when choosing source resolution; retain imported canvases.
- Scale the target video bitrate from 12 Mbps at 1080p to 48 Mbps at UHD, bounded to that range. Use the same resolution policy for conservative destination-space estimates. Keep the 1080p export limit and smaller-preview policy intact.
- Add actual UHD landscape/portrait/1080p-limit export tests and editor/source-canvas coverage.
- Add opt-in real-footage export acceptance, with source hashes, full decode, publication, separate source-resolution/UHD test files, portable project copies, and local reports. A UHD canvas does not add detail to lower-resolution footage.
- Pin the workflow run name to the source release version so a stale PR title cannot mislabel a build.
- Installed-app/real-media playback, hour-scale synchronization, actual drive failures, and whole-app performance remain acceptance gates.

# 0.54.6 — Repeatable release video acceptance

- Add an opt-in optimized-build acceptance test using an eight-second 1080p/audio fixture, non-frame-grid trimming, crop, rotation, gain, and the real export/publication pipeline.
- Record export wall time, processing rate, stage start times, output properties, and the maximum individual native child peak working set. Memory instrumentation exists only in test builds; this does not measure whole-app memory.
- Save a machine-labeled environment report without personal library paths or host identifiers. Fresh output directories and report creation prevent reuse of stale results.
- Run the acceptance test in the Windows installer job and publish JSON reports alongside the installer. Keep real-media/GUI, hour-scale synchronization, actual drive failures, startup/seek performance, and whole-app memory as open Phase 6 gates.

# 0.54.5 — Phase 6 export hardening

- Validate video and audio spans independently, so longer audio cannot hide truncated video. Preserve legitimately unequal source tracks and omit audio when the kept range has none.
- Inspect packet timing with bounded streaming reads when source containers omit stream durations. Require timing metadata on generated MP4 tracks and cap video timing tolerance at 100 ms.
- Prevent delayed or out-of-order export-status responses from clearing a newly started job or regressing completed progress.
- Add the directory separator required by Windows free-space checks for UNC shares.
- Add timing and status-race regression coverage. Installed-app GUI, real-footage/hardware, and measured performance/memory acceptance remain incomplete.

# 0.54.4 — Phase 6.4: Validated video export

- Export saved single-video edits to a new SDR H.264/AAC MP4 using the same trim/crop/rotation/flip/audio/canvas graph as edited previews. Offer the project canvas or an orientation-aware 1080p limit.
- Export an immutable saved snapshot, with explicit first-audio/stereo policy and confirmation for multiple source tracks. Drop subtitles, chapters, and source metadata intentionally; reject detected HDR until tone mapping is tested.
- Add an app-wide progress/elapsed/cancellation panel. Exports survive editor closure, and normal app closure waits for exports to finish or be cancelled. Serialize native processing with preview jobs.
- Check destination space, stage beside the destination, validate streams/timing/geometry/size, fully decode output, reverify source identity, then publish without overwrite. Cancel/failure cleans only the job's temporary file; racing destination files survive.
- Fix timestamp quantization in compatible previews and edited render/export by carrying source encoder time bases and a finer movie clock. Add jittered-VFR and non-frame-grid trim coverage.
- Add decoded-output, preview/export pixel/timestamp/audio comparisons, a 90-second VFR/audio fixture, portrait 1080p, cancellation/commit race, corrupt-output, changed-source, disk-space, overwrite, and UI lifecycle tests.
- Real-media/hardware/performance acceptance remains required before Phase 6 can be considered complete. HDR tone mapping and waveform UI remain deferred.

# 0.54.3 — Phase 6.3: Saved single-video edits

- Add versioned projects with stable asset/clip IDs, relative source paths, full SHA-256 fingerprints, rational source-time trim ranges, transform/audio settings, and output canvas settings.
- Save drafts in SQLite with revision checks and bounded previous-document history. Serialize/coalesce autosaves, retain pending saves when switching media, block window closure while saving, and surface failure/retry/recovery-copy options.
- Add recent drafts, session undo/redo/reset, non-overwriting portable project copies, strict project-file validation, and fingerprint-verified relinking.
- Persist trim, crop (free and common aspect presets), quarter-turn rotation, flips, mute/gain, and fit/fill canvas choices. Generate cancellable edited previews through a shared validated processing graph, rather than CSS transforms.
- Check source fingerprints before/after rendering. Add decoded-pixel, audio-gain/mute, VFR-trim, persistence/conflict/relink, copy protection, queue recovery, and close-guard tests.
- Correct video details sizing so long player/editor controls scroll instead of being clipped inside a photo preview box.
- Export, HDR tone mapping, waveform UI, and real-media/hardware acceptance remain incomplete Phase 6 work.

# 0.54.2 — Phase 6.2: Playback and compatible previews

- Add play/pause, a scrubber, time display, keyboard seeking, clickable filmstrip frames, and temporary in/out markers with marked-range playback.
- Preserve preview marks as integer source ticks; switching between original and compatible playback retains the selection and playhead. These markers do not yet save or trim a video.
- Add serialized, cancellable background jobs for filmstrips and compatible SDR H.264/AAC previews. Apply rotation and square-pixel scaling while preserving variable frame timing and relative audio offsets.
- Keep original media read-only and stream video bytes. Bound derivative size, duration, dimensions, runtime, and thumbnail output; surface errors while retaining original/Windows playback options.
- Give native video processes Windows job ownership so app exit terminates native work. Clean session-owned derivatives on release and retry abandoned-cache cleanup after a day.
- Prevent seeking shortcuts from navigating to another library item; ignore stale jobs and cancel work on player closure/source changes.
- Add real-media timing/rotation/audio/large-file/source-preservation tests, process ownership and cancellation cleanup tests, and player/marker lifecycle coverage.
- HDR proxy conversion, saved editing projects, undo/redo, and export remain incomplete Phase 6 work.

# 0.54.1 — Phase 6.1: Local video inspection

- Bundle a fixed, checksum-verified LGPL FFmpeg/ffprobe engine and its shared libraries/licenses in the Windows installer.
- Show video duration, dimensions, codec, exact frame rate, rotation, HDR/color information, audio tracks, and inspection warnings alongside existing playback.
- Inspect canonical local media paths in bounded background jobs, with timeout, superseded-job cancellation, bounded diagnostics, and network/playlist input rejection.
- Expose bundled decoder/encoder inventories for subsequent editing milestones.
- Add real-engine MP4/MOV, Unicode-path, audio/silent, rotation, HDR, variable-timing, corrupt-input, and process-lifecycle tests.
- Add a reproducible local check script and persist the user's development instructions in AGENTS.md.
- Video editing controls, proxies, project persistence, and export remain incomplete Phase 6 work.

# 0.54.0 — Library integrity and editing foundations

- Fixed the Tags initialization crash, complete metadata batching, active-filter invalidation, and partial tag-write reporting.
- XMP keyword merges preserve existing XML properties and use namespace-aware parsing. Conflicting external edits are detected before replacement; Windows replacement is atomic with a recovery copy.
- Incomplete scans retain previous index snapshots, with visible read errors.
- Shared image decode normalizes EXIF orientation and applies explicit allocation/pixel limits. Editor jobs run off the UI thread, serialize allocations, and drop superseded queued previews.
- Editor previews use export-scale blur/sharpen semantics and a bounded normalized-source cache. Completed exports publish atomically without overwriting another file.
- Inline video uses scoped range-aware local streaming rather than whole-file base64; decoder-dependent fallback remains available.
- Organizational data migrates into local SQLite with previous-value history; startup load failures do not replace saved data. Settings can export a separate JSON metadata backup.
- People IDs and names persist independently of filenames; named identities are never automatically merged with new suggestions. Existing compatible legacy names migrate when their original group is available.
- Fixed save-dialog permissions and incremental Live Photo metadata loss.
- Added dependency lockfiles, pinned toolchains, frontend regression tests, independent frontend/Rust checks, and gated installer packaging.
- Added an authoritative Phase 6/7 roadmap. Video editing itself remains planned.

# Changelog

This file records the major Open-Photo feature milestones, important add-ons, safety changes, and notable build repairs.

Open-Photo is still in **0.x active development**. During this phase:

- a green predecessor advances to the next **minor** version for feature work;
- a red build is repaired with a **patch** version;
- patch releases often contain formatting, lint, regression, or compatibility fixes rather than new user-facing features.

The detailed Git commit history remains the source of truth for every individual change.

## 0.53.1 — 2026-10-27

### Fixed
- Applied the exact Rust formatter change required by CI for the managed tag read regression test.
- No hierarchical tag behavior, filtering, XMP ownership rules, or safety behavior changed.

## 0.53.0 — 2026-10-27

### Added
- Added read-back of keywords from Open-Photo-managed XMP sidecars.
- Replaced the Tags placeholder with a real hierarchical Tags browser.
- Tags use `/` as the hierarchy separator, such as `People/Family/Marc`.
- Parent branches are generated automatically and show unique tagged-media counts.
- Selecting a branch opens the Library filtered to that branch and all descendant tags.
- Added a visible active-tag filter chip and a Refresh tags action.
- Added regression coverage proving tag reads ignore foreign/unknown XMP sidecars.

### Changed
- Major date/smart/collection filters clear an active tag filter so organization filters do not stack invisibly.

### Safety
- Tag indexing is read-only and only parses XMP sidecars carrying the Open-Photo ownership marker.
- Foreign/unknown sidecars remain ignored and untouched.
- Managed sidecar reads are capped at 256 KB and 5,000 media paths per request.

## 0.52.1 — 2026-10-27

### Fixed
- Applied the exact Rust formatter changes required by CI for the managed XMP merge implementation.
- No XMP behavior, ownership rules, limits, or source-media safety behavior changed.

## 0.52.0 — 2026-10-27

### Added
- Added safe keyword merging for XMP sidecars created and owned by Open-Photo.
- New Open-Photo sidecars are marked with `xmp:CreatorTool="Open-Photo"`.
- Existing Open-Photo keywords are preserved while new tags are merged case-insensitively.
- The tagging UI now reports created, updated and skipped sidecars separately.
- Added regression coverage proving foreign XMP files remain untouched and managed sidecars merge tags without modifying source media.

### Changed
- Foreign or unknown XMP sidecars are still skipped rather than overwritten.
- Managed sidecar replacement now uses a temporary file plus rollback backup instead of truncating an existing XMP file in place.

### Safety
- Original photos and videos are never edited by the tagging workflow.
- XMP sidecars larger than 256 KB or not carrying the Open-Photo ownership marker are skipped.
- Managed sidecars are limited to 200 keywords.

## 0.51.0 — 2026-10-27

### Added
- Added local embedded-preview support for Nikon NEF and Sony ARW RAW files.
- The Library grid, list thumbnails and full viewer can now use the largest embedded JPEG preview available in supported NEF/ARW files.
- RAW preview orientation is applied from the camera metadata before the image is shown.

### Changed
- RAW files can use a larger bounded source-file limit for preview extraction because the preview reader seeks to embedded JPEG data instead of decoding the RAW sensor payload.
- Full RAW sensor-data development/editing remains intentionally out of scope for this milestone.

### Safety
- RAW preview extraction is read-only.
- The preview library applies bounded directory/preview limits and does not decode raw sensor data.
- Open-Photo caps supported RAW source files at 250 MB for this preview path.

## 0.50.0 — 2026-10-27

### Added
- Added Apple Live Photo content-identifier extraction for supported still images and MOV/MP4/M4V motion clips.
- Added persistent `live_asset_id` indexing for full scans and incremental updates.
- Live Photo pairing now prefers exact shared Apple asset IDs.
- The Library reports metadata-matched versus filename-fallback pair counts.
- Added regression coverage for Apple MakerNote tag 0x0011 parsing.

### Changed
- Same-folder + same-filename-stem pairing remains as a conservative fallback only when Apple asset metadata is absent or stripped by an exporter.

### Safety
- Live Photo identifier extraction reads metadata only; it never modifies source stills or movies.
- Movie identifier parsing skips large media payloads and bounds the in-memory `moov` metadata read to 16 MB.
- Ambiguous asset-ID groups are not paired automatically.

## 0.49.0 — 2026-10-27

### Added
- Added pure-Rust metadata fallback support for HEIC/HEIF, AVIF, Canon CR3, Fujifilm RAF and Phase One IIQ containers.
- HEIC/HEIF capture dates can now participate in Timeline, Memories and date sorting when embedded EXIF capture metadata is present.
- Added CR3, RAF and IIQ to supported library indexing for metadata-focused workflows.
- Added regression coverage for timezone-less and timezone-aware extended metadata date normalization.

### Changed
- Existing JPEG/TIFF EXIF parsing and the verified MOV/MP4/M4V QuickTime parser remain unchanged.
- RAW metadata indexing is now broader, but full RAW pixel previewing is still a separate unfinished feature.

### Safety
- Extended metadata parsing is read-only and does not decode or rewrite source image pixels.
- Invalid or missing metadata safely falls back to filesystem modified time.

## 0.48.0 — 2026-10-27

### Added
- Added capture-date coverage counts to each year in the Memories **All years** browser.
- Each year now reports how many items use **EXIF metadata**, **QuickTime metadata**, or **file modified fallback**.

### Changed
- Memories makes date-source quality visible before users rely on year-based organization, helping identify libraries that still depend heavily on filesystem timestamps.

### Safety
- Coverage counts are derived from already-indexed metadata and do not trigger additional source-file reads.
- No source media or metadata is moved, copied, renamed, or modified.

## 0.47.0 — 2026-10-27

### Added
- Added an **All years** browser to Memories.
- Every capture year in the current workspace is listed with its indexed media count.
- Any year can be opened directly in the Library using the existing Memory year filter, even when there is no On This Day match.

### Changed
- Memories now remains useful on dates with zero On This Day results by providing full year-based navigation from the same view.

### Safety
- Year counts are derived from the already-loaded local index and do not trigger additional source-file reads.
- No source media or metadata is moved, copied, renamed, or modified.

## 0.46.0 — 2026-10-27

### Added
- Added **Browse all media from YEAR** to each Memories year group.
- Added a dedicated Memory year filter to the Library with a visible **Show all years** control.
- Year filtering uses the same capture-date preference as Memories and Timeline.

### Changed
- Memory year, Timeline month, smart collection, custom smart rule, and virtual collection filters are kept mutually exclusive to avoid hidden filter stacking.

### Safety
- Year browsing is a presentation-only filter over the existing local index.
- No source media or metadata is moved, copied, renamed, or modified.

## 0.45.0 — 2026-10-27

### Added
- Added a dedicated **Memories** view to the main navigation.
- On This Day matches are grouped by capture year and labeled by how many years ago they were captured.
- Individual memories can be opened directly from the Memories view.
- Added one-click actions for **Open all On This Day** and **This month in past years**.

### Changed
- Memories now uses the same verified EXIF / QuickTime / modified-date fallback rules as Timeline and smart collections instead of being discoverable only as a smart filter.

### Safety
- Memories is a read-only presentation layer over the existing local index.
- No source media or metadata is moved, copied, renamed, or modified.

## 0.44.0 — 2026-10-27

### Added
- Timeline month entries now open the Library filtered to that exact year/month.
- The Library shows the active Timeline month with a **Show all months** control.
- Added a stable internal `YYYY-MM` month key so localized display labels do not drive filtering logic.

### Changed
- Timeline month filtering uses the same EXIF / QuickTime / modified-date fallback logic as sorting and smart collections.
- Timeline month filtering is cleared when a smart collection, custom smart rule, or virtual collection is selected to avoid hidden filter stacking.

### Safety
- Timeline filtering is presentation-only and does not move, rename, copy, or modify source media.

## 0.43.0 — 2026-10-27

### Added
- Added explicit date provenance to the media details panel.
- The active date source is labeled as **EXIF metadata**, **QuickTime metadata**, or **File modified fallback**.
- When embedded capture metadata exists, the details panel also shows both the embedded capture value and the filesystem modified value.

### Changed
- Timeline help text now reflects the verified EXIF + QuickTime capture-date behavior instead of describing QuickTime dates as planned.

### Safety
- Provenance is derived from already-indexed metadata and does not trigger additional file reads.
- No source media or metadata is modified.

## 0.42.1 — 2026-10-27

### Fixed
- Applied the exact Rust formatter output required by CI for the QuickTime capture-date parser and tests.
- No QuickTime parsing, timestamp conversion, timeline, sorting, or smart-filter behavior was changed.

## 0.42.0 — 2026-10-27

### Added
- Added read-only QuickTime movie-header capture-date extraction for MOV, MP4 and M4V media.
- The parser walks ISO base-media/QuickTime box headers to find `moov → mvhd` without decoding video frames or loading the full file into memory.
- Supports both version 0 (32-bit) and version 1 (64-bit) `mvhd` creation timestamps.
- Added regression coverage for the QuickTime 1904 epoch and a minimal movie-header container.

### Changed
- Timeline, newest/oldest sorting and date-based smart collections can now use QuickTime video capture time before falling back to filesystem modified time.
- QuickTime timestamps are stored as UTC ISO strings with a `Z` suffix; EXIF timestamps remain timezone-less camera-local values.

### Safety
- Invalid box sizes, unsupported movie-header versions and corrupt containers return no capture date and safely fall back to modified time.
- Video files are opened read-only and never rewritten.
- Capture-date parsing seeks over large media payloads instead of buffering them into memory.

## 0.41.4 — 2026-10-27

### Fixed
- Added explicit calendar/time range checks after EXIF parsing so impossible values such as month 13 or hour 25 are rejected.
- This fixes the capture-date regression test while keeping the EXIF library parser for structural parsing.
- No source media is modified.

## 0.41.3 — 2026-10-27

### CI
- Pinned the Windows CI job to the supported `windows-2022` hosted runner pool after repeated `windows-latest` jobs failed before step execution and produced no logs.
- Application and capture-date behavior are unchanged.

## 0.41.2 — 2026-10-27

### Fixed
- Replaced manual EXIF timestamp splitting with the kamadak-exif `DateTime::from_ascii` parser already used by the project.
- Capture timestamps are now validated by the EXIF library before being stored.
- No source files are modified.

## 0.41.1 — 2026-10-27

### Fixed
- Applied the exact Rust formatter output required by CI for the capture-date foundation.
- No EXIF parsing, SQLite indexing, timeline, sorting, or smart-filter behavior was changed.

## 0.41.0 — 2026-10-27

### Added
- Added EXIF capture-date extraction during library scans for supported JPEG/TIFF-family still images.
- Capture date preference order is **DateTimeOriginal → DateTimeDigitized → DateTime**.
- Added persistent `capture_local` storage to the SQLite media index with an in-place schema migration.
- Incremental file updates now refresh capture-date metadata as well.

### Changed
- Timeline now prefers capture date and falls back to file modified date.
- Newest/oldest sorting and date-based smart collections now use the same capture-date-first behavior.
- File details now show both **Captured** and **Modified** dates.

### Safety
- Camera timestamps without a trustworthy timezone are stored as local date/time strings; Open-Photo does not invent a timezone.
- Capture-date extraction is read-only and does not modify media.
- QuickTime/iPhone video capture dates are not yet claimed as supported.

## 0.40.0 — 2026-10-27

### Added
- Added centered crop presets for **Original / Free**, **1:1**, **4:3** and **16:9**.
- Crop presets use the decoded source dimensions returned by the existing preview request.
- Preset calculations account for the current 90° rotation before determining the centered crop.

### Changed
- Crop sliders now use 0.1% precision so preset-generated crop values can be adjusted without being rounded to whole percentages.

### Safety
- Crop presets still use the existing 0–45% per-edge bounds and preserve the existing minimum-image-area validation.
- No additional source-file read or write is performed for crop preset calculation.
- Original media remains read-only.

## 0.39.0 — 2026-10-27

### Changed
- Centralized the frontend editor source-format list so preview visibility and export availability use the same contract.
- Added strict whole-number resize parsing before preview and export requests.
- Animated GIF is no longer offered to the Phase 4 editor because the current image pipeline would otherwise render only a decoded still frame.

### Safety
- Invalid, fractional, zero, negative and over-20,000 resize values are rejected before they reach the Rust edit pipeline.
- Backend preview and export now both validate the same supported source extensions.
- Original media remains read-only.

## 0.38.1 — 2026-10-27

### Fixed
- Applied the exact Rust formatter output required by CI for the bounded-preview geometry helpers and regression tests.
- No preview, geometry, sizing, or export behavior was changed.

## 0.38.0 — 2026-10-27

### Changed
- Refactored editor geometry so rotation, crop and resize dimensions are calculated through shared backend helpers.
- Live preview now uses a bounded preview-size resize instead of allocating the full requested export dimensions first.
- Final export width and height are still calculated from the exact requested edit geometry and reported unchanged.

### Safety
- Large but valid export targets no longer require equally large live-preview resize buffers.
- The 100-megapixel final-output limit remains enforced before preview or export work proceeds.
- Original media remains read-only.

## 0.37.1 — 2026-10-27

### Fixed
- Applied the exact Rust formatter output required by CI for the 100-megapixel regression test.
- No output-size validation, preview, or export behavior was changed.

## 0.37.0 — 2026-10-26

### Added
- Added backend-reported final edited output dimensions to the live preview.
- Added visible width × height and megapixel count before export.
- Added a hard **100 megapixel** edited-output limit.

### Safety
- The pixel cap is enforced before resize allocation, reducing the risk of accidental extremely large image allocations.
- Preview and export share the same output-dimension validation.
- Original media remains read-only.

## 0.36.1 — 2026-10-26

### Fixed
- Applied the exact Rust formatter output required by CI for the export-date preservation regression test.
- No timestamp-preservation, preview, or export behavior was changed.

## 0.36.0 — 2026-10-26

### Added
- Added **Preserve source modified date** for edited exports, enabled by default.
- Added an opt-out so users can use the export time instead.
- Export confirmation now reports when the source date was preserved.

### Fixed
- Removed duplicated editor reset state when switching photos.
- Reset Edits now restores all current editor/export controls to their defaults.

### Safety
- Timestamp preservation changes only the new edited copy.
- If the requested source timestamp cannot be applied, the new export is removed and the operation reports an error.
- Original media remains read-only.

## 0.35.1 — 2026-10-26

### Fixed
- Applied the exact Rust formatter output required by CI for the JPEG encoder import.
- No before/after comparison, JPEG quality, preview, or export behavior was changed.

## 0.35.0 — 2026-10-26

### Added
- Added **Show original / Show edits** comparison directly in the photo preview.
- Added explicit JPEG export quality from 40–100 with a default of 92.
- Added backend validation for JPEG quality.
- Added regression coverage for JPEG quality bounds.

### Fixed
- Reset Edits now clears grayscale, hue, blur, sharpen and sharpen-threshold controls too.
- Removed duplicated advanced-adjustment resets when switching photos.

### Safety
- Before/after comparison is read-only.
- JPEG quality only changes newly rendered JPEG copies; originals remain untouched.

## 0.34.1 — 2026-10-26

### Fixed
- Applied the exact Rust formatter output required by CI for the advanced-adjustment regression tests.
- No grayscale, hue, blur, sharpen, preview, or export behavior was changed.

## 0.34.0 — 2026-10-26

### Added
- Added grayscale editing with live preview.
- Added hue rotation from -180° to +180°.
- Added blur from 0.0 to 10.0.
- Added sharpening from 0.0 to 10.0 with a 0–100 threshold.
- Added backend validation and regression tests for the new adjustment limits.

### Safety
- All new adjustments use the existing shared preview/export pipeline.
- Original media remains read-only and export remains create-new only.

## 0.33.1 — 2026-10-26

### Fixed
- Applied the exact Rust formatter output required by CI for the new crop/resize regression tests.
- No Phase 4 crop, resize, preview, or export behavior was changed.

## 0.33.0 — 2026-10-26

### Added
- Added **live edit preview** generated by the same Rust pipeline used for final export.
- Added independent crop controls for left, right, top and bottom edges.
- Added resize by width, height, or exact dimensions.
- Added aspect-ratio-preserving resize when only one dimension is supplied.
- Added **Reset edits** for the complete edit state.
- Added regression tests for crop/resize dimensions and excessive-crop rejection.

### Safety
- Crop settings are bounded to 0–45% per edge and must leave at least 10% of the image.
- Resize dimensions are limited to 20,000 pixels per side.
- Export remains create-new only; originals and existing destination files are never overwritten.

## 0.32.2 — 2026-10-26

### Fixed
- Replaced the eight-argument edited-export command with a typed `EditOptions` request object to satisfy strict Clippy without suppressing lint rules.
- Updated the frontend export call to use the typed edit-options payload.
- No Phase 4 editing functionality was removed.

## 0.32.1 — 2026-10-26

### Fixed
- Applied the exact Rust formatter output required by CI for the new non-destructive edited-export backend.
- No Phase 4 editing functionality was removed or rolled back.

## 0.32.0 — 2026-10-26

### Added
- Started **Phase 4** with a non-destructive **Edit & Export** workflow.
- Added 90° rotation, horizontal/vertical flip, brightness and contrast adjustments.
- Added an explicit save dialog for exporting a new edited copy.
- Added backend export validation that prevents overwriting the original source or any existing destination.
- Added cleanup of partial exports if encoding or disk sync fails.
- Added regression tests for edit limits and quarter-turn dimensions.

### Safety
- Original media remains read-only.
- Edited output is always a new file chosen by the user.
- Existing files are never silently overwritten.

### Limitations
- First-pass editing supports common locally decodable still-image formats; HEIC/HEIF, RAW and video editing remain excluded.
- Export supports JPG/JPEG, PNG, WebP, BMP and TIFF.
- Metadata preservation is not yet guaranteed for rendered edited copies.

## 0.31.0 — 2026-10-26

### Added
- Added a backend **Phase 3 AI self-check** report.
- Added Settings UI to run the self-check and report Semantic Search, People and OCR bundle readiness.
- Added DirectML availability and CPU-fallback status to the self-check.
- Added tests that distinguish missing from incompatible model slots.

### Changed
- Photo-details semantic AI actions are now disabled until the verified OpenCLIP bundle is ready.
- Documentation now distinguishes **Phase 3 core implementation complete** from **real-world validation still required**.

### Phase 3 validation still required
- Representative real-library testing for semantic search, People and OCR.
- CPU-vs-DirectML comparison on real Windows hardware.
- People grouping threshold tuning and OCR post-processing refinement.
- Stronger pause/resume behavior if very long AI indexing jobs require persistent queues.

## 0.30.0 — 2026-10-26

### Added
- Added backend-provided compatibility metadata for every supported AI model slot.
- Added Settings readiness states for **Semantic Search**, **People**, and **OCR**.
- Added model-level **verified / missing / incompatible** status in the Local AI inventory.
- Added a regression test that every known AI slot has a valid pinned SHA-256 contract.

### Changed
- Removed the duplicated checksum table from the React frontend; Rust is now the single source of truth for supported AI assets.
- Model imports now use the backend-provided expected checksum.
- Semantic Search, People, and OCR actions are disabled until their complete verified model bundles are ready.

### Phase 3 status
- Core implementation now exists for semantic search, DirectML-first execution with CPU fallback, People/face grouping, and English-first OCR.
- These AI features remain experimental until representative real-library and real-hardware validation is complete.

## 0.29.2 — 2026-10-26

### Fixed
- Added the missing `serde_json` dependency required to persist OCR region metadata in local application data.
- No OCR functionality was removed or rolled back.

## 0.29.1 — 2026-10-26

### Fixed
- Applied the exact Rust formatter output required by CI for the new OCR pipeline and OCR model guards.
- No OCR functionality was removed or rolled back.

## 0.29.0 — 2026-10-26

### Added
- Added the first working **OCR** pipeline for local photo-text indexing and search.
- Pinned the English PP-OCRv3 mobile detector by SHA-256.
- Pinned the English PP-OCRv4 mobile recognizer by SHA-256.
- Added local detector preprocessing, probability-map region extraction and conservative text-region bounding boxes.
- Added local English CTC text recognition using the pinned PP-OCR character contract.
- Added persistent OCR text and region metadata in `ai-ocr.sqlite`.
- Added incremental OCR indexing that skips photos already current for the same source timestamp and model pair.
- Added a Library toolbar for **Index library text** and **Search photo text**.
- Reused the existing DirectML-first / CPU-fallback AI processing preference.

### Safety
- OCR never modifies original media.
- Extracted text remains local application data unless the user later chooses an explicit export/write workflow.

### Limitations
- The first OCR release is English-first.
- Text-region post-processing uses conservative rectangular connected components rather than full DB polygon reconstruction.
- Rotated, curved, handwritten and dense document text still need validation and refinement.

## 0.28.2 — 2026-10-26

### Fixed
- Reworked ArcFace landmark packing to satisfy the strict Clippy iterator rule.
- Switched People-group ordering to `sort_by_key(Reverse(...))` as required by the Windows lint gate.
- No People recognition functionality was removed or rolled back.

## 0.28.1 — 2026-10-26

### Fixed
- Applied the exact Rust formatter output required by the Windows CI gate for the new People pipeline and face-model import guard.
- No People functionality was removed or rolled back.

## 0.28.0 — 2026-10-26

### Added
- Added the first working **People** pipeline using pinned OpenCV Zoo models.
- Added exact YuNet 2026may face-detector enforcement (MIT weights, SHA-256 pinned).
- Added exact SFace 2021dec face-embedder enforcement (Apache-2.0 weights, SHA-256 pinned).
- Added local YuNet preprocessing, 12-head output decoding, confidence filtering and non-maximum suppression.
- Added five-landmark ArcFace alignment to 112×112 crops before SFace inference.
- Added normalized 128-value face embeddings and a separate local `ai-faces.sqlite` index.
- Added per-photo model provenance and source-modification tracking so current People results can be skipped safely.
- Added multi-photo People indexing with shared ONNX sessions per batch.
- Replaced the People placeholder with local suggested groups, index status and manual local naming.
- Added automatic use of Open-Photo's pinned checksums for known AI model imports.

### Safety
- People indexing never modifies original photos.
- Suggested identity groups are advisory and are not permanently auto-merged.
- Face embeddings remain local application data and are not exported by default.

### Notes
- People grouping is experimental and still needs representative real-library validation and threshold tuning.
- OCR remains unfinished.

## 0.27.2 — 2026-10-26

### Fixed
- Kept the DirectML-aware ONNX session builders mutable through model commit for both semantic image and semantic text inference.
- This resolves the Rust Clippy/compile error introduced by the 0.27.0 GPU-provider integration.

## 0.27.1 — 2026-10-26

### Fixed
- Applied the exact Rust formatter layout required by the Windows CI fail-fast gate for the new DirectML-aware semantic image/text commands.
- No Phase 3 functionality was removed or rolled back.

## 0.27.0 — 2026-10-26

### Added
- Added Windows **DirectML-first** ONNX execution for Automatic AI processing mode with safe CPU fallback.
- Added local AI runtime status reporting so Settings can show whether DirectML is available.
- Added visible semantic indexing progress in bounded 64-photo batches.
- Added safe cancellation between AI indexing batches; embeddings completed before cancellation remain stored and reusable.

### Changed
- Routed semantic image indexing and natural-language text inference through the selected AI processing preference.
- Updated the Settings copy so GPU behavior is explicit instead of being labeled as future support.
- Updated the in-app version display to 0.27.0.

### Phase 3 guardrails
- Face recognition and OCR model slots remain intentionally non-executable until Open-Photo pins supported model contracts (preprocessing, output shape, checksums, licensing and regression fixtures). Arbitrary ONNX files are not treated as compatible merely because they import successfully.
- DirectML still requires real-hardware validation against the CPU path before semantic search is considered production-ready.

## 0.26.2 — 2026-10-26

### Fixed
- Made the AI Library toolbar callbacks explicitly null-safe so TypeScript does not lose the surrounding `result` guard when those callbacks execute later.

## 0.26.1 — 2026-10-26

### Fixed
- Applied the exact Rust formatter output to the incremental semantic indexing path so the Phase 3 library-indexing milestone can reach compile, lint, regression-test and installer validation.

## 0.26.0 — 2026-10-26

### Added
- Added **Index library with AI** for the current workspace.
- Added multi-root AI indexing orchestration in the Library UI.
- Added multi-root natural-language semantic search that merges and ranks matches across workspace folders.
- Added explicit batch failure counts separate from safe already-current skips.

### Performance
- Semantic batch indexing now reuses one ONNX vision session per batch instead of loading the model once per photo.
- Heavy batch inference runs on Tauri's blocking worker pool rather than the main UI thread.
- Existing embeddings are skipped when the source modification time, semantic pipeline key and 512-value dimension are already current.
- Raised the backend batch limit to 5,000 photos; the UI chunks larger root groups.

### Notes
- Full cancellable queue/progress/pause/resume support is still planned.
- Semantic search remains experimental until the verified OpenCLIP bundle is exercised end-to-end on representative photo libraries.

## 0.25.3 — 2026-10-26

### Fixed
- Disabled the optional `tokenizers` `esaxx_fast` C++ acceleration feature on Windows builds to avoid duplicate MSVC C++ runtime symbols when the tokenizer and ONNX Runtime are linked into the same Rust regression-test binary.
- Kept the tokenizer's Oniguruma regex backend enabled, so CLIP tokenization functionality remains available without the conflicting C++ helper path.

## 0.25.2 — 2026-10-26

### Fixed
- Rounded OpenCLIP normalization constants to valid f32 precision so Rust 1.99 Clippy does not reject the semantic preprocessing module.

### Documentation
- Replaced the original project-foundation README with a current end-user and developer guide.
- Documented working features, limitations, privacy behavior, local data locations, iPhone support, duplicate tools, XMP sidecars, AI setup, supported semantic model files, and unfinished work.
- Corrected the in-app File Safety note so it accurately states that original media is read-only while explicit create-only XMP sidecar writes are supported.
- Added this changelog.

## 0.25.0–0.25.1 — Natural-language semantic search

### Added
- Added the text side of the OpenCLIP semantic-search pipeline.
- Added a dedicated semantic text-model slot and tokenizer slot.
- Added local tokenizer support through the Rust tokenizers crate.
- Added 77-token CLIP text input handling.
- Added 512-dimensional normalized text embeddings.
- Added natural-language semantic search over locally stored image embeddings.
- Added Library UI for queries such as “dog at the beach.”
- Added exact compatibility checks for one supported OpenCLIP ViT-B/32 LAION-2B split ONNX bundle.
- Added strict SHA-256 validation for:
  - vision_model.onnx
  - text_model.onnx
  - tokenizer.json
- Added tokenizer JSON import support.

### Changed
- Replaced the earlier generic 224×224 image preprocessing with model-correct OpenCLIP preprocessing:
  - resize/center crop to 224×224;
  - RGB channel-first tensor;
  - OpenCLIP mean/std normalization.
- Normalized semantic image embeddings before storage/search.
- Versioned semantic embeddings by the supported model/preprocessing pipeline so older incompatible embeddings can be marked stale.
- Semantic slots now reject unrelated ONNX/tokenizer assets rather than accepting arbitrary files.

### Notes
- Natural-language semantic search remains experimental until the exact bundle has been exercised end-to-end against representative real photo libraries.
- GPU acceleration is not part of this milestone.

## 0.24.0–0.24.2 — Semantic photo similarity

### Added
- Added local cosine-similarity search over stored semantic image embeddings.
- Added photo-to-photo semantic similarity lookup.
- Added ranked similarity scores in the photo details UI.
- Added embedding decoding and cosine-similarity regression tests.

### Fixed
- Updated embedding decoding for current Rust/Clippy requirements.
- Applied formatting and lint repairs required by the Windows CI gate.

## 0.23.0–0.23.1 — Batch AI indexing

### Added
- Added multi-photo semantic indexing.
- Added a bounded batch size of 500 files.
- Added selected-photo batch indexing controls in the Library.
- Added indexed/skipped/error result reporting.

### Notes
- Batch indexing is local and does not modify original photos.
- AI indexing remains root-scoped and needs more multi-folder end-to-end testing than the normal library scanner.

## 0.22.0–0.22.2 — Persistent semantic embeddings

### Added
- Added ai-embeddings.sqlite under local application data.
- Added persistent semantic image embeddings.
- Added model fingerprint tracking for embedding invalidation.
- Added per-photo “Index this photo” UI.
- Added embedding serialization regression coverage.

### Changed
- Refactored semantic inference so the embedding indexer can reuse the same local model execution path.

### Fixed
- Corrected syntax and formatting issues discovered by Windows CI.

## 0.21.0–0.21.2 — Local ONNX inference

### Added
- Added ONNX Runtime through the Rust ort crate.
- Added CPU-first local semantic image inference.
- Added model loading from Open-Photo’s confined local AI model directory.
- Added input/output validation and embedding-size safety checks.

### Fixed
- Updated the implementation to the current ort environment/session API.
- Fixed formatting issues before the milestone reached a green Windows build.

## 0.20.0–0.20.2 — AI image preprocessing

### Added
- Added deterministic local image preprocessing for AI inference.
- Added a diagnostic Tauri command for prepared image tensors.
- Added regression tests for tensor shape/layout.

### Changed
- Refactored preprocessing so inference can operate on an internal Rust tensor instead of requiring a round trip through the frontend.

### Fixed
- Rust formatting and unused-import lint repairs.

## 0.19.0 — Local AI model removal

### Added
- Added explicit removal of installed local AI model slots.
- Added confirmation before deleting a stored model asset.
- Kept model removal confined to Open-Photo’s private application-data model directory.

### Safety
- Removing a model never deletes original photos.

## 0.18.0–0.18.1 — Local AI model inventory/import

### Added
- Added offline AI model inventory.
- Added semantic, face, and OCR model slots.
- Added manual local ONNX import.
- Added mandatory SHA-256 verification before installation.
- Added a 2 GB per-model safety limit.
- Added create-new behavior so existing model slots are not silently overwritten.
- Added Settings UI for local AI model inspection/import.

### Notes
- This milestone created the model-management foundation only; it did not make face recognition or OCR functional.

## 0.17.0 — Custom smart collections

### Added
- Added workspace-scoped custom smart rules.
- Rules can filter by:
  - minimum star rating;
  - media type;
  - minimum file size.
- Smart rules are stored locally and recompute dynamically.

## 0.16.0 — Persistent duplicate review preference

### Added
- Preferred-copy choices from duplicate review now persist locally between sessions.

### Safety
- Preferred-copy state is advisory only; no file is moved or deleted.

## 0.15.0 — Guided duplicate review

### Added
- Added a non-destructive duplicate-review workflow.
- Added Preview for each candidate.
- Added “Mark to keep” preferred-copy selection.
- Combined exact duplicate and visually similar review results.

## 0.14.0 — Expanded smart memories

### Added
- Added Unrated media smart filter.
- Added This Month in Past Years memory filter.

## 0.13.0 — Dynamic smart collections / memories

### Added
- Added dynamic read-only smart collections.
- Added Last 30 Days.
- Added On This Day.
- Added Large Media.
- Added reusable organization filtering without moving media.

### Notes
- Date-based filters currently use filesystem modification timestamps rather than a complete EXIF/QuickTime capture-date index.

## 0.12.0 — Full-screen viewer and CI improvements

### Added
- Added a full-screen photo details viewer.
- Added keyboard left/right navigation.
- Added Escape-to-close behavior.
- Expanded preview sizing in full-screen mode.

### CI
- Added version-aware workflow run names.
- Added cancellation of superseded workflow runs.
- Added npm cache use to reduce repeated dependency work.

## 0.11.0 — Privacy-first local AI opt-in

### Added
- Added Local AI preference controls.
- AI is off by default.
- Added Automatic/future-GPU and CPU-only preference choices.
- Stored AI preferences locally.

### Notes
- This release added user consent/settings only; inference was not active yet.

## 0.10.0 — Ratings and favorites

### Added
- Added local 1–5 star ratings.
- Added Favorites filter using 5-star ratings.
- Added Rated filter.

### Safety
- Ratings are Open-Photo local application state and do not alter original media.

## 0.9.0–0.9.1 — Library health check

### Added
- Added a read-only indexed-library health report.
- Added counts for:
  - indexed;
  - available;
  - missing;
  - inaccessible;
  - modified.
- Added Settings UI for the health check.

### Safety
- Health checks never delete source files or index rows.
- An unavailable root is treated conservatively rather than as a mass-delete signal.

## 0.8.0–0.8.1 — iPhone media compatibility baseline

### Added
- Added bounded local reading for HEIC/HEIF and common iPhone motion formats.
- Added local HEIC decoding.
- Added inline motion-video preview when supported.
- Added external Windows media-player fallback.
- Added filename-based Live Photo pairing.
- Added Live Photo labeling and motion preview in details.

### Limitations
- Pairing is based on same folder + filename stem, not Apple asset identifiers.
- HEVC playback depends on Windows/WebView2 codecs.
- Large motion clips may require the external player.
- HDR/color/orientation and RAW combinations are not fully validated.

## 0.7.0–0.7.1 — Incremental-index safety regression coverage

### Added
- Added regression tests for missing folders and directory events in incremental indexing.

### Safety
- Strengthened protection against treating unavailable folder events as valid file deletions.

## 0.6.0 — Inaccessible-storage protection

### Fixed
- Prevented inaccessible/stat-failed storage from causing indexed media to be purged.

## 0.5.0 — Watcher event serialization

### Fixed
- Serialized incremental event batches.
- Preserved filesystem events that arrive while an update is already in progress.

## 0.4.0–0.4.1 — Incremental file indexing

### Added
- Added per-file SQLite index updates for filesystem events.
- Added bounded incremental library updates with full-scan fallback.
- Added changed-path event handling.

### Fixed
- Applied Windows rustfmt repairs required for the green build.

## 0.3.0 — Sync observability

### Added
- Added unchanged-media counts to indexed sync summaries.
- Expanded sync reporting for added, updated, unchanged and removed entries.

## 0.2.0 — Indexed-scan performance

### Changed
- Reworked indexed snapshot comparison to compare the complete snapshot in memory instead of querying SQLite once per file.

## 0.1.0–0.1.1 — Desktop foundation and first functional library

This early development line grew well beyond the original scaffold before the project adopted the current green-minor/red-patch versioning policy.

### Desktop foundation
- Created the Tauri 2 + React + TypeScript Windows application.
- Added reproducible app-icon generation.
- Added Windows GitHub Actions installer builds.
- Added enforced Rust formatting, Clippy and regression tests.

### Local browsing
- Added safe recursive local folder scanning.
- Added local thumbnail and detail previews.
- Added grid/list views, sorting and thumbnail zoom.
- Added preview path-boundary regression tests.
- Added virtualized photo tiles and multi-select.

### XMP
- Added explicit create-only XMP keyword sidecars.
- Added bounded tag validation.
- Added protection against overwriting existing sidecars or modifying originals.

### Workspaces and organization
- Added separate workspaces.
- Added multiple folder roots per workspace.
- Added folder/media filters.
- Added workspace-scoped virtual collections.
- Added timeline navigation.
- Added workspace metadata JSON export.

### Map and video
- Added EXIF GPS extraction.
- Added Leaflet/OpenStreetMap photo map.
- Added common desktop/iPhone video indexing.
- Added safe “Open in Windows player” action.

### Durable indexing
- Added SQLite media index.
- Added safe indexed rescans.
- Added exact duplicate detection across workspace roots.
- Added SHA-256 dependency for exact duplicate detection.
- Added persistent local PNG thumbnail cache.

### Sync and watchers
- Added per-sync added/updated/removed summaries.
- Added native recursive filesystem watchers.
- Added debounced indexed rescans with polling fallback.
- Added overlap/stale-scan protection.
- Added optional periodic auto-sync.

### Similar-photo and Live Photo foundations
- Added CPU dHash visual near-duplicate grouping.
- Added exact/visual duplicate review UI.
- Added filename-based likely iPhone Live Photo companion matching.
- Added paired-rename handling to retain virtual collection membership.

### Versioning policy introduced
- Added the current development rule:
  - green build → next minor version for feature work;
  - red build → patch repair;
  - major version reserved for approved main release.
- Added CI validation that package.json, Cargo.toml and tauri.conf.json use the same version.

## Planned / not yet completed

The following remain active roadmap items and should not be represented as finished:

- local face detection and recognition;
- People review, merge and naming;
- XMP face-region export;
- OCR;
- GPU acceleration;
- background AI queue/progress/pause/resume;
- full EXIF/QuickTime capture-date timeline;
- complete RAW preview pipeline;
- hierarchical XMP editing/merging and broader metadata portability;
- non-destructive photo editing/export presets;
- safe delete/trash workflows;
- offline map tiles;
- metadata-based Apple Live Photo pairing;
- Immich API synchronization and person mapping;
- formal public licensing/release.

## Independent-process XMP sharing characterization (development)

- Add bounded separate-process tests for replacement under delete-sharing and
  delete-denying read guards, including retained-handle/pathname byte comparison,
  child execution/status verification, staged-candidate preservation and source
  SHA-256 checks. These experiments leave the production writer unchanged.
- Issue #90 remains open; identity, crash recovery and installed Windows gates
  remain outstanding. No release or installer is produced.

## Local XMP safety continuation

- Add writer-first cross-process refusal/fresh-read checks with explicit process
  coordination and bounded child cleanup.
- Add hardlink and parent-directory identity experiments using Windows handle
  identities and disposable-source SHA-256 checks. Parent rename refusal while
  the file is open is checked before exercising post-release path rebinding.
- Production save behavior and release version remain unchanged; Issue #90's
  production conflict-prevention and installed acceptance gates remain open.
