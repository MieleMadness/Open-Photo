# Foreground Gemma search checkpoints — local 0.56.148

## Behavior

Workspace semantic search now passes its existing request-ID/serial cancellation predicate through Open Photo's text adapter into shared native query-only loading and inference. Validation still precedes model access; a valid canceled request stops before model-directory lookup. Full pinned verification remains mandatory for every admitted session, with checks around bounded reads and between loading stages. Query-only sessions do not load the vision graph.

The shared query checks immediately before inference and after the graph returns. Cancellation after an active graph finishes discards its pending vector. Search also checks before semantic inference and before opening the photo/video semantic provider. Explicit cancellation, a replacement request, and replacement using the same ID with a new serial all invalidate the old request. Current queries retain token counts, vectors and model keys.

If cancellation is observed after semantic processing, search now returns the existing empty canceled response before its final exclusions query. The final response check remains in place for cancellation during that query/filtering. Existing per-window/shared permits remain owned by the blocking worker until it returns; no cancellation callback releases them early. Request locks are held only for the predicate, not model execution or index scans.

## Scope and limits

Checks are cooperative: active ONNX operators, tokenizer work, model graph loading and provider setup/SQLite work are not forcibly interrupted. Cancellation can race with a stage's last check; providers retain their existing row-level checks and the response retains its final stale-result check. This change does not promise an immediate pause deadline or process-wide CPU cap.

Direct text inference still uses the same adapter with a no-op predicate, preserving its IPC contract and behavior. Direct image/batch, sampled-video and People/OCR admission/publication need separate review. Background-photo generation callbacks and final transactional publication fencing remain intact. The shared packages stay at private 0.1.0; only Open Photo advances to 0.56.148. CPU inference stays at one thread, with the same normalized 512-value space and decoder/model keys.

No original-media/XMP write, cache migration, Offline modification, new model download or remote publication is part of this checkpoint. Installed-app testing remains deferred until near V1; representative 512/768 quality, aggregate thread/resource policy and full release acceptance remain open.

## Verification

**862 native tests passed, 16 optional tests ignored**, with no failures (58.95 seconds). Model-free tests cover early cancellation with unchanged validation, cancellation/replacement before semantic lookup (including the same request ID with a new serial), current-query lookup and inference-error propagation.

The explicit generated-text probe passed separately (36.30 seconds). Cancellation during artifact verification prevented runtime initialization; cancellation after an actual query graph discarded its completed vector. A subsequent current query passed with no vision loading, the same model key and 512 values. Its maximum serialized-reference component difference was approximately 2.78e-17, below the 1e-7 threshold. This proves behavior preservation for a synthetic fixture, not representative retrieval quality or installed resource acceptance.

All **19 frontend tests** across unified search and indexing controls passed, along with TypeScript `--noEmit`, app Clippy on all targets with warnings denied, recursive Rust formatting, aligned app/workflow versions and Git whitespace checks. The production frontend build was not repeated because frontend source/IPC shapes did not change. All 68 original mixed-worktree preservation hashes match; no personal-library inference or new model download occurred.

Workspace evidence: `audit-output/gemma-search-native-0.56.148.log`, `gemma-search-inference-0.56.148.log`, `gemma-search-frontend-0.56.148.log`, `gemma-search-typescript-0.56.148.log` and `gemma-search-clippy-0.56.148.log`. The generated-text acceptance report remains in the existing D: Gemma evaluation directory at `results-v1/windows-gemma-search-v1.json`. This checkpoint is local only: no push, PR, remote CI, merge or release.
