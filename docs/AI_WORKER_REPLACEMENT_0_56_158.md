# AI worker ownership and replacement — local 0.56.158

## Checklist 1 of 20: ownership audit complete

Inspection of the actual local 0.56.157 source established these lifetimes:

| Owner | Resources and lifetime | Outstanding boundary |
| --- | --- | --- |
| `ai_runtime::environment` | One process-retained ORT environment via `OnceLock`; no global thread pool configured | Environment reuse does not cap sessions or process memory |
| `ai_index::run` | One retained worker enum: photo/video Gemma or the OCR/People pair; reused across units and released on generation change/exit | It remains resident while foreground work is admitted |
| `ai_embeddings` / `ai_ocr` / `ai_faces` manual batches | Each admitted startup creates its own session or pair; retained across images while per-image permits yield | Multiple waiting batch owners can retain resources; no aggregate session-count cap |
| Foreground image/text/OCR/People commands | Local sessions owned by admitted blocking work; dropped on completion/error | Can coexist in memory with retained background/batch sessions despite serialized inference |
| `video_semantic::IndexWorker` | Gemma session plus database and current sampled-video plan | Intermediate staging and retained plan ownership remain separate gates |
| Shared native `Session` | Text graph, optional vision graph and tokenizer; ordinary Rust ownership releases fields | Graph/provider allocators may retain process resources after a session drops |

The transition `worker = Some(Worker::new(...)?)` evaluates the replacement before assigning/dropping the previous worker. That creates avoidable overlap between old/new background service allocations. On replacement failure, the previous worker remains until `run` exits. The shared gate serializes active audited work, but does not prevent these retained allocations. No physical-memory measurements or installed resource acceptance are claimed by this source audit.

## Checklist 2 of 20: release before replacement complete

The coordinator now calls `replace_worker`, which takes and drops the old worker before invoking the new service loader. Failure or cooperative cancellation leaves the slot empty and preserves the original error. The service label changes only after successful creation. Same-service reuse and generation-change disposal remain unchanged. Replacement stays inside the existing background admission permit; no source read, inference or cache/publication check is moved outside its protected scope.

Two ownership regressions use resources with observable destructors: successful replacement must release the old owner before any new allocation; generation cancellation after partial allocation must release both old/partial owners, leave an empty slot and allow a subsequent fresh load. They require no model download, private files or inference.

This removes overlap for a single background service transition. It does not bound concurrent retained owners across foreground/manual/background paths, guarantee an immediate resident-memory reduction, cap provider-owned caches, or change thread counts/model math. Those are checklist items 3–4. Item 2 does not require repeating vector parity because no inference, model contract or builder settings changed; the preceding 0.56.157 exact parity evidence remains scoped to that checkpoint.

## Checklist 3 of 20: design review started, implementation pending

A session-count limit must account for an entire service group (Gemma text/vision or OCR/People pairs), not treat every graph as an interchangeable owner. All three manual-batch entry points, the retained background worker, foreground query/image paths and video workers must participate. The retained ORT environment is not a session lease.

Admission and residency need an explicit acquisition order. In particular, foreground work must not hold the inference permit while waiting for a residency lease owned by a background/manual worker that can release it only after acquiring that same permit. Reject designs that introduce this wait cycle. Tests must cover a waiting foreground query, a retained batch, cancellation during loading, partial construction failure and detached blocking ownership. Paused/replaced generations must release resources without discarding committed cache data or reviewed identities.

The next implementation decision is whether retained workers should yield/drop and reload under pressure or share an app-owned session broker. A graph-count bound will not be labeled a byte-level memory cap; representative measurements are still needed. No new residency policy is implemented in 0.56.158.

## Verification

The native suite passed **896 tests with 19 optional tests ignored**, zero failures, in 87.10 seconds, including both new worker-lifetime regressions. All 68 original mixed-worktree preservation hashes match and app/workflow versions are aligned. All-targets Clippy passed with warnings denied; Rust formatting and `git diff --check` passed. The shared build target contains zero incremental-cache files.

Evidence is recorded in workspace `audit-output/ai-worker-replacement-native-0.56.158.log` and `audit-output/ai-worker-replacement-clippy-0.56.158.log`. No frontend source or IPC shape changed, so frontend/model suites were not repeated. No remote publication or CI is requested.
