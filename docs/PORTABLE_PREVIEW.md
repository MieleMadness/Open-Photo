# Local Windows portable preview

For development 0.56.12 and later, [isolated QA profiles](QA_PROFILES.md) provide a separate native/browser test launch. The 0.56.9 results below remain a historical checkpoint; normal launches still use the existing profile.

The unsigned 0.56.9 preview is a local QA artifact, not a published release or installer. Keep the entire folder together. It includes the executable, native DLLs, `bundled-ai/` and `video-engine/`. Windows WebView2 is still required. The executable uses the normal Open Photo application profile; this folder does not provide profile isolation.

## Build and stage

From the repository with the supported Node/Rust/MSVC tools installed, run:

```powershell
npx tauri build --no-bundle -- --locked --offline
$env:TAURI_ENV_DEBUG='false'
./scripts/prepare-native-runtime.ps1
```

Cargo's `--offline` applies to Cargo. The existing preparation scripts may download missing model/video resources; the recorded run used already cached, hash-verified assets and made no downloads. `--no-bundle` skips the bundle hook, so native-runtime preparation is explicit here.

Create a fresh output directory. Copy `src-tauri/target/release/open-photo.exe`, the contents of `resources/native/` to its root, `resources/ai-models/` to `bundled-ai/`, and `resources/video-engine/` to `video-engine/`. Preserve notices/manifests. Do not copy every DLL from the build output: it can contain old, unused artifacts. The inspected executable does not import `open_photo_lib.dll`.

With PowerShell 7, audit the staged folder against this matching source checkout:

```powershell
./scripts/check-portable-preview.ps1 -Directory <staged-folder>
```

The checker verifies the executable version, seven model pins, native manifest hashes and required DLLs, the independent DirectML pin, required notices, and video binaries against the pinned original ZIP in `src-tauri/target/ve/`. It rejects unexpected root DLLs. The verified ZIP cache is required; this is a developer QA check, not a self-contained end-user verifier. Native manifest consistency alone is not proof of authenticity. The executable digest must be recorded separately against the build/source evidence; version metadata alone does not identify a build.

## Recorded 0.56.9 checks

The November 13, 2026 local build at runtime source commit `b442b1e` passed the normal Tauri Windows release build and frontend build. The unsigned executable SHA-256 is `700a2e83b02e139142303ff7a17e742f39b0c0ac2ed0a14a776af819d105ff73`. The staged payload contains 43 files totaling 897,907,295 bytes. Resource audit passes for seven models, eleven native DLLs and nine video binaries. An added synthetic unexpected DLL was rejected and removed afterward.

The explicit bundled-model acceptance test also passes under `cargo test --release` using the staged models and generated input. Its JSON reports `debug_assertions: false`, CPU semantic text/image inference, face detection/embedding, OCR, shared identity/scoring, normalized vectors, repeated-text consistency and unchanged source input. This is an optimized test executable using staged assets, not GUI inference through the staged application executable.

The normal app GUI was not launched: startup restores the user's durable settings/library, and a separate WebView2 folder alone would not isolate that native profile. Private photo libraries were not used. GUI acceptance with a safely isolated synthetic profile, GPU/fallback behavior, low-memory loading, accuracy and cross-app output equivalence remain unverified. No signing, installer, publication, GitHub workflow or minimum-Rust-version verification is included.
