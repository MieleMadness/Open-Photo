# CPU and automatic provider verification

The [0.56.20 bounded quarter-turn fallback](QUARTER_TURN_OCR.md) now reads both generated quarter-turn directions when upright OCR is empty, within an eight-megapixel probe budget. It changes OCR cache keys and requires OCR reindexing. Historical rotated-text failures below remain previous-version measurements, not the current generated-case result.

The 0.56.17 positive text follow-up found and fixed character clipping in OCR crops. CPU/automatic recognition and staged-app OCR search now pass the generated `EXIT 123` example. **Reindex OCR after updating** because crop revision keys changed; see [migration, failed gate and scope](POSITIVE_OCR.md). The provider/numerical measurements below remain historical 0.56.16 checks.

## Face/OCR numerical follow-up — November 15, 2026

New test-only optimized diagnostics compare raw CPU/automatic output names, shapes and values before thresholds, NMS or OCR decoding. Generated gradient detector inputs, a gray SFace tensor and a generated OCR crop are passed identically to each provider. Recovery is disabled; all automatic runs in this recorded test contain DirectML events (OCR recognition also contains CPU events).

| Stage | Values compared | Maximum absolute difference |
| --- | ---: | ---: |
| YuNet detector heads | 33,600 | 0.0000025033950805664062 |
| SFace raw embedding | 128 | 0.0000017583370208740234 |
| OCR probability map | 409,600 | 0.000000001339981570147586 |
| OCR recognition scores | 3,880 | 0.00000035762786865234375 |

All 447,208 values satisfy `abs(auto - cpu) <= 0.001 + 0.001 * abs(cpu)`. SFace additionally requires raw-vector cosine above 0.999; the measured double-precision cosine is `0.9999999999981488`. These are engineering consistency bounds on synthetic inputs, not calibrated recognition thresholds or an accuracy benchmark. The OCR detector CPU reference is all zero, so its cosine is undefined (`null`); tiny automatic values pass the absolute bound. This fixture does not exercise positive text detections. Representative positive face/text fixtures, threshold-boundary behavior and other hardware remain open.

```powershell
$env:OPENPHOTO_AI_BUNDLE_DIRECTORY=(Resolve-Path src-tauri/resources/ai-models).Path
$env:OPENPHOTO_AI_FACE_OCR_NUMERICAL_OUTPUT='<existing-parent>/new-numerical-evidence'
cargo test --release --lib --manifest-path src-tauri/Cargo.toml --locked --offline ai_models::tests::face_ocr_numerical_diagnostics -- --ignored --exact --nocapture
```

The new evidence directory is required; results are saved before numerical assertions so failures remain reviewable. Local evidence: `OpenPhoto-v0.56.16-face-ocr-numerics/diagnostics.json` and eight finalized provider profiles. Strict Clippy, rustfmt, optimized numerical acceptance and 126 native regressions pass (ten optional ignored). All additions are `cfg(test)` only. No app rebuild, frontend rerun, version change, private fixture, model download, remote workflow or publication occurred. The existing 0.56.16 executable remains the build from runtime source `438e866`.

## Face/OCR provider follow-up — November 15, 2026

Test-only optimized diagnostics now profile all four stages using generated color/blank inputs and the production stage postprocessors. Each session uses verified model bytes and the common provider options, with recovery deliberately disabled so a CPU replacement cannot be mistaken for the original automatic session. Errors are recorded as stage outcomes; completing the diagnostic alone is not a claim that every automatic stage succeeded. In this recorded run, all CPU and automatic stages succeeded:

| Stage | Explicit CPU events | Automatic DirectML events | Automatic CPU events |
| --- | ---: | ---: | ---: |
| YuNet detector | 106 | 91 | 0 |
| SFace embedder | 87 | 1 | 0 |
| OCR detector | 139 | 162 | 0 |
| OCR recognizer | 347 | 290 | 2 |

