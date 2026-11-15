# Local AI search, duplicate detection and GPU acceleration

## Empty-result quarter-turn fallback — 0.56.20

Eligible empty upright OCR results now probe both quarter turns, select a confidence-gated candidate and map boxes back to the decoded source frame. Both generated quarter-turn directions pass CPU/automatic acceptance. Extra probing is capped at eight megapixels; recognized upright text is preserved and OCR keys require reindex. See [policy, coordinates and limitations](QUARTER_TURN_OCR.md). Broad orientation accuracy, mixed/partial text, larger-image fallback, memory pressure and device loss remain open.

## OCR rotation boundary

Generated upright and ±5° `EXIT 123` fixtures read correctly in CPU/automatic mode; the complete 90° pixel-rotated image yields no text or regions in either mode. The diagnostic records this failed recognition outcome and requires the upright control to pass. See [results and reproduction](POSITIVE_OCR.md). Orientation-aware OCR remains a development gap; no automatic rotation, binary or cache-key change is included in this test-only follow-up.

## Closer OCR spacing follow-up

Generated closer lines and neighboring same-row groups now pass on CPU/automatic mode, and the earlier three cases pass again. The observed close-line crops retain a ten-pixel vertical gap. See [exact coverage and commands](POSITIVE_OCR.md). This test-only extension leaves the v0.56.17 binary unchanged; tables, overlapping text, rotation, diverse fonts/languages, real photographs and broad accuracy remain open.

## OCR layout smoke follow-up

Generated two-line, top-left-edge regular and right-edge bold fixtures now pass text/bounds/source-preservation checks on both CPU and automatic mode. This test-only matrix broadens the v0.56.17 crop smoke gate without changing the binary. See [exact cases and reproduction](POSITIVE_OCR.md). Tight layouts, rotation, other fonts/languages, real photographs, broad accuracy and memory/device-loss tests remain open.

## Positive OCR crop correction — 0.56.17

A generated sign uncovered clipped leading characters despite successful direct recognition. Area/perimeter rectangle expansion fixes the positive CPU/automatic example. OCR keys now version crop behavior and require reindex; old results remain stored until successful replacement. See [positive OCR verification](POSITIVE_OCR.md). More positive fonts/layouts, rotated text, threshold boundaries, recognition accuracy, low-memory pressure and other hardware remain open.

## Face/OCR numerical consistency follow-up

Generated-input raw CPU/automatic comparisons now pass across all four stages: 447,208 output values before postprocessing, with provider profiles and explicit numerical bounds. SFace raw embedding cosine is above 0.99999999999. See [exact measurements and reproduction](AI_PROVIDER_VERIFICATION.md). This narrows the current-machine numerical gate only; positive face/text fixtures, threshold-boundary behavior, accuracy, other hardware, low-memory pressure and device loss remain open. Test-only changes leave the 0.56.16 application unchanged.

## Face/OCR provider attribution follow-up

Optimized generated-input profiles now establish DirectML node execution in all four face/OCR stages on this machine, with mixed CPU/DirectML execution in OCR recognition. Recovery is disabled during attribution tests. See [exact results and reproduction](AI_PROVIDER_VERIFICATION.md). This closes the synthetic provider-attribution gate on the current machine; other hardware, provider numerical equivalence, sustained performance, low-memory pressure, driver/device loss and recognition accuracy remain open. This test-only follow-up leaves the 0.56.16 executable unchanged.

## Face/OCR execution recovery — 0.56.16

All four face/OCR stages now use bounded execution recovery with reverified CPU rebuilds and identical prepared inputs. Recovered stages stay CPU, while validated outputs are still stored only after complete photo processing. Explicit synthetic stage recovery and packaged duplicate-path batch checks extend the existing semantic gates. The controlled test reports when initialization had already selected CPU instead of claiming an execution retry. Face/OCR GPU node attribution, actual driver/device loss, hangs, low-memory pressure, accuracy and cross-app equivalence remain separate work; see [provider verification](AI_PROVIDER_VERIFICATION.md).

## Semantic execution recovery — 0.56.15

Semantic image/text execution now permits one CPU rebuild/replay after a returned automatic runtime error, with reverified models and identical prepared inputs. A recovered image batch keeps its CPU session; validation errors, explicit CPU errors and subsequent CPU errors cannot cause repeated rebuilds. Source/database behavior and frontend batch-boundary cancellation are preserved. Face/OCR execution recovery, real driver/device loss or hangs, low-memory pressure, accuracy and cross-app equivalence remain separate gates. See [provider verification](AI_PROVIDER_VERIFICATION.md) for controlled-fault testing and limits.

## Initialization recovery follow-up — 0.56.14

All semantic, face and OCR model sessions share a verified-byte factory with one fresh CPU retry after automatic session initialization fails. Verification/contract errors stay outside retry, explicit CPU mode attempts once, and double failure preserves both causes. The optional provider test now covers an injected initialization failure followed by real CPU inference. This advances the session-creation recovery gate; failures during inference, device loss, low-memory pressure, face/OCR DirectML acceptance and accuracy remain separate work. See [provider verification](AI_PROVIDER_VERIFICATION.md).

## Provider execution follow-up — 0.56.13

Automatic sessions now explicitly use DirectML-compatible memory/sequential options. Optimized synthetic semantic acceptance records actual DirectML and CPU vision-node execution, CPU/automatic vector consistency and CPU fallback after deliberate provider-registration failure. See [provider verification](AI_PROVIDER_VERIFICATION.md) for exact results and reproducible profiling. This partially closes the GPU acceptance gate for semantic vision on this machine; text provider attribution, face/OCR GPU execution, other hardware, throughput, low-memory pressure and retry after later session/inference failures remain open.

## Native QA isolation follow-up — 0.56.12

Disposable Windows QA profiles now route settings, media/AI indexes, video drafts, custom models, previews and WebView2 away from the normal library. Reusable synthetic acceptance covers the CPU search pipeline and persisted gallery reload; see [QA profiles](QA_PROFILES.md). This enables controlled own-app testing without treating profile selection as encryption or a security boundary. Broader retrieval/recognition accuracy fixtures, GPU/fallback acceptance, low-memory measurements and matched-fixture cross-app equivalence remain separate work. Offline's protected family storage must remain encrypted and separate.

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
- Supported OpenCLIP ViT-B/32 image + text inference.
- Persistent semantic image embeddings and natural-language search.
- Incremental/full-library AI indexing with stale-embedding skips.
- Windows DirectML-first execution in Automatic mode with CPU fallback.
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
- Exercise the exact supported OpenCLIP bundle end-to-end on representative libraries before calling semantic search production-ready.

The old architecture-only status below has been superseded by the implemented milestones above.
