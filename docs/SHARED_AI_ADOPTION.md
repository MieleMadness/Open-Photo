# Shared AI adoption — 0.56.20

## Bounded quarter-turn OCR fallback

Empty upright OCR results at or below eight megapixels now probe both quarter turns. Confident candidates with at least three alphanumeric characters are mapped back into the source frame with correction metadata; existing recognized text is preserved. Both generated quarter-turn directions pass CPU/automatic acceptance, alongside upright/±5° controls. A new OCR revision requires reindex while keeping old rows until successful replacement; semantic/face keys and the shared contract are unchanged. See [limits and verification](QUARTER_TURN_OCR.md). Offline's runtime and separate encrypted family storage are unchanged.

## OCR rotation characterization

New test-only generated diagnostics confirm upright/±5° text on CPU/automatic mode, but 90° pixel-rotated text returns no regions in both modes. The saved report distinguishes a completed diagnostic from recognition success; 90° support is not established. Strict Clippy, rustfmt and 127 native regressions pass (thirteen optional ignored). See [scope and commands](POSITIVE_OCR.md). Binaries, versions, OCR keys, shared contract and protected Offline storage remain unchanged; orientation-aware OCR is still open.

## Closer OCR layout verification

The test-only layout generator now includes closer lines and neighboring same-row text groups. Both cases pass CPU/automatic text, crop-bounds and source-preservation checks; close-line crops have an observed ten-pixel gap in both modes. The earlier three fixtures were rerun successfully, for ten passing case/mode combinations. Strict Clippy, rustfmt and 127 native regressions (twelve optional ignored) pass. See [scope and evidence](POSITIVE_OCR.md). No binary/version, index-key, shared-contract or storage changes; real tables, overlaps and broad accuracy remain separate gates.

## OCR layout verification follow-up

Test-only generated layout acceptance now passes three additional cases in both CPU/automatic modes: separated bold lines, regular text near the top-left edge and bold text near the right edge. Text matches, crops stay within the source image and source hashes remain unchanged; observed region counts are 2/1/1 in each mode. Optimized layout acceptance, 127 native regressions (twelve optional ignored), strict Clippy and rustfmt pass. See [fixture scope and commands](POSITIVE_OCR.md). No app/frontend rebuild, version/index-key change, private fixture or publication; both applications' existing binaries/storage are unchanged.

## Positive OCR crop correction

The generated `EXIT 123` fixture exposed a real crop error: full-pipeline CPU/automatic recognition returned `Xt123`, while direct recognition returned `EXIT123`. Area/perimeter expansion of component rectangles fixes this example. Both OCR index keys include a new crop revision, requiring OCR reindex; semantic/face keys, model pins, shared contract and protected Offline storage are unchanged. See [reproduction, migration and limitations](POSITIVE_OCR.md). This is a positive smoke example, not general accuracy or cross-app equivalence.

## Raw face/OCR numerical consistency

Test-only optimized diagnostics now compare CPU/automatic raw heads/maps/scores before thresholding across 447,208 values on generated inputs. All meet `0.001 + 0.001 * abs(cpu)` absolute-error bounds; maximum absolute error is about `2.5034e-6`. SFace raw-vector cosine is `0.9999999999981488`. Recovery is disabled and traces confirm DirectML execution in each automatic stage. The OCR reference probability map is zero, so its cosine is undefined and positive text-detection coverage remains open. See [scope and reproduction](AI_PROVIDER_VERIFICATION.md). The 126 native regressions, strict Clippy and rustfmt pass; binaries, versions, shared contract and storage are unchanged.

## Face/OCR provider attribution follow-up

Test-only optimized diagnostics confirm DirectML events in YuNet (91), SFace (one fused event), OCR detection (162) and OCR recognition (290 plus two CPU events) on generated inputs. Recovery is disabled for these sessions; automatic failures are reported instead of hidden by fallback. Explicit CPU references and all automatic stages succeeded in this run. See [provider verification](AI_PROVIDER_VERIFICATION.md) for raw evidence, limitations and commands. The 126 native regressions, strict Clippy and rustfmt pass. Normal app behavior/version, shared contract and both applications' existing executables/storage are unchanged; no frontend or app build was repeated.

## Face/OCR execution recovery

YuNet, SFace and OCR detector/recognizer execution now use the same bounded recovery controller as semantic inference, with stage-specific approved model slots. A returned automatic runtime error permits one CPU rebuild/replay; recovered stages retain CPU state. Metadata, alignment/decoding, tensor construction and output validation stay outside retry. Float-output copies reject nonfinite values; valid model/preprocessing/index identity is unchanged. Per-photo face transactions and OCR completion writes remain in place. See [provider verification](AI_PROVIDER_VERIFICATION.md) for generated-input tests and limits. Offline's runtime and separate encrypted family storage are unchanged.

