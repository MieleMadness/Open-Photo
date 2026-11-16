# Cooperative OCR/People cancellation — local 0.56.153

## Implementation

Background OCR and People workers now pass their current generation fence into checked model loaders and image processing. Device validation precedes model access; a canceled valid constructor stops before model lookup or database creation. Checks bracket full pinned-model verification, environment acquisition and detector/secondary-model construction. A post-load check precedes opening the service database. Partial loading never admits a worker.

Checked processing rejects cancellation before source access, after decoding/before detection, after detection, around every recognition/alignment/embedding operation, and before returning the complete result. Both services use one checked item collector: it checks before an item starts and after its operation returns, drops the current and previously collected values on error, and never starts the next item after invalidation is observed. Skip/filter order and ordinary error propagation are preserved.

The existing background queue still owns admission permits through worker completion and rejects obsolete progress/errors. OCR text/regions and face-cache publication keep their final generation-fenced transactions. No AI control mutex is held across inference, preprocessing or source/model reads.

## Limits and preservation

These are cooperative boundaries, not active ONNX termination. Whole pinned-model hash checks, graph construction, image decoding, preprocessing/alignment, one recognition/embedding operation and source/OS/SQLite calls can finish before cancellation is observed. This does not add bounded-read cancellation inside the OCR/People manifest verifier or establish a hard latency deadline.

Direct/batch operations retain their ordinary wrappers with no-op predicates. They do not acquire a new generation or process-wide admission budget. Detector/recognizer/embedder models, tensor/preprocessing math, normalization, provider/thread policy, keys, serialization, database schemas, reviewed identities and separate grouping operations are unchanged. The shared collector is host control flow, not a second inference implementation.

App/workflow versions advance to 0.56.153; shared AI packages and Gemma's 512-value/one-thread settings remain unchanged. Original media/XMP, prior indexes and Offline are untouched. No model/compiler download, push, PR, remote CI, merge or release is part of this checkpoint.

## Verification

**886 native tests passed, 18 optional tests ignored**, with no failures (55.53 seconds). Model-free tests cover canceled constructor admission before models/databases, invalid-device rejection, cancellation after the first item preventing the next and discarding results, preserved item/skip order and unchanged processing-error propagation.

Each explicit generated-only model probe cancels before secondary-model loading, then invalidates the actual background generation after a real detector call, verifies no per-item work starts, and confirms the sessions work afterward. It also runs the real OCR recognizer or SFace embedder on a generated crop and verifies the generated PNG is unchanged. These blank fixtures do not establish OCR/face accuracy or representative positive-detection quality. Per-item cancellation is separately exercised with deterministic generated items rather than relying on a model to detect a particular fixture.

Both explicit CPU model probes passed: OCR in 1.24 seconds and People in 1.84 seconds. GPU parity was not tested.

All **29 focused People/indexing frontend tests**, TypeScript `--noEmit`, app Clippy on all targets with warnings denied, recursive Rust formatting and Git whitespace checks passed. All 68 original mixed-worktree preservation hashes match; app/workflow versions are aligned. The production frontend build was not repeated because frontend source and IPC contracts did not change.

Workspace evidence: `audit-output/ocr-people-checkpoints-native-final-0.56.153.log`, `ocr-people-checkpoints-ocr-model-0.56.153.log`, `ocr-people-checkpoints-people-model-0.56.153.log`, `ocr-people-checkpoints-frontend-0.56.153.log`, `ocr-people-checkpoints-typescript-0.56.153.log` and `ocr-people-checkpoints-clippy-0.56.153.log`. The initial test compilation log is retained separately; its two checkpoint-name typos were corrected before the passing full run. Builds, generated PNGs and model reads use existing D: locations; no model download or personal-library inference occurred.

## Remaining gates

Review direct/batch admission, aggregate concurrency and host thread-pool settings before Offline native-adapter adoption. Keep encrypted/index-space boundaries, separate People grouping/intermediate video staging review, representative 512/768 retrieval quality, full installed release resource/packaging acceptance and deferred near-V1 hands-on checks open.
