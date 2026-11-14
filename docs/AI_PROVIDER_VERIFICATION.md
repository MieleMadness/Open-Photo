# CPU and automatic provider verification

Development 0.56.13 explicitly disables memory patterns and parallel execution before registering DirectML. Both settings are required by [ONNX Runtime's DirectML configuration guidance](https://onnxruntime.ai/docs/execution-providers/DirectML-ExecutionProvider.html#configuration-options). The common adapter applies to semantic, face and OCR session creation. CPU mode keeps its existing defaults. Model pins, preprocessing, normalized output contract and valid semantic-index identities are unchanged.

Silent provider-registration fallback is distinct from recovery after session creation or inference fails. Automatic mode still permits CPU kernels for unsupported graph nodes, and registration failure can leave CPU as the execution provider. `directml_available` is a runtime provider-API observation, not proof that a GPU executed a model.

## Initialization recovery — 0.56.14

All six production ONNX model loaders now call one `model_session` factory. It validates the device preference, reads/verifies one owned model buffer and creates the shared environment before the retry boundary. Automatic session configuration or creation failure triggers exactly one fresh CPU attempt using those same immutable bytes; it does not reopen the asset path or allocate another model copy. Failed session options are released before retry. If both attempts fail, the returned error preserves the automatic and CPU causes. Explicit CPU requests attempt once; invalid preferences never attempt session creation.

Hash failures are not retried. Existing bundle checks run before this factory and model input/output contract checks run after it, so they cannot trigger or be bypassed by fallback. Index identities, pins and preprocessing remain compatible. This is initialization recovery only: `Session::run` failures, device loss during inference and allocation failure before the retry boundary still propagate.

Unit regressions cover retry count/order, default automatic mode, successful automatic execution, explicit CPU failure, invalid preferences and retention of both errors. The optional optimized test also injects an automatic initialization failure at the shared retry boundary, then creates a real CPU vision session, profiles its inference and compares its output with the CPU baseline. This controlled fault is not a real driver crash or device-loss test. The existing public-model CPU acceptance exercises the refactored semantic, face and OCR loaders; protected/private libraries are not used.

The November 14 optimized 0.56.14 test passes: the injected initialization-failure case records 453 CPU node events, no DirectML nodes and image cosine `1.0` against the CPU baseline. Normal automatic vision remains 336 DirectML/104 CPU events; registration fallback remains CPU-only. Image/text CPU/automatic cosines remain above 0.99999999999. The all-seven-asset CPU smoke also passes semantic text/image, face detector/embedder, OCR detector/recognizer, shared identity/scoring and source-preservation checks through the refactored loaders. Local evidence: `OpenPhoto-v0.56.14-provider-acceptance/acceptance.json` and `OpenPhoto-v0.56.14-bundled-cpu-acceptance.json`.

Final 0.56.14 checks pass: 123 optimized native tests (seven optional ignored), both separately invoked model/provider acceptance tests, 78 frontend tests, strict Clippy, rustfmt, shared-snapshot fingerprints, TypeScript/production frontend build and the normal local Windows release build. Packaged WebView2 CPU/automatic search, synthetic gallery/settings reload, six database paths, cache/browser isolation and startup rejections pass in `openphoto-qa-948285885d674e138c6be5360c1b071a/`. That packaged check does not inject a driver failure; controlled initialization failure is exercised separately in the native test. The unsigned resource audit passes seven models, eleven native DLLs and nine video binaries. Executable SHA-256: `65d82dadd36b7d9f16954720b069a484c3b0477aa1b699a46d390e049f95ca4e`. No private fixture, model download, push, remote workflow, signing, installer or publication occurred. Inference-time recovery and low-memory/accuracy/device-loss gates remain open.

## Explicit synthetic acceptance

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
