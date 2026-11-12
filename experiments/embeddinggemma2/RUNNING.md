# Running the isolated AI build

This is an experimental Node/CPU evaluator, not an installed Open Photo backend. Production Rust/frontend, OpenCLIP validation, OCR, face models and existing indexes are unchanged. Use Node 22 or newer. Python is not required.

## Artifact and runtime lock

`model-lock.json` pins the text/vision q8 ONNX conversion at revision `daa72c51243991dfcaf9f9137d2c573d8f7790c0`, its ten file hashes/sizes, preprocessing/tokenizer configuration and Transformers.js 4.3.2. The exact bundle is **541,792,313 bytes**. Audio weights are excluded. The experimental runtime's npm lockfile is in `runtime/package-lock.json`; install it in a separate generated directory, not in the app's dependency tree.

Commands below run from `experiments/embeddinggemma2`. On this machine the installed runtime is:

```powershell
$gemmaRuntime = 'D:/ChatGPT Files/Open Photo Generated Files/2026-11-09/gemma-evaluation/runtime-4.3.2-v1'
node cli.mjs runtime --runtime $gemmaRuntime
node --test test/evaluator.test.mjs
```

The loader disables remote-model loading, filesystem/browser download caches and JS `fetch`. Model verification precedes runtime loading; audio is disabled in the pinned config. This does not certify native-library telemetry behavior or production Rust/DirectML compatibility. Those audits remain adoption gates.

## Explicit model acquisition

There is no automatic weight download. Only run this after the model download scope is authorized:

```powershell
$gemmaBundle = 'D:/ChatGPT Files/Open Photo Generated Files/2026-11-09/gemma-evaluation/model-daa72c5-q8-text-vision-v1'
node fetch-model.mjs --accept-download --out $gemmaBundle
node cli.mjs verify --bundle $gemmaBundle
```

The downloader accepts only the locked repository/revision, streams each artifact through size/hash checks and publishes with no-overwrite links. It requires a new directory and does not overwrite/resume an existing bundle. Failed downloads can leave a partial directory; the loader rejects incomplete/unlisted content. No recursive cleanup is automatic. Keep source media and application model directories outside the experiment.

## First real inference smoke test

```powershell
$gemmaRoot = 'D:/ChatGPT Files/Open Photo Generated Files/2026-11-09/gemma-evaluation'
node make-fixture.mjs --out "$gemmaRoot/smoke-input-v1"
New-Item -ItemType Directory -Path "$gemmaRoot/results-v1"
node cli.mjs encode --bundle $gemmaBundle --runtime $gemmaRuntime --corpus "$gemmaRoot/smoke-input-v1/corpus.json" --out "$gemmaRoot/results-v1/gemma-index.json" --dimensions 512
node cli.mjs score --index "$gemmaRoot/results-v1/gemma-index.json" --corpus "$gemmaRoot/smoke-input-v1/corpus.json" --out "$gemmaRoot/results-v1/gemma-report.json" --k 1
```

This generates text plus a red PNG and XMP sentinel. It is a shape/flow smoke test, not evidence that Gemma outperforms OpenCLIP. The evaluator reads bounded source bytes and pins image hashes; PNG header dimensions are bounded before decoding. The initial image adapter accepts PNG fixture copies only. It does not use the application's original-media admission/decoder and should not be pointed at an arbitrary live photo library.

Indexes carry a model-space fingerprint derived from the entire model lock, dimensions, task prefixes and vision-token policy. 256/512/768-dimensional Gemma embeddings are truncated then renormalized. Existing OpenCLIP vectors are never reused in this space. New JSON outputs use exclusive creation and require an existing output parent outside fixture/model/runtime directories. Outputs are private local artifacts containing vectors and IDs; source text is omitted from indexes/reports.

## Comparing models

### Repeatability regression

The following opt-in check uses the already downloaded model and exact generated smoke corpus only. It performs two six-input passes, checks 256/512/768-dimensional projections, compares 512-dimensional output to the initial index and verifies PNG/XMP preservation. It never downloads models. Choose a new output filename for subsequent runs.

```powershell
node repeatability.mjs --bundle $gemmaBundle --runtime $gemmaRuntime --corpus "$gemmaRoot/smoke-input-v1/corpus.json" --reference "$gemmaRoot/results-v1/gemma-index.json" --out "$gemmaRoot/results-v1/repeatability-v2.json"
```

The v2 output already exists on this machine. See [observed results](TESTING_0_1_1.md).

