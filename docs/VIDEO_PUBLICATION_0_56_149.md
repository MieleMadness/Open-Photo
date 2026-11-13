# Generation-fenced sampled-video publication — local 0.56.149

## Change

The background queue already rejected obsolete job progress, but its video worker could commit searchable frame vectors before that outer check. Both final publication paths now receive the same `GenerationFence`: immediately after the last frame is staged and when resuming a video whose complete staged set is already available.

Publication prepares one SQLite transaction containing old searchable-frame replacement, insertion of representative staged vectors, video-index state, staging-row removal and source-version ledger publication. Metadata and source-content verification remain in place and occur before the control lock. Only the final transaction commit enters the existing generation fence. No AI control guard is held during decoding, inference or source hashing.

An obsolete generation or temporary control-lock contention prevents commit. Dropping the prepared transaction rolls back all those changes together; prior cached frames/state/ledger and the staged rows survive. Contention returns incomplete work so the queue can retry. A SQLite commit failure rolls back and propagates its error. The current generation keeps the control lock through commit: either invalidation wins and publication is abandoned, or the admitted commit completes before invalidation acknowledges. Already committed data is not retroactively removed. SQLite/OS I/O can delay acknowledgment; there is no hard cancellation deadline.

## Scope

This protects the final **sampled-video searchable-cache transaction**. Invisible frame staging and its source-version setup retain their existing behavior and may complete before cancellation is observed; this change does not generation-fence every intermediate write. Sampling, deduplication, inference, model/decoder keys, vector dimensions, thread count and resume rules are unchanged. Video loader/graph-boundary cancellation, direct/batch entry points, People/OCR publication and aggregate resource policy remain separate tasks.

The six new publication tests use generated source bytes and real in-memory SQLite transactions; they do not claim those bytes are a decoded video. The existing optional acceptance test uses a generated three-scene video, real decoding/inference, cancellation and resumption. No personal media is required. App/workflow versions are aligned at 0.56.149; the private shared AI packages stay at 0.1.0. No original-media/XMP write, index migration, Offline modification or model download is introduced.

## Verification

**868 native tests passed, 16 optional tests ignored**, with no failures (53.39 seconds). All six new tests passed: invalidation after transaction preparation, nonblocking refusal under control contention, atomic successful publication, deferred SQLite commit failure with control-lock release, source replacement with preserved size/timestamp, and an empty representative set preserving the previous cache. Existing shared-fence tests cover ordering of invalidation against an admitted commit and poisoned-control refusal.

The existing generated-video inference/resume acceptance passed separately (77.29 seconds). It embeds a generated three-scene video using the real pinned bundle, checks cancellation without searchable partial frames, reloads/resumes the staged work, publishes three 512-value vectors through the current generation fence, clears staging and confirms the generated source fingerprint is unchanged. This does not establish representative retrieval quality, installed throughput or arbitrary-media acceptance.

All six indexing-control frontend tests, TypeScript `--noEmit`, app Clippy on all targets with warnings denied, recursive Rust formatting and Git whitespace checks passed. All 68 original mixed-worktree preservation hashes match and app/workflow versions are aligned. The production frontend build was not repeated because frontend source/IPC shapes did not change.

Workspace evidence: `audit-output/video-publication-native-0.56.149.log`, `video-publication-inference-0.56.149.log`, `video-publication-frontend-0.56.149.log`, `video-publication-typescript-0.56.149.log` and `video-publication-clippy-0.56.149.log`. Builds, generated video/SQLite fixtures and model reads use the existing D: locations.

## Remaining gates

Keep representative 512/768 retrieval quality, aggregate CPU/host-pool policy, remaining admission/publication review, full Windows packaging/resource acceptance and deferred near-V1 hands-on checks open. This is a local checkpoint: no push, PR, remote CI, merge or release.
