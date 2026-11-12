# Native Gemma CPU reuse and reload diagnostics

This focused follow-up to local Windows 0.56.141 measures the native Rust backend directly. It does not change application inference, models, settings, databases or release versions. The JavaScript experiment remains archived. No new model download or personal-library access is required.

## Reproduce locally

Use the existing Windows Rust/MSVC development environment. Keep Cargo's target directory, temporary files and reports in the selected generated-files location on D:. Set `OPENPHOTO_GEMMA_BUNDLE` to the existing complete pinned ten-file Gemma directory, and `OPENPHOTO_GEMMA_LIFETIME_OUTPUT` to a **new** JSON filename in an existing directory outside that model tree. Then run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --lib ai_gemma::lifetime_tests::native_cpu_reuse_and_reload -- --ignored --exact --test-threads=1 --nocapture
```

The test is deliberately ignored during ordinary regression runs: it requires explicit local model paths and performs real CPU inference. It never downloads weights. The report is opened with `create_new`, and the full pinned bundle is verified before and after the probe. A failed attempt may leave an empty reserved report; choose a new output filename when retrying.

## Scope

Each isolated test process performs two full image/text session lifetimes. Each lifetime reuses its session for two passes across three generated RGB patterns: a square gradient, a landscape red/blue split and a portrait checkerboard. It then drops that session, loads a text-only session, verifies that no vision session exists and repeats the three text queries.

That totals 12 image encodes and 18 text encodes per process. All outputs must contain 512 finite values with unit norm. Reuse, full reload and text-only execution must remain within an absolute component delta of `1e-5` from the first native output. Fixture and first-output vector SHA-256 hashes allow independent process reports to be compared. This is a native repeatability check; upstream numerical equivalence remains covered by the separate migration probe.

The report records load/inference durations and Windows process memory after every phase, including explicit session drops. `workingSetBytes` and `privateBytes` are phase snapshots. `processPeakWorkingSetBytes` is the operating system's cumulative peak for the entire test process, including startup and any transient allocations between snapshots. It is not per-session ownership or a continuously sampled private-byte peak. Session drop does not guarantee the process allocator immediately returns memory to Windows.

## Observed local result — November 12, 2026

The explicit native probe passed: 12 image encodes and 18 text encodes, zero maximum component delta across reuse/reload, all finite unit-normalized vectors, and the pinned bundle reverified. The test process completed in 293.69 seconds; the report's 282.193-second interval excludes initial admission/report setup. Three fast Gemma regression tests also passed; three explicit model tests were ignored in that fast run. Clippy on all targets with warnings denied, Rust formatting and Git whitespace checks passed. No frontend behavior changed, so frontend tests/builds were not repeated.

| Measurement | Observed value |
| --- | --- |
| Image inference (12 generated inputs) | 14.188–16.393 seconds; mean 15.341 seconds |
| Query inference in image/text session (12 queries) | 0.641–0.811 seconds; mean 0.727 seconds |
| Query inference in text-only session (6 queries) | 0.655–0.835 seconds; mean 0.741 seconds |
| Image/text session loading, including bundle verification | 16.060 and 17.784 seconds |
| Text-only session loading, including bundle verification | 17.526 and 18.728 seconds |
| OS cumulative peak working set after each image lifetime | 951.5 and 955.2 MiB |
| Working set after final text-only session drop | 49.6 MiB (initial 14.0 MiB) |
| Private bytes after final text-only session drop | 29.2 MiB (initial 5.2 MiB) |

These timings include local machine and storage conditions; lint compilation overlapped part of the run. They are diagnostic observations, not comparative benchmark results or product budgets. Two lifetimes show substantial memory release, with retained process memory above startup; they do not prove long-running stability.

Evidence remains local: `audit-output/windows-gemma-lifetime-fast.log`, `audit-output/windows-gemma-lifetime-v1.log`, `audit-output/windows-gemma-lifetime-clippy.log`, and `D:\ChatGPT Files\Open Photo Generated Files\2026-11-09\gemma-evaluation\results-v1\windows-native-gemma-lifetime-v1.json`. All 68 files in the original mixed-worktree preservation manifest were unchanged. No app database or media/XMP write occurred. No push, PR, remote CI, merge or installer acceptance occurred.

The next performance priority is to investigate native session/verified-bundle reuse, especially the text-query startup path, while preserving artifact-change checks, device/model keys, bounded ownership and cancellation. Skipping verification to improve timing would not satisfy that requirement. Image throughput also needs further profiling before representative-library resource acceptance.

## Acceptance limits

This bounded diagnostic cannot establish a production resource budget, absence of a long-running leak, concurrent cancellation behavior, real-photo accuracy, GPU compatibility or installed-app readiness. Those remain release gates. It reads no source media/XMP and opens no app database. No frontend behavior changes, so frontend tests/builds need not be repeated for this test-only change.
