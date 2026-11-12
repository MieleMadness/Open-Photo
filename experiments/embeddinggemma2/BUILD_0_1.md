# Isolated evaluator 0.1.0 — local checkpoint

EmbeddingGemma 2 successfully encoded text and a generated PNG on Windows CPU. This is a standalone experiment, not an Open Photo backend or evidence of improved retrieval over OpenCLIP.

## Scope and reproducibility

- Branch: `experiment/embeddinggemma2`; app baseline `2cf6ee621534cef429d11926d940e0f9e596ab57` (0.56.140).
- Conversion: `onnx-community/embeddinggemma-2-ONNX`, revision `daa72c51243991dfcaf9f9137d2c573d8f7790c0`, q8 text/vision only. Ten files, 541,792,313 bytes, individually size/hash verified.
- Runtime: Transformers.js 4.3.2 with committed npm lock; CPU, one intra-op and one inter-op thread. Node v24.22.1, Windows x64.
- User authorization: “Download and run synthetic smoke test.” No personal-media corpus was used.
- Generated root: `D:\ChatGPT Files\Open Photo Generated Files\2026-11-09\gemma-evaluation`. Runtime, model weights, fixtures, indexes and reports stay there, outside Git.

## Observed results

The real model processed three documents (two text, one generated red PNG) and three text queries into 512-dimensional normalized vectors. Each query ranked its expected item first: cat, dog and red. Recall@1, Hit@1, MRR@1 and binary nDCG@1 were all 1 on these three synthetic examples. This verifies basic flow only; the corpus is too small and artificial for a quality conclusion.

Six encodes took 16,970.9 ms combined, including cold encoding. Model load and verification took 2,430.9 ms. Sampled process RSS reached 1,033,830,400 bytes; this is not an OS peak-memory measurement or a warmed latency benchmark. Bundle verification ran again before saving the index. The generated PNG checksum and XMP sentinel were unchanged after inference.

The real index namespace is `eg2-dcf8c2bebb0a6e9d8c0c41065225af9202889a3571c1666b6222f708af8efe3e`. It includes the locked model, dimensions, task prefixes and vision-token policy; existing OpenCLIP indexes cannot be reused as Gemma vectors.

Evidence outside Git: workspace `audit-output/gemma-model-download.log`, `gemma-runtime-smoke.log`, `gemma-image-decoder-smoke.log`, `gemma-real-inference.log`, `gemma-real-score.log`, `gemma-real-summary.json` and `gemma-evaluator-tests.log`. Actual index/report are in the generated root's `results-v1` directory.

## Verification and boundaries

The evaluator has 23 passing local tests covering artifact integrity, path/link rejection, corpus bounds and fingerprints, normalization, model-space separation, scoring, no-overwrite output, adapter contracts, download integrity and fixture preservation. All five implementation modules pass syntax checks. Fake-runtime unit tests are distinct from the successful real-model smoke test above.

The loader disables remote model loading and JavaScript fetch. Native-library telemetry/egress remains unaudited. PNG fixture admission is deliberately bounded and is not the production media decoder. Rust/DirectML compatibility, notices/license review, resource budgets, warmed performance and representative retrieval quality remain adoption gates. No app Rust/frontend code changed, so those suites were not rerun for this checkpoint. No app version or workflow was changed. No push, PR, remote CI or merge was performed.

## Next priorities

1. Build a read-only OpenCLIP vector export adapter for the same explicitly scoped synthetic corpus; compare separately scored reports with matching judgments and top-k.
2. Expand generated fixtures and retrieval judgments, measure warmed encoding and query latency, and audit native egress/resource behavior.
3. Verify Rust/DirectML and model notices before considering optional app integration. Any personal corpus needs separate explicit scope.
4. At adoption time, port selected experiment commits onto the actual current verified development head and retest there. Keep this branch unmerged until that decision.
