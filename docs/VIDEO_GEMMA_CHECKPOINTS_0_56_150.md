# Sampled-video Gemma cancellation — local 0.56.150

## Implementation

Video worker construction now checks its background generation before engine validation and model admission. It uses the existing checked semantic session loader, so pinned verification reads and environment/text/vision/tokenizer loading boundaries observe invalidation. A check after loading precedes cache-database opening. Partial verification never produces an admitted session.

Processing now accepts one generation fence instead of independent cancellation and publication inputs. Its predicate drives the existing FFmpeg probe/frame cancellation and the existing final searchable-cache commit fence. Checks reject an obsolete generation before source access and after source capture, probing and frame extraction; deduplication checks per staged row, and staging paths check before writes/commit. Source metadata/content verification remains intact.

Video frames use a shared checked dynamic-image adapter, also consumed by background photo decoding. It passes the host check through RGB preparation and native vision/text graph boundaries. Invalidation after vision discards features and skips the text graph; invalidation after text discards the pending embedding. The queue's outer checks still prevent obsolete completion/errors from updating new-generation progress. The admitted inference permit remains owned until the worker returns.

## Limits and preservation

Active ONNX calls, graph construction, decoding/source hashing and SQLite/OS calls are not forcibly interrupted. Checks occur at cooperative boundaries, without holding the AI control mutex through those operations. Existing FFmpeg cancellation remains in place. This does not promise an immediate pause deadline or establish aggregate CPU/resource acceptance.

Final video publication remains atomically generation-fenced by the preceding checkpoint. Intermediate invisible staging has cooperative checks, not an atomic generation fence; cancellation can race with a write after its last check. Source/model-bound staging remains eligible for validated resumption by a current worker. No new cache schema, model key, vector-space, sampling, deduplication, thread-count or pooling policy is introduced.

Open Photo app/workflow versions advance to 0.56.150. Private shared AI packages remain 0.1.0; shipping Gemma remains CPU/one thread with normalized 512-value vectors. Direct/batch inference and People/OCR admission/publication remain separate tasks. Offline, original media/XMP and earlier indexes are untouched. No model/compiler download or remote publication is required.

## Verification

**869 native tests passed, 16 optional tests ignored**, with no failures (70.36 seconds). The new model-free constructor regression uses an obsolete generation and unavailable engine to prove cancellation precedes engine/model/database access. The generated dynamic-frame probe invalidates the host generation after real vision inference, checks skipped text work and refused obsolete publication, then reuses the session against the saved synthetic image reference. The generated-video acceptance now invalidates a real generation after staging a frame, checks rejection before accessing unavailable source paths, then resumes with a fresh current fence and verifies complete publication and source preservation.

The explicit dynamic-frame generation probe passed (46.11 seconds): cancellation during artifact reading prevented runtime initialization; invalidation after real vision skipped text inference and refused obsolete publication. The shared frame adapter returned the expected error, and session reuse produced the saved 512-value image reference with maximum serialized-reference difference approximately 1.39e-17 (threshold 1e-7), with the same model key. This is a synthetic behavior-preservation check, not representative retrieval-quality acceptance.

The updated generated-video acceptance passed separately (74.25 seconds), exercising real generation invalidation after staging, rejection before unavailable-source access and complete resumption/publication under a fresh current fence, with the generated source unchanged. After removing two redundant callback borrows identified by Clippy, the final focused video run passed **all 12 tests**, including generated-video acceptance, with none ignored (77.24 seconds). This focused rerun verifies the final code without repeating the broad suite.

All six indexing-control frontend tests, TypeScript `--noEmit`, final app Clippy on all targets with warnings denied, recursive Rust formatting and Git whitespace checks passed. All 68 original mixed-worktree preservation hashes match; app/workflow versions are aligned. The production frontend build was not repeated because frontend source and IPC shapes did not change.

Workspace evidence: `audit-output/video-checkpoints-native-0.56.150.log`, `video-checkpoints-dynamic-0.56.150.log`, `video-checkpoints-resume-0.56.150.log`, `video-checkpoints-video-final-0.56.150.log`, `video-checkpoints-frontend-0.56.150.log`, `video-checkpoints-typescript-0.56.150.log` and `video-checkpoints-clippy-final-0.56.150.log`. The initial Clippy log is retained separately. The generated dynamic-frame report is under the existing D: Gemma evaluation root at `results-v1/windows-video-frame-generation-v1.json`. Builds, temporary video/SQLite fixtures and model reads use the existing D: locations.

## Remaining gates

Review remaining direct/batch and People/OCR paths, settle aggregate concurrency and host thread-pool behavior, then connect Offline through a reviewed pinned native adapter with encrypted-index preservation. Representative 512/768 retrieval quality, installed release packaging/resource acceptance and deferred near-V1 hands-on checks remain open. This checkpoint is local: no push, PR, remote CI, merge or release.
