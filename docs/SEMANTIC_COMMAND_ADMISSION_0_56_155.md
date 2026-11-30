# Direct semantic command admission — local 0.56.155

## Change

`ai_index_semantic_image`, `ai_find_similar_by_photo` and `ai_search_semantic_text` now enter the same foreground queue as workspace search and the four previously admitted one-shot inference commands. Each Rust command is async and dispatches its complete previous implementation to the existing admitted blocking-worker helper. Internal implementations remain ungated so already-admitted code need not acquire the same mutex recursively.

Cheap query/device validation precedes admission where applicable. Once admitted, source access, current workspace/exclusion checks, model validation/inference, cache reads/ranking and any direct cache transaction run while the worker owns the slot. Dropping a queued future removes its registration without starting that work. Dropping an active caller does not release admission before its worker exits. Foreground FIFO/background priority behavior is inherited from the existing gate.

The single-image operation retains its source-version capture/verification and ordinary atomic cache publication. Admission ownership spans that final commit; this is resource serialization, not a new generation fence. Direct/manual operations remain independent of background pause/exclusion generation semantics. Existing background photo/video/OCR/People cache fences are unchanged.

## Scope and preservation

Tauri command names, arguments and success payloads are unchanged; frontend invocation was already promise-based. Vector math, ranking/sort/limit behavior, model keys, decoding, database schemas and source/exclusion policy remain in their previous blocking implementations. Workspace/exclusion checks execute inside the admitted job rather than before waiting. No new native cancellation token is added, and active graph/SQLite/OS work remains non-preemptive.

Batch indexing, status/model-inventory operations, People grouping and diagnostics remain outside this new coverage. This is not an all-entry-point CPU or memory budget. A slow admitted scan/commit can delay later foreground work; batch fairness and aggregate thread/session policy still need review.

App/workflow versions advance to 0.56.155. Private shared AI packages, Gemma's 512-value space/one-thread setting, reviewed People data, Offline and prior indexes are unchanged. No original-media/XMP write, new model download, push, PR, remote CI, merge or release is included. Local native validation retains `CARGO_INCREMENTAL=0` from the storage cleanup follow-up.

## Verification

**892 native tests passed, 19 optional tests ignored**, with no failures (58.88 seconds), after the bounded cache repair below. The expanded public-command regression holds the real global gate, checks invalid input/device rejection without model access, then polls and drops all three valid queued commands while the gate is occupied. No personal workspace/database setup or inference is required for those queued-path checks. The existing blocking helper's input-validation regression remains in place.

The first native build stopped on an ONNX Runtime artifact-format error (`ort_sys` required in rlib form). Only `ort-sys` generated Cargo artifacts were cleaned inside the verified D: build target (86 files, 737.9 MiB), then the same pinned dependency was rebuilt offline. Source, models, dependency versions and unrelated caches were not changed. The initial build log and bounded cache-repair log are retained separately from final verification.

A new real in-memory SQLite/channel test pauses an admitted worker with a prepared update, verifies another owner cannot acquire the slot, then commits and verifies both the persisted value and subsequent admission. Existing tests cover dropped active callers, FIFO, queued-drop cleanup and failure/panic release. Existing source-version/publication/ranking tests retain cache correctness coverage.

All **38 focused frontend tests** across AI dashboard/settings, People/indexing and unified search passed, along with TypeScript `--noEmit`, app Clippy on all targets with warnings denied, recursive Rust formatting and Git whitespace checks. All 68 original mixed-worktree preservation hashes match and versions are aligned. The frontend production build was not repeated because frontend source and IPC contracts did not change. Incremental compilation remained disabled, with no incremental cache files generated.

Workspace evidence: `audit-output/semantic-command-admission-native-final-0.56.155.log`, `semantic-command-admission-cache-repair-0.56.155.log`, `semantic-command-admission-frontend-0.56.155.log`, `semantic-command-admission-typescript-0.56.155.log` and `semantic-command-admission-clippy-0.56.155.log`. The initial native failure log remains separate. Builds and generated fixtures use existing D: locations.

Inference and query algorithms were moved unchanged, so model-backed inference acceptance is not repeated for this admission-only update. No active library or application-data cache is populated by validation. Representative 512/768 quality, GPU parity, aggregate resource policy, installed packaging/resource acceptance and deferred near-V1 hands-on gates remain open.