SFace's single DirectML event represents a fused graph execution, not one operation or low utilization. Counts differ with graph partitioning/fusion; they are not hardware utilization, coverage percentages or a speed comparison. The results establish actual provider execution on this machine for these synthetic inputs, not recognition accuracy, numerical equivalence across providers, driver-loss recovery, sustained throughput or low-memory behavior.

Reproduce with a new evidence directory and cached public assets:

```powershell
$env:OPENPHOTO_AI_BUNDLE_DIRECTORY=(Resolve-Path src-tauri/resources/ai-models).Path
$env:OPENPHOTO_AI_FACE_OCR_PROVIDER_OUTPUT='<existing-parent>/new-provider-evidence'
cargo test --release --lib --manifest-path src-tauri/Cargo.toml --locked --offline ai_models::tests::face_ocr_provider_diagnostics -- --ignored --exact --nocapture
```

The report and eight finalized raw profiles are local `OpenPhoto-v0.56.16-face-ocr-providers/`. Explicit CPU results require nonempty CPU-only node events; automatic errors remain visible instead of being hidden by retry. Optimized diagnostics and 126 ordinary native tests pass (nine optional ignored); strict Clippy and rustfmt pass. All new profiler helpers are `cfg(test)` only. No version change, application rebuild, frontend rerun, private fixture, model download, remote workflow or publication is included in this follow-up. The previously verified 0.56.16 executable remains the build from runtime source `438e866`.

