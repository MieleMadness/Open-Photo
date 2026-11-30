# Shared ORT idle-thread policy — local 0.56.157

## Change

The pinned ORT SDK documents intra/inter-op spinning as enabled by default. Open Photo retains sessions between images and foreground handoffs, so a shared session-local idle policy is the next bounded resource change. Private `miele-photo-ai-native` 0.1.1 now exports `configure_session_pool(builder)`: it requests independent session pools and sets both spinning options false. Gemma uses it directly; Open Photo's OCR/People provider builder uses the same helper. The implementation is not copied between those paths.

Independent pools keep the policy tied to the admitted session even if a future host supplies an environment with global pools. Open Photo's current retained environment has no global pool, so this does not replace a current global-thread budget. The host still owns the one retained environment, its lifetime and admission/generation checks.

The helper does not set thread counts, execution mode, providers or memory allocators. Gemma keeps its shipping one-thread CPU setting and bounded 1/2/4-thread experimental options; OCR/People keep their existing thread/provider defaults. The model manifests, tensors, decoding, vector normalization, model/decoder keys, cache schemas, source and publication fences are unchanged. Idle options do not redefine the vector space or require cache migration.

## Limits

This configures ORT-managed pools to block rather than spin between work. It does not prove a measured CPU percentage reduction, a throughput improvement, idle-process zero CPU, or installed resource acceptance. Provider/library-managed workers can have their own behavior. Wake-up/throughput effects need representative release measurements.

Independent pools still retain their resources while sessions are held. This does not cap session count, resident memory, default OCR/People compute threads, whole-process parallelism or model hashing/decoding. Existing shared admission serializes audited native units; active-work CPU and retained-session lifetime policy remain separate gates. No active ONNX cancellation behavior changes.

Open Photo app/workflow versions advance to 0.56.157. The native package's exact path dependency is 0.1.1 in normal/development builds; the pure core stays 0.1.0. No package/repository publication or Offline adapter change occurs. Original media/XMP, reviewed identities and previous indexes are preserved. No model/compiler download is needed.

## Verification

The standalone native package passed **three admission tests**. Open Photo passed **894 native tests, 19 optional tests ignored**, with no failures (65.43 seconds). All **38 focused frontend tests** and TypeScript `--noEmit` passed. All 68 original mixed-worktree preservation hashes match; app/workflow and exact native-package versions are aligned.

Generated-only Gemma phase probes use the shipping one-thread setting and the existing four-thread diagnostic setting, each performing six image and nine query encodes across red, gradient and checkerboard fixtures. Saved image/query vectors are compared with the preceding same-thread baselines. Four threads remain diagnostic-only. Actual bundled CPU acceptance also checks semantic image/text, People detector/embedder and OCR detector/recognizer in the same retained runtime and confirms synthetic-source preservation.

Both probes passed (140.72 seconds at one thread and 81.51 seconds at four). All **6,144 saved components across 12 vectors matched exactly**: maximum component delta zero, minimum cosine one, matching model key and RGB fixture hashes. Both recorded source-fingerprint sets match this checkpoint. The bundled CPU acceptance passed in 80.02 seconds, verified seven model inventory entries, executed all six semantic/face/OCR paths and confirmed the synthetic source was unchanged.

Standalone SDK Clippy (all targets/features) and app Clippy (all targets) passed with warnings denied. Formatting checks passed for both manifests, and `git diff --check` passed. The shared build target contains zero incremental-cache files; incremental compilation remains disabled in the workspace validation helper.

Workspace evidence: `audit-output/ai-idle-pool-sdk-0.56.157.log`, `ai-idle-pool-native-0.56.157.log`, `ai-idle-pool-frontend-0.56.157.log`, `ai-idle-pool-typescript-0.56.157.log`, `ai-idle-pool-profile-1-0.56.157.log`, `ai-idle-pool-profile-4-0.56.157.log`, `ai-idle-pool-comparison-0.56.157-threads1.json`, `ai-idle-pool-comparison-0.56.157-threads4.json`, `ai-idle-pool-bundle-0.56.157.log`, `ai-idle-pool-sdk-clippy-0.56.157.log` and `ai-idle-pool-app-clippy-0.56.157.log`. Profile/inference reports use the existing D: Gemma evaluation root (`ai-idle-pool-profile-v1`, `ai-idle-pool-profile-4-v1`, `results-v1/windows-ai-idle-pool-bundle-v1.json`). No frontend source/IPC contract changed, so the production frontend build was not repeated.

Synthetic parity/model execution do not establish representative retrieval/OCR/face accuracy, GPU parity, installed throughput or aggregate resource acceptance. Full Windows packaging, representative 512/768 quality, encrypted Offline migration and deferred near-V1 hands-on acceptance remain open. This checkpoint stays local: no push, PR, remote CI, merge or release.
