# Manual AI batch cancellation for local 0.56.161

Semantic, OCR and People batch commands share the same cancellation lifecycle. They continue to validate the device, workspace, source paths and folder exclusions and to use the existing retained-model and inference gates.

## Command contract

1. Call `start_manual_ai_batch` to reserve a single-use job ID. A reservation expires after 30 seconds if the batch command has yet to claim it. Up to 32 reservations or tracked workers can coexist.
2. Pass `jobId` to `ai_index_semantic_batch`, `ai_index_ocr_batch` or `ai_index_faces_batch` with the existing arguments. Existing calls may omit `jobId`.
3. Call `cancel_manual_ai_batch` with that `jobId`. It returns whether the ID was present. A cancelled reservation cannot be claimed. A started batch reports `cancelled` as the number of images it did not admit, alongside the usual indexed, skipped and failed counts.

Cancellation is checked while waiting for model residency, while waiting for startup inference admission and between images. The worker keeps its guards through an already-admitted startup or image unit. An admitted image can finish its source-checked transaction, and previously committed rows remain available. Workers release the job ID after their sessions and permits drop. No production frontend currently calls these manual batch commands.

## Verification

The full local native suite passed **907 tests**, with 19 optional tests ignored. Five new regressions cover reservation expiry and single use, wait cancellation under both gates, worker lease cleanup, and preservation of existing and in-flight SQLite commits. All-targets Clippy with warnings denied, Rust formatting and `git diff --check` passed. All 68 original mixed-worktree file hashes matched the preservation manifest.

Native test and Clippy logs are in the workspace's `audit-output/ai-batch-cancellation-native-0.56.161.log` and `audit-output/ai-batch-cancellation-clippy-0.56.161.log`. This checkpoint used a local branch and no remote CI.

Item 6 covers refreshing the workspace, AI opt-in and exclusion policy after a batch has waited. Item 7 covers publication fencing. Installed Windows acceptance remains pending.
