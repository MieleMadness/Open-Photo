# EmbeddingGemma 2 evaluation branch

Status: isolated evaluator 0.1.7; 37 evaluator tests and the native OpenCLIP export passed. Both actual encoders completed the pinned eight-image/twelve-query comparison; see [image-only results](IMAGE_COMPARISON_0_1_7.md). Next are native Gemma compatibility and offline/license checks; representative photo quality, resource acceptance and production integration remain open. Original runtime stays default. Earlier [inference](BUILD_0_1.md), [repeatability](TESTING_0_1_1.md), [soak](SOAK_0_1_2.md), [cleanup](TENSOR_CLEANUP_0_1_3.md), [loading diagnosis](LOAD_MEMORY_0_1_4.md), [runtime candidate](RUNTIME_CANDIDATE_0_1_5.md), [initial comparison](COMPARISON_0_1_6.md) and [instructions](RUNNING.md) remain available.

## Branch and baseline

- Branch: `experiment/embeddinggemma2`
- Initial baseline: `2cf6ee621534cef429d11926d940e0f9e596ab57` (verified local Open Photo 0.56.140).
- Separate checkout: `gemma-evaluation-source` beside `cleanup-review-source`.
- Normal development continues independently in `cleanup-review-source`. No branch named `main` is assumed to be the current local development baseline.
- This is a local Git worktree sharing repository history, rather than a separate GitHub fork. Keep this experiment unmerged until a decision is made.

The baseline includes the existing application's history. Commits after this baseline must contain only the Gemma evaluation/integration work. Creating this branch does not replace OpenCLIP, change installed models, alter existing indexes or enable a new backend.

## Scope

Evaluate `google/embeddinggemma-2` for local image/text semantic retrieval first. Video and audio are later stages. Keep the existing OpenCLIP backend as a comparison and fallback. OCR, face identification, exact-duplicate detection and source-media handling remain separate systems.

References: [Google model card](https://ai.google.dev/gemma/docs/embeddinggemma/model_card_2?hl=en), [developer guide](https://developers.googleblog.com/embeddinggemma-2-the-developer-guide/), [community ONNX conversion](https://huggingface.co/onnx-community/embeddinggemma-2-ONNX). A conversion's availability is not evidence that our Windows runtime supports it correctly. The q8 text/vision conversion and runtime are now pinned for evaluation in model-lock.json; production acceptance remains pending.

## Implementation sequence

1. Record an exact model/conversion revision, file hashes, tokenizer, preprocessing, task prefixes, normalization, dimensions and notices before accepting artifacts. Start with text and vision only.
2. Build an evaluation adapter outside production startup. Verify supported inputs/outputs on Windows CPU and DirectML; record unsupported operators and fallback behavior. Do not relax the existing OpenCLIP bundle checks to load a different model into that slot.
3. Use a separate model/version namespace and experimental index. Equal vector dimensions do not make different model spaces compatible. Preserve existing indexes and require explicit reindexing if a new backend is selected.
4. Compare both models on the same explicitly selected, consented fixture collection and judged queries. Measure retrieval quality, indexing throughput, query latency, peak RAM/VRAM, disk usage and CPU fallback. Record device, runtime, precision, preprocessing and corpus/query versions with results. Synthetic regression results are recorded; representative quality/resource benchmarks remain pending.
5. Only after evidence supports adoption, add an explicit backend choice and preserve OpenCLIP fallback. Account for model/index work in cleanup freshness and worker guards. Keep sources/XMP read-only and retain all export/no-overwrite safeguards.

Generated models, benchmark indexes, results and build/cache/temp output belong under the user-approved D: generated-files root, in a distinct Gemma experiment subdirectory. Small source files and manifests remain in this checkout. Do not put weights or private photo datasets in Git. The user explicitly approved the pinned 542 MB model download and synthetic CPU smoke test; both completed without using personal media. Any model download and any use of a personal-media evaluation corpus need an explicit, recorded scope before execution.

## Staying compatible with ongoing development

Keep commits focused and portable: adapter/contracts, isolated benchmark tooling, index migration, and optional app integration should be separable. Record baseline changes and rerun affected comparisons when preprocessing, source admission, indexing or runtime APIs change. There is no automatic synchronization between worktrees.

If this experiment needs newer app APIs, update this experimental branch from the verified current development head deliberately and resolve/test the changes here. Do not alter the normal development checkout to make the experiment build.

## Adopting later

1. Inspect the actual development/integration branch and exact head at decision time; do not assume it still matches 0.56.140.
2. Create a fresh integration branch/worktree from that current verified head, preserving both existing worktrees.
3. Cherry-pick only the selected Gemma implementation commits, or port their behavior if APIs have diverged. Do not merge the entire experimental history merely to obtain the model adapter.
4. Reconcile model manifests, provider handling, settings/schema versions, cache/index namespaces, worker observation and cleanup invalidation against the current code. Recompute comparisons when relevant behavior changes.
5. Run targeted frontend/Rust tests and the applicable broader checks on the combined result. Remote CI, exact-head merge checks and installer/release acceptance apply at an authorized publication checkpoint. A successful evaluation on this old baseline is not verification of the future integration head.

This checkpoint adds standalone evaluator tooling and documentation. Application/version/workflow files are unchanged from the baseline; no app tests are claimed as newly run. Source media, XMP, normal development, intentionally unmerged drafts and release gates are preserved.
