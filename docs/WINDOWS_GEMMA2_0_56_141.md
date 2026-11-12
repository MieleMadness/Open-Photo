# Windows EmbeddingGemma 2 migration — local 0.56.141

## Decision and branch

The user selected Gemma 2 for semantic search, requested removal of the separate experiment branch, and confirmed the latest verified Windows development baseline (0.56.140). Development continues in `cleanup-review-source` on `feature/windows-gemma2-0.56.141`, based on `2cf6ee621534cef429d11926d940e0f9e596ab57`. The older desktop branch was not substituted for that verified head.

Before deleting `experiment/embeddinggemma2`, its verified head `b4a818344d1a6222ff62784e32f759a4983c7a9e` was preserved as local tag `archive/gemma-evaluation-0.1.7` and verified Git bundle `D:\ChatGPT Files\Open Photo Generated Files\2026-11-09\gemma-evaluation\experiment-b4a8183.bundle`. That incremental bundle requires the retained baseline commit above. The old source checkout remains detached at the archive head; no worktree or source media was removed. Experimental history was not merged wholesale into Windows development.

## Active Windows implementation

- Photo embeddings, natural-language queries and sampled-video frame embeddings now use EmbeddingGemma 2 through the app's existing Rust ONNX Runtime dependency. No Node/Transformers.js AI runtime is required by the app.
- The exact q8 text/vision conversion is pinned at `onnx-community/embeddinggemma-2-ONNX` revision `daa72c51243991dfcaf9f9137d2c573d8f7790c0`. Ten original files total 541,792,313 bytes; complete file sizes/hashes are compiled from `config/gemma-models.json`. Audio weights are not included.
- The native encoder supplies bounded full-frame RGB patches and position IDs, matches the reference's 64-phase/fixed-point bicubic sampling, applies the search-query prefix, truncates native 768-value outputs to 512 and renormalizes. Empty/malformed/nonfinite inputs or outputs fail before publication.
- Gemma sessions explicitly use CPU with one intra-op thread for both device preferences. Automatic GPU preference continues to apply to the existing People/OCR providers; Gemma GPU support remains unvalidated and is not silently claimed. Text-only queries load no vision session; bounded photo/video workers reuse their image session.
- People, face grouping and OCR keep their existing models and APIs. Existing source admission, file/source-version checks, cancellation, worker ownership and no-overwrite publication rules remain in place.

## Cache and source preservation

Gemma uses `ai-embeddings-gemma2.sqlite`; the prior `ai-embeddings.sqlite` is neither rewritten nor reinterpreted. Image keys contain the complete conversion revision, precision, preprocessing contract, dimensions and decoder policy. Video keys identify the Gemma frame space and existing sampling/decoder policy. Pending indexing jobs reconcile to the new key, and semantic searches filter that exact space.

Cleanup's two read-only inventory endpoints now observe both databases. A regression test changes each cache independently, confirms the fingerprint changes and verifies that scanning does not mutate either store. This adds observation, not ownership proof or permission to recycle sources; recycling and undo remain disabled as before. The new private database is registered in the existing explicit installer/app-data deletion inventory; no deletion was performed during this work.

The updated settings describe Gemma search, CPU execution and the separate index. Previous search data is retained while the updated backend builds its own cache when AI is enabled. No actual personal library was indexed or used for acceptance in this development session.

## Bundle preparation and notices

`config/ai-models.json` retains seven visible service slots and adds the supporting Gemma files. Fourteen artifacts are prepared in total: ten Gemma files plus the existing four People/OCR ONNX files. Semantic readiness requires the complete pinned Gemma directory; importing a single descriptor into a semantic slot is refused because it would omit external weights/configuration.

The preparation script accepts local sources, an explicit destination/cache and `-Offline`, validates nested artifact names and hashes, and refuses an existing mismatched model artifact. The actual staged bundle is `D:\ChatGPT Files\Open Photo Generated Files\2026-11-09\windows-gemma-bundle-v1`. All fourteen assets were verified from already available files; no new model download or new large C: model staging occurred.

Apache-2.0 license text and attribution were added for EmbeddingGemma 2. The upstream [Google model card](https://huggingface.co/google/embeddinggemma-2/blob/main/README.md) and [ONNX conversion card](https://huggingface.co/onnx-community/embeddinggemma-2-ONNX/raw/main/README.md) declare Apache-2.0. Original artifact hashes remain pinned independently of mutable card text. Existing People/OCR and native-runtime notices remain retained. The Rust sampler implements the reference's numerical contract directly; it does not add a Sharp/libvips dependency to the application.

## Local verification

- Full native regression suite: **838 passed, 11 ignored**, with no failures. Ignored tests are not counted as passed.
- Affected frontend tests: **10 passed** across AI settings, dashboard, indexing and app-data ownership.
- Actual Rust model contract probe loaded both pinned ONNX graphs and the tokenizer successfully.
- Actual generated-red-image/text inference passed the unchanged cosine tolerance of 0.9999. Observed similarities to the archived verified reference were 0.9999999999999191 (text) and 0.9999999999999198 (image). Image pixel bytes, position IDs and token IDs matched their reference hashes exactly.
- The first image attempt exposed a centered-resize/affine mismatch. Input-level diagnostics identified the sampling difference; fixed-point affine compatibility corrected it. The tolerance was not lowered. The exact pixel hash is now a fast regression assertion.
- Actual native bundled-AI acceptance passed on the staged Gemma/People/OCR bundle with generated inputs and source preservation checks: **1 explicit ignored test passed**. This is inference acceptance, not representative accuracy or installed-app acceptance.
- TypeScript and production frontend build passed with output on D:. The pre-existing large-chunk advisory remains.
- Clippy with warnings denied passed for normal targets and combined `phase-j-preview private-vault` targets. Rust formatting and version alignment are checked before the local commit.

Workspace logs include `audit-output/windows-gemma-native-final-0.56.141.log`, `windows-gemma-frontend-0.56.141.log`, `windows-gemma-native-contract-v1.log`, `windows-gemma-native-inference-v4.log`, `windows-gemma-stage-v1.log`, `windows-gemma-bundle-0.56.141.log`, `windows-gemma-production-build-0.56.141.log`, `windows-gemma-clippy-final-0.56.141.log` and `windows-gemma-combined-clippy-0.56.141.log`. Earlier failed image diagnostics are preserved separately. Machine-readable native contract/equivalence/bundle evidence is in the Gemma generated root's `results-v1` directory.

App, lockfile, Tauri and workflow naming are aligned at 0.56.141. No push, PR, GitHub Actions run or merge occurred. Existing draft PRs were left untouched. The former experiment archive and the existing mixed-worktree preservation manifest remain separate from this source commit.

## Remaining release gates

1. Measure representative photo/video quality, resource budgets and worker/session lifetimes using separately authorized media copies; generated inputs do not establish real-library accuracy.
2. Validate Gemma DirectML/GPU behavior and CPU parity before enabling it. Current semantic execution remains explicitly CPU.
3. Verify actual Windows installer resources, notices, installed offline behavior and installed-app acceptance closer to V1. The local staged bundle and frontend build do not prove installer acceptance.
4. At an authorized publication/integration checkpoint, inspect the then-current integration head, run exact-head CI and preserve intentionally unmerged drafts. No release gate is relaxed by the model decision or local-first workflow.