Development 0.56.13 explicitly disables memory patterns and parallel execution before registering DirectML. Both settings are required by [ONNX Runtime's DirectML configuration guidance](https://onnxruntime.ai/docs/execution-providers/DirectML-ExecutionProvider.html#configuration-options). The common adapter applies to semantic, face and OCR session creation. CPU mode keeps its existing defaults. Model pins, preprocessing, normalized output contract and valid semantic-index identities are unchanged.

Silent provider-registration fallback is distinct from recovery after session creation or inference fails. Automatic mode still permits CPU kernels for unsupported graph nodes, and registration failure can leave CPU as the execution provider. `directml_available` is a runtime provider-API observation, not proof that a GPU executed a model.

## Initialization recovery — 0.56.14

All six production ONNX model loaders now call one `model_session` factory. It validates the device preference, reads/verifies one owned model buffer and creates the shared environment before the retry boundary. Automatic session configuration or creation failure triggers exactly one fresh CPU attempt using those same immutable bytes; it does not reopen the asset path or allocate another model copy. Failed session options are released before retry. If both attempts fail, the returned error preserves the automatic and CPU causes. Explicit CPU requests attempt once; invalid preferences never attempt session creation.

Hash failures are not retried. Existing bundle checks run before this factory and model input/output contract checks run after it, so they cannot trigger or be bypassed by fallback. Index identities, pins and preprocessing remain compatible. This factory handles initialization; the semantic and face/OCR wrappers described below add execution recovery. Allocation/validation failures outside their retry boundaries still propagate.

Unit regressions cover retry count/order, default automatic mode, successful automatic execution, explicit CPU failure, invalid preferences and retention of both errors. The optional optimized test also injects an automatic initialization failure at the shared retry boundary, then creates a real CPU vision session, profiles its inference and compares its output with the CPU baseline. This controlled fault is not a real driver crash or device-loss test. The existing public-model CPU acceptance exercises the refactored semantic, face and OCR loaders; protected/private libraries are not used.

The November 14 optimized 0.56.14 test passes: the injected initialization-failure case records 453 CPU node events, no DirectML nodes and image cosine `1.0` against the CPU baseline. Normal automatic vision remains 336 DirectML/104 CPU events; registration fallback remains CPU-only. Image/text CPU/automatic cosines remain above 0.99999999999. The all-seven-asset CPU smoke also passes semantic text/image, face detector/embedder, OCR detector/recognizer, shared identity/scoring and source-preservation checks through the refactored loaders. Local evidence: `OpenPhoto-v0.56.14-provider-acceptance/acceptance.json` and `OpenPhoto-v0.56.14-bundled-cpu-acceptance.json`.

Final 0.56.14 checks pass: 123 optimized native tests (seven optional ignored), both separately invoked model/provider acceptance tests, 78 frontend tests, strict Clippy, rustfmt, shared-snapshot fingerprints, TypeScript/production frontend build and the normal local Windows release build. Packaged WebView2 CPU/automatic search, synthetic gallery/settings reload, six database paths, cache/browser isolation and startup rejections pass in `openphoto-qa-948285885d674e138c6be5360c1b071a/`. That packaged check does not inject a driver failure; controlled initialization failure is exercised separately in the native test. The unsigned resource audit passes seven models, eleven native DLLs and nine video binaries. Executable SHA-256: `65d82dadd36b7d9f16954720b069a484c3b0477aa1b699a46d390e049f95ca4e`. No private fixture, model download, push, remote workflow, signing, installer or publication occurred. Inference-time recovery and low-memory/accuracy/device-loss gates remain open.

## Semantic execution recovery — 0.56.15

Semantic image and text inference now use a recoverable session. A returned `Session::run` error in automatic mode permits one CPU rebuild and one replay of the current input. The failed session is dropped before CPU creation; the CPU loader reverifies the approved asset rather than retaining a large model buffer for the lifetime of a batch. The same prepared pixels/token IDs and attention mask are replayed, so a retry does not reopen the input photo or retokenize the query. The small input tensors are copied for replay; memory-pressure/performance calibration remains pending.

After recovery the image batch retains its CPU session, including for later photos. Explicit CPU requests and sessions already known to have selected CPU during initialization do not rebuild on execution error. Silent provider registration fallback can still count as an automatic request, so it may get one explicit CPU rebuild on a later returned execution error. If CPU loading fails, that session becomes unavailable and cannot repeatedly rebuild on subsequent photos. If the CPU replay fails, both causes are retained; the session stays CPU and cannot reenter automatic recovery.

Only returned execution errors trigger recovery. Source/decode/validation errors, tensor construction errors, wrong output type/dimensions and nonfinite/zero vectors reject without retry. Writes occur after successful validated inference, preserving the existing per-photo store behavior. Cancellation semantics are unchanged: the frontend checks between batches and cannot interrupt an in-flight native ONNX call or its bounded recovery. Face/OCR inference recovery, real driver/device loss, hangs/process crashes, other hardware, low-memory pressure and retrieval/recognition accuracy remain unverified or unimplemented.

Regressions cover failed-session drop before CPU allocation, persistent CPU state for later photos, retry limits, error retention, no rebuild after failed recovery, and exclusion of CPU/validation failures. The optional native acceptance injects a typed execution error through the production recoverable wrapper, then runs real pinned CPU vision inference and another image on the recovered session. The fault is controlled injection, not a real driver failure; provider profiles still cover the baseline vision cases. The packaged QA helper now generates a second photo and checks duplicate-path batch indexing stores one new embedding and skips the repeated path; that normal app check does not inject a fault.

Optimized 0.56.15 native acceptance passes on November 14: injected vision execution recovery matches CPU cosine `1.0`, and the following image reuses the recovered session. Registration/initialization fallback checks remain green; baseline automatic vision records 336 DirectML and 104 CPU node events. Semantic image/text CPU/automatic numerical consistency, unchanged generated source and all-seven-asset CPU inference also pass. Evidence is `OpenPhoto-v0.56.15-provider-acceptance/acceptance.json` and `OpenPhoto-v0.56.15-bundled-cpu-acceptance.json`. The controlled execution-fault case is vision-only; normal text inference and the shared state machine are exercised separately, without an injected text execution fault.

Final checks pass: 126 optimized native tests (seven optional ignored), both separately invoked provider/model tests, 78 frontend tests, strict Clippy, rustfmt, shared-snapshot fingerprints, TypeScript/production frontend build and normal local Windows release build. Actual packaged WebView2 CPU/automatic search, duplicate-path batch (one new embedding, one skipped repeat), gallery/settings reload, six isolated database routes and startup-rejection checks pass. Evidence: `openphoto-qa-fc8d29f022d44c8dad6e57bf07476e6a/`. The packaged app smoke does not inject an execution fault. The complete unsigned resource audit passes seven models, eleven native DLLs and nine video binaries. Executable SHA-256: `d357e1aa3fb6c2c73660cc70749f0bc1583844dd13aa1fe922cbaafe29e72c6a`. No private fixture, model download, push, remote workflow, signing, installer or publication occurred.

## Explicit synthetic acceptance

For the additional face/OCR stage acceptance in 0.56.16, supply cached assets and a new evidence directory:

```powershell
$env:OPENPHOTO_AI_BUNDLE_DIRECTORY=(Resolve-Path src-tauri/resources/ai-models).Path
$env:OPENPHOTO_AI_FACE_OCR_OUTPUT='<existing-parent>/new-face-ocr-evidence'
cargo test --release --lib --manifest-path src-tauri/Cargo.toml --locked --offline ai_models::tests::face_ocr_recovery_acceptance -- --ignored --exact --nocapture
```

This uses generated color/blank images and crops, compares results with explicit CPU baselines and checks subsequent-crop consistency. Injection is test-only: it arms a returned execution error only when the automatic session is still eligible for recovery. A false injection flag means initialization already chose CPU; that stage's execution recovery was not injected or counted as exercised. The report preserves this distinction. Blank/color inputs establish runtime consistency, not face/OCR accuracy or real GPU device-loss recovery. No fault-injection control is compiled into the application or exposed through IPC/environment settings.

Supply the already prepared public model directory and an absolute, nonexistent evidence directory whose parent exists. The test refuses to reuse the evidence directory. It verifies that the required bundled semantic files exist before inference, generates a gradient PNG and does not open a photo library or application database.

```powershell
$env:OPENPHOTO_AI_BUNDLE_DIRECTORY=(Resolve-Path src-tauri/resources/ai-models).Path
$env:OPENPHOTO_AI_PROVIDER_OUTPUT='<existing-parent>/new-provider-evidence'
cargo test --release --manifest-path src-tauri/Cargo.toml --locked --offline ai_runtime::tests::automatic_semantic_provider_acceptance -- --ignored --exact --nocapture
```

The test uses the same verified model bytes, session adapter and production image preprocessing/inference helper. It records executed-node provider counts from finalized ORT profiles for CPU, automatic mode and invalid-adapter registration fallback. It requires actual profiled nodes, CPU-only execution in explicit CPU/registration-failure cases, CPU/automatic image and text cosine similarity above 0.999, and retrieval-score difference below 0.005. The forced registration must first reject when errors are requested. Generated source bytes must remain unchanged. These thresholds check numerical consistency on one input; they are not a retrieval or recognition accuracy benchmark.

`acceptance.json` and raw model-graph profiles remain inside the supplied evidence directory. Vision profiles prove provider attribution only for the profiled vision executions. Semantic text is compared numerically without its own provider profile. Face/OCR GPU behavior, large-library throughput, low-memory pressure, device loss and retry after later execution failures require separate acceptance.

The [native QA wrapper](QA_PROFILES.md) additionally exercises CPU and automatic image indexing/text retrieval through the staged executable's WebView2 IPC, checks score agreement on the generated photo and restores that synthetic gallery after reload. A successful automatic request alone does not prove GPU execution; use the separate ORT profile evidence for attribution.

## Recorded optimized results — November 14, 2026

The explicit 0.56.13 acceptance passes with `debug_assertions: false` and cached, pinned public semantic assets. The finalized vision profiles record:

| Requested mode | DirectML node events | CPU node events |
| --- | ---: | ---: |
| CPU | 0 | 453 |
| Automatic | 336 | 104 |
| Invalid-adapter registration fallback | 0 | 453 |

These are executed-node event counts, not GPU utilization, operation coverage percentages or a speed comparison; graph partitioning/fusion differs by provider. Automatic execution is mixed DirectML/CPU on this machine. CPU/automatic image cosine is `0.999999999997007`; text cosine is `0.9999999999989755`. Invalid-registration fallback matches CPU image cosine `1.0`. CPU and automatic text/image scores differ by approximately `7.73e-8`. The generated source is unchanged.

Evidence is the local `OpenPhoto-v0.56.13-provider-acceptance/` directory, containing `acceptance.json`, generated input and finalized CPU/automatic/registration-failure profiles. Results apply to this runtime/device and one synthetic semantic input. Text provider attribution, face/OCR DirectML inference, other devices, sustained throughput, low-memory pressure and recovery from later execution failures remain unverified.

Final checks pass: 121 optimized native tests (seven optional ignored), 78 frontend tests, strict Clippy, rustfmt, shared-snapshot fingerprints, TypeScript/production frontend build and the normal local Windows release build. The optional provider test above is run separately and passes. Packaged WebView2 CPU/automatic indexing/text retrieval also passes with scores `0.37141952`/`0.3714196`; settings persistence, six isolated databases, preview/browser caches, unchanged generated source, rendered gallery reload and startup-rejection checks remain green. Its evidence is local `openphoto-qa-c3618c1fb30a4e2db2158d3428bfd2ca/acceptance.json` and `startup-rejections.json`.

The unsigned portable payload passes audit for seven models, eleven native DLLs and nine video binaries. Executable SHA-256: `93dd72e7431dff5b467d3133bd59f06532322956e65b5ae7314c234a8aecddc1`. No private fixture, model download, remote workflow, signing, installer or publication was involved.

## Face/OCR execution recovery — 0.56.16

YuNet, SFace and OCR detector/recognizer stages now use the same bounded recovery state as semantic inference. Each stage separately drops a failed automatic session, reverifies its approved model on a CPU rebuild and replays its already prepared tensor. A recovered stage stays CPU for later crops/photos; its healthy companion stage is unchanged. Input tensors and owned output copies add bounded working memory, which still needs pressure/performance calibration.

The shared float runner checks one-input metadata, float output types and finite values. Output count/names/dimensions and decoding/normalization remain validated by the existing stage postprocessors. These failures do not trigger retries. Original photos are decoded read-only; face results remain local until every crop succeeds, then use the existing transactional store. OCR still writes one completed photo result. No partial-result store was added. Cancellation remains at existing frontend batch boundaries.

The isolated app helper also indexes duplicate paths through automatic semantic, face and OCR batches and requires one new index entry plus one skip in each pipeline. It does not inject a fault or attribute the face/OCR nodes to GPU. Real driver/device loss, hangs, other hardware, low-memory pressure, accuracy and cross-app equivalence remain open.

On November 15, optimized 0.56.16 acceptance passes with all four fault-injection flags true: YuNet, SFace, OCR detector and OCR recognizer each recover to CPU, match their generated-input CPU baselines and retain CPU state. Following embedding/recognition crops remain consistent. SFace's existing float32 normalized dot-product comparison is approximately `1.0` (the recorded value is `1.000000238418579` from accumulation rounding); it is not an accuracy metric. Evidence: `OpenPhoto-v0.56.16-face-ocr-recovery/acceptance.json`. The 126 ordinary optimized native tests pass (eight optional ignored), and all three expensive model/provider acceptances are separately invoked and pass. The controlled faults are not real driver errors, and face/OCR GPU node attribution is not established by this test.

Final 0.56.16 gates also pass: 78 frontend tests, strict Clippy, rustfmt, shared-snapshot fingerprints, TypeScript/production frontend build, normal local Windows release build and unsigned portable resource audit (seven models, eleven native DLLs, nine video binaries). Actual packaged WebView2 semantic CPU/automatic search plus semantic/face/OCR duplicate-path batches each store one new index entry and skip one repeat; settings/gallery reload, six database locations, preview/browser isolation and startup rejections remain green. Evidence: `openphoto-qa-b05b45487bdf41cd8fae08c9e63217a8/`. This app check injects no fault and supplies no recognition-accuracy or GPU-attribution proof. Executable SHA-256: `231e942290e9ca048b0a12b6dfca69f06e2f99ffb2e842b8e92c19b69c004a71`. No private fixture, model download, push, remote workflow, signing, installer or publication occurred.
