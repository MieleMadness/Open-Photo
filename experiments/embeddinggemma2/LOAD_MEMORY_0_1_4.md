# Loading-memory diagnosis — evaluator 0.1.4

## What the controls established

On November 11, 2026 two fresh-process controls used the existing pinned model/runtime with two load/dispose cycles and **zero encodes**. Both used Node v24.22.1 with laboratory explicit GC. No weights were downloaded and no personal media was accessed. Exact generated fixtures and the initial reference index were checked before loading; corpus/PNG/XMP hashes remained unchanged and the bundle was reverified afterward.

The first control reproduced growing immediate post-GC samples without inference: RSS 308,838,400 then 739,893,248 bytes; tracked ArrayBuffers 8,605,715 then 387,665,939 bytes. This establishes that inference is not required for the observed behavior. It does not identify every retained allocation.

A second control added a bounded one-second idle interval after each cycle, then another pair of explicit GC/event-loop turns. Decimal MB below are rounded process samples, not OS peak/private memory:

| Stage | Load cycle 1 | Load cycle 2 |
| --- | ---: | ---: |
| Immediate post-GC RSS | 309.2 MB | 348.5 MB |
| RSS after one-second settling | 620.7 MB | 658.9 MB |
| RSS after settled GC | 295.3 MB | 331.4 MB |
| Tracked ArrayBuffers after settling | 314.1 MB | 314.1 MB |
| Tracked ArrayBuffers after settled GC | 0.217 MB | 0.217 MB |

Most tracked buffers were therefore collectible after background work settled. Earlier immediate post-disposal/GC samples in 0.1.2/0.1.3 were not steady-state retention measurements. This qualifies those reports; it does not invalidate their exact observations or prove a permanent leak. Settled RSS still differed by about 36.1 MB between cycles, so allocator/runtime retention, longer lifetimes and memory budgets remain unresolved. Laboratory GC is not normal app behavior.

## Reproduced mechanism

Inspection of the pinned dependency found that `FileResponse` immediately creates a Node read stream and enqueues every data chunk into a Web ReadableStream. Its constructor does not wait for a consumer or apply queue backpressure. The local model loader can then return the file path without consuming or canceling that response body. The installed CJS bundle contains the same eager stream construction.

A separate source-level probe verified FileResponse SHA-256 `3552856187db8e11f687aafc69ddc570c1edb3283abfcd1addeb8ed1ebc7e073`, generated an 8,388,608-byte zero-filled file and constructed two responses. Both read to EOF: 16,777,216 bytes were read with **zero acquired stream readers**. The probe then canceled the queues and restored its own temporary stream instrumentation. Installed runtime source hashes remained unchanged.

This demonstrates unnecessary eager reads and queueing in that pinned wrapper. Together with the load-only/timing controls, it provides a concrete remediation target. It does not attribute all RSS or every buffer in model loading to this mechanism. No dependency patch, runtime upgrade or unsupported internal monkey patch was installed.

## Tooling and verification

- 32 local tests pass, including load-only option isolation, duplicate/invalid modes, pass/count bounds and the bounded settling interval.
- All seven implementation modules pass syntax checks. No encoder/model-space settings changed; no new inference-quality result is claimed this checkpoint.
- Schema 3 controls explicitly record `inferenceValidated: false`, zero passes, empty dimension reports and null vector-drift fields, preventing a no-inference run from being presented as successful retrieval validation.
- Fresh output paths, generated-only probes and existing source/XMP/no-overwrite safeguards remain enforced.

Workspace logs: `audit-output/gemma-evaluator-tests-v5.log`, `gemma-load-only-v5.log`, `gemma-load-only-settled-v5.log` and `gemma-file-response-probe-v5.log`. D: evidence under the Gemma generated root: `results-v1/load-only-v5.json`, `results-v1/load-only-settled-v5.json` and `file-response-probe-v5/report.json`. The retained probe binary occupies 8 MiB. See [commands](RUNNING.md).

## Next priorities

1. Create a separate, hash-verified runtime candidate that cancels unused local response bodies before returning file paths (or makes streams lazy). Preserve the original runtime and lock; repeat both load-only controls and real synthetic inference against the candidate before selecting it.
2. Add settled observations to a bounded inference comparison, then test fresh-process worker lifetimes and longer memory behavior as needed. Do not resolve resource acceptance from immediate GC samples alone.
3. Continue the read-only OpenCLIP bridge and matched comparison. Native egress, notices/licenses, Rust/DirectML and separately authorized representative-corpus testing remain adoption gates.

The normal app stays at 0.56.140. No frontend/Rust change or app suite rerun, remote CI, push, PR or merge occurred; original-media/index safeguards remain unchanged.
