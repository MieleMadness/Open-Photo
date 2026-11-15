# Positive OCR crop verification — 0.56.17

The later [0.56.20 quarter-turn fallback](QUARTER_TURN_OCR.md) supersedes the historical 90° limitation recorded below for eligible empty-result images. It adds an eight-megapixel probe guard and new OCR cache keys; OCR must be reindexed again when updating from 0.56.17. Earlier fixture results remain historical measurements.

The generated `EXIT 123` sign exposed an actual pipeline error in 0.56.16. Both CPU and automatic mode detected a crop at `(114,66)-(545,148)` and returned `Xt123`, while a known full-line crop correctly returned `EXIT123`. The crop omitted leading characters. Failed diagnostics remain in local `OpenPhoto-v0.56.16-positive-ocr/`.

The fix expands connected-component rectangles using `area * 1.5 / perimeter` in detector-map coordinates, then applies the existing source scales and clamps to image bounds. This follows the expansion-distance idea in [PaddleOCR DB postprocessing](https://github.com/PaddlePaddle/PaddleOCR/blob/main/ppocr/postprocess/db_postprocess.py), using axis-aligned component rectangles. It does not implement the upstream contour/polygon pipeline. Rotated text, crowded layouts, neighboring-word merges and broad recognition accuracy still require representative testing.

Both CPU and automatic full-pipeline recognition now return the expected `EXIT123` on the unchanged generated sign. Native acceptance binds the fixture to a manifest SHA-256, saves detector boxes, full-pipeline regions/text and direct-crop recognition before checking expectations, and verifies source preservation. This is one positive smoke example, not an accuracy benchmark or GPU attribution test.

## Reindex OCR

Both OCR cache keys now include `dbrect-unclip1.5-v1`, since cropping changes recognized text. Run the existing **Index library text** action after updating. Old rows remain stored and are excluded from current OCR search until reindexed successfully; the existing per-photo upsert then replaces them. A synthetic in-memory SQLite regression verifies stale rejection, retention before success and replacement. Semantic and face keys, model pins and original photos are unchanged.

## Reproduce locally

Use Windows PowerShell to render the literal text with an installed Arial font. No font binary or private photo is supplied to the repository; font identity and generated PNG hash are recorded in `fixture.json`. Choose fresh output directories.

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/create-ocr-fixture.ps1 -OutputDirectory <new-fixture-directory>
$env:OPENPHOTO_AI_BUNDLE_DIRECTORY=(Resolve-Path src-tauri/resources/ai-models).Path
$env:OPENPHOTO_OCR_POSITIVE_FIXTURE_DIRECTORY='<generated-fixture-directory>'
$env:OPENPHOTO_OCR_POSITIVE_OUTPUT='<new-evidence-directory>'
cargo test --release --lib --manifest-path src-tauri/Cargo.toml --locked --offline ai_models::tests::positive_ocr_acceptance -- --ignored --exact --nocapture
```

For staged WebView2 verification, pass `-PositiveOcrFixture <generated-fixture-directory>` to `scripts/verify-native-profile.ps1`. The helper copies the verified generated PNG into its fresh QA library, checks positive OCR text, duplicate-path indexing and lookup by `EXIT`, and verifies source bytes remain unchanged. Normal app checks use no injected fault. Never substitute a private library for these fixtures.

## Verified November 15, 2026

The corrected box is `(35,49)-(624,164)`, covering the leading characters. CPU and automatic full-pipeline recognition both read `EXIT123`. The staged Windows app also returns `EXIT123`, indexes one entry/skips its repeated path and finds it by `EXIT`. Evidence: local `OpenPhoto-v0.56.17-positive-ocr/diagnostics.json` and `openphoto-qa-fec1dc378dcc4874aa50b0ee32643fff/acceptance.json`. The generated fixture hash is `c0a9444985705228a9807765ac663678ecace3996c3536e1f392d9d09b63c064`.

Checks pass: 127 optimized native tests (eleven optional ignored), explicit positive CPU/automatic acceptance, all-seven-asset CPU smoke, 78 frontend tests, strict Clippy, rustfmt, shared snapshot fingerprints, frontend production build, normal local Windows release build and resource audit (seven models, eleven native DLLs, nine video binaries). Packaged semantic/face/OCR batches, positive OCR search, profile isolation and reload checks pass. The unsigned executable SHA-256 is `f980e84ca7e8e132fc75635f81b0f5aa171bc2008b46e979c9e15e15b448ab95`. No private fixture, model download, push, remote workflow, installer, signing or publication occurred.

## Generated layout follow-up

Test-only layout acceptance now checks three additional generated Arial cases on CPU and automatic mode:

| Case | Expected normalized text | Observed regions, CPU/automatic |
| --- | --- | --- |
| Two separated bold lines | `EXIT123OPEN456` | 2 / 2 |
| Regular text near top-left edge | `EXIT123` | 1 / 1 |
| Bold text near right edge | `OPEN456` | 1 / 1 |

All six runs return the expected text. Automated checks require nonempty matching text, positive crop sizes within source bounds and unchanged source hashes. Region counts above are recorded observations. The two-line fixture has a generous line gap; tightly packed text, rotations, overlapping words, other fonts/languages and real photographs still need testing. This sample matrix does not establish broad OCR accuracy or guarantee identical layout behavior on other devices.

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/create-ocr-layout-fixtures.ps1 -OutputDirectory <new-layout-directory>
$env:OPENPHOTO_AI_BUNDLE_DIRECTORY=(Resolve-Path src-tauri/resources/ai-models).Path
$env:OPENPHOTO_OCR_LAYOUT_FIXTURES='<generated-layout-directory>'
$env:OPENPHOTO_OCR_LAYOUT_OUTPUT='<new-layout-evidence-directory>'
cargo test --release --lib --manifest-path src-tauri/Cargo.toml --locked --offline ai_models::tests::ocr_layout_acceptance -- --ignored --exact --nocapture
```

The PowerShell execution-policy flag applies only to the launched process; no machine policy is changed. The generator records filenames, dimensions, expected text, font identity and PNG hashes. No font binary or private photo is redistributed. The test saves all diagnostics before checking expectations.

Local evidence is `OpenPhoto-v0.56.17-ocr-layout-fixtures/fixtures.json` and `OpenPhoto-v0.56.17-ocr-layouts/diagnostics.json`. Optimized layout acceptance, 127 native regressions (twelve optional ignored), strict Clippy and rustfmt pass. These additions are `cfg(test)` only; no application rebuild, frontend rerun, version change, new OCR key revision, private fixture, model download, remote workflow or publication occurred. Existing v0.56.17 update/reindex guidance above still applies.

## Closer spacing follow-up

The generator now accepts `-Crowded`, producing a separately identified v2 fixture manifest. It renders two bold lines 68 pixels apart at their draw origins, and two neighboring bold text groups on one row. Both cases read `EXIT123OPEN456` on CPU and automatic mode. The close-line case returns two regions with an observed ten-pixel vertical gap in both modes; the same-row groups return one region containing the complete text. These are observations on the saved runs, not a guarantee that arbitrary nearby regions never overlap or merge.

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/create-ocr-layout-fixtures.ps1 -OutputDirectory <new-crowded-directory> -Crowded
$env:OPENPHOTO_OCR_LAYOUT_FIXTURES='<generated-crowded-directory>'
$env:OPENPHOTO_OCR_LAYOUT_OUTPUT='<new-crowded-evidence-directory>'
# Keep OPENPHOTO_AI_BUNDLE_DIRECTORY set to prepared public models.
cargo test --release --lib --manifest-path src-tauri/Cargo.toml --locked --offline ai_models::tests::ocr_layout_acceptance -- --ignored --exact --nocapture
```

The test supports the original three-case manifest and the new two-case manifest separately. Both matrices were rerun, totaling ten successful CPU/automatic case runs with exact normalized text, bounded regions and unchanged source hashes. Strict Clippy, rustfmt and 127 native regressions (twelve optional ignored) pass. Evidence: `OpenPhoto-v0.56.17-ocr-crowded-fixtures/`, `OpenPhoto-v0.56.17-ocr-crowded/diagnostics.json` and `OpenPhoto-v0.56.17-ocr-layout-compat/diagnostics.json`.

This follow-up changes only test code and its generator. The application binary/version, OCR cache keys and previous update/reindex guidance are unchanged. No frontend/app rebuild, private fixture, model download, remote workflow or publication occurred. The same-row fixture is not a multi-column document test; real tables, denser/overlapping text, rotations, other fonts/languages and broad accuracy remain unverified.

## Rotation diagnostics

The generator accepts `-Rotated` as a separate mode, producing upright, -5°, +5° and 90° `EXIT 123` fixtures. The small tilts are rendered around the canvas center; the 90° case rotates the complete bitmap and swaps its dimensions, preserving every character. These PNGs contain rotated pixels without an orientation tag, so this does not test EXIF-based correction.

On November 15, CPU and automatic mode both return `EXIT123` for upright and ±5° inputs. Both return empty text and zero regions at 90°. That quarter-turn recognition case **fails**; the diagnostic itself completes because only the upright positive control is required to match. Rotation outcomes are saved rather than assumed supported. All source hashes remain unchanged and returned regions, where present, are within source bounds.

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/create-ocr-layout-fixtures.ps1 -OutputDirectory <new-rotation-directory> -Rotated
$env:OPENPHOTO_AI_BUNDLE_DIRECTORY=(Resolve-Path src-tauri/resources/ai-models).Path
$env:OPENPHOTO_OCR_ROTATION_FIXTURES='<generated-rotation-directory>'
$env:OPENPHOTO_OCR_ROTATION_OUTPUT='<new-rotation-evidence-directory>'
cargo test --release --lib --manifest-path src-tauri/Cargo.toml --locked --offline ai_models::tests::ocr_rotation_diagnostics -- --ignored --exact --nocapture
```

`-Crowded` and `-Rotated` are mutually exclusive. Evidence: local `OpenPhoto-v0.56.17-ocr-rotation-fixtures/fixtures.json` and `OpenPhoto-v0.56.17-ocr-rotation/diagnostics.json`. Strict Clippy, rustfmt and 127 native regressions pass (thirteen optional ignored). These are test-only changes: no application/frontend rebuild, version/index-key change, private fixture, model download, remote workflow or publication. The existing v0.56.17 executable remains the build from runtime source `d3d7447`.

Orientation-aware OCR is still a development gap for pixel-rotated text. The successful ±5° sample is not a general skew guarantee. More angles, real photographs, vertical scripts, tables, fonts/languages, broad accuracy and actual driver/memory-pressure cases remain open. No automatic rotation feature or confidence-based orientation heuristic was added.
