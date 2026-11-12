# Bounded native Gemma CPU thread experiment

This diagnostic follow-up to local 0.56.142 compares 1, 2 and 4 ONNX intra-op threads. Shipping image/text constructors continue to request **one** thread, and no app setting, model key, artifact requirement, database or public IPC response changes. App version remains 0.56.142. The configurable construction path is private; the profile test supplies an object-scoped thread count, without a global environment override on application inference.

## Reproduce

Use the existing Windows Rust/MSVC environment and D: generated-build/cache/temp locations. In PowerShell 7, invoke `scripts/test-gemma-phase-profile.ps1` with `-Variant optimized-hotpaths-test`, an existing pinned `-BundleDirectory`, a **new** `-OutputDirectory` for each run and `-IntraThreads 1`, `2` or `4`. Run each candidate sequentially. The explicit package optimization overrides and source hashes are retained in each invocation report; this remains a selected-hot-path test build, not an installed-release benchmark.

The runner permits only those three thread counts, records the host logical processor count and restores its previous profiling environment on completion. Rust also rejects unsupported counts before model-path access. Every new session performs the full pinned-bundle checks; completed probes reverify the bundle. Previous reports and directories cannot be overwritten.

Pass the three completed output directories to `scripts/compare-gemma-thread-profiles.ps1 -RunDirectories @('D:\path\to\one','D:\path\to\two','D:\path\to\four')`. It returns comparison JSON without writing files. It rejects missing/duplicate thread candidates, source/build/fixture mismatches, unsupported workloads, nonfinite/non-normalized vectors, parity failures and missing Windows memory evidence. Choose a new report path when saving its output.

## Workload and acceptance

Schema 2 of the phase probe uses three generated RGB fixtures: a 64×64 red square, a 240×80 color-gradient landscape and a 48×192 checkerboard portrait. Their bytes/shapes and first native image/query vectors are retained for comparison. Two passes through one image/text session plus a separate text-only session produce **six image encodes and nine query encodes per process**. Every vector must have 512 finite, unit-normalized values. Reuse/text-only reload differences must remain below a component delta of `1e-5`. Cross-thread source hashes, model keys, fixture hashes and every saved vector must also be checked before accepting parity.

The original schema-1 reports remain unchanged historical evidence with their earlier two-image/three-query red-only workload. Do not combine those timings with the expanded workload as if they were the same experiment. The `image` and `query` fields still retain the first red vectors for reference checks; `cases` holds all three inputs in schema 2.

Windows phase snapshots report current working set/private bytes and the OS's cumulative process peak working set. They include the complete test process, not just graph allocations; a session drop need not immediately return all allocator memory. Intra-op threads are configured **per graph session**, not as a process-wide CPU cap: the image/text worker owns separate text and vision sessions/pools. This experiment does not establish aggregate scheduling, pool spinning, UI responsiveness, cancellation latency, long-run memory stability or release resource budgets.

A faster candidate is not permission to change the default. Representative inputs, broader parity, process/worker resource budgets and cancellation behavior still need acceptance. GPU, installed offline behavior and authorized exact-head remote CI remain separate gates. Only generated inputs and existing pinned models are used; no personal media/XMP, previous search database or archived experiment is modified.

## Local results — November 12, 2026

All three explicit optimized-hot-path probes passed on the same 12-logical-processor host, with matching selected source/model/fixture hashes. Across every saved image/query vector, **maximum cross-thread component delta was zero and minimum cosine similarity was 1**. Each run also passed reuse/text-only-reload checks and final bundle reverification. In total the matrix performed 18 image encodes and 27 query encodes.

| Intra-op threads per session | Mean image time (6 encodes) | Mean vision stage | Mean warm query (6 queries) | Process peak working set | Final working set / private bytes |
| --- | --- | --- | --- | --- | --- |
| 1 | 13.418 s | 12.023 s | 0.652 s | 947.8 MiB | 43.1 / 24.8 MiB |
| 2 | 9.503 s | 8.363 s | 0.484 s | 948.1 MiB | 42.7 / 23.2 MiB |
| 4 | 5.851 s | 5.130 s | 0.298 s | 949.7 MiB | 44.1 / 27.2 MiB |

Four threads was the fastest candidate in this bounded workload, with similar observed peak working set. These are sequential local observations, not controlled release benchmarks: OS caches and other machine activity were not controlled. Two passes and three generated cases cannot establish representative accuracy, UI responsiveness, pool-spinning cost, cancellation latency or long-run resource safety. **Shipping constructors remain at one thread.** The next implementation step is a bounded foreground/background CPU policy with pool/ownership/cancellation checks before adopting a faster default.

Validation: four fast Gemma tests passed, four explicit model probes were ignored in that fast run, and the three matrix probes separately passed. Clippy on all targets with warnings denied, Rust formatting, PowerShell parsing and Git whitespace checks passed. The runner rejected unsupported counts without creating an output directory. The comparer passed the real matrix and rejected deliberately altered fixture hashes, source hashes and missing memory evidence in disposable copies. All 68 original mixed-worktree preservation hashes were unchanged. No frontend source/IPC change occurred, so frontend checks were not repeated.

Evidence is retained under `D:\ChatGPT Files\Open Photo Generated Files\2026-11-09\gemma-evaluation\thread-probe-v1-1`, `thread-probe-v1-2`, `thread-probe-v1-4` and `thread-comparison-v1.json`. Workspace evidence includes `audit-output/windows-gemma-thread-fast.log`, `windows-gemma-thread-comparison-v1.json`, `windows-gemma-thread-runner-guards.log`, `windows-gemma-thread-comparer-guards.log` and `windows-gemma-thread-clippy.log`. Previous reports/models remain intact. No push, PR, remote CI, merge or installed-app acceptance occurred.