For bounded memory/disposal observation, use the same command with `--passes 4 --cycles 2`, a fresh output path, and launch Node with `--expose-gc`. Each cycle loads the model, runs the requested six-input passes, disposes it and records process memory before/after optional explicit garbage collection. Passes are limited to 1–6 per cycle and cycles to 1–2. The default remains two passes in one cycle. Schema 2 results retain measurements and first-pass vectors only during execution; other pass vectors are released between iterations. Memory samples are observations, not a leak certification or an operating-system peak.

Evaluator 0.1.3 explicitly disposes owned input/output tensors after copying each embedding. Runtime profiles record `tensorCleanup: explicit-v1`; this changes resource handling, not model-space identity. The earlier v3 evidence predates that cleanup. Use a new result name when comparing revisions; cleanup failures stop the run and do not publish a successful index.

```powershell
node --expose-gc repeatability.mjs --bundle $gemmaBundle --runtime $gemmaRuntime --corpus "$gemmaRoot/smoke-input-v1/corpus.json" --reference "$gemmaRoot/results-v1/gemma-index.json" --out "$gemmaRoot/results-v1/soak-v3.json" --passes 4 --cycles 2
```

### Loading-only controls

Use `--mode load-only --cycles 2` instead of `--passes` to observe model load/disposal without encoding. The same exact generated corpus and reference-index preflight are required. These schema 3 reports have `inferenceValidated: false`, empty pass/dimension arrays and null vector-drift fields. They are not retrieval test results.

Add `--settle-ms 1000` for a bounded idle interval after immediate disposal/GC snapshots. The optional interval is limited to 0–2000 ms; additional samples record memory after settling and, with `--expose-gc`, after another pair of GC/event-loop turns. This separates in-progress background reads from later retained buffers. Defaults keep the interval at zero.

```powershell
node --expose-gc repeatability.mjs --bundle $gemmaBundle --runtime $gemmaRuntime --corpus "$gemmaRoot/smoke-input-v1/corpus.json" --reference "$gemmaRoot/results-v1/gemma-index.json" --out "$gemmaRoot/results-v1/load-only-settled-v5.json" --mode load-only --cycles 2 --settle-ms 1000
node probe-file-response.mjs --runtime $gemmaRuntime --out "$gemmaRoot/file-response-probe-v5"
```

These v5 outputs already exist. Choose new names for reruns. The narrow probe verifies the installed FileResponse source hash before importing it, creates one 8 MiB generated binary, observes two eager reads with no acquired stream readers, cancels both queues and restores its process-local instrumentation. It never edits installed runtime code. See [results and limits](LOAD_MEMORY_0_1_4.md).

### Explicit runtime candidate

The default still loads the original npm bundle. To build the separate local file-stream cancellation candidate from its exact supported original hash:

```powershell
node runtime-candidate.mjs --runtime $gemmaRuntime
$gemmaCandidate = "$gemmaRuntime/candidates/openphoto-file-response-cancel-v2"
node cli.mjs runtime --runtime $gemmaRuntime --runtime-candidate $gemmaCandidate
node --expose-gc repeatability.mjs --bundle $gemmaBundle --runtime $gemmaRuntime --runtime-candidate $gemmaCandidate --corpus "$gemmaRoot/smoke-input-v1/corpus.json" --reference "$gemmaRoot/results-v1/gemma-index.json" --out "$gemmaRoot/results-v1/NEW-candidate.json" --passes 2 --cycles 2
```

The builder's fixed candidate directory already exists on this machine. It refuses to overwrite it. No original installed file is modified and no package/model download occurs. Candidate bytes and manifest must exactly match the deterministic three-site patch of the pinned CJS source. Verification precedes import; arbitrary paths, changed source, changed manifests and changed candidate bundles are rejected. `encode` also accepts `--runtime-candidate DIR`. Runtime profiles record the candidate identity separately; model-space settings remain unchanged.

The patch cancels unused, unlocked local FileResponse bodies before successful buffer/direct-path/cached-path returns. Streams already locked by a completed progress reader are left alone. Native runtime and ONNX code are not changed. This is an experimental overlay, not a new official runtime release or production approval.

### Cross-model reports

`score` also accepts an imported vector set with the same schema as the generated index, matching corpus fingerprint, document source hashes and query/document IDs. Mark external data as `imported-vectors` and use its own model-space identity. The explicit native fixture export bridge below now supplies a real baseline. Do not substitute invented vectors for an actual baseline run.

Score each model separately against the same judged corpus and top-k, then run:

```powershell
node cli.mjs compare --baseline OPENCLIP_REPORT.json --candidate GEMMA_REPORT.json --out NEW_COMPARISON.json
```

