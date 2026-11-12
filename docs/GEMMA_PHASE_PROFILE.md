# Native Gemma phase profiling

This diagnostic follow-up to local 0.56.142 separates costs that were combined in the earlier reuse/reload measurements. It does not change shipping inference, model pins, the decoder policy, provider selection, databases or public command responses. All clocks, timing fields and the explicit profiling test are compiled only under `cfg(test)`. The app version remains 0.56.142.

The current runner has since gained the [schema-2 CPU thread experiment](GEMMA_CPU_THREAD_PROBE.md): three generated cases, memory snapshots and `-IntraThreads 1`, `2` or `4` (default 1). Reproduction commands below now run that expanded workload. The measurements/checks and recorded comparison below describe the original schema-1 red-only experiment; its reports remain unchanged and must not be treated as matched inputs to schema 2.

After the 0.56.145 shared-core extraction, source fingerprints also include the core package/implementation, and the optimized variant additionally requests level 2 for `miele-photo-ai-core`. Historical reports predate that package and retain their original overrides; do not treat new and historical invocation metadata as identical.

## Reproduce

In the existing Windows Rust/MSVC development environment, set `CARGO_TARGET_DIR`, temporary folders and ORT cache to the selected generated-files locations. Use PowerShell 7. Run the following twice with distinct, new output directories:

```powershell
./scripts/test-gemma-phase-profile.ps1 `
  -BundleDirectory 'D:\path\to\existing\pinned\Gemma-bundle' `
  -OutputDirectory 'D:\path\to\new\ordinary-report' `
  -Variant ordinary-test

./scripts/test-gemma-phase-profile.ps1 `
  -BundleDirectory 'D:\path\to\existing\pinned\Gemma-bundle' `
  -OutputDirectory 'D:\path\to\new\hotpaths-report' `
  -Variant optimized-hotpaths-test
```

The runner uses Cargo offline and requires already available model weights/dependencies. It refuses an existing output directory, linked directory ancestors or a report inside the model tree. The Rust report additionally uses `create_new`. Each output directory contains the exact Cargo arguments, selected source hashes, explicit optimization overrides, test log and JSON phase measurements. No personal media, app database or network service is used.

The ordinary variant inherits the local test profile. The hot-path variant explicitly overrides the app package to optimization level 2, and `sha2`, `image`, `tokenizers` and `serde_json` to level 3. Other packages/profile settings remain inherited. Debug assertions remain enabled. This is a controlled diagnostic comparison of selected optimized paths, **not a complete release build or installed-app benchmark**. Native ONNX Runtime comes from the existing dependency in both runs.

## Original schema-1 measurements and checks

The probe creates an image/text session, runs two generated red-square image/text passes, drops it, then creates a text-only session and repeats the query. It records:

- Complete bundle size/hash and directory verification, environment setup, text graph, vision graph and tokenizer loading separately.
- RGB preprocessing/input-tensor construction, vision inference/feature extraction and the subsequent text stage separately. These stages include normal copying/normalization work in their respective paths.
- Full per-operation elapsed times, normalized vectors and within-process repeat/reload differences.

All vectors must contain 512 finite values with unit norm and stay within a component delta of `1e-5` across reuse/reload. The full pinned bundle is reverified after inference. Compare source hashes, model keys, vectors and build labels across reports before interpreting timing differences. Initial admission/setup and final verification are outside the individual operation measurements.

Repeated queries in this isolated probe reuse a live session. Ordinary application text requests still create a new session; the diagnostic does not implement persistent query caching. One generated fixture and two passes cannot establish representative quality, throughput, memory stability or a production budget. GPU, real-library resource/quality, installed offline acceptance and authorized remote integration CI remain outstanding.

## Local comparison — November 12, 2026

Both explicit probes passed, as did three fast Gemma regression tests (four explicit model probes were ignored in that fast run). Each phase probe performed two image encodes and three queries; maximum within-process repeat delta and cross-build component delta were **zero** for both vectors. Selected source hashes and model keys matched across invocations. The ordinary vectors also matched the prior verified native red-image/query reference exactly. Full bundle checks remained enabled in both variants.

| Phase | Ordinary test | Selected optimized paths |
| --- | --- | --- |
| Full bundle verification at image-session load | 11.729 s | 0.360 s |
| Text graph load | 0.513 s | 0.520 s |
| Vision graph load | 0.351 s | 0.391 s |
| Tokenizer load | 2.880 s | 1.052 s |
| Complete image/text session load | 15.531 s | 2.382 s |
| Image preprocessing/tensors, first pass | 0.728 s | 0.033 s |
| Vision stage, two passes | 12.790–13.577 s | 12.449–12.752 s |
| Image text stage, two passes | 1.382–1.421 s | 1.423–1.528 s |
| Complete text-only session load | 15.842 s | 2.021 s |
| Warm text-only query | 0.730 s | 0.709 s |

The inference runs followed their builds sequentially; the second variant required a one-time optimized native compile. OS caches were not flushed and other machine activity was not controlled. Selected package overrides, inherited test settings and two passes do not isolate each compiler optimization or establish stable release throughput. Cargo's overall test-profile banner still reports the default profile; the explicit package overrides are recorded in `invocation.json`.

The expensive startup figure from the earlier ordinary test build was largely debug verification/tokenizer work, rather than graph loading. Optimized full verification remains enabled and takes roughly 0.36 seconds in this probe. Vision execution now clearly dominates this generated-image path. The next experiment should compare bounded CPU thread counts with vector parity and resource checks before changing the default. Persistent query reuse may still reduce startup, but requires independent invalidation, idle-release, ownership and cancellation design; this evidence does not justify skipping verification.

Reports are retained under `D:\ChatGPT Files\Open Photo Generated Files\2026-11-09\gemma-evaluation\phase-ordinary-v1`, `phase-hotpaths-v1` and `phase-comparison-v1.json`. Workspace evidence includes `audit-output/windows-gemma-phase-fast.log`, `windows-gemma-phase-comparison-v1.json`, `windows-gemma-phase-reference-check.json`, `windows-gemma-phase-runner-guards.log` and `windows-gemma-phase-clippy.log`. The runner's existing-output/model-directory refusal checks passed. Clippy on all targets with warnings denied, Rust formatting, PowerShell parsing and Git whitespace checks passed. All 68 original mixed-worktree preservation hashes were unchanged. Frontend checks were not repeated for this test-only work. No push, PR, remote CI, merge or installer acceptance occurred.
