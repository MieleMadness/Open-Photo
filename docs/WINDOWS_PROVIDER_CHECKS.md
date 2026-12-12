# Windows AI provider checks

December 12, 2026 · [Issue #127](https://github.com/MieleMadness/Open-Photo/issues/127) · Local evidence while [#126](https://github.com/MieleMadness/Open-Photo/issues/126) is in review.

## What ran

The paired native probe used the same pinned v4 manifest for both modes, with 23 face photos and six OCR photos. The host reported NVIDIA GeForce RTX 3060, driver 32.0.16.1088 and DirectML.dll 1.15.4. Rust ort was 2.0.0-rc.15. ONNX Runtime reported rel-1.31.0, build 402979a. Sessions used the app's runtime configuration, loaded the verified model files, and called the actual image processing paths. Only the opt-in test enables profiling. Gemma stays on CPU and is outside this probe.

| Model | Explicit CPU kernels | Automatic DirectML kernels | Automatic CPU kernels |
| --- | ---: | ---: | ---: |
| YuNet | 2,862 | 2,457 | 0 |
| SFace | 957 | 11 | 0 |
| PP-OCR detector | 973 | 1,134 | 0 |
| PP-OCR recognizer | 9,022 | 7,540 | 52 |

Counts are completed ONNX Runtime node kernel events and include the cancellation checks. Automatic ran DirectML compute for all four models. SFace used fused nodes. The recognizer also ran Slice and Concat on CPU. Kernel counts change with graph fusion. They cannot measure speedup or establish which adapter executed a kernel in a multi-adapter system.

One instrumented debug pass with loaded models took 6.150 seconds for CPU People and 6.124 seconds for Automatic People. OCR took 3.534 and 3.522 seconds respectively. These totals cover image processing only, excluding model loading, cancellation trials and grouping. CPU ran first for each pair. The measurements do not establish a performance advantage. Each mode honored a cooperative cancellation at DetectionFinished on the first fixture per service. In-flight native calls remain non-interruptible.

## Identity regression and fix

All 11 matched face vectors differed at the byte level even though minimum cosine similarity was 0.99999988. A changed detector key forced a reindex of the same source in a disposable database. The previous implementation preserved zero of 11 synthetic reviewed names from CPU to Automatic because identity keys include exact vector bytes. A preference change alone skips already-current items.

The replacement transaction now retains the linked vector only for the same source version, modification timestamp and embedder. A unique match is required in both directions. All four box coordinates and ten landmark coordinates must agree within 0.01 source pixels and all 128 vector components within 0.0002. These are local roundoff limits for the same crop. An incoming vector with its own assignment takes precedence. No names are inferred across photos. Appending a rescan leaves prior rows untouched. This prevention does not reconstruct previously lost associations.

With the fix, 11/11 names remained attached in each direction. Minimum box IoU was 0.99999946, maximum landmark difference 0.0000611 pixels and maximum vector component difference 0.0001352. Both modes produced identical text in 26 ordered OCR regions. Independent CPU group checks still matched 83/83 locations after rescans and kept 29 reviewed links. Local tests passed with 938 native tests, 25 ignored, formatting and all-target Clippy. The opt-in paired probe and group checks ran separately.

## Automatic startup retry

The earlier registration policy allowed CPU execution if DirectML registration failed. A later failure while loading the model still ended the job. Automatic now checks for cancellation after either failure, then builds a fresh CPU session for just that model. CPU sessions exclude environment providers. A second failure reports both errors. Explicit CPU mode makes one attempt. Verification of model files and validation of input and output shapes stay outside the retry. No inference is repeated.

The paired probe uses the same retry policy. A successful CPU retry adds `_cpu_retry` to the Automatic profile prefix so a partial profile from an earlier attempt cannot replace it. Check the provider counts for each model. A successful CPU retry by itself does not establish why initialization failed.

The December 12 follow-up report `m10-session-retry-1212.json` reproduced the kernel counts above with no CPU retries on the RTX 3060. All 11 reviewed names survived both directions and the 26 OCR regions matched. The native suite passed 942 tests with 25 ignored. The opt-in paired test and People and OCR cancellation tests ran separately. Formatting and all-target Clippy passed. Unit tests simulated a failed Automatic load, cancellation, two failed attempts and explicit CPU mode. Unsupported hardware remains untested.

## Reproduce

Use the verified model directory, the unchanged `ai-people-ocr-real-v4` fixture directory and an unused JSON output path outside it. The probe creates a fresh sibling directory ending in `.traces`. Keep all local reports and raw traces outside the repository. It uses in-memory databases and omits embeddings and text from the summary.

```powershell
$env:OPENPHOTO_AI_BUNDLE_DIRECTORY = $bundle
$env:OPENPHOTO_QUALITY_FIXTURES = $fixtures
$env:OPENPHOTO_QUALITY_REPORT = $report
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib ai_quality_tests::providers -- --include-ignored --nocapture --test-threads=1
node scripts/check-provider-traces.mjs $report directml
```

The checker pins the manifest hash, full model and preprocessing keys, fixture IDs and per-photo baseline counts. It rehashes every trace, recounts kernels and checks equivalent results and reviewed links. It rejected altered copies with a renamed fixture, a missed portrait offset by a false positive, shifted OCR counts, a negative vector difference and a changed detector key. The original post-fix report is `m10-verified-1212.json`. The pre-fix reproduction is `m10-before-1212.json`. Neither raw report contains user-library inputs.

Repeat on an independently confirmed unsupported Windows machine and use `fallback` in place of `directml`. Record that machine's adapter, driver, runtime, hardware support and any initialization errors. A CPU-only run on a supported machine cannot complete this gate. The RTX run correctly failed the fallback checker. Remote CI, installed Windows acceptance and packaging remain open.

## Gemma search

On December 12, 2026 the same RTX 3060 machine ran the pinned Gemma text and vision graphs under both preferences. Each image session encoded a generated red square and a query. A separate text-only session encoded the same query. Every completed node kernel used the CPU provider. The checker also required matrix multiplication or equivalent compute in each trace.

| Graph and workload | CPU setting | Automatic setting |
| --- | ---: | ---: |
| Text graph in the image session | 2,132 | 2,132 |
| Vision graph in the image session | 707 | 707 |
| Text graph in the query-only session | 1,066 | 1,066 |

The 512-component vectors were finite and normalized. The maximum component difference across settings and between equivalent query paths was zero. The compiled manifest hash on this Windows checkout was `dccf23948764fc017a1a7e1639ab702cd2136582fe14a96413d48c7d5e572d01`. The loader verified the pinned bundle before each load and the probe verified it again at the end. No user library or vector index was involved.

The probe uses the app's Gemma session options, shared graph loader and retained runtime. Only the diagnostics build can enable profiles. Supply the verified Gemma directory and an unused directory outside it, with an existing parent.

```powershell
$env:OPENPHOTO_GEMMA_BUNDLE = $gemmaDirectory
$env:OPENPHOTO_GEMMA_TRACES = $newTraceDirectory
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib gemma_provider_profiles -- --ignored --test-threads=1
node scripts/check-gemma-providers.mjs $newTraceDirectory
```

The checker rehashed all six traces and recounted the events. It rejected a changed trace and a copy with a DirectML event even after updating that copy's digest. Gemma stays on CPU. These results do not establish fallback behavior for People or OCR on unsupported hardware.
