# Image-only comparison — evaluator 0.1.7

## Corpus and fixed judgments

On November 11, 2026 both actual CPU encoders processed the same **eight generated images and twelve text queries**, replacing the mixed text/image smoke corpus for this comparison. The drawings contain red/blue/green/yellow squares, red/blue circles and red/blue vertical/horizontal halves. There are no text documents among the indexed items. No personal photos or new model downloads were used.

The generator and committed `image-corpus-v1.json` define PNG hashes, query text, relevance IDs and groups before scoring. Generated images are 192×192 RGB PNGs with no fonts or external assets. Each has an XMP sentinel. Tests independently inflate PNG pixel data to check colors, circle-versus-square corners and left/right/top/bottom layout rather than relying solely on generator-derived checksums.

- Corpus ID: `synthetic-images-v1`.
- Source/generated corpus-file SHA-256: `758dbdac47e13c6ca977c3542cb2ddfee985b01e62fb52d8e578b318a8b78059`.
- Scored corpus fingerprint: `4137de873bacff19c19490fe4ed47237118981ab511c7779441e6010d49a5fa4`.

The native ignored exporter accepts exactly this compiled-in image contract or the prior fixed smoke contract. It validates every PNG/XMP pair before/after, rechecks the pinned models and publishes a new file exclusively. It reuses the application's existing vision-session API across images; text query tokenization/inference still uses the existing production functions. This change is confined to experiment/test code.

## Results

| Query group | Queries | OpenCLIP top-1 hits | Gemma top-1 hits |
| --- | ---: | ---: | ---: |
| Color | 4 | 4 | 4 |
| Shape | 2 | 2 | 2 |
| Spatial layout | 2 | 1 | 2 |
| Negation | 3 | 3 | 3 |
| Broad red/blue halves | 1 | 1 | 1 |
| **Total** | **12** | **11** | **12** |

OpenCLIP ranked the vertical halves first for “red on top and blue on the bottom”; the correct horizontal image ranked second. Gemma ranked the horizontal image first. All other top-1 judgments matched for both models. No query, image or judgment was removed or adjusted after seeing the results.

| Metric | OpenCLIP | Gemma |
| --- | ---: | ---: |
| Hit@1 | 0.9167 | 1.0000 |
| Recall@1 | 0.8750 | 0.9583 |
| MRR@1 | 0.9167 | 1.0000 |
| nDCG@1 | 0.9167 | 1.0000 |
| Hit@3 | 1.0000 | 1.0000 |
| Recall@3 | 1.0000 | 1.0000 |
| MRR@3 | 0.9583 | 1.0000 |
| nDCG@3 | 0.9692 | 1.0000 |

Recall@1 differs from Hit@1 because the broad query has two relevant images and only one can occupy the first position. These metrics use the same corpus/judgments and matching k in separate model spaces; vectors are never mixed across models.

This is a useful generated-diagram regression, not evidence of representative photo-library accuracy, statistical significance, general negation understanding or replacement suitability. Eight simple drawings omit textures, lighting, natural scenes, multiple objects and the ambiguity of real searches. The one top-1 difference does not justify adopting a new backend by itself.

## Execution and safeguards

Gemma used the pinned q8 text/vision bundle, Transformers.js 4.3.2 CPU, explicit tensor cleanup and opt-in `openphoto-file-response-cancel-v2`. Eight image and twelve query encodes succeeded at 512 dimensions. Encoding measured 120,774.8 ms, model load/verification 2,392.7 ms and sampled process RSS 1,109,078,016 bytes. Local Rust compilation overlapped part of Gemma encoding; these are diagnostic samples, not comparable speed or OS peak-memory measurements.

The actual native OpenCLIP export passed: **1 test passed, 844 filtered out**, 195.13 seconds test time. The raw export phase measured 182,307.7 ms, including model/session work and verification. Vision sessions are reused but text sessions are created by the production per-call API, and native CPU threading differs from Gemma's one-thread configuration. No model-speed conclusion is drawn. The same process-only local-test resource/icon setup from 0.1.6 was used; no tracked Tauri configuration or release packaging gate changed.

All eight PNG checksums and XMP sentinels matched after both runs; the generated corpus file still matched its source manifest byte-for-byte. Native models were reverified, and Gemma's bundle was reverified before its index was saved. Existing artifacts were preserved. Original photos, application indexes and the normal development checkout were not modified.

## Validation and evidence

- 37 evaluator tests passed, including deterministic contract/no-overwrite checks and independent decoded-pixel assertions.
- The explicit native exporter passed on the new image-only contract. No full Rust/frontend suite or installed UI acceptance is claimed.
- Ten JavaScript modules pass syntax checks; the modified Rust exporter passes rustfmt checks. No production inference function or app version changed.

Workspace logs: `audit-output/gemma-evaluator-tests-v8-final.log`, `gemma-image-fixtures-v8.log`, `gemma-image-inference-v8.log`, `gemma-openclip-image-build-v8.log`, `gemma-openclip-image-native-v8.log`, `gemma-openclip-image-import-v8.log`, the model score/comparison `k1`/`k3` v8 logs, and `gemma-image-summary-v8.log`. Summary probe source is retained locally in `audit-output/gemma-image-summary-v8.mjs`.

Generated root: `D:\ChatGPT Files\Open Photo Generated Files\2026-11-09\gemma-evaluation`. Inputs are in `images-input-v1`; `results-v1` contains `gemma-image-index-v8.json`, `openclip-image-native-v8.json`, `openclip-image-index-v8.json`, both models' `image-report-k1-v8.json` / `image-report-k3-v8.json`, `image-comparison-k1-v8.json`, `image-comparison-k3-v8.json` and `image-comparison-summary-v8.json`.

## Next priorities

1. Probe native Rust/ONNX Gemma compatibility on generated inputs, including required input/output contracts, before considering an optional app adapter. Keep the existing OpenCLIP backend intact.
2. Review native offline/egress behavior and pinned model/conversion/runtime license notices. Define comparable session/device resource budgets; retained RSS and production worker lifetimes remain open.
3. Obtain separate explicit scope before using representative personal-media copies for quality evaluation. Broader quality and near-V1 installer/app acceptance remain adoption gates. Repeat this generated regression only when relevant code, model or corpus changes justify it.

The original runtime remains default, the candidate remains opt-in and the normal app stays at 0.56.140. No push, PR, remote CI or merge occurred.
