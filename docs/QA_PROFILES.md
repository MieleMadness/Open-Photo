# Isolated Windows QA profiles

The 0.56.16 helper extends duplicate-path indexing to face and OCR automatic batches, requiring one completed index entry and one skip in each pipeline. These generated-image app checks exercise normal execution and profile routing; controlled recovery faults run only in separate native test binaries. See [provider verification](AI_PROVIDER_VERIFICATION.md) for the stage-specific report and exclusions.

The 0.56.15 helper also creates a second generated PNG and exercises a duplicate-path automatic indexing batch: one new embedding is stored and the repeated path is skipped. The staged app retains the existing settings/gallery reload and isolation checks. Controlled execution-failure recovery is tested separately in native acceptance, not injected through the app's IPC; see [provider verification](AI_PROVIDER_VERIFICATION.md).

The 0.56.13 follow-up extends the same generated-photo wrapper to CPU/automatic indexing and text retrieval. Both pass through the staged executable; see [provider verification](AI_PROVIDER_VERIFICATION.md) for exact results, separate ORT vision-provider attribution and remaining GPU/failure-recovery gates. The 0.56.12 record below remains the original isolation checkpoint.

Development 0.56.12 adds an explicit disposable QA launch mode. Set `OPENPHOTO_QA_PROFILE_DIRECTORY` to an absolute, nonexistent directory whose parent already exists. Do not use this mode for personal libraries. Every launch requires a new directory; existing destinations, relative paths, parent traversal and setup failures stop startup with exit code 1. No normal-profile fallback is attempted.

The selected directory contains:

- `data/`: settings, media index, semantic embeddings, face/OCR indexes, video drafts and custom model slots.
- `cache/`: generated photo previews.
- `webview/`: explicitly selected WebView2 data directory, using an InPrivate session.
- `framework/`: Tauri application directories, including framework cache/log paths.

Bundled models remain read-only application resources. Updates are disabled for QA launches. Inherited `WEBVIEW2_USER_DATA_FOLDER` or `user-data-dir` browser arguments are rejected. Normal launches retain their existing native data/cache locations. This is test isolation, not encryption, a sandbox or protected family-workspace security; Open Photo can still open a folder explicitly supplied to it. It must not become a plaintext backend for protected Offline family data.

## Reproduce own-app acceptance

Build and stage a complete unsigned Windows folder using [portable preview steps](PORTABLE_PREVIEW.md), then run with Node 22 available:

```powershell
./scripts/verify-native-profile.ps1 -Executable <staged-folder>/open-photo.exe -OutputParent <existing-QA-output-directory>
```

The wrapper supplies a new GUID profile and a temporary loopback debugging port to its owned process, restores environment values afterward and closes the owned application. The Node helper creates a gradient PNG without external fixtures. It checks native settings persistence, scanning/previews, CPU image indexing and text retrieval, empty face/OCR/video stores, all six routed database files, custom-model storage, preview/browser directories and unchanged generated-source bytes. It persists a synthetic workspace and reloads the frontend to verify that its photo renders. Evidence and a screenshot remain inside that disposable profile. It also verifies actual process rejection for profile reuse and conflicting browser storage overrides. This helper must only target the application process it starts; do not connect it to an existing browser or library.

The semantic single-photo test establishes that the pipeline executes and returns a finite result. It does not measure retrieval quality, face-recognition accuracy, GPU/fallback behavior, low-memory loading, full UI interactions or cross-app model/index equivalence.

## Verified November 14, 2026

Development 0.56.12 passes 121 native tests (six optional ignored), 78 frontend tests, strict Clippy, rustfmt, TypeScript/production frontend build, shared-snapshot fingerprints and the normal local Windows release build. The complete staged unsigned folder passes resource audit for seven models, eleven native DLLs and nine video binaries. The actual packaged WebView2 acceptance passes the operations above, including one 512-dimensional CPU image embedding, a finite text-retrieval result, all six database files under the QA root and the photo rendered after workspace reload. Actual existing-profile and browser-override launches both reject with exit 1. No push, GitHub workflow or publication occurred. These are synthetic smoke checks; the separate gates listed above remain open.

## Failed gate and correction

The first 0.56.10 candidate passed unit tests but failed native acceptance: the installed `tauri-runtime` 2.12.2 conversion from `WindowConfig` omits `data_directory`. The application inherited pre-existing browser state despite the configured path. The owned test was stopped, copied QA metadata was removed without exposing contents in evidence, and the rejected staged executable was removed. No private fixture was intentionally supplied. That candidate is not a verified isolated launch.

The fix disables automatic QA window creation, uses the direct window-builder `data_directory` API and InPrivate mode, and overrides Tauri application directories as an additional safeguard. The helper now checks that the explicit browser directory is populated before invoking test operations. A subsequent strict lint gate caught an unused import; development patch 0.56.12 records the corrected version. These failed gates explain the patch increments; neither candidate was published.
