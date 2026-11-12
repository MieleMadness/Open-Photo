# Shared native photo-AI backend — local 0.56.146

## Implementation

The private `miele-photo-ai-native` 0.1.0 package now owns the existing pinned Gemma bundle verification, tokenizer and CPU text/vision sessions. Open Photo consumes it through an exact-version relative Cargo dependency; the previous implementation was moved, not copied into a second backend. The dependency-free numeric core remains a separate 0.1.0 package. The canonical ten-file model manifest moved from `config/gemma-models.json` into the native package without changing its pins or weights. Profiling source fingerprints and model notices follow that location.

The host supplies its retained ONNX Runtime environment. Gemma excludes environment execution providers and retains the default CPU provider, even if a future host configures another provider for its other models. Options accept only the existing 1/2/4 thread experiment values; Open Photo's production constructors still use one thread. There is no competing global runtime, model download, decoder, Tauri, database, archive, profile or encryption implementation in this package.

Open Photo keeps file decoding/orientation, source identity, scheduling, generation checks and database publication. Its saved model/decoder keys, normalized 512-value vectors and separate Gemma database remain unchanged. Existing original media, XMP and prior indexes are preserved. The extraction does not settle 512-versus-768 quality acceptance.

## Cancellation boundary

Checked loading, bundle verification and inference APIs allow host callbacks between bounded file reads, loading stages and graph stages. A failed callback discards the pending result; image cancellation after vision prevents the following text graph. Active ONNX operators remain non-preemptive. Open Photo currently uses the ordinary wrappers, retaining its existing admission and final publication fences. Wiring its generation token into the new checked API is the next focused task, not a completed feature of this extraction.

The optional `diagnostics` feature is enabled through Open Photo's development dependency. Normal builds omit profiling clocks/getters. RGB conversion occurs in the host, so the shared preprocessing phase starts after conversion; do not directly compare those phase timings with older profiles. The synthetic vector comparison remains meaningful.

## Validation

The standalone native package passed three model-free admission tests. Open Photo passed **857 native tests, 14 optional tests ignored**, with no failures (82.31 seconds). The new optional checkpoint test was then run explicitly against the existing pinned bundle: cancellation after vision skipped the text graph, cancellation after a query discarded its result, and subsequent image/query inference reused the session successfully with normalized 512-value output.

The actual three-case native profile performed six image and nine query encodes. All six saved image/query vectors matched the preceding shared-core checkpoint exactly: **3,072 components, maximum delta 0, minimum cosine 1**, identical model key and RGB fixture hashes. The profile's ten source fingerprints still matched after verification. Synthetic parity preserves behavior; it does not establish representative search quality or installed performance.

The corrected bundled acceptance passed generated Gemma image/text, face detection/embedding and OCR detection/recognition inference in the same process, verified all seven model inventory entries and preserved the synthetic source (67.66 seconds). Five standalone core tests also passed. Native package Clippy passed on all targets/features and app Clippy passed on all targets, both with warnings denied. Rust formatting, PowerShell parsing and Git whitespace checks passed.

The pinned manifest is semantically unchanged and all 68 original mixed-worktree preservation hashes match. App/workflow versions are aligned at 0.56.146. Frontend source and IPC shapes did not change, so frontend tests/build were not repeated. No Offline change, personal-library inference or new model download occurred.

Workspace logs: `audit-output/shared-native-standalone-0.56.146.log`, `shared-native-app-0.56.146.log`, `shared-native-profile-0.56.146.log`, `shared-native-checkpoints-0.56.146.log`, `shared-native-bundle-final-0.56.146.log`, `shared-native-core-0.56.146.log`, `shared-native-sdk-clippy-0.56.146.log`, `shared-native-app-clippy-0.56.146.log` and `shared-native-comparison-0.56.146.json`. Actual inference reports remain under the existing D: generated Gemma evaluation root in `shared-native-profile-v1`, `results-v1/windows-shared-native-checkpoints-v1.json` and `results-v1/windows-shared-native-bundle-v1.json`. The first bundled-model attempt used an incorrect diagnostic path and failed inventory admission before inference; its log is retained separately from the corrected run.

## Remaining adoption and release gates

Offline was not modified by this checkpoint and does not consume either package yet. Its earlier toolchain declaration update is recorded in [the cross-project audit](SHARED_AI_WITH_OFFLINE.md). A reviewed pinned shared dependency, native adapter, strict archive/member/owner checks, encrypted-index migration and document-prefix coverage remain required. Preserve its existing 768-value MediaPipe indexes; never relabel them as this native space. No shared repository or package was published.

Next priorities are host cancellation wiring, aggregate CPU/resource policy, then Offline's adapter. Representative 512/768 retrieval quality, installed release resource/packaging acceptance, direct/video/People/OCR publication fences and deferred near-V1 hands-on checks remain open. This checkpoint is local only: no push, PR, remote CI, merge or release.