## Semantic execution recovery

Returned automatic semantic image/text execution errors now get at most one fresh CPU rebuild/replay through a recoverable session. Model pins are reverified when rebuilding, prepared pixels/tokens are reused, and image batches remain on the recovered CPU session. Decode/output/normalization errors do not retry; failed CPU recovery cannot loop. Model identity, preprocessing, source preservation, per-photo database writes and Offline's encrypted family storage are unchanged. See [provider verification](AI_PROVIDER_VERIFICATION.md) for controlled-fault tests, unchanged batch-boundary cancellation and outstanding face/OCR, driver-loss, low-memory and accuracy gates.

## CPU initialization recovery

All six Open Photo ONNX model loaders now share one factory that verifies owned model bytes before attempting initialization. Automatic configuration/creation failure gets one fresh CPU attempt from the same immutable buffer; explicit CPU mode attempts once. Hash/bundle checks and post-load model contracts are outside retry, and double failure retains both causes. No asset reopen, new model, index revision or protected-storage change is introduced. See [provider verification](AI_PROVIDER_VERIFICATION.md) for the controlled fault test and scope. This does not retry failures during inference or change Offline's runtime/encrypted family data.

## DirectML options and actual provider execution

Automatic session setup now disables memory patterns and parallel execution as required by DirectML. Explicit optimized synthetic acceptance confirms mixed DirectML/CPU vision execution (336/104 profiled node events), CPU/automatic semantic-vector consistency and CPU-only execution after deliberate invalid-adapter registration failure. See [provider verification](AI_PROVIDER_VERIFICATION.md) for scope and evidence. Provider availability alone is not acceleration evidence. The common setup serves semantic, face and OCR sessions, but live DirectML face/OCR acceptance and CPU retry after later execution failures remain separate work. Shared contract, pins, preprocessing and valid index identity are unchanged; Offline's runtime and encrypted storage are unchanged.

## Isolated native search acceptance

Development 0.56.12 adds fresh Windows QA profiles for native storage, preview caches, Tauri directories and explicitly built InPrivate WebView2 windows. The staged release now passes actual packaged-WebView2 settings/scan/preview checks, CPU semantic image indexing/text retrieval, all six database paths and persisted synthetic-gallery reload. Profile reuse and browser storage conflicts reject with exit 1. See [QA profiles](QA_PROFILES.md) for reproducible checks, the failed window-config isolation gate and correction, and remaining scope. Normal storage locations and valid semantic indexes remain compatible; no private storage is shared with Offline. This does not establish GPU behavior, accuracy, low-memory performance or cross-app equivalence.

## Local release follow-up

The normal Windows release build now passes locally. An unsigned portable preview has been staged and audited: seven pinned models, eleven native DLLs and nine video binaries, with required notices. The new PowerShell 7 checker rejects unexpected root DLLs and checks video binaries against the pinned original ZIP. Optimized CPU acceptance passes using those staged models, with `debug_assertions: false` recorded in the test report. See [portable preview verification](PORTABLE_PREVIEW.md) for reproducible steps, executable digest and scope. These QA/test-only changes do not change the app version or runtime source.

The app GUI was not launched because startup restores the existing native profile; WebView2 data isolation alone is insufficient. The release-mode test uses synthetic input and does not prove staged-executable GUI behavior. GPU, low-memory performance, accuracy and matched-fixture cross-app equivalence remain pending. No installer, signing, download, publication or remote workflow was involved in this follow-up.

## Exact verified-byte loading

All semantic, face and OCR ONNX sessions now use the standard owned-session `commit_from_memory` API, and tokenizer parsing uses `from_bytes`. `verified_model_bytes` reads from one read-only file handle, requires a regular file, hashes under the existing 2 GiB ceiling and compares the reviewed slot pin before allocation. It rewinds that same handle, fallibly reserves bounded capacity, reads at most the observed size plus one byte and rechecks the copied buffer. Windows sharing denies writes/deletion during verification/copy; the copied bytes are independently pinned on every platform. Changing or replacing the path afterward cannot change the owned buffer loaded by the parser/runtime.