Metrics are macro-average Recall@k, Hit@k, MRR@k and binary nDCG@k; ranking ties break by ID. Comparison refuses mismatched corpora/judgments/top-k and the same model space. It does not compare incompatible vectors directly. Measurements include load/verification time, per-input encode time and sampled process RSS, not GPU/OS peak memory. Real quality testing, warmed latency, resource budgets, Rust/DirectML support and production integration remain pending.

References: [Google guide](https://developers.googleblog.com/embeddinggemma-2-the-developer-guide/), [conversion interface](https://huggingface.co/onnx-community/embeddinggemma-2-ONNX/blob/main/README.md). No benchmark improvement is claimed by this checkpoint.

## Native OpenCLIP fixture export

From the repository root, with the existing Rust/MSVC environment and D: target/temp directories configured, run the ignored diagnostic explicitly. It accepts only the two committed generated fixture contracts and their sentinel hashes. It uses the existing production Rust model validation, tokenizer, image preprocessing and CPU inference. It does not install models or touch application indexes.

```powershell
$env:OPENPHOTO_EVAL_FIXTURES = "$gemmaRoot/smoke-input-v1"
$env:OPENPHOTO_EVAL_MODELS = (Resolve-Path '../cleanup-review-source/src-tauri/resources/ai-models').Path
$env:OPENPHOTO_EVAL_OUTPUT = "$gemmaRoot/results-v1/NEW-openclip-native.json"
cargo test --manifest-path src-tauri/Cargo.toml --offline --lib ai_models::evaluation_export::export_synthetic_openclip_vectors -- --ignored --exact --nocapture
node experiments/embeddinggemma2/openclip-import.mjs --vectors $env:OPENPHOTO_EVAL_OUTPUT --corpus "$gemmaRoot/smoke-input-v1/corpus.json" --out "$gemmaRoot/results-v1/NEW-openclip-index.json"
node experiments/embeddinggemma2/cli.mjs score --index "$gemmaRoot/results-v1/NEW-openclip-index.json" --corpus "$gemmaRoot/smoke-input-v1/corpus.json" --out "$gemmaRoot/results-v1/NEW-openclip-report.json" --k 1
node experiments/embeddinggemma2/cli.mjs compare --baseline "$gemmaRoot/results-v1/NEW-openclip-report.json" --candidate "$gemmaRoot/results-v1/gemma-report.json" --out "$gemmaRoot/results-v1/NEW-comparison.json"
```

The normal checkout supplies read-only existing model assets. The experiment's Tauri checkout lacks generated packaging resources, so this machine's native test process used `TAURI_CONFIG` with empty bundle resources and the existing normal-checkout icon path. This process-only diagnostic override was not saved to repository configuration; it is not installer validation and must not be carried into a release build. The app's version/configuration and release gates remain unchanged.

The raw export contains model hashes, runtime/preprocessing identity, corpus, vectors and preservation observations. Admission checks those contracts and the source/vector fingerprints before creating a common scored index. JSON metadata alone does not certify execution: retain the native test log with the export. Namespace differs from Gemma; vectors are scored separately against matching judgments. Current v7 outputs already exist. See [results and limitations](COMPARISON_0_1_6.md).

## Image-only generated comparison

From `experiments/embeddinggemma2`, generate the exact versioned contract and encode it:

```powershell
node image-fixtures.mjs --out "$gemmaRoot/images-input-v1"
node cli.mjs encode --bundle $gemmaBundle --runtime $gemmaRuntime --runtime-candidate $gemmaCandidate --corpus "$gemmaRoot/images-input-v1/corpus.json" --out "$gemmaRoot/results-v1/NEW-gemma-image-index.json" --dimensions 512
```

The v1 directory already exists; use fresh output names for another run. The generator verifies every generated hash and query against committed `image-corpus-v1.json` before creating files. It produces eight 192×192 PNG drawings with XMP sentinels, four color queries, two shape queries, two spatial queries, three negation queries and one broad query with two relevant images. No user media, fonts or download is needed.

Run the same ignored native export from the repository root with `OPENPHOTO_EVAL_FIXTURES` pointing at `images-input-v1` and a fresh native output. It now accepts exactly the image manifest or the earlier fixed smoke contract. It verifies every image/sidecar before and after and uses the existing production reusable vision-session API. Text queries still use the existing per-call production tokenizer/session policy. No production inference code changes.

Admit the native export with `openclip-import.mjs`, then score each model separately at **k=1 and k=3** and compare matching-k reports with `cli.mjs compare`. Do not alter judgments after scoring. Current v8 evidence already exists under `results-v1`; see [results](IMAGE_COMPARISON_0_1_7.md). Keep these synthetic diagram results separate from real-photo acceptance and performance benchmarks.

The v1 example outputs already exist on this machine. Use new directory/file names for another run. CPU inference uses one intra-op and one inter-op thread.
