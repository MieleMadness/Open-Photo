# Explicit tensor cleanup — evaluator 0.1.3

## Change and verification

The adapter previously copied the sentence embedding but left input/output tensor cleanup to runtime collection. It now disposes all owned tensors returned in the processor/model records, including unused hidden states, after copying the normalized vector. Wrappers sharing an underlying tensor are released once. Cleanup also runs after inference or output-validation failure; cleanup errors fail the operation, preserve the primary inference error when present and do not publish a successful index.

Model disposal now returns a shared promise to concurrent callers and clears captured model/processor references when finished. The pinned local runtime's Tensor disposal and model-session release implementations were inspected before using these APIs. Runtime profiles record `tensorCleanup: explicit-v1`; model-space identity is unchanged because encoding settings remain the same.

All 31 local tests pass. Added coverage verifies alias deduplication, continued cleanup after a release error, copied output survival, unused-output cleanup, cleanup on malformed tensors and thrown inference, combined-error preservation and shared awaited model disposal. All six modules pass syntax checks.

## Real CPU comparison

On November 11, 2026 the updated adapter completed the same bounded configuration as [0.1.2](SOAK_0_1_2.md): four six-input passes per model load, two loads, exact generated corpus, Node v24.22.1 with laboratory `--expose-gc`, pinned q8 Transformers.js 4.3.2 CPU, one intra/inter-op thread. Each invocation started in its own fresh process; no inference runs overlapped. No model download or personal-media use occurred.

All 48 encodes succeeded; all 24 pass/dimension reports retained perfect top-1 smoke scores. Maximum coordinate difference across passes/reloads was 0, and against the initial 512-dimensional reference was `5.551115123125783e-17`. PNG, XMP and corpus hashes remained unchanged, and the model bundle was reverified.

Decimal MB below are rounded process samples, not OS peak/private memory:

| Observation | Previous adapter | Explicit cleanup |
| --- | ---: | ---: |
| Largest RSS sample | 1,603.5 MB | 1,482.6 MB |
| Post-GC RSS after load cycle 1 | 266.5 MB | 269.5 MB |
| Post-GC RSS after load cycle 2 | 676.2 MB | 548.9 MB |
| Post-GC tracked ArrayBuffers, cycle 1 | 62.9 MB | 53.8 MB |
| Post-GC tracked ArrayBuffers, cycle 2 | 321.3 MB | 312.4 MB |
| Eight-pass encode time (excludes loading) | 135,951.4 ms | 134,328.3 ms |

The explicit-cleanup run sampled less RSS, but tracked ArrayBuffers still rose by about 258.6 MB across cycles. JS heap used after GC remained near 12–13 MB. This single sequential comparison cannot establish causal memory savings, a throughput improvement or absence of a leak. The result rules out a complete fix from owned tensor disposal alone. Runtime-internal tensors/buffers, model loading, caches, allocator retention and collection timing still need isolation. Resource acceptance stays open.

## Evidence and next work

Workspace logs: `audit-output/gemma-evaluator-tests-v4.log` and `audit-output/gemma-soak-explicit-release-v4.log`. Immutable machine-readable result: `D:\ChatGPT Files\Open Photo Generated Files\2026-11-09\gemma-evaluation\results-v1\soak-explicit-release-v4.json`; comparison source remains `soak-v3.json` beside it. Use [the bounded runner](RUNNING.md) with a fresh output path for future runs.

Next isolate model-loading-only retention from inference retention, then compare bounded fresh-process worker lifetimes and runtime-internal tensor ownership. Keep OpenCLIP comparison, native egress, notices/licenses, Rust/DirectML compatibility and separately authorized representative-corpus testing as adoption gates. No frontend/Rust changes or app test reruns, remote CI, push, PR or merge are claimed. Normal app 0.56.140 and original-media/index safeguards remain unchanged.