This closes the previously documented verify-then-reopen boundary for these AI inference paths. Inventory/status fingerprinting still reports observations, while execution uses exact verified bytes. Model pins, preprocessing, complete cache identity, storage and valid 0.56.5+ index compatibility are unchanged. A synthetic regression verifies the old copy remains stable after file replacement and subsequent corrupt/empty reads reject. Temporary model buffers are dropped immediately after session creation. Loading now requires an in-memory asset copy as well as runtime memory; low-memory/performance calibration remains separate work, and allocation failure is reported rather than intentionally bypassing checks.

Final 0.56.9 verification passes 118 native tests (six optional ignored), 78 frontend tests, TypeScript/production frontend build, rustfmt, strict Clippy, vendored fingerprints and a Windows native debug build. Explicit real CPU acceptance passes with all seven cached public assets using the new memory-loading path: semantic text/image, face detection/embedding, OCR, shared identity/scoring, repeated text consistency and generated-source preservation remain valid. No download, private fixture, remote workflow or installer/release build occurred. Shared-crate tests were not repeated because its snapshot is unchanged; GPU/fallback, low-memory performance, full UI and matched-fixture cross-app equivalence remain separate gates.

## Shared model fingerprints

Open Photo's existing `fingerprint` adapter now calls contract 0.1.2 `fingerprint_asset` with its existing explicit 2 GiB ceiling. The reviewed snapshot is from Offline commit `649e885bd5728ad5f55341ebf509c561ab43a6a3`. Nonempty streams are hashed in bounded chunks; reads stop at the host limit plus one byte and read errors reject. Returned byte counts/digests continue through the same supported-model and installation checks. This preserves Open Photo's policy without widening Offline's exact-pin verifier, which still caps assets at 1 GiB.

A fingerprint is an observation, not approval: expected hashes must still come from reviewed metadata. At the 0.56.8 checkpoint this adapter did not close path-reopen races; the verified-byte loading section above describes the 0.56.9 fix for AI inference. No model, index revision, schema, source-photo handling or private storage changes. Existing valid 0.56.5+ semantic indexes remain usable; no redownload is required.

0.56.8 checks pass: eleven vendored tests, 117 Open Photo native tests (six optional ignored), 78 frontend tests, TypeScript/production frontend build, rustfmt, strict Clippy, reviewed snapshot fingerprints and a Windows native debug build. Explicit real CPU acceptance passes with seven cached public assets and generated images, including shared identity/scoring and source preservation. Canonical library tests and Offline's 53 native tests also pass after the common hashing refactor (two optional Ollama tests ignored). No downloads, private fixtures, remote workflows, installer/release builds or new accuracy/GPU/cross-app equivalence claims are included.

## Production shared ranking

Photo similarity and text-to-photo search now use the shared model-aware similarity implementation. Database queries first select only the current complete model-space revision, and the scorer independently checks that revision against the approved space before comparing exact-dimension vectors. Invalid, zero and nonfinite values reject before result sorting. Max-based scaling avoids overflow/underflow for extreme finite values and returns bounded finite cosine scores.

This reuses the 0.56.5 identity; current valid 0.56.5 indexes do not need another rebuild for this ranking-only change. Older vision-only indexes still need reindexing as described below. No model, prompt, embedding output, asset-loading policy, schema or private-data storage change is introduced. Open Photo adopts production shared scoring here; Offline's scorer is unchanged, so cross-app output/index interchangeability is not implied.

The first locked native command detected the unsynchronized version in Cargo.lock before running tests. Metadata was corrected under patch 0.56.7; no dependency checks were bypassed.

Final 0.56.7 verification passes 117 native tests (six optional ignored), 78 frontend tests, TypeScript/production frontend build, rustfmt, strict Clippy, snapshot fingerprints and native Windows debug build. Explicit real CPU acceptance also passes with seven cached public assets and generated images: the exact production scoring helper agrees with shared similarity within 1e-6, output norms/repeat consistency remain valid, and face/OCR/source-preservation checks pass. No private fixture, download, remote CI or installer/release build was involved. The ten shared-library tests were not repeated for this app-only adapter change; their snapshot is unchanged. GPU/fallback, accuracy, full search-UI acceptance and cross-app output equivalence remain separate verification gates.

## Production semantic cache identity

Open Photo now consumes shared contract 0.1.1 from canonical commit `97c726aa780133aec0abecd983e163a45cfe2954`. Both supported-bundle and supported-vision validation return `EmbeddingSpace::revision()`, covering the ordered text/vision model pair, tokenizer pin, preprocessing revision `openphoto-openclip-oriented-v2-l2f64-v1`, and 512 dimensions. Existing asset hash checks remain in place before returning that revision. Image-only validation identifies the reviewed pair expected for later queries; it does not load the text model or bypass bundle validation when text inference runs.

