# Generation-fenced Gemma image publication — local 0.56.144

Previously, the background queue rejected stale job-progress updates after pause, exclusion or configuration changes, but the Gemma photo worker could already have committed its embedding. This checkpoint binds its final SQLite publication to the same `AiIndexState` generation used by those controls. Gemma execution remains CPU/one-thread, with unchanged model/input/vector keys and databases.

## Commit boundary

Embedding insertion and source-version publication are prepared in one SQLite transaction using the existing source verification. No AI control mutex is held during inference or source hashing. A generation fence then attempts the control lock without blocking. A changed generation, temporary control contention or poisoned control prevents publication; dropping the prepared transaction rolls back both embedding and ledger changes.

If the generation is current and control is available, the guard remains held through the final SQLite commit. Pause/exclusion/configuration changes use that same mutex: either invalidation wins and the result is discarded, or the commit finishes before the generation change acknowledges. An already admitted commit is not retroactively removed. SQLite/OS I/O can delay acknowledgment; this is not a hard cancellation deadline.

Using a nonblocking final lock avoids adding an unbounded control-lock wait after source verification. On temporary contention, the semantic unit remains pending and may recompute on retry; this favors safe publication over retaining an unverified prepared result. Control is never acquired while waiting through model execution or source hashing. Existing source-version verification/rollback behavior is retained, not replaced with timestamps alone.

The queue also generation-fences its `running` update after model/session construction, so a generation change during construction cannot start that obsolete job. Background workers check cancellation before processing and after inference. Queue completion retains its existing generation checks. The admitted workspace inference permit remains owned through the worker's source and publication work.

## Scope

The new cache commit fence covers **background Gemma photo embeddings**. Direct image/batch commands still use their existing unfenced transaction path. Sampled-video, People and OCR internal cache publication still need equivalent review; their queue progress checks are not claimed as cache-publication protection. Running ONNX operators and long source reads remain non-preemptive in this checkpoint. No model download or personal-library inference is needed for its validation.

The previous OpenCLIP cache, original media/XMP and archived experiment remain untouched. No cleanup/recycling gate changes. Shipping Gemma remains at one thread pending aggregate CPU/pool/ownership policy and active-work cancellation checks.

## Verification

New tests use real SQLite transactions, generated source files and thread/channel synchronization. They check stale/busy generations without executing publication; ordering between an admitted commit and generation invalidation; failure/poison handling; old-vector/old-ledger preservation when a distinct new source version is canceled after preparation; atomic successful publication of the new vector/version; rollback after a deferred SQLite constraint fails at commit; and rejection of a source replacement with a preserved timestamp.

App, lockfile, Tauri and workflow naming are aligned at 0.56.144. Builds and generated fixtures use the existing D: locations. This checkpoint is local: no push, PR, remote CI, merge or installed-app acceptance. Representative quality/resource, GPU parity and near-V1 Windows installer/offline acceptance remain required.

Local results: **857 native tests passed, 13 ignored**, no failures (56.12 seconds), including all seven new fence/transaction tests. The targeted publication subset separately passed 32 tests, with one explicit acceptance test ignored; it is a subset, not additional coverage counts. **Six indexing-control frontend tests passed**. TypeScript `--noEmit`, Clippy on all targets with warnings denied, recursive Rust formatting, version alignment and Git whitespace checks passed. All 68 original mixed-worktree preservation hashes remained unchanged. The production frontend build was not repeated because frontend source/IPC shapes did not change.

Workspace evidence: `audit-output/gemma-publication-targeted-0.56.144.log`, `gemma-publication-native-0.56.144.log`, `gemma-publication-frontend-0.56.144.log` and `gemma-publication-clippy-0.56.144.log`. Generated files stayed in the selected D: build/temp locations; no real library, media/XMP write or model download was used.
