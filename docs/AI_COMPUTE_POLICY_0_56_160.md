# Explicit AI compute policy — local 0.56.160

## Checklist item 4 of 20 complete

Gemma already requests one intra-op CPU thread in shipping builds. OCR/People previously inherited ORT's compute-thread defaults even though their idle spinning was disabled. The app's common OCR/People session builder now explicitly requests one intra-op thread, one inter-op thread and sequential graph execution. It retains the shared independent/non-spinning pool helper and the existing DirectML-first Automatic / CPU fallback selection. CPU fallback nodes receive the same ORT session settings. The private native SDK stays 0.1.1; no duplicate model implementation or Offline change is introduced.

This chooses a conservative compute policy for interactive browsing rather than automatically scaling CPU pools with machine size. CPU indexing may run slower on machines where the prior defaults used more parallelism. Representative throughput and installed CPU usage remain acceptance work; no speedup or fixed utilization percentage is promised.

## Runtime evidence and limits

The pinned ORT rc.15 source documents sequential graph execution as its default, inter-op counts as relevant to parallel execution, and an OpenMP caveat for intra-op settings. The explicit sequential/inter-op settings avoid depending on graph-execution defaults; the intra-op setting requests one ORT-managed compute thread. No process-wide `OMP_NUM_THREADS` or other environment override is added.

The runtime probe uses `ort::info()` from the binary actually linked by these local tests, rather than inferring the runtime version from the Rust wrapper's version. Build information and bounded synthetic process observations are recorded in workspace evidence. Missing flags or an unobserved OpenMP module do not prove every operator/library follows ORT's pool limits.

The actual local probe reports: `ORT Build Info: git-branch=rel-1.31.0, git-commit-id=402979a, fp8-kv-cache=1, build type=Release`. This string identifies the linked release/commit but does not enumerate OpenMP or all provider compile options; those details remain unproven by the reported fields. A separate installed/package binary must be checked at its release checkpoint rather than assumed identical from a local test.

The local Cargo build links ONNX Runtime statically from the pinned Windows x64 DirectML distribution. MSVC `dumpbin` found ONNX Runtime thread-pool symbols in that archive and zero matches for the common `GOMP_`, `__kmpc_` or `_vcomp_` symbol prefixes or the `vcomp`, `libomp` or `iomp` linker directives. The inspected `onnxruntime.lib` SHA-256 is `62264c006c6071c95d0a2a08e50082015f8da1dfa2de08a8909086c6f76d0a47`.

This is **not a whole-process CPU cap**. DirectML, OpenMP/other operator libraries, source decoding, hashing, rendering and separate processes may have their own workers. Admission continues to serialize audited native units; the one-retained/one-foreground ownership policy from 0.56.159 is unchanged. Active native calls remain non-preemptive. No model pins, preprocessing, output dimensions, vector/cache identities, grouping thresholds or source/publication checks change.

## Local verification

The native suite passed **902 tests**, with 19 optional tests ignored, zero failures, in 82.30 seconds. The actual-runtime builder probe also passed when run independently with captured build information. Bundled CPU acceptance passed in 62.07 seconds: all seven inventory entries verified, all six Gemma/People/OCR execution paths passed and the synthetic source was unchanged. This is execution/finite-output evidence, not representative accuracy, numerical parity for OCR/People, GPU parity or installed resource acceptance.

The process observer collected **55 samples** during part of that bundled test, observing **2–4 process threads**. `directml.dll` was present in the sampled module inventory; this does not establish GPU execution (the test explicitly selected CPU) or rule out other library threading. The sampled CPU clock advanced from 33.234375 to 60.796875 seconds. No full-run peak, CPU ceiling or before/after improvement is inferred from these samples.

All 68 original mixed-worktree preservation hashes match; app/workflow versions are aligned. All-targets Clippy passed with warnings denied; Rust formatting and `git diff --check` passed. The incremental cache contains zero files.

Workspace logs: `audit-output/ai-compute-native-0.56.160.log`, `ai-compute-runtime-0.56.160.log`, `ai-compute-bundle-0.56.160.log`, `ai-compute-process-observation-0.56.160.json` and `ai-compute-clippy-0.56.160.log`. The bundled report uses the existing D: evaluation directory, `results-v1/windows-ai-compute-policy-v1.json`. Process observations match the test executable's exact bundled-acceptance command line; they are bounded samples of a synthetic debug test, not a before/after or representative performance comparison. Original mixed-worktree preservation hashes and app/workflow version alignment are checked before committing. No frontend code/IPC changed, so the preceding 38 focused frontend checks are historical evidence and are not represented as rerun here. No download, push, PR, remote CI, merge or release occurs.

## Next: manual-batch cancellation

Checklist item 5 must connect queued residency waits and later batch units to explicit cancellation, retaining ownership through any active blocking call and preserving committed per-image results. Automatic-index generation cancellation already exists; manual waits currently use a noncancelable lifetime. Design the command/request ownership before changing UI behavior. Policy freshness and final direct/manual publication remain separate checklist items 6–7.

Current source search found no production frontend call to the three legacy `ai_index_*_batch` commands (the Library lifecycle regression explicitly checks no semantic-batch invocation). Their native command compatibility still matters. Review an explicit request identity/cancel registry with cancellation checks before residency, before each admitted unit and around existing model checkpoints. Avoid treating a dropped UI future as native cancellation, reusing an identity while its old worker is active, or discarding the batch's committed counts. No cancellation API is added in this checkpoint.
