# Single-admission Gemma inference — local 0.56.142

This focused change follows the native CPU lifetime diagnostic at `276749b`. That diagnostic measured debug/test-process behavior, not an installed release benchmark. Session loading included full artifact verification; its observed 16–19 second duration must not be attributed entirely to ONNX graph loading.

## Change

Direct text search, direct image indexing, image batch startup and background image-worker startup previously verified the entire 541,792,313-byte Gemma bundle, then created an inference session that verified the same bundle again. Those paths now obtain their model key from the session or its successful inference result. Each newly constructed session still performs the original full ten-file size/hash and closed-directory checks before loading its graphs/tokenizer.

The model key is internal metadata on text/image inference results and is excluded from serialization. Existing text IPC returns `tokens` and `values`; image IPC returns `output_shape` and `values`. The multi-provider library search already validated once per query and retains that behavior. Cached-photo similarity/status endpoints retain their independent validation because they do not create an inference session.

Invalid text queries or device preferences now fail before model-directory resolution; direct text search rejects these before opening active-workspace state. Image session setup also rejects an unsupported device before resolving model paths. A background image worker admits the session before opening its private index database.

No global verification cache or persistent query session was introduced. Every new request/session still detects changed model bytes. Existing bounded batch/worker session ownership remains unchanged, as do cancellation, source-version checks, private database separation and no-overwrite publication. Token counts and embeddings for the explicit text command now share the same inference path used by search.

## Validation and limits

Regression coverage checks early input rejection and exact text/image JSON field compatibility. The explicit prepared-bundle acceptance checks actual native image/text inference and matching admitted model keys, along with the unchanged People/OCR providers, using generated inputs only.

Local results: **842 native tests passed, 12 ignored**, no failures (61.51 seconds). The explicit prepared-bundle CPU acceptance separately passed (61.07 seconds); it is not counted among the 842. Clippy on all targets with warnings denied, TypeScript `--noEmit`, recursive Rust formatting and Git whitespace checks passed. Frontend source and response fields did not change; frontend tests/production build were not repeated. All 68 original mixed-worktree preservation hashes remained unchanged.

Evidence is retained in `audit-output/windows-gemma-admission-native-0.56.142.log`, `windows-gemma-admission-bundle-0.56.142.log`, `windows-gemma-admission-clippy-0.56.142.log`, and `D:\ChatGPT Files\Open Photo Generated Files\2026-11-09\gemma-evaluation\results-v1\windows-gemma-bundle-0.56.142.json`. The JSON's seven verified models refer to visible service slots, not the total number of external weight/config artifacts.

Removing one redundant full read from the four audited paths is a structural improvement; no end-to-end speedup percentage or release throughput is claimed. The earlier one-thread CPU image cost remains unresolved. Persistent session reuse requires a separate design for model replacement/invalidation, bounded memory ownership, device changes, cancellation and idle release. GPU, representative-library resource/quality, installer/offline acceptance and authorized exact-head remote CI remain release gates.

This branch is local. No media/XMP or previous embedding database is migrated or deleted, and no new model is downloaded. README, changelog, roadmap and app/lockfile/workflow versions are aligned at 0.56.142. No push, PR, remote CI or merge is part of this checkpoint.
