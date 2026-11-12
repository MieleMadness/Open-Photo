# Background Gemma generation checkpoints — local 0.56.147

## Behavior

Background photo indexing now passes the current `AiIndexState` generation through Open Photo's adapter into the shared native Gemma loader and image encoder. The worker checks before model-directory lookup and after loading, before opening its embedding database. The shared loader checks around bounded artifact reads and between environment/text/vision/tokenizer loading stages. Every admitted session still performs the complete pinned verification; cancellation never turns a partial check into a usable session.

Processing retains source capture, metadata verification and current-cache checks. The checked image path validates cancellation before source access, around decoding, before RGB conversion/preprocessing and between vision/text graph stages. Pause, exclusions or configuration changes invalidate the same generation. Cancellation after vision discards features and skips the text graph; cancellation after the text stage discards the pending vector. The existing outer queue checks prevent obsolete errors or completion from updating the new generation's progress.

No control mutex is held across decoding, hashing or model execution. The existing generation-fenced final SQLite transaction remains the publication authority; these earlier checks save unnecessary work and do not replace it. The admitted inference permit remains held until the worker returns.

## Scope and limits

This change covers background **photo semantic indexing**, including its session construction. Direct image/batch operations, foreground query, sampled video, People and OCR keep their existing paths. Running ONNX calls, decoder calls and source hashing are not interrupted; checks occur at cooperative boundaries. This is not a hard pause deadline or an aggregate CPU policy. No model/session pooling or thread-count change is introduced.

The shared packages remain at private version 0.1.0 with unchanged APIs and numeric code. Open Photo app/workflow versions advance to 0.56.147. Shipping CPU inference remains one thread and normalized vectors remain 512 values under the same model/decoder key. No model download, original-media/XMP write, cache migration, Offline modification, remote publication or installed-app acceptance is part of this checkpoint.

## Verification

**859 native tests passed, 15 optional tests ignored**, with no failures (58.29 seconds). The model-free regressions exercise canceled background-worker/session admission before model lookup or database opening and retain invalid-device rejection. The explicit generated-only probe then passed separately (43.60 seconds): it invalidates the actual host generation during artifact reading and after vision, verifies that environment/text stages are skipped where appropriate, refuses obsolete publication, checks cancellation before decoding and then reuses the session against the previous red-image vector reference. Maximum serialized-reference component difference was approximately 1.39e-17, below the probe threshold of 1e-7; dimensions and model key match.

All six indexing-control frontend tests, TypeScript `--noEmit`, app Clippy on all targets with warnings denied, recursive Rust formatting, version alignment and Git whitespace checks passed. All 68 original mixed-worktree preservation hashes match. No frontend source or IPC contract changed, so the production frontend build was not repeated. No personal-library inference or model download was used.

Workspace evidence: `audit-output/gemma-generation-native-0.56.147.log`, `gemma-generation-inference-0.56.147.log`, `gemma-generation-frontend-0.56.147.log`, `gemma-generation-typescript-0.56.147.log` and `gemma-generation-clippy-0.56.147.log`. The generated-only acceptance report is in the existing D: Gemma evaluation directory at `results-v1/windows-gemma-generation-v1.json`; model and build locations remain on D:. This is a local checkpoint: no push, PR, remote CI, merge or release.

## Next

Wire foreground query/other relevant admission tokens into the shared checked API, then settle aggregate concurrency and host thread-pool behavior before Offline adapter adoption. Preserve encrypted/index-space boundaries during that separate integration. Representative 512/768 retrieval quality, remaining publication fences, full Windows packaging/resource acceptance and deferred near-V1 hands-on checks stay open.