**Reindex existing semantic entries after updating.** Legacy vision-only keys no longer match, so those entries are excluded until the existing indexing action recomputes them. Rows are retained and replaced only as reindexing succeeds; original photos are unchanged. No model redownload or database schema migration is required. The new SQLite regression verifies legacy rejection, retention and successful replacement in memory. This changes Open Photo's semantic cache identity only; it does not share its database or make Offline's EmbeddingGemma vectors compatible.

The canonical revision is a bounded SHA-256 identity using a domain separator, the model-bundle and tokenizer hashes, a length-prefixed preprocessing revision and little-endian dimension count. Shared tests verify that every compatibility-field change changes the key. The snapshot fingerprint check records this reviewed update.

0.56.5 verification passes ten shared tests, 116 native tests (six optional ignored), 78 frontend tests, TypeScript/production frontend build, rustfmt, Clippy with warnings denied, snapshot fingerprints and a native Windows debug build. Explicit real CPU acceptance also passes using seven cached public assets and generated images, including assertions that production text/image validation return the same shared cache revision. The JSON evidence includes that revision. No private fixture, download, remote CI or installer/release build was involved; accuracy, GPU/fallback and cross-app output equivalence remain unverified.

## 0.56.4 live CPU acceptance — November 13, 2026

The explicit ignored bundled-model test now passes with all seven cached, pinned public assets and generated images. It exercises semantic text/image inference through the adopted validator, face detection/embedding and OCR, and verifies that the generated source image is unchanged. The strengthened test constructs the shared model-pair identity from the verified text/vision/tokenizer pins, checks unit-norm outputs, scores a real text/image pair with the shared similarity API, and verifies repeated text similarity above 0.999. Clippy with warnings denied passes. No new downloads or private photo fixtures were used.

Run explicitly with `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline ai_models::tests::bundled_ai_models_acceptance -- --ignored --exact --nocapture`. `OPENPHOTO_AI_BUNDLE_DIRECTORY` selects the already prepared asset directory; `OPENPHOTO_AI_ACCEPTANCE_OUTPUT` optionally writes a new JSON report and refuses overwrite. Both runs passed: the original acceptance and its strengthened identity/scoring follow-up. Ordinary unit tests keep this expensive model check opt-in. App binaries/version are unchanged by this test-only update; frontend and normal native suites were not repeated.

At the 0.56.4 checkpoint the identity was only used for smoke acceptance; production cache identity adoption is now described above. Actual CPU outputs are verified, but this is not a recognition/retrieval accuracy benchmark, GPU/fallback verification, file-picker/UI acceptance or proof of cross-app output/index equivalence. Production shared scoring and matched-fixture comparison between apps remain pending.

Open Photo initially adopted the `42a9e94` snapshot in 0.56.4. The current 0.1.1 update is described above. Vendored files are byte-for-byte copies; `vendor/local-ai-contract/PROVENANCE.json` records their source and SHA-256 digests. `scripts/check-shared-ai.ps1` verifies the snapshot without requiring another checkout or network access. Updates must be reviewed, copied from the canonical source, recorded in provenance and tested; the verifier is a drift check, not a signature or independent trust source.

The path dependency is internal to this repository. No machine-specific path, new GitHub repository, submodule or remote fetch is required. The crate's `sha2` dependency is already used by this app. Rust 1.92 is now the declared minimum; exact-minimum testing remains separate from the installed compiler.

Semantic text and image inference pass their 512-value outputs through `ai_runtime::normalize_semantic_embedding`, which uses shared validation to reject nonfinite, zero and wrong-length vectors. Norm accumulation is float64, avoiding overflow/underflow for finite float32 inputs. Originals are not mutated. A native regression exercises invalid and extreme values. Existing text/image model pins, preprocessing, runtime provider policy and index formats remain intact; no private storage is shared with Offline.

This adopts vector validation, not shared model loading or interchangeable indexes. The shared verifier's 1 GiB asset ceiling differs from this app's 2 GiB limit, and the applications' YuNet pins differ. Do not substitute their loaders blindly. Production identity adoption is described above. Production shared scoring/loading and matched-fixture cross-app inference acceptance remain future work. No private photo or archive fixtures were introduced.

Validation: nine vendored crate tests, 115 native tests (six optional tests ignored), 78 frontend tests, TypeScript, production frontend build, rustfmt, Clippy with warnings denied, and the native Windows debug app build pass locally. Vendored fingerprints match. The vendored README preserves upstream snapshot context; this document describes current Open Photo adoption. No remote CI, installer/release build, live bundled-model acceptance or recognition-accuracy claim is included in these results.
