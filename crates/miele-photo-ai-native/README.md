# Miele Photo AI Native — 0.1.0 (private/local)

Shared Windows-native pinned EmbeddingGemma 2 CPU inference, consumed by Open Photo. Offline does not consume this package yet. Rust 1.92 is declared; local verification uses installed Rust 1.99.1, not an exact minimum-version compiler.

`Session::load(root, SessionOptions::new(with_vision, intra_threads)?, environment)` verifies the complete compiled ten-file manifest before calling the host's environment factory. The host must return its retained ONNX Runtime environment; this library does not initialize a competing process-global runtime. Gemma sessions exclude environment execution providers and use ONNX Runtime's default CPU provider. Thread options are limited to 1, 2 or 4; Open Photo ships with 1. The existing Windows ORT build also contains DirectML for other app models; Gemma does not enable it.

`query` validates/formats text. `image_rgb` accepts contiguous, already oriented RGB8 bytes and uses `miele-photo-ai-core` preprocessing. Both return the existing normalized 512-value space. The checked variants accept a host callback before/after expensive stages; verification also checks between bounded reads. Errors discard the pending result, and a session can be reused. These are cooperative checkpoints, not termination of an active ONNX operator. Hosts still own admission, generation checks and transactional publication.

The canonical pins are in `models/gemma-models.json`. The loader reads only that local bundle; it downloads nothing and includes no weights. Keep the repository's model notices and redistribution approvals. There is no Tauri, image decoder, media-path, archive, database, profile or encryption dependency. Hosts retain their source ownership, byte/pixel limits, orientation, privacy and storage rules. Never mix Offline's saved 768-value MediaPipe vectors into this space.

The optional `diagnostics` feature exposes phase timings and tokenizer inspection for controlled tests. Open Photo enables it only through its development dependency. Normal app builds omit it. RGB conversion remains in the host, so preprocessing timings start after conversion and should not be compared directly with older in-app phase timings.

Hosts must coordinate aggregate concurrency and any environment-level thread-pool configuration. The allowed per-session thread options are not an aggregate CPU cap. Open Photo's retained environment currently uses no global thread pool; acceptance of a different host configuration remains part of adapter integration.

Run `cargo test --offline --manifest-path crates/miele-photo-ai-native/Cargo.toml`. Admission tests need no model. Actual graph, checkpoint/reuse and vector parity tests remain in Open Photo's synthetic-only local diagnostics. This package is unpublished; a future Offline adapter must use a reviewed pinned dependency, not a copied implementation or machine-specific sibling path.
