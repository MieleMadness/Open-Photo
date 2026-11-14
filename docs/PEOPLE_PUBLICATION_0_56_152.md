# Generation-fenced background People cache publication — local 0.56.152

## Behavior

Background People indexing now receives the same generation fence as queue progress. Face replacement, face-index state and source-version ledger publication are prepared together, then only the final SQLite commit enters the control fence. A stale generation or control contention refuses publication; dropping the prepared transaction restores prior embeddings, geometry/landmarks, model keys, metadata, state and source ledger. Refusal returns incomplete work, so current queue work stays pending for retry rather than being marked indexed.

Source metadata/content verification remains unchanged and occurs outside the AI control lock. No guard spans decoding, detection, embedding or source hashing. A current generation retains the control guard through commit; invalidation either wins before admission or acknowledges after an admitted commit finishes. SQLite commit failure rolls back and propagates its error. Already committed data is not retroactively removed, and SQLite/OS I/O may delay acknowledgment; there is no hard cancellation deadline.

A valid result with no faces replaces old cached embeddings, records zero faces and advances the source ledger. It does not delete reviewed people or assignments merely because their old face vector is no longer in the current cache.

## Identity and scope

Face indexing and People grouping are separate transactions. This change does not invoke grouping, rewrite names/IDs, or modify `people`/`person_faces`. Tests seed a reviewed identity/assignment and confirm it survives rollback, successful replacement and zero-face publication. This checks stored identity preservation, not whether a later regrouping algorithm will assign changed embeddings to the same person.

Direct/batch face indexing uses the same prepared-result helper with its existing ordinary commit. It is not claimed as generation-fenced. Separate grouping writes are unchanged. Background processing checks cancellation before work and after inference; model loading and individual detection/alignment/embedding operations remain non-preemptive. Aggregate CPU policy and remaining admission/cancellation work stay open.

Models, detection/alignment, embedding values/normalization, serialization, keys, schema and IPC shapes are unchanged. Open Photo app/workflow versions advance to 0.56.152; private shared AI packages and Gemma's 512-value/one-thread settings stay unchanged. No original-media/XMP write, index migration, Offline modification, model download or remote publication is introduced.

## Verification

**881 native tests passed, 16 optional tests ignored**, with no failures (56.73 seconds). All six new real-SQLite/generated-source regressions passed: invalidation after preparation, control contention, atomic multi-face publication, deferred commit failure/control release, source replacement preserving size/timestamp and a valid no-face result. Assertions compare complete embedding/geometry/landmark payloads, state/model keys and source ledger, plus reviewed identity and assignment rows. Existing shared-fence tests cover commit/invalidation ordering and poisoned control; existing face tests retain identity, source, alignment and normalization coverage.

All **29 focused People/indexing frontend tests**, TypeScript `--noEmit`, app Clippy on all targets with warnings denied, recursive Rust formatting and Git whitespace checks passed. All 68 original mixed-worktree preservation hashes match; app/workflow versions are aligned. The production frontend build was not repeated because frontend source and IPC shapes did not change.

Workspace evidence: `audit-output/people-publication-native-0.56.152.log`, `people-publication-frontend-0.56.152.log`, `people-publication-typescript-0.56.152.log` and `people-publication-clippy-0.56.152.log`. Builds and generated source/SQLite fixtures use the existing D: locations.

Inference/model code did not change, so model-backed face acceptance is not repeated for this transaction-only update. Representative face accuracy, remaining direct/grouping/admission review, full Windows packaging/resource acceptance, 512/768 retrieval quality and deferred near-V1 hands-on gates remain open. This is local only: no push, PR, remote CI, merge or release.
