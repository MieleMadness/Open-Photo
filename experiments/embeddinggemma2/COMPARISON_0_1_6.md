# Native baseline and bounded memory checkpoint — evaluator 0.1.6

## Actual OpenCLIP bridge

An explicit ignored test now exports vectors using the application's production Rust model validation, 77-token text policy, oriented image preprocessing and CPU inference. The only native source hook is a `cfg(test)` module in `ai_models.rs`; production code, settings, indexes and app version remain unchanged. The exporter implementation lives with this experiment.

The exporter admits only the exact generated cat/dog/red-square smoke corpus and PNG/XMP sentinels. It reads the existing pinned OpenCLIP bundle from the normal checkout, verifies it before/after, checks sources before/after and creates a new output file exclusively outside model/fixture directories. It does not create a library database or import/install models. The Node admission bridge rejects altered model hashes, runtime/preprocessing identity, corpus, source fingerprints and malformed vectors before writing a scored index.

On November 11, 2026 the real native export passed: **1 test passed, 844 filtered out**, 101.38 seconds test time. Initial build setup failed because this isolated checkout lacks generated packaging resources and an icon. A process-only Tauri configuration used no bundle-resource copying and the normal checkout's existing icon, resolving setup without changing tracked configuration. Final local compilation took 1m53s. This was a diagnostic test build, not an installer build or packaging acceptance. Cargo used cached dependencies offline and D: target/temp/output directories. No model download occurred.

## Matched smoke comparison

Both vector sets were scored separately at k=1 against corpus fingerprint `84818a71204f59c593820027bed06c111b208c2b485548b2f3b83c7a97287b30` and identical relevance judgments.

| Query | Expected item | Native OpenCLIP first result | Gemma first result |
| --- | --- | --- | --- |
| a sleeping cat | cat text | cat | cat |
| a dog outdoors | dog text | dog | dog |
| a completely red square | red PNG | dog | red |

OpenCLIP Recall@1, Hit@1, MRR@1 and binary nDCG@1 were each 2/3; Gemma's were each 1. This demonstrates a working real baseline/comparison pipeline and one difference on these fixtures. **Three artificial examples mixing two text documents and one image cannot establish photo-search quality, statistical significance or model adoption suitability.** Production photo search indexes images; this mixed-modality smoke corpus does not represent that workload. No quality threshold or ranking was changed to obtain this result.

The Gemma comparison index is the initial real 512-dimensional index; final-runtime regressions below independently matched those vectors within rounding error. OpenCLIP's scored namespace is `openclip-native-f7ec33f1bed6162eda6086bbe6e1af164144f63aa88d6b66fe08b311e97232e6`. The models' vectors were never combined or compared across spaces.

The native export measured 88,597.3 ms inside its export phase, including repeated session creation/model verification. Gemma's measured passes reuse a loaded session. These timings are not a fair throughput or latency comparison; no speed conclusion is drawn.

## Final-candidate memory checks completed

The opt-in final `openphoto-file-response-cancel-v2` candidate completed twelve passes across two model loads, six inputs per pass: **72 encodes**, 36 pass/dimension reports, all expected synthetic top-1 rankings preserved. Maximum vector difference across passes/reloads was 0; the initial 512-dimensional reference differed by at most `5.551115123125783e-17`.

Encoding totaled 198,663.6 ms, excluding loading and one-second settling intervals. Largest sampled RSS was 1,292,300,288 bytes. After settled GC, tracked ArrayBuffers were 217,107 bytes in each cycle; RSS was 192,638,976 then 346,701,824 bytes. Buffer buildup stayed absent, but RSS grew by about 154.1 MB across reloads. A bounded two-cycle observation does not establish indefinitely stable native/allocator memory. Laboratory GC and sampled RSS are not normal app behavior or OS peak/private-memory acceptance.

Two additional sequential fresh-process controls each ran one six-input pass and exited successfully. They started at 46,964,736 and 47,079,424 RSS bytes, then settled at 193,126,400 and 191,307,776 bytes. Both ended at 217,107 tracked ArrayBuffer bytes and matched the initial reference within the same rounding tolerance. Distinct recorded PIDs were 6468 and 43204. This verifies separate-process baseline reset in the diagnostic; **no production worker lifecycle was implemented**. Resource acceptance remains open, but these bounded diagnostics are complete. Further memory testing should be tied to a specific implementation or unresolved hypothesis rather than repeated unchanged smoke runs.

## Verification and evidence

- 35 evaluator tests passed, including native-vector admission/mismatch coverage.
- Actual native fixture export passed (one explicit ignored test); no full Rust/frontend suite rerun is claimed.
- Nine JavaScript modules pass syntax checks; the new Rust exporter and native module hook pass targeted rustfmt checks.
- Native models and generated corpus/PNG/XMP remained verified and unchanged. Existing outputs were preserved.

Workspace logs: `audit-output/gemma-evaluator-tests-v7.log`, `gemma-openclip-native-v7-final.log`, `gemma-openclip-import-v7.log`, `gemma-openclip-score-v7.log`, `gemma-openclip-comparison-v7.log`, `gemma-soak-final-settled-v7.log` and `gemma-fresh-worker-1-v7.log` / `gemma-fresh-worker-2-v7.log`. Earlier setup failures remain in the corresponding native v7/configured logs.

D: machine-readable evidence under the Gemma generated root's `results-v1`: `openclip-native-v7.json`, `openclip-index-v7.json`, `openclip-report-v7.json`, `openclip-gemma-comparison-v7.json`, `soak-final-settled-v7.json`, `fresh-worker-1-v7.json` and `fresh-worker-2-v7.json`.

## Next priorities

1. Expand to an explicitly generated, checksum-pinned **image-only** corpus and multiple judged text queries. Run both actual encoders on the same images before drawing photo-retrieval conclusions.
2. Measure comparable load/cold/warmed query/indexing costs and define resource budgets. Investigate RSS growth when implementing an actual persistent or isolated worker lifecycle.
3. Keep native egress, model/license notices, Rust/DirectML compatibility, representative personal-corpus authorization and near-V1 app/installer acceptance as adoption gates.

The candidate remains opt-in and the normal app stays at 0.56.140. No push, PR, remote CI or merge occurred. Existing drafts and original-media/index safeguards remain preserved.
