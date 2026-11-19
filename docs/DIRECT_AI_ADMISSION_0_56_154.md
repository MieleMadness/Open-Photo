# One-shot AI command admission — local 0.56.154

## Behavior

`ai_run_semantic_text`, `ai_run_semantic_image`, `ai_ocr_photo` and `ai_detect_faces` now use the existing shared foreground queue. Previously those one-shot commands could start model sessions/inference alongside an admitted workspace search or background unit. Each now validates cheap input/device constraints before queueing, waits asynchronously, then runs model/source/native work on a blocking worker while owning the shared permit.

Workspace searches and one-shot requests share FIFO foreground admission. Foreground registrations still take priority over the next background unit; active work remains non-preemptive. A queued Rust future can be dropped without starting inference or retaining priority. After a blocking worker starts, dropping its Rust caller does not release the permit early: the worker owns it until completion, error or unwind. Worker join failures become command errors, and later requests can still acquire admission.

Only command entry points acquire this new admission. Internal inference helpers stay ungated, allowing already-admitted search/background code to call them without recursively acquiring the same mutex. Existing per-window search permits, generation callbacks and final publication fences remain intact.

## Scope and contracts

The four Rust command functions are now async, while Tauri command names, arguments, success payloads and frontend promise-based invocation stay unchanged. No active command cancellation token is added, and dropping a JavaScript promise is not claimed to cancel native execution. Session/provider/thread/model policies, decoding, normalization, model/decoder keys and source checks are unchanged. These one-shot operations do not publish cache rows or modify media/XMP.

Batch index commands, direct embedding-index commands, legacy direct semantic search, People grouping and diagnostics remain outside this new entry-point coverage. Therefore this is not a process-wide CPU/memory budget. Batch fairness and aggregate host thread-pool behavior still require review; a single acquired unit can delay later foreground work. No faster Gemma thread policy is adopted.

App/workflow versions advance to 0.56.154; private shared AI packages remain 0.1.0. Gemma vectors remain 512 values with one intra-op thread. Offline, previous indexes and reviewed People data are unchanged. No model download or remote publication occurs.

## Local storage policy

Following the authorized cleanup, the workspace-local `audit-tools/native-env.ps1` sets `CARGO_INCREMENTAL=0` for local native validation. This keeps incremental state from accumulating across checkpoints while retaining compiled dependency output. That helper is outside the source checkout and is not published. It changes local build caching, not shipping inference behavior or CI configuration.

## Verification

**891 native tests passed, 19 optional tests ignored**, with no failures (59.55 seconds). The five new model-free tests passed: dropped queued requests, permit retention after an active caller is dropped, shared FIFO with search, success/error/panic release and invalid commands failing before a held gate. Real mutexes, futures and thread/channel synchronization are used; active worker ownership is checked without timing-based sleeps.

The explicit CPU probe calls all four real async command entry points using generated PNG/text fixtures and the already pinned bundle. It checks semantic dimensions/model compatibility, OCR/face payload structure and source preservation. It does not establish OCR/face/retrieval accuracy or installed resource acceptance.

The explicit CPU probe passed separately in 48.83 seconds, including all four command results and unchanged generated source bytes.

All **38 focused frontend tests** across AI dashboard/settings, People/indexing and unified search passed, along with TypeScript `--noEmit`, app Clippy on all targets with warnings denied, recursive Rust formatting and Git whitespace checks. All 68 original mixed-worktree preservation hashes match; versions are aligned. The production frontend build was not repeated because frontend source/IPC contracts did not change. Local checks left only an empty incremental directory: zero incremental files.

Workspace evidence: `audit-output/direct-ai-admission-native-0.56.154.log`, `direct-ai-admission-model-0.56.154.log`, `direct-ai-admission-frontend-0.56.154.log`, `direct-ai-admission-typescript-0.56.154.log` and `direct-ai-admission-clippy-0.56.154.log`. Builds and generated fixtures use the existing D: locations; no model download or personal-library inference occurred.

Representative 512/768 quality, GPU parity, aggregate resource policy, full Windows packaging and deferred near-V1 hands-on acceptance remain open. This checkpoint is local only: no push, PR, remote CI, merge or release.
