# Generation-fenced background OCR publication — local 0.56.151

## Behavior

Previously the queue rejected obsolete OCR progress after pause/exclusion/configuration changes, but the OCR worker could already have committed its cache result. The background worker now receives the same indexing `GenerationFence` and returns a completion boolean. Current cached work returns complete; refused final publication returns incomplete, leaving the job pending for retry rather than indexed.

The existing OCR upsert and source-version ledger write are prepared in one transaction. Text, region JSON, modified time and detector/recognizer keys move together. Source verification still occurs inside preparation, before acquiring the AI control lock. Only the final SQLite commit belongs to the generation fence; no guard is held during OCR execution, serialization or source hashing.

An obsolete generation or temporary control contention refuses commit, so dropping the transaction restores all previous OCR fields and its source-version ledger. A failed SQLite commit likewise rolls back and returns its error. If the generation is current, the control guard remains held through commit: invalidation either wins before admission or acknowledges after an admitted commit completes. Existing committed cache data is not removed retroactively. SQLite/OS I/O can delay acknowledgment; this is not a hard cancellation deadline.

A valid result containing no recognized regions still commits empty text/region JSON with the new source identity. It must clear stale recognized text, rather than be treated as an indexing failure.

## Scope and preservation

The shared prepared-result helper serves both paths: background indexing uses its fenced commit; existing direct/batch OCR uses its ordinary commit. Direct/batch publication is not claimed as generation-fenced. Models, decoding, detection/recognition, text joining, JSON serialization, keys, database schema and IPC contracts are unchanged.

Background processing checks cancellation before work and after OCR inference, but constructor/model loading and individual OCR graph/region work remain non-preemptive. This checkpoint does not add per-region active-work cancellation or an aggregate CPU policy. People publication remains the next analogous gap.

Open Photo app/workflow versions advance to 0.56.151. Shared AI packages and Gemma's 512-value/one-thread settings remain unchanged. No original-media/XMP write, prior-index migration, Offline modification, model download, push, PR, remote CI, merge or release is included.

## Verification

**875 native tests passed, 16 optional tests ignored**, with no failures (50.05 seconds). All six new generated-source/real-SQLite regressions passed: invalidation after preparation, control contention, atomic successful publication, deferred commit failure with control-lock release, source replacement with preserved size/timestamp, and successful publication of an empty OCR result. Rollback assertions check recognized text, region JSON, model keys, metadata and source ledger together. Existing shared-fence tests cover commit/invalidation ordering and poisoned-control refusal; existing OCR tests cover the ordinary direct/batch helper's source checks and serialization.

All six indexing-control frontend tests, TypeScript `--noEmit`, app Clippy on all targets with warnings denied, recursive Rust formatting, version alignment and Git whitespace checks passed. All 68 original mixed-worktree preservation hashes match. The production frontend build was not repeated because frontend source and IPC contracts did not change.

Workspace evidence: `audit-output/ocr-publication-native-0.56.151.log`, `ocr-publication-frontend-0.56.151.log`, `ocr-publication-typescript-0.56.151.log` and `ocr-publication-clippy-0.56.151.log`. Builds and generated source/SQLite fixtures use the existing D: locations.

Inference/model code did not change, so model-backed OCR acceptance is not repeated for this transaction-only change. Representative OCR accuracy, installed resource/packaging acceptance, remaining admission/publication review and deferred near-V1 hands-on gates remain open.
