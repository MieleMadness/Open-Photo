# Per-image AI batch admission — local 0.56.156

## Behavior

Semantic-image, OCR and People manual batch workers now participate in the existing shared admission gate. Model verification/session construction and database opening occur under one startup permit. That permit is explicitly released before iterating images. Each image then acquires a fresh permit before source access/current-cache checks and retains it through inference and the existing complete cache transaction. Cache-hit and error/continue paths also release their unit guard before the next image.

Batches use the same non-queued retry lane as background units. They never reserve a FIFO mutex position ahead of a registered workspace search or one-shot/direct foreground request. A registered foreground waiter gets priority when the active startup/image unit completes. Active native work or a transaction is not preempted. No database transaction or prepared statement is held while waiting for the next image's permit; the connections and model sessions themselves remain retained for reuse.

The existing blocking batch worker owns each permit. Dropping its Rust caller does not release an active unit prematurely or cancel the rest of the manual batch. This preserves existing detached-batch completion semantics; it is not a new cancellation-token implementation.

## Preservation and limits

Batch command names, arguments, success/result counts, per-path errors, limits, model keys, math and serialization are unchanged. Invalid devices are rejected before admission/source-policy lookup. Existing initial opt-in/workspace/exclusion validation remains before worker dispatch. It is not redefined as a per-image generation fence or refreshed exclusion policy; those semantics need separate review. Source version capture/verification and ordinary direct/manual cache commits remain unchanged. Background generation-fenced publication is untouched.

Foreground priority is guaranteed only at an observed unit boundary, not during active work. There is no strict fairness/latency guarantee among multiple background/batch workers or under continual foreground traffic. Retained sessions may coexist with another worker's sessions while a batch waits; this does not cap resident memory, ORT thread-pool spinning or all process CPU activity. Status/model inventory, grouping and diagnostics remain outside this inference gate coverage.

App/workflow versions advance to 0.56.156. Private shared AI packages, provider/thread policy, Gemma's 512-value/one-thread settings, reviewed People data, Offline and previous indexes are unchanged. No original-media/XMP write, model download or remote publication is introduced. Local native checks retain `CARGO_INCREMENTAL=0`.

## Verification

**894 native tests passed, 19 optional tests ignored**, with no failures (71.47 seconds). The synchronized worker test passed using the real shared gate and SQLite transactions: it holds startup, registers foreground work, checks that image one cannot start first, then registers another foreground request during image one and verifies image two waits until that request releases admission. Both image transactions must commit successfully. No timing-based sleeps or model fixtures determine the ordering.

A second test drops the blocking task's caller after batch-unit acquisition and verifies the active permit remains owned until the worker is released. The command-validation test covers all three batch entry points rejecting invalid device preferences while the global gate is held. Existing tests cover FIFO, background priority, source/publication correctness, direct-worker errors and panic cleanup.

Both new scheduling tests and the expanded batch validation checks passed. All **38 focused frontend tests** across AI dashboard/settings, People/indexing and unified search passed, along with TypeScript `--noEmit`, app Clippy on all targets with warnings denied, recursive Rust formatting, version alignment and Git whitespace checks. All 68 original mixed-worktree preservation hashes match. Incremental caching remained disabled with zero incremental files generated. The production frontend build was not repeated because frontend source and IPC contracts did not change.

Workspace evidence: `audit-output/batch-ai-admission-native-0.56.156.log`, `batch-ai-admission-frontend-0.56.156.log`, `batch-ai-admission-typescript-0.56.156.log` and `batch-ai-admission-clippy-0.56.156.log`. Builds and generated SQLite/source fixtures use the existing D: locations.

Inference and batch result processing are unchanged, so model-backed inference acceptance is not repeated for this scheduling-only update. Tests use generated inputs/in-memory databases; no personal library or application-data cache is populated. Representative 512/768 quality, GPU parity, aggregate resource policy, full installed packaging/resource acceptance and deferred near-V1 hands-on gates remain open. This is local only: no push, PR, remote CI, merge or release.
