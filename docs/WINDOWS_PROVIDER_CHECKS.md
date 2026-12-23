# Windows AI provider checks

December 12, 2026 · [Issue #127](https://github.com/MieleMadness/Open-Photo/issues/127) · [#126](https://github.com/MieleMadness/Open-Photo/issues/126) is complete. Item 10 is blocked on access to a Windows machine without a supported DirectML adapter.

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

The first fix at `7d843751e` retained the linked vector only for the same source version, modification timestamp and embedder. A unique match is required in both directions. It required all four box coordinates and ten landmark coordinates to agree within 0.01 source pixels and all 128 vector components within 0.0002. See the [updated group rule](#group-photos-across-providers) below. These are local roundoff limits for the same crop. An incoming vector with its own assignment takes precedence. No names are inferred across photos. Appending a rescan leaves prior rows untouched. This prevention does not reconstruct previously lost associations.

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
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib ai_quality_tests::providers::paired_provider_probe -- --exact --ignored --nocapture --test-threads=1
node scripts/check-provider-traces.mjs $report directml
```

The checker pins the manifest hash, full model and preprocessing keys, fixture IDs and per-photo baseline counts. It rehashes every trace, recounts kernels and checks equivalent results and reviewed links. It rejected altered copies with a renamed fixture, a missed portrait offset by a false positive, shifted OCR counts, a negative vector difference and a changed detector key. The original post-fix report is `m10-verified-1212.json`. The pre-fix reproduction is `m10-before-1212.json`. Neither raw report contains user-library inputs.

Repeat on an independently confirmed unsupported Windows machine and use `fallback` in place of `directml`. Record that machine's adapter, driver, runtime, hardware support and any initialization errors. A CPU-only run on a supported machine cannot complete this gate. The RTX run correctly failed the fallback checker. Remote CI, installed Windows acceptance and packaging remain open.

### Recording a Windows run

Use PowerShell 7 in a prepared Windows development environment with Cargo dependencies cached, Node available and a new output directory outside the checkout, models and fixtures. For the mixed v4 corpus run the following command.

```powershell
./scripts/test-windows-ai-providers.ps1 -BundleDirectory $bundle -FixtureDirectory $fixtures -OutputDirectory $newDirectory -ExpectedProvider directml
```

Use `fallback` only on independently confirmed unsupported hardware. The argument selects expected trace behavior. It never forces an execution provider. The script records Windows, adapters, drivers and the manifest digest before running. Only a successful native probe and trace check produce `verification.json`, including runtime information, hashes of the host record and report, and any CPU session retries indicated by the trace names. Keep any failure output and record the reason the machine cannot use DirectML. No hardware capability is inferred from the adapter name or CPU counts.

## Group photos across providers

December 12, 2026. On the RTX 3060 the paired probe indexed each group and performed the explicit rescan in each mode. It compared the combined detections by location and forced the replacement of those complete result sets in disposable databases with synthetic names, in both directions. This exercises replacement of the same locations. A preference change alone skips current photos. The [follow-up](#refresh-after-a-rescan) covers faces absent from the incoming set.

| Labeled group | Indexed in each mode | After rescan | Names retained each way |
| --- | ---: | ---: | ---: |
| 2000 | 17 | 17 | 17 |
| 1998 | 31 | 31 | 31 |
| 1978 | 0 | 35 | 35 |
| 1996 | 42 | 43 | 43 |

The initial run lost two names on the panorama. A separate 1996 case then exposed one more missed match. Each had identical boxes with small landmark differences. These examples informed the correction and are now regression cases. The nine extra negative controls remained empty before and after rescan. The mixed v4 run preserved 11 portrait names in each direction, kept its 12 negatives empty and matched all 26 ordered OCR regions. All Automatic profiles showed DirectML compute. This is a quality comparison on supported hardware.

The current replacement rule requires an unchanged source version, timestamp and embedder, unique geometry in both directions and no competing incoming assignment. The usual maximum component difference remains 0.0002. Only identical boxes with all ten landmark coordinates within 0.001 pixel can use 0.0004. Every case also requires squared Euclidean distance at most 0.000002 across all 128 components. For unit vectors this corresponds to cosine similarity of at least 0.999999. Both the per-component and total limits apply. The largest group difference measured was 0.000294805 for one component and 0.000001721 overall squared distance. No cross-photo grouping threshold changed.

To reproduce, set the same bundle and report variables as above. Use a fresh report path for each of `ai-people-groups-1212` and `ai-people-extra-1211`. The third checker argument is the corresponding fixture directory.

```powershell
$env:OPENPHOTO_QUALITY_FIXTURES = $groupDirectory
$env:OPENPHOTO_QUALITY_REPORT = $newReport
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib paired_provider_probe -- --ignored --test-threads=1
node scripts/check-provider-traces.mjs $newReport directml $groupDirectory
```

The checker verifies source hashes and requires a one-to-one match to the labeled centers in both modes, including the pairing between modes. It rejected nine altered group reports and a fallback claim on the RTX run. The local native suite passed 943 tests with 26 ignored. The paired probes ran separately. Rust formatting and warnings-denied all-target Clippy passed. Reports and traces stay outside Git. The local report names are `m9-m10-groups-verified-1212.json`, `m9-m10-additional-verified-1212.json` and `m9-m10-mixed-verified-1212.json`.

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

## Refresh after a rescan

December 12, 2026. A regression test appended a named face to an unchanged photo, then forced a detector refresh with an empty result. The saved count fell from one to zero. Replacement now keeps an eligible missing record with its original box, landmarks and vector. The same transaction checks the source version, records the combined count and commits the new index. A canceled write leaves the prior rows intact.

The photo, timestamp and embedding model must still match. The saved index must be consistent and the record must have a nonempty person name, valid geometry, score and normalized vector. An overlapping incoming box or a nearly identical incoming vector prevents this carryover. The 100-face limit still applies. This policy applies to named records regardless of which scan found them. Unnamed suggestions can expire. It cannot reconstruct records already removed.

The paired group probe now also replaces each complete named set with only the other mode's ordinary index output in a fresh database. Run the group commands above with fresh reports. The checker requires saved boxes in original name order for both directions. Use the earlier checker at local `b366ff6aa` for the older reports without these fields.

- CPU to Automatic and Automatic to CPU each preserved 126 of 126 names at their labeled centers. The ordinary scans found 90 faces. Saved records accounted for the 35 additional panorama faces and one additional face in the 1996 photo.
- All nine group controls and 12 mixed controls stayed empty. The 11 portrait names and 26 ordered OCR regions matched. All four Automatic model profiles contained DirectML compute on the RTX 3060. Unsupported-device verification remains open.
- Eight changed reports failed as expected for dropped, swapped, duplicated or missing refresh evidence in either direction. The new reports are `m9-m10-groups-refresh-1212.json`, `m9-m10-additional-refresh-1212.json` and `m9-m10-mixed-refresh-1212.json`.
- The native suite passed 945 tests with 26 ignored. The three paired probes ran separately. Rust formatting and all-target Clippy with warnings denied passed.

## Unavailable adapter exercise

December 12, 2026. The Windows-only test requests the nonexistent ordinal i32::MAX. The regular app and ordinary paired probe still use default device selection. An explicit ordinal uses a different DirectML registration entry point. This exercise tests recovery after a real registration error. It cannot verify default selection on unsupported hardware.

With the mixed v4 fixtures, pinned bundle and a fresh report path as above, run

```powershell
cargo test --locked --offline --manifest-path src-tauri/Cargo.toml --lib ai_quality_tests::providers::unavailable_adapter_probe -- --exact --ignored --test-threads=1 --nocapture
node scripts/check-provider-traces.mjs $env:OPENPHOTO_QUALITY_REPORT absent
```

On the RTX 3060, DirectML returned 0x887A0002 on all four registrations. Each Automatic attempt retried once on CPU. Explicit CPU and retry traces both contained 2,862 face detector, 957 face embedder, 973 OCR detector and 9,022 OCR recognizer CPU kernels. The 11 face embeddings matched byte for byte and all 26 ordered OCR regions agreed. The probe also checks cancellation and reviewed names. The local report is `m10-absent-checked-1212.json`.

Both the adapter selection and the trace names identify the test-only run. The checker verifies the session attempts against the trace names and rejects it in hardware modes. Historical DirectML reports remain readable. Fallback reports must include default selection and startup evidence. Eleven negative checks rejected four incorrect mode claims, three altered collection files and four inconsistent startup histories. Eleven focused runtime tests, formatting and warnings-denied all-target Clippy passed.

## Offline Windows kit

Use only on owner-controlled Windows x64 machines. Build from the checkout on a prepared development PC with cached dependencies, the pinned bundle, mixed v4 fixture directory and a fresh destination outside the inputs.

```powershell
node scripts/build-windows-provider-kit.mjs $bundle $fixtures $kit
```

Keep the original kit and its manifest hash. Copy a ZIP containing the entire kit folder. Extract it on a writable local drive. Follow [the included instructions](WINDOWS_PROVIDER_KIT.txt) in PowerShell 7 with local scripts permitted. The collector needs the x64 Visual C++ runtime. Leave script policy unchanged. The diagnostic uses a private library test executable, DirectML, four models and licensed samples. It collects local measurements without using the app library. Do not publish the kit. Inspect the logs for local paths before sharing.

Bring the entire new results folder back and run the verifier on the development PC.

```powershell
node scripts/check-windows-provider-run.mjs $kit $results fallback
```

The verifier compares the kit manifest digest, machine and report checksums, startup log and raw profiles. Review the recorded adapters, drivers, startup errors and independent reason the machine lacks suitable hardware before accepting fallback. CPU-only traces alone cannot prove this. A fresh ZIP extraction on the supported RTX 3060 passed the same command with `directml`, with no startup errors, and failed the fallback check as expected. No second PC was available. The offline run is separate from the installed application and release checks.
