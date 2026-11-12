# Bounded CPU memory/disposal observations — evaluator 0.1.2

On November 11, 2026 the isolated evaluator ran eight six-input inference passes on the exact generated smoke corpus, divided into two model-load cycles of four passes. The existing pinned q8 model and Transformers.js 4.3.2 CPU runtime were reused; no download or personal-media evaluation occurred. Node v24.22.1 ran with `--expose-gc`, one intra-op and one inter-op thread.

## Results

- All 48 input encodes succeeded. Maximum vector difference across passes and reloads was 0. The initial 512-dimensional reference differed by at most `5.551115123125783e-17`.
- All 24 pass/dimension reports (256, 512 and 768 dimensions) retained perfect top-1 scores on the three generated queries. This remains pipeline regression, not representative quality evidence.
- Corpus, PNG and XMP hashes were unchanged. The model bundle was reverified after the run. The fresh result was created without overwriting existing artifacts.
- Per-pass encoding took 16,703.4–17,184.5 ms; eight passes totaled 135,951.4 ms, excluding model load and verification. Repeated passes showed no meaningful throughput improvement.
- All 28 local tests passed; all six implementation modules passed syntax checks. New tests reject excessive/invalid run counts, existing result paths and altered synthetic content before runtime loading.

Memory samples below are decimal MB (1 MB = 1,000,000 bytes), rounded. They are process observations at explicit points, not OS peak/private-memory measurements.

| Stage | First load cycle | Second load cycle |
| --- | ---: | ---: |
| Before loading | 47.0 MB | 266.5 MB |
| After loading | 356.1 MB | 689.2 MB |
| After pass 1 | 890.9 MB | 1,300.4 MB |
| After pass 2 | 1,151.2 MB | 1,566.9 MB |
| After pass 3 | 1,179.9 MB | 1,591.4 MB |
| After pass 4 | 1,189.6 MB | 1,603.4 MB |
| After awaited model disposal | 336.5 MB | 744.1 MB |
| After two explicit GC/event-loop turns | 266.5 MB | 676.2 MB |

The largest RSS sample, including after-input samples, was 1,603,522,560 bytes. Disposal released substantial native-session memory. However, post-GC RSS increased by about 409.7 MB between cycles. Post-GC tracked ArrayBuffers also rose from 62,869,523 to 321,343,507 bytes, while JS heap used remained near 12–13 MB. These observations narrow the investigation toward retained buffers/runtime state but do not establish a leak or its owner. Allocator retention, runtime caches, delayed collection and tensor lifetimes remain possible contributors. Explicit laboratory GC does not represent normal application behavior.

## Scope and evidence

The runner accepts 1–6 passes per cycle and 1–2 load cycles; default remains two passes in one cycle. It holds one reference vector set plus the current pass, retaining measurements rather than all later vectors. Schema 2 reports add cycle/pass labels and lifecycle memory snapshots. Original schema 1 evidence remains unchanged. See [commands](RUNNING.md).

Logs: workspace `audit-output/gemma-evaluator-tests-v3.log` and `audit-output/gemma-soak-v3.log`. Machine-readable evidence: `D:\ChatGPT Files\Open Photo Generated Files\2026-11-09\gemma-evaluation\results-v1\soak-v3.json`.

The normal checkout remains at `2cf6ee621534cef429d11926d940e0f9e596ab57`; original mixed-worktree preservation checks remain required at commit. This change affects experimental tooling/docs only. App frontend/Rust tests, remote CI, installer checks and live UI acceptance were not run. No push, PR or merge was performed.

## Next priorities

1. Isolate retained buffers: inspect input/output tensor ownership and runtime model/cache lifetimes, then compare a controlled explicit-release candidate and fresh-process runs on these same generated fixtures. Do not hide the growth by changing acceptance thresholds.
2. Build the read-only OpenCLIP bridge for matched synthetic comparisons. Synthetic rankings cannot determine production model choice.
3. Keep native egress audit, resource budgets, notices/license review, Rust/DirectML compatibility and separately authorized representative-corpus testing as adoption gates. Memory acceptance is unresolved.
