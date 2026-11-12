# Verified local runtime candidate — evaluator 0.1.5

## Implementation and isolation

The evaluator can now explicitly select `openphoto-file-response-cancel-v2`, a separate CJS bundle derived from pinned Transformers.js 4.3.2. It cancels unused, unlocked local FileResponse bodies before three successful return paths: buffers, direct file paths and cached file paths. Streams already locked by a completed progress reader remain untouched. This targets the [reproduced eager-read behavior](LOAD_MEMORY_0_1_4.md).

The original npm bundle is unchanged and remains the default. No installed dependency or ONNX binary is overwritten. The builder requires the exact original hash and one occurrence of each patch target, then creates a new dedicated candidate directory without overwriting. Before import, the loader verifies the original bundle, deterministically reconstructs expected candidate bytes, checks its manifest and verifies the candidate hash. No arbitrary executable path or fallback to an unverified candidate is accepted.

- Original CJS SHA-256: `daaa615b3d336b7e3abb61bcc6bcd07f8068311e2147587d3019bcde81e2d100`.
- Final candidate SHA-256: `f3254b9d766246cf3233e6b0ea6cf7abc33f154746058d43af1101b3d7a8310d`.
- Generated location: `D:\ChatGPT Files\Open Photo Generated Files\2026-11-09\gemma-evaluation\runtime-4.3.2-v1\candidates\openphoto-file-response-cancel-v2`.

Runtime profiles identify the candidate separately; encoding settings/model-space identity are unchanged. This is a local experimental overlay, not an official dependency release or production adoption. Packaging, redistribution notices and upstream remediation still need review before integration. No upstream message was sent.

## Final-candidate evidence — November 11, 2026

All 34 local tests pass. New tests reject unpinned/ambiguous source changes and arbitrary candidate paths, verify awaited cancellation across all three return paths, propagate cancellation errors and preserve a real locked stream already consumed by a reader. All eight implementation modules pass syntax checks.

The final v2 candidate completed two load-only cycles with one-second settling observations. Post-GC tracked ArrayBuffers were 217,107 bytes immediately and after settling in both cycles. The original control reached 314,073,107 bytes during settling before another GC. The candidate did not reproduce that background-read buffer buildup. Settled RSS was 290,512,896 then 324,157,440 bytes; the original settled control was 295,272,448 then 331,382,784 bytes. These samples show the targeted buffer behavior is addressed in this control, not a complete memory-budget validation.

The final v2 candidate then completed **four** real CPU inference passes (two per load, two loads), totaling 24 input encodes. Maximum vector difference across passes/reloads was 0; the initial 512-dimensional reference differed by at most `5.551115123125783e-17`. All 12 pass/dimension reports (256/512/768) retained perfect top-1 scores on three generated queries. Encode time totaled 66,516.3 ms excluding loading. Largest sampled RSS was 1,291,710,464 bytes. Post-GC tracked ArrayBuffers remained 217,107 bytes in both cycles; RSS was 196,268,032 then 349,626,368 bytes.

Thus the observed tracked-buffer buildup was absent, but post-GC RSS still rose by about 153.4 MB across inference load cycles. Native arenas, allocator/runtime retention and longer lifetimes remain open questions. Samples are not OS peak/private-memory measurements; explicit laboratory GC is not app behavior. Different pass counts and ordinary run variance preclude claims of a measured throughput gain or a complete leak fix.

A separate final-candidate check loaded the pinned config and processor with progress callbacks, receiving 495 progress events, with remote models disabled. No inference was performed in that progress check. This exercises the consumed-stream safeguard against the actual runtime. Synthetic corpus, PNG and XMP hashes stayed unchanged during inference; the complete model bundle was reverified. No model download or personal-media use occurred.

## Interim evidence and reproducibility

An initial v1 cancellation candidate completed an eight-pass/two-load run with identical vectors and 217,107 post-GC tracked ArrayBuffer bytes per cycle. Review then identified the need to preserve streams already locked by progress readers. The final v2 candidate includes that safeguard and was separately rebuilt/retested. **Do not describe the eight-pass v1 result as an eight-pass v2 test.** The current verifier accepts only v2; preserved v1 files are historical diagnostics.

Workspace logs: `audit-output/gemma-evaluator-tests-v6-final.log`, `gemma-runtime-candidate-v6-final.log`, `gemma-load-only-candidate-v6-final.log`, `gemma-soak-candidate-v6-final.log` and `gemma-candidate-progress-v6.log`. The progress probe source remains locally in `audit-output/gemma-candidate-progress-v6.mjs`.

D: machine-readable final evidence in the Gemma root's `results-v1`: `load-only-candidate-v6-final.json`, `soak-candidate-v6-final.json` and `candidate-progress-v6.json`. Interim evidence is preserved in the corresponding v6 files without `-final`. See [commands and candidate selection](RUNNING.md).

## Next priorities and boundaries

1. Run a longer bounded test of the final candidate with settled inference samples and fresh-process worker lifetimes; investigate RSS growth without changing thresholds or treating tracked ArrayBuffers as total memory.
2. Build the read-only OpenCLIP bridge and compare matching judged synthetic reports. These smoke fixtures do not establish model quality or replacement suitability.
3. Keep native egress, license/notices, Rust/DirectML compatibility, resource budgets and separately authorized representative-corpus testing as adoption gates. Candidate use stays explicit until a verified decision.

The normal app remains 0.56.140. No frontend/Rust changes or app suite reruns, remote CI, push, PR or merge occurred. Source media/XMP, existing indexes, other worktrees and the original runtime are preserved.
