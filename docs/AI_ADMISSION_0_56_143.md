# Cancel-aware workspace AI admission — local 0.56.143

The CPU experiment found a faster four-thread Gemma candidate, but admission and cancellation safeguards are needed before changing its shipping policy. This focused checkpoint improves the existing workspace-search/background-index gate. Gemma remains at one intra-op thread. No model, vector space, database or public command shape changes.

## Behavior

Previously, background indexing checked the search-waiter counter and then blocked in the mutex FIFO queue. A search registering after that check could be forced behind the already queued background unit. Canceled searches could also remain queued for their per-window or shared inference mutex until the current work released it.

Background work now uses cancellation-aware retries without reserving a FIFO position. It checks foreground registration before attempting acquisition and again while holding the candidate permit. Once granted, an active unit is not preempted; a search registering afterward waits for that unit to finish. Registered foreground waiters retain FIFO order across cancellation polling timeouts because the underlying lock future is kept alive.

Searches register at the shared gate before waiting for their per-window scope. This prevents a background unit from slipping through the previous search's final shared-to-window permit handoff. Cancellation or request replacement is observed while waiting for either permit and after acquisition, returning the existing canceled response without invoking providers. Dropping a waiting future releases its priority token and queue position. Background generation changes can likewise abandon admission while another unit still owns the slot.

Both acquired permits are moved into the blocking search worker and retained through its completion. Canceling the caller does not release a permit while detached native work still owns it. Current generation/source/publication checks remain unchanged.

The 25 ms interval is a polling choice, **not a cancellation latency guarantee**: executor progress and cancellation-state locks can delay observation. The gate applies to the audited workspace search and background index paths. It does not establish a process-wide CPU budget across direct inference/diagnostic commands.

## Verification

Seven isolated gate tests exercise background-first contention with later search priority, foreground cancellation without releasing the active owner, dropped waiters, background cancellation while occupied, cancellation as a mutex becomes available, FIFO preservation across reverse-order timeout polling, and shared registration before a blocked per-window scope. Real Tokio mutexes/timers and thread/channel synchronization are used; no models or personal media are required for these tests.

Targeted frontend tests cover unified search, late-response rejection, AI-disabled behavior and indexing controls. Native regression and warnings-denied lint results are recorded with the final checkpoint. App, lockfile, Tauri and workflow naming are aligned at 0.56.143. All builds/temporary artifacts use the existing D: development locations.

Final local results: **850 native tests passed, 13 ignored**, no failures (58.23 seconds), including all seven gate tests. The final targeted gate run separately passed all seven (a subset of the full suite, not additional tests). **19 frontend tests passed** across unified search and indexing controls. TypeScript `--noEmit`, Clippy on all targets with warnings denied, recursive Rust formatting, version alignment and Git whitespace checks passed. The installed Tauri dependency's default runtime uses `TokioRuntime::new`; the explicit Tokio time feature supports the admission polling timers. Frontend source/response shapes were unchanged, so the production frontend build was not repeated.

Workspace evidence: `audit-output/ai-admission-targeted-final-0.56.143.log`, `ai-admission-native-final-0.56.143.log`, `ai-admission-frontend-0.56.143.log` and `ai-admission-clippy-final-0.56.143.log`. Earlier pre-ordering-check logs remain separate. All 68 original mixed-worktree preservation hashes were unchanged. No new model download or real-library inference was needed for this scheduling change.

## Remaining gates

This change does not interrupt an already executing ONNX operator, discard every stale background cache write, or prove complete native-work ownership. In-flight Gemma/video/People/OCR cancellation/publication, other inference entry points, CPU pool spinning, aggregate foreground/background budgets and worker lifetimes still require review before adopting the faster thread policy. Original media/XMP, the previous OpenCLIP database and archived experiment remain untouched. Recycling/undo remain gated as before.

Representative release quality/resource, Gemma GPU parity, installed offline acceptance and authorized exact-head integration CI remain separate gates. Installed application testing stays deferred until near V1. This checkpoint is local: no push, PR, remote CI or merge.
