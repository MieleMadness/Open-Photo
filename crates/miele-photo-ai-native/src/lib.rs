//! Shared Windows-native Gemma backend. CPU by default, DirectML when a host opts in. Hosts own decoding, runtime lifetime and publication.
use miele_photo_ai_core::{normalize_embedding as normalized, MAX_PATCHES};
use ort::session::builder::SessionBuilder;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};
mod bpe;
#[cfg(all(windows, feature = "directml"))]
mod directml_probe;
mod graph;
mod held;
mod overlap;
mod startup;
mod tokenizer;
mod weights;

pub const PINNED_MANIFEST_JSON: &str = include_str!("../models/gemma-models.json");

/// Session-local ORT pools sleep between work, without changing thread counts or providers.
/// Independent pools keep this policy effective even when the host uses a global pool.
pub fn configure_session_pool(
    builder: ort::session::builder::SessionBuilder,
) -> Result<ort::session::builder::SessionBuilder, String> {
    builder
        .with_independent_thread_pool()
        .map_err(|e| e.to_string())?
        .with_intra_op_spinning(false)
        .map_err(|e| e.to_string())?
        .with_inter_op_spinning(false)
        .map_err(|e| e.to_string())
}

/// One logical request, including its query, vision and image-text calls.
/// Share with the request owner only. Termination is sticky, so a replacement
/// must use a fresh handle even when reusing the same model session.
pub struct InferenceRun {
    standard: ort::session::RunOptions,
    // Empties the arena after an image, or after a query with an arena of its own.
    // A run with CPU shrinkage must never reach a graph without a CPU arena.
    // Prepare both handles before publication so cancellation stays sticky
    // even when it races the transition from text to vision or back.
    per_image: ort::session::RunOptions,
}

fn per_image_options() -> ort::Result<ort::session::RunOptions> {
    let mut options = ort::session::RunOptions::new()?;
    options.set("memory.enable_memory_arena_shrinkage", "cpu:0")?;
    Ok(options)
}

impl InferenceRun {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            standard: ort::session::RunOptions::new().map_err(|e| e.to_string())?,
            per_image: per_image_options().map_err(|e| e.to_string())?,
        })
    }

    /// Ask the runtime to stop at its next opportunity. Host ownership and
    /// publication checks remain mandatory even if termination succeeds.
    pub fn terminate(&self) -> Result<(), String> {
        let standard = self.standard.terminate();
        let per_image = self.per_image.terminate();
        standard.and(per_image).map_err(|e| e.to_string())
    }
}

/// Cooperative host checks, independent of optional in-flight termination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checkpoint {
    VerifyBundle,
    ArtifactRead,
    LoadEnvironment,
    LoadText,
    LoadVision,
    LoadTokenizer,
    Ready,
    Query,
    QueryFinished,
    PrepareImage,
    Vision,
    VisionFinished,
    ImageText,
    ImageFinished,
}

#[derive(Clone, Copy, Debug)]
pub struct SessionOptions {
    with_vision: bool,
    intra_threads: usize,
    disable_cpu_arena: bool,
    per_image_arena: bool,
    stream_text_weights: bool,
    stream_vision_weights: bool,
    balance_cpu: bool,
    larger_vision_blocks: bool,
    parallel_cpu_load: bool,
    overlap_query_load: bool,
    hold_files: bool,
    #[cfg(all(windows, feature = "directml"))]
    vision_adapter: Option<GpuAdapter>,
    #[cfg(all(windows, feature = "directml"))]
    text_on_gpu: bool,
    unpadded_vision: bool,
}

/// Which device DirectML should use. Automatic selection asks Windows for its
/// high performance GPU, so it is not tied to one vendor.
#[cfg(all(windows, feature = "directml"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuAdapter {
    HighPerformance,
    Index(i32),
}

impl SessionOptions {
    pub fn new(with_vision: bool, intra_threads: usize) -> Result<Self, String> {
        if !matches!(intra_threads, 1 | 2 | 4) {
            return Err("Gemma supports only 1, 2 or 4 intra-op threads".into());
        }
        Ok(Self {
            with_vision,
            intra_threads,
            disable_cpu_arena: false,
            per_image_arena: false,
            stream_text_weights: false,
            stream_vision_weights: false,
            balance_cpu: false,
            larger_vision_blocks: false,
            parallel_cpu_load: false,
            overlap_query_load: false,
            hold_files: false,
            #[cfg(all(windows, feature = "directml"))]
            vision_adapter: None,
            #[cfg(all(windows, feature = "directml"))]
            text_on_gpu: false,
            unpadded_vision: false,
        })
    }

    /// Windows diagnostic trials only. Text stays on CPU. If provider setup
    /// fails, build a fresh CPU vision session before running any images.
    #[cfg(all(windows, feature = "directml"))]
    #[must_use]
    pub fn with_directml_vision_probe(self, adapter: i32) -> Self {
        self.with_directml_vision(GpuAdapter::Index(adapter))
    }

    /// Run the image encoder on DirectML. If the device cannot be set up, the
    /// load continues with a fresh CPU session before any image is processed.
    #[cfg(all(windows, feature = "directml"))]
    #[must_use]
    pub fn with_directml_vision(mut self, adapter: GpuAdapter) -> Self {
        self.vision_adapter = Some(adapter);
        self
    }

    /// Also run the text graph on the device chosen for vision. Meant for
    /// indexing sessions, where each photo ends with a text graph pass.
    /// Ignored unless DirectML vision is selected. Falls back to CPU by itself.
    #[cfg(all(windows, feature = "directml"))]
    #[must_use]
    pub fn with_directml_text(mut self) -> Self {
        self.text_on_gpu = true;
        self
    }

    /// On four-thread multimodal sessions keep four vision threads and
    /// use three for text. Use dynamic work blocks in both pools. Smaller
    /// sessions and text-only sessions retain their existing scheduling.
    #[must_use]
    pub fn with_balanced_cpu_scheduling(mut self) -> Self {
        self.balance_cpu = self.with_vision && self.intra_threads == 4;
        self
    }

    /// Use larger initial work blocks for the balanced four-thread CPU
    /// vision pool. Text, other providers and the per-image arena keep their
    /// normal scheduling. Does not enable balancing or change thread counts.
    #[must_use]
    pub fn with_larger_vision_blocks(mut self) -> Self {
        self.larger_vision_blocks = true;
        self
    }

    fn dynamic_block_base(self, vision: bool) -> Option<u32> {
        if !self.balance_cpu {
            return None;
        }
        #[cfg(all(windows, feature = "directml"))]
        if self.vision_adapter.is_some() {
            return Some(4);
        }
        // A smaller base gives workers more rows per assignment. ORT still
        // reduces block sizes as the operator approaches completion.
        Some(
            if vision && self.larger_vision_blocks && !self.per_image_arena {
                2
            } else {
                4
            },
        )
    }

    fn text_threads(self) -> usize {
        if self.balance_cpu {
            3
        } else {
            self.intra_threads
        }
    }

    /// On four-thread CPU image sessions, prepare the graphs and tokenizer
    /// together after verification. Load checkpoints admit work on the caller
    /// before launch. Ready still runs after all components have completed.
    #[must_use]
    pub fn with_parallel_cpu_load(mut self) -> Self {
        self.parallel_cpu_load = true;
        self
    }

    fn parallel_setup(self) -> bool {
        #[cfg(all(windows, feature = "directml"))]
        if self.vision_adapter.is_some() {
            return false;
        }
        self.parallel_cpu_load && self.with_vision && self.intra_threads == 4
    }

    /// Supply just the real image patches to the pinned dynamic vision graph.
    /// This preserves the original resize, patch order and soft token count.
    #[must_use]
    pub fn with_unpadded_vision(mut self) -> Self {
        self.unpadded_vision = true;
        self
    }

    /// Decode Q8 weights one matrix at a time for the pinned CPU text graph.
    /// Opt in independently of the image provider and thread policy.
    #[must_use]
    pub fn with_streamed_text_weights(mut self) -> Self {
        self.stream_text_weights = true;
        self
    }

    /// Use on-demand Q8 projections in the CPU vision graph. A successful
    /// DirectML session uses its own graph and ignores this option.
    /// With unpadded input, also compact attention and group feed-forward rows.
    #[must_use]
    pub fn with_streamed_vision_weights(mut self) -> Self {
        self.stream_vision_weights = true;
        self
    }

    /// Keep the verified files open while the session lives, and refuse writers.
    /// A host can then use the session again without reading the bundle again.
    /// See [`Session::still_verified`].
    #[must_use]
    pub fn with_held_files(mut self) -> Self {
        self.hold_files = true;
        self
    }

    /// Load a text-only session sooner with three short-lived helper threads. One
    /// verifies the unused image weights. One verifies the tokenizer file and then
    /// parses those bytes. One reads the text weights while the caller checks them.
    /// With streamed weights and no CPU arena, each query also gets an arena that is
    /// emptied afterwards. No graph is loaded until every file has
    /// passed. Needs four processors, otherwise the load stays on one thread.
    #[must_use]
    pub fn with_overlapped_query_load(mut self) -> Self {
        self.overlap_query_load = true;
        self
    }

    /// Trade buffer reuse for lower retained memory between requests.
    #[must_use]
    pub fn without_cpu_arena(mut self) -> Self {
        self.disable_cpu_arena = true;
        self.per_image_arena = false;
        self
    }

    /// Reuse scratch buffers within each compact four-thread CPU vision call.
    /// Keep arenas off for text, smaller sessions and diagnostic providers.
    #[must_use]
    pub fn with_per_image_cpu_arena(mut self) -> Self {
        self.disable_cpu_arena = true;
        self.per_image_arena = true;
        self
    }

    /// Typed searches decode every weight matrix into scratch memory. Without an
    /// arena Windows supplies and clears about 550 MB of new pages for a query of
    /// a new length. The arena reuses a few and is emptied after every query.
    fn per_query_arena(self) -> bool {
        self.overlap_query_load
            && !self.with_vision
            && self.stream_text_weights
            && self.disable_cpu_arena
    }

    fn managed_vision(self) -> bool {
        self.parallel_setup()
            && self.balance_cpu
            && self.unpadded_vision
            && self.stream_vision_weights
            && !self.per_image_arena
            && !self.larger_vision_blocks
    }

    fn use_per_image_arena(self) -> bool {
        #[cfg(all(windows, feature = "directml"))]
        if self.vision_adapter.is_some() {
            return false;
        }
        self.per_image_arena
            && self.with_vision
            && self.intra_threads == 4
            && self.unpadded_vision
            && self.stream_vision_weights
    }
}
#[cfg(test)]
#[test]
fn host_threads_only_apply_to_the_balanced_streamed_vision_pool() {
    for vision in [false, true] {
        for threads in [1, 2, 4] {
            let options = SessionOptions::new(vision, threads).unwrap();
            let active = options
                .with_balanced_cpu_scheduling()
                .with_parallel_cpu_load()
                .with_streamed_vision_weights()
                .with_unpadded_vision();
            assert_eq!(active.managed_vision(), vision && threads == 4);
            assert!(!active.with_per_image_cpu_arena().managed_vision());
            assert!(!active.with_larger_vision_blocks().managed_vision());
            assert!(!options
                .with_balanced_cpu_scheduling()
                .with_parallel_cpu_load()
                .managed_vision());
            #[cfg(all(windows, feature = "directml"))]
            assert!(!active.with_directml_vision_probe(0).managed_vision());
        }
    }
}

#[cfg(test)]
#[test]
fn scheduling_only_reduces_the_four_thread_multimodal_text_pool() {
    for vision in [false, true] {
        for threads in [1, 2, 4] {
            let normal = SessionOptions::new(vision, threads).unwrap();
            assert!(!normal.balance_cpu);
            assert_eq!(normal.text_threads(), threads);
            assert!(!normal.parallel_setup());
            let startup = normal.with_parallel_cpu_load();
            assert_eq!(startup.parallel_setup(), vision && threads == 4);
            #[cfg(all(windows, feature = "directml"))]
            assert!(!startup.with_directml_vision_probe(0).parallel_setup());
            let tuned = normal.with_balanced_cpu_scheduling();
            let active = vision && threads == 4;
            assert_eq!(tuned.balance_cpu, active);
            assert_eq!(tuned.text_threads(), if active { 3 } else { threads });
            assert_eq!(tuned.intra_threads, threads);
        }
    }
}

#[test]
fn larger_blocks_leave_text_and_other_pool_policies_unchanged() {
    for vision in [false, true] {
        for threads in [1, 2, 4] {
            let original = SessionOptions::new(vision, threads).unwrap();
            let balanced = original.with_balanced_cpu_scheduling();
            let trial = balanced.with_larger_vision_blocks();
            let normal = (vision && threads == 4).then_some(4);
            assert_eq!(
                original
                    .with_larger_vision_blocks()
                    .dynamic_block_base(true),
                None
            );
            assert_eq!(balanced.dynamic_block_base(true), normal);
            assert_eq!(trial.dynamic_block_base(true), normal.map(|_| 2));
            assert_eq!(trial.dynamic_block_base(false), normal);
            assert_eq!(trial.text_threads(), balanced.text_threads());
            assert_eq!(trial.intra_threads, threads);
            assert_eq!(
                trial.with_per_image_cpu_arena().dynamic_block_base(true),
                normal
            );
            #[cfg(all(windows, feature = "directml"))]
            assert_eq!(
                trial.with_directml_vision_probe(0).dynamic_block_base(true),
                normal
            );
        }
    }
}

#[test]
fn per_image_memory_is_limited_to_opted_in_compact_cpu_vision() {
    for threads in [1, 2, 4] {
        let session = SessionOptions::new(true, threads)
            .unwrap()
            .with_unpadded_vision();
        assert!(!session.with_per_image_cpu_arena().use_per_image_arena());
        let compact = session.with_streamed_vision_weights();
        assert!(!compact.use_per_image_arena());
        let opt_in = compact.with_per_image_cpu_arena();
        assert_eq!(opt_in.use_per_image_arena(), threads == 4);
        assert!(opt_in.disable_cpu_arena);
        assert!(!opt_in.without_cpu_arena().use_per_image_arena());
        #[cfg(all(windows, feature = "directml"))]
        assert!(!opt_in.with_directml_vision_probe(0).use_per_image_arena());
    }
    let padded = SessionOptions::new(true, 4)
        .unwrap()
        .with_per_image_cpu_arena()
        .with_streamed_vision_weights();
    assert!(!padded.use_per_image_arena());
    let text = SessionOptions::new(false, 4)
        .unwrap()
        .with_per_image_cpu_arena()
        .with_streamed_vision_weights()
        .with_unpadded_vision();
    assert!(!text.use_per_image_arena());
}

#[test]
fn only_overlapped_typed_searches_get_an_arena_for_text() {
    let search = |vision| {
        SessionOptions::new(vision, 1)
            .unwrap()
            .with_streamed_text_weights()
            .without_cpu_arena()
            .with_overlapped_query_load()
    };
    assert!(search(false).per_query_arena());
    assert!(!search(false).use_per_image_arena());
    assert!(!search(true).per_query_arena());
    let text = SessionOptions::new(false, 1).unwrap();
    assert!(!text.with_overlapped_query_load().per_query_arena());
    let streamed = text.with_streamed_text_weights().without_cpu_arena();
    assert!(!streamed.per_query_arena());
}

// The pinned graph accepts a variable patch axis. One soft token represents
// a 3x3 group. Never remove a real patch, including a completely black one.
fn unpadded_patch_count(positions: &[i64], tokens: usize) -> Result<usize, String> {
    if positions.len() != MAX_PATCHES * 2 || !(1..=MAX_PATCHES / 9).contains(&tokens) {
        return Err("Invalid Gemma patch count".into());
    }
    let count = tokens * 9;
    let (real, padding) = positions.split_at(count * 2);
    if real.iter().any(|&v| v < 0) || padding.iter().any(|&v| v != -1) {
        return Err("Unexpected Gemma image padding".into());
    }
    Ok(count)
}

#[cfg(test)]
#[test]
fn only_a_trailing_run_of_sentinel_pairs_is_padding() {
    let mut positions = vec![-1; MAX_PATCHES * 2];
    assert!(unpadded_patch_count(&positions, 0).is_err());
    assert!(unpadded_patch_count(&positions, usize::MAX).is_err());
    assert!(unpadded_patch_count(&positions, 1).is_err());
    for tokens in 1..=MAX_PATCHES / 9 {
        let count = tokens * 9;
        positions[..count * 2].fill(0);
        assert_eq!(unpadded_patch_count(&positions, tokens).unwrap(), count);
        assert!(unpadded_patch_count(&positions, tokens - 1).is_err());
    }
    positions[1] = -1;
    assert!(unpadded_patch_count(&positions, MAX_PATCHES / 9).is_err());
}

// The arena shrinks when the graph returns, while its outputs are still live.
// Bind the small output separately so it cannot pin a large scratch region.
// Both the binding and the output are local to this one image or query.
fn run_in_arena(
    session: &mut ort::session::Session,
    inputs: Vec<(
        std::borrow::Cow<'_, str>,
        ort::session::SessionInputValue<'_>,
    )>,
    name: &str,
    shape: [usize; 2],
    run: Option<&InferenceRun>,
) -> ort::Result<Vec<f32>> {
    let mut binding = session.create_binding()?;
    for (input, value) in &inputs {
        binding.bind_input(input.as_ref(), &**value)?;
    }
    let output = ort::value::Tensor::<f32>::new(&ort::memory::Allocator::default(), shape)?;
    binding.bind_output(name, output)?;
    let local;
    let options = match run {
        Some(run) => &run.per_image,
        None => {
            local = per_image_options()?;
            &local
        }
    };
    let outputs = session.run_binding_with_options(&binding, options)?;
    let (_, values) = outputs[name].try_extract_tensor::<f32>()?;
    Ok(values.to_vec())
}

/// DirectML keeps the prepared kernels for the first input shape of a session and
/// prepares every other shape again on each run, which costs about 0.4 s of CPU
/// time a photo. So give both graphs one shape. This is the size of a 4:3 photo,
/// and 3:2, 16:9, square and most phone formats need no more. Padding works as in
/// the padded CPU path. Larger inputs keep their own shape.
#[cfg(all(windows, feature = "directml"))]
const GPU_TOKENS: usize = 266;
/// The image tokens with the text around them, which takes four now.
#[cfg(all(windows, feature = "directml"))]
const GPU_TEXT: usize = GPU_TOKENS + 6;

/// Successful registration and graph creation on the GPU, for reporting.
#[cfg(all(windows, feature = "directml"))]
#[derive(Clone, Debug, Default)]
pub struct GpuStatus {
    pub vision: bool,
    pub text: bool,
    /// The setup error behind a CPU fallback. Absent when none happened.
    pub fallback: Option<String>,
}

pub struct Session {
    root: PathBuf,
    /// Every verified file, opened so that nothing can change it. Empty when the
    /// host did not ask for this or when it was not possible.
    held: Vec<held::HeldFile>,
    #[cfg(all(windows, feature = "directml"))]
    gpu: GpuStatus,
    /// The GPU has prepared both graphs for the shared shape.
    #[cfg(all(windows, feature = "directml"))]
    gpu_shape_ready: bool,
    /// Shares ownership of the text weights with `text`.
    _ahead: Option<weights::ahead::ReadAhead>,
    text: ort::session::Session,
    vision: Option<ort::session::Session>,
    per_image_arena: bool,
    per_query_arena: bool,
    tokenizer: tokenizer::Tokenizer,
    unpadded_vision: bool,
    #[cfg(feature = "diagnostics")]
    load_profile: LoadProfile,
    #[cfg(feature = "diagnostics")]
    image_profile: Option<ImageProfile>,
}

#[cfg(feature = "diagnostics")]
#[derive(serde::Serialize)]
pub struct LoadProfile {
    bundle_verification_ms: u128,
    verification: startup::verification::Profile,
    environment_ms: u128,
    text_graph_ms: u128,
    vision_graph_ms: u128,
    tokenizer_ms: u128,
}
#[cfg(feature = "diagnostics")]
#[derive(serde::Serialize)]
pub struct ImageProfile {
    preprocessing_and_tensors_ms: u128,
    vision_stage_ms: u128,
    text_stage_ms: u128,
}

impl Session {
    /// Full pin verification precedes the host environment callback and every graph load.
    pub fn load(
        root: &Path,
        options: SessionOptions,
        environment: impl FnOnce() -> Result<ort::environment::Environment, String>,
    ) -> Result<Self, String> {
        Self::load_checked(root, options, environment, |_| Ok(()))
    }
    pub fn load_checked(
        root: &Path,
        options: SessionOptions,
        environment: impl FnOnce() -> Result<ort::environment::Environment, String>,
        check: impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Self, String> {
        Self::load_graphs(
            root,
            options,
            environment,
            check,
            Ok,
            #[cfg(feature = "diagnostics")]
            None,
        )
    }

    /// Give the host ownership of thread creation for an eligible CPU vision
    /// session. The runtime still determines work assignments and thread count.
    /// The text pool, smaller configurations and diagnostic providers stay native.
    pub fn load_with_vision_threads(
        root: &Path,
        options: SessionOptions,
        environment: impl FnOnce() -> Result<ort::environment::Environment, String>,
        check: impl FnMut(Checkpoint) -> Result<(), String>,
        manager: impl ort::environment::ThreadManager + Clone + 'static,
    ) -> Result<Self, String> {
        Self::load_graphs(
            root,
            options,
            environment,
            check,
            |builder| {
                builder
                    .with_thread_manager(manager.clone())
                    .map_err(|e| e.to_string())
            },
            #[cfg(feature = "diagnostics")]
            None,
        )
    }

    /// Only opt-in diagnostics builds can write ORT traces. Use a new directory
    /// for each session so query-only and multimodal profiles cannot collide.
    #[cfg(feature = "diagnostics")]
    pub fn load_profiled(
        root: &Path,
        options: SessionOptions,
        environment: impl FnOnce() -> Result<ort::environment::Environment, String>,
        directory: &Path,
    ) -> Result<Self, String> {
        let parent = directory
            .parent()
            .ok_or("Missing trace parent")?
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if parent.starts_with(root.canonicalize().map_err(|e| e.to_string())?) {
            return Err("Keep Gemma traces outside the model bundle".into());
        }
        fs::create_dir(directory).map_err(|e| e.to_string())?;
        Self::load_graphs(root, options, environment, |_| Ok(()), Ok, Some(directory))
    }

    #[cfg(feature = "diagnostics")]
    pub fn finish_profiles(&mut self) -> Result<Vec<PathBuf>, String> {
        std::iter::once(&mut self.text)
            .chain(self.vision.iter_mut())
            .map(|session| {
                session
                    .end_profiling()
                    .map(PathBuf::from)
                    .map_err(|e| e.to_string())
            })
            .collect()
    }

    fn load_graphs(
        root: &Path,
        options: SessionOptions,
        environment: impl FnOnce() -> Result<ort::environment::Environment, String>,
        mut check: impl FnMut(Checkpoint) -> Result<(), String>,
        manage: impl Fn(SessionBuilder) -> Result<SessionBuilder, String> + Sync,
        #[cfg(feature = "diagnostics")] directory: Option<&Path>,
    ) -> Result<Self, String> {
        #[cfg(feature = "diagnostics")]
        let phase = std::time::Instant::now();
        let verified = verify_files(root, &mut check, Some(options))?;
        #[cfg(feature = "diagnostics")]
        let verification = startup::verification::Profile::new(phase.elapsed(), verified.artifacts);
        let root = verified.root;
        let tokenizer_bytes = verified.tokenizer;
        let parsing = verified.parsing;
        #[cfg(feature = "diagnostics")]
        let phase = std::time::Instant::now();
        check(Checkpoint::LoadEnvironment)?;
        let environment = environment()?;
        #[cfg(feature = "diagnostics")]
        let environment_ms = phase.elapsed().as_millis();
        let make_builder = |threads: usize, vision: bool| -> Result<_, String> {
            let mut builder = configure_session_pool(
                ort::session::Session::builder(&environment).map_err(|e| e.to_string())?,
            )?
            .with_no_environment_execution_providers()
            .map_err(|e| e.to_string())?
            .with_intra_threads(threads)
            .map_err(|e| e.to_string())?;
            if let Some(base) = options.dynamic_block_base(vision) {
                builder = builder
                    .with_dynamic_block_base(base)
                    .map_err(|e| e.to_string())?;
            }
            Ok(builder)
        };
        let text_weights = verified.text_weights;
        let load = |name: &str, threads: usize| -> Result<ort::session::Session, String> {
            let mut builder = make_builder(threads, name == "vision_encoder_quantized.onnx")?;
            if name == "vision_encoder_quantized.onnx" && options.managed_vision() {
                builder = manage(builder)?;
            }
            if options.disable_cpu_arena {
                let scratch = if name == "vision_encoder_quantized.onnx" {
                    options.use_per_image_arena()
                } else {
                    options.per_query_arena()
                };
                if scratch {
                    // A plan for one input size can inflate the peak of the next.
                    builder = builder
                        .with_memory_pattern(false)
                        .map_err(|e| e.to_string())?;
                }
                let cpu = ort::ep::CPU::default().with_arena_allocator(scratch);
                builder = builder
                    .with_execution_providers([cpu.build().error_on_failure()])
                    .map_err(|e| e.to_string())?;
            }
            #[cfg(feature = "diagnostics")]
            if let Some(dir) = directory {
                builder = builder
                    .with_profiling(dir.join(name))
                    .map_err(|e| e.to_string())?;
            }
            if (options.stream_text_weights && name == "model_quantized.onnx")
                || (options.stream_vision_weights && name == "vision_encoder_quantized.onnx")
            {
                return weights::load(
                    builder,
                    &verified.inputs,
                    &root.join("onnx"),
                    name,
                    options.unpadded_vision,
                    options.use_per_image_arena(),
                    text_weights.as_ref(),
                );
            }
            builder
                .commit_from_file(root.join("onnx").join(name))
                .map_err(|e| format!("Cannot load Gemma {name}: {e}"))
        };
        let text = || load("model_quantized.onnx", options.text_threads());
        let cpu = || load("vision_encoder_quantized.onnx", options.intra_threads);
        let tokenizer = || startup::measure(|| tokenizer::load(tokenizer_bytes));
        #[cfg(all(windows, feature = "directml"))]
        let mut gpu = GpuStatus::default();
        #[cfg(all(windows, feature = "directml", not(feature = "diagnostics")))]
        let directory: Option<&Path> = None;
        let (text, vision, tokenizer, ahead) = if options.parallel_setup() {
            let (text, vision, tokenizer) = startup::parallel(
                &mut check,
                || startup::measure(text),
                || startup::measure(|| cpu().map(Some)),
                tokenizer,
            )?;
            (text, vision, tokenizer, None)
        } else {
            check(Checkpoint::LoadText)?;
            #[cfg(all(windows, feature = "directml"))]
            let text = startup::measure(|| {
                let Some(adapter) = options.vision_adapter.filter(|_| options.text_on_gpu) else {
                    return text();
                };
                let graph = directml_probe::verified_text_graph(&root)?;
                let builder = make_builder(options.text_threads(), false)?;
                let profile = directory.map(|dir| dir.join("text_directml"));
                match directml_probe::load(builder, &root, &graph, adapter, profile) {
                    Ok(session) => {
                        gpu.text = true;
                        Ok(session)
                    }
                    Err(error) => {
                        check(Checkpoint::LoadText)?;
                        gpu.fallback = Some(error);
                        text()
                    }
                }
            })?;
            #[cfg(not(all(windows, feature = "directml")))]
            let text = startup::measure(text)?;
            // Not beside the graph build, which it slows down on a busy PC.
            let ahead = parsing
                .as_ref()
                .filter(|p| p.one_helper_ended())
                .and(text_weights.clone())
                .and_then(weights::ahead::ReadAhead::start);
            let vision = startup::measure(|| {
                if !options.with_vision {
                    return Ok(None);
                }
                check(Checkpoint::LoadVision)?;
                #[cfg(all(windows, feature = "directml"))]
                let mut load_vision =
                    || {
                        let Some(adapter) = options.vision_adapter else {
                            return cpu();
                        };
                        // Admission errors must propagate. Only retry provider setup,
                        // never cancellation, model verification or an inference.
                        let graph = directml_probe::verified_graph(&root)?;
                        let builder = make_builder(options.intra_threads, true)?;
                        let profile = directory.map(|dir| dir.join("vision_directml"));
                        match directml_probe::load(builder, &root, &graph, adapter, profile) {
                            Ok(session) => {
                                gpu.vision = true;
                                Ok(session)
                            }
                            Err(error) => {
                                check(Checkpoint::LoadVision)?;
                                gpu.fallback = Some(error.clone());
                                cpu().map_err(|second| {
                            format!("DirectML setup failed: {error}. CPU retry failed: {second}")
                        })
                            }
                        }
                    };
                #[cfg(all(windows, feature = "directml"))]
                let session = load_vision()?;
                #[cfg(not(all(windows, feature = "directml")))]
                let session = cpu()?;
                Ok(Some(session))
            })?;
            check(Checkpoint::LoadTokenizer)?;
            let tokenizer = match parsing {
                Some(parsing) => parsing.finish(&mut check)?,
                None => tokenizer()?,
            };
            (text, vision, tokenizer, ahead)
        };
        drop(verified.inputs);
        check(Checkpoint::Ready)?;
        Ok(Self {
            root,
            held: verified.held,
            #[cfg(all(windows, feature = "directml"))]
            gpu,
            #[cfg(all(windows, feature = "directml"))]
            gpu_shape_ready: false,
            _ahead: ahead,
            text: text.value,
            vision: vision.value,
            per_image_arena: options.use_per_image_arena(),
            per_query_arena: options.per_query_arena(),
            tokenizer: tokenizer.value,
            unpadded_vision: options.unpadded_vision,
            #[cfg(feature = "diagnostics")]
            load_profile: LoadProfile {
                bundle_verification_ms: verification.wall_us / 1000,
                verification,
                environment_ms,
                text_graph_ms: text.ms,
                vision_graph_ms: vision.ms,
                tokenizer_ms: tokenizer.ms,
            },
            #[cfg(feature = "diagnostics")]
            image_profile: None,
        })
    }
    /// Indicates successful registration and graph creation. Use a profile to
    /// determine actual kernel placement.
    #[cfg(all(windows, feature = "directml"))]
    pub fn has_directml_vision(&self) -> bool {
        self.gpu.vision
    }

    /// What was set up on the GPU, and why a graph uses CPU instead.
    #[cfg(all(windows, feature = "directml"))]
    pub fn gpu_status(&self) -> &GpuStatus {
        &self.gpu
    }

    /// True if the bundle on disk is still the one this session verified in full.
    /// The held files cannot be written, replaced or deleted, so only their
    /// number and the folder contents are checked. False without held files.
    pub fn still_verified(&self) -> bool {
        self.held.len() == pinned_manifest().files.len()
            && bundle_layout(&self.root).is_ok_and(|(root, _)| root == self.root)
    }

    pub fn has_vision(&self) -> bool {
        self.vision.is_some()
    }
    #[cfg(feature = "diagnostics")]
    pub fn tokenizer(&self) -> &tokenizer::Tokenizer {
        &self.tokenizer
    }
    #[cfg(feature = "diagnostics")]
    pub fn load_profile(&self) -> &LoadProfile {
        &self.load_profile
    }
    #[cfg(feature = "diagnostics")]
    pub fn image_profile(&self) -> Option<&ImageProfile> {
        self.image_profile.as_ref()
    }
    fn embed(
        &mut self,
        text: &str,
        features: Vec<f32>,
        tokens: usize,
        batch: usize,
        run: Option<&InferenceRun>,
    ) -> Result<Vec<Vec<f32>>, String> {
        let encoding = self
            .tokenizer
            .encode(text, true)
            .map_err(|e| e.to_string())?;
        let ids: Vec<i64> = encoding.get_ids().iter().map(|id| i64::from(*id)).collect();
        if ids.is_empty()
            || ids.len() > 4096
            || batch == 0
            || features.len() != batch * tokens * 512
        {
            return Err("Invalid Gemma input contract".into());
        }
        let image_id = self
            .tokenizer
            .token_to_id("<|image|>")
            .ok_or("Gemma image token missing")?;
        if encoding
            .get_ids()
            .iter()
            .filter(|id| **id == image_id)
            .count()
            != tokens
        {
            return Err("Gemma image token/feature mismatch".into());
        }
        let attention = vec![1i64; ids.len()];
        #[cfg(all(windows, feature = "directml"))]
        let (ids, attention, tokens, features) = if self.gpu.text {
            // The mask hides the added text. No position refers to the added rows.
            let (mut ids, mut attention, mut features) = (ids, attention, features);
            ids.resize(ids.len().max(GPU_TEXT), 0);
            attention.resize(ids.len(), 0);
            let rows = tokens.max(GPU_TOKENS);
            features.resize(batch * rows * 512, 0.0);
            (ids, attention, rows, features)
        } else {
            (ids, attention, tokens, features)
        };
        let tensor = |shape: Vec<usize>, values: Vec<f32>| {
            ort::value::Tensor::from_array((shape, values.into_boxed_slice()))
                .map_err(|e| e.to_string())
        };
        let input_ids = ort::value::Tensor::from_array((
            [batch, ids.len()],
            ids.repeat(batch).into_boxed_slice(),
        ))
        .map_err(|e| e.to_string())?;
        let attention = ort::value::Tensor::from_array((
            [batch, ids.len()],
            attention.repeat(batch).into_boxed_slice(),
        ))
        .map_err(|e| e.to_string())?;
        let inputs = ort::inputs![
            "input_ids" => input_ids,
            "attention_mask" => attention,
            "image_features" => tensor(vec![batch * tokens, 512], features)?,
            "video_features" => tensor(vec![0, 512], vec![])?,
            "audio_features" => tensor(vec![0, 512], vec![])?
        ];
        let values = if self.per_query_arena {
            let output = [batch, miele_photo_ai_core::NATIVE_DIMENSIONS];
            run_in_arena(&mut self.text, inputs, "sentence_embedding", output, run)
                .map_err(|e| e.to_string())?
        } else {
            let outputs = match run {
                Some(run) => self.text.run_with_options(inputs, &run.standard),
                None => self.text.run(inputs),
            }
            .map_err(|e| e.to_string())?;
            let (_, values) = outputs["sentence_embedding"]
                .try_extract_tensor::<f32>()
                .map_err(|e| e.to_string())?;
            values.to_vec()
        };
        if values.len() != batch * miele_photo_ai_core::NATIVE_DIMENSIONS {
            return Err("Gemma returned an unexpected batch".into());
        }
        values
            .as_chunks::<{ miele_photo_ai_core::NATIVE_DIMENSIONS }>()
            .0
            .iter()
            .map(|row| normalized(row))
            .collect()
    }
    pub fn query(&mut self, text: &str) -> Result<Vec<f32>, String> {
        self.query_checked(text, |_| Ok(()))
    }
    pub fn query_checked(
        &mut self,
        text: &str,
        check: impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Vec<f32>, String> {
        self.query_with_run(text, None, check)
    }
    pub fn query_with_run(
        &mut self,
        text: &str,
        run: Option<&InferenceRun>,
        mut check: impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Vec<f32>, String> {
        check(Checkpoint::Query)?;
        let result = self
            .embed(&miele_photo_ai_core::search_query(text)?, vec![], 0, 1, run)?
            .remove(0);
        check(Checkpoint::QueryFinished)?;
        Ok(result)
    }
    pub fn image_rgb(&mut self, width: u32, height: u32, rgb: &[u8]) -> Result<Vec<f32>, String> {
        self.image_rgb_checked(width, height, rgb, |_| Ok(()))
    }
    pub fn image_rgb_checked(
        &mut self,
        width: u32,
        height: u32,
        rgb: &[u8],
        check: impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Vec<f32>, String> {
        self.image_rgb_with_run(width, height, rgb, None, check)
    }
    pub fn image_rgb_with_run(
        &mut self,
        width: u32,
        height: u32,
        rgb: impl AsRef<[u8]>,
        run: Option<&InferenceRun>,
        mut check: impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Vec<f32>, String> {
        self.encode_rgb(width, height, rgb, run, &mut check)
    }
    fn encode_rgb(
        &mut self,
        width: u32,
        height: u32,
        rgb: impl AsRef<[u8]>,
        run: Option<&InferenceRun>,
        check: &mut dyn FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Vec<f32>, String> {
        check(Checkpoint::PrepareImage)?;
        #[cfg(feature = "diagnostics")]
        let phase = std::time::Instant::now();
        let input = miele_photo_ai_core::prepare_rgb(width, height, rgb.as_ref())?;
        // An owned full-resolution buffer can be much larger than the model input.
        drop(rgb);
        let (mut pixels, mut positions, tokens) = (
            input.pixel_values,
            input.pixel_position_ids,
            input.soft_tokens,
        );
        let patches = if self.unpadded_vision {
            let count = unpadded_patch_count(&positions, tokens)?;
            pixels.truncate(count * 768);
            positions.truncate(count * 2);
            #[cfg(all(windows, feature = "directml"))]
            let count = if self.gpu.vision {
                if tokens > GPU_TOKENS && !self.gpu_shape_ready {
                    // The first shape is the one that stays prepared, and it must
                    // not be a rare one. Costs about a second, once per session.
                    self.encode_rgb(64, 64, [0; 64 * 64 * 3], run, check)?;
                }
                let padded = count.max(GPU_TOKENS * 9);
                pixels.resize(padded * 768, 0.0);
                positions.resize(padded * 2, -1);
                padded
            } else {
                count
            };
            count
        } else {
            MAX_PATCHES
        };
        let pixels = ort::value::Tensor::from_array(([1, patches, 768], pixels.into_boxed_slice()))
            .map_err(|e| e.to_string())?;
        let positions =
            ort::value::Tensor::from_array(([1, patches, 2], positions.into_boxed_slice()))
                .map_err(|e| e.to_string())?;
        #[cfg(feature = "diagnostics")]
        let preprocessing_and_tensors_ms = phase.elapsed().as_millis();
        #[cfg(feature = "diagnostics")]
        let phase = std::time::Instant::now();
        let features = {
            check(Checkpoint::Vision)?;
            let vision = self
                .vision
                .as_mut()
                .ok_or("Gemma image session is unavailable")?;
            if self.per_image_arena {
                let inputs =
                    ort::inputs!["pixel_values" => pixels, "pixel_position_ids" => positions];
                run_in_arena(vision, inputs, "image_features", [tokens, 512], run)
                    .map_err(|e| e.to_string())?
            } else {
                let inputs =
                    ort::inputs!["pixel_values" => pixels, "pixel_position_ids" => positions];
                let outputs = match run {
                    Some(run) => vision.run_with_options(inputs, &run.standard),
                    None => vision.run(inputs),
                }
                .map_err(|e| e.to_string())?;
                let (_, values) = outputs["image_features"]
                    .try_extract_tensor::<f32>()
                    .map_err(|e| e.to_string())?;
                values.to_vec()
            }
        };
        check(Checkpoint::VisionFinished)?;
        #[cfg(feature = "diagnostics")]
        let vision_stage_ms = phase.elapsed().as_millis();
        #[cfg(feature = "diagnostics")]
        let phase = std::time::Instant::now();
        check(Checkpoint::ImageText)?;
        let mut result = self.embed(
            &format!("<|image>{}<image|>", "<|image|>".repeat(tokens)),
            features,
            tokens,
            1,
            run,
        )?;
        check(Checkpoint::ImageFinished)?;
        #[cfg(all(windows, feature = "directml"))]
        {
            self.gpu_shape_ready = true;
        }
        #[cfg(feature = "diagnostics")]
        {
            self.image_profile = Some(ImageProfile {
                preprocessing_and_tensors_ms,
                vision_stage_ms,
                text_stage_ms: phase.elapsed().as_millis(),
            });
        }
        Ok(result.remove(0))
    }

    /// Encode photos that share one patch count in a single graph call. Hosts
    /// group them with [`PreparedImage::patches`]. Results keep input order.
    #[cfg(all(windows, feature = "directml"))]
    pub fn prepared_batch_with_run(
        &mut self,
        images: &[PreparedImage],
        run: Option<&InferenceRun>,
        mut check: impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Vec<Vec<f32>>, String> {
        let first = images.first().ok_or("Empty Gemma image batch")?;
        let (patches, tokens, batch) = (first.patches, first.tokens, images.len());
        if images.iter().any(|image| image.patches != patches) || !self.unpadded_vision {
            return Err("Gemma image batches need one patch count".into());
        }
        check(Checkpoint::Vision)?;
        let (mut pixels, mut positions) = (Vec::new(), Vec::new());
        let padded = if self.gpu.vision {
            patches.max(GPU_TOKENS * 9)
        } else {
            patches
        };
        for (index, image) in images.iter().enumerate() {
            pixels.extend_from_slice(&image.pixels);
            pixels.resize((index + 1) * padded * 768, 0.0);
            positions.extend_from_slice(&image.positions);
            positions.resize((index + 1) * padded * 2, -1);
        }
        let patches = padded;
        let pixels =
            ort::value::Tensor::from_array(([batch, patches, 768], pixels.into_boxed_slice()))
                .map_err(|e| e.to_string())?;
        let positions =
            ort::value::Tensor::from_array(([batch, patches, 2], positions.into_boxed_slice()))
                .map_err(|e| e.to_string())?;
        let features = {
            let vision = self
                .vision
                .as_mut()
                .ok_or("Gemma image session is unavailable")?;
            let inputs = ort::inputs!["pixel_values" => pixels, "pixel_position_ids" => positions];
            let outputs = match run {
                Some(run) => vision.run_with_options(inputs, &run.standard),
                None => vision.run(inputs),
            }
            .map_err(|e| e.to_string())?;
            let (_, values) = outputs["image_features"]
                .try_extract_tensor::<f32>()
                .map_err(|e| e.to_string())?;
            values.to_vec()
        };
        check(Checkpoint::VisionFinished)?;
        check(Checkpoint::ImageText)?;
        let result = self.embed(
            &format!("<|image>{}<image|>", "<|image|>".repeat(tokens)),
            features,
            tokens,
            batch,
            run,
        )?;
        check(Checkpoint::ImageFinished)?;
        Ok(result)
    }
    pub fn query_token_count(&self, text: &str) -> Result<usize, String> {
        self.tokenizer
            .encode(miele_photo_ai_core::search_query(text)?, true)
            .map(|e| e.len())
            .map_err(|e| e.to_string())
    }
}

/// One photo after resizing and patching, with no padding. Preparing it needs
/// no model, so a host can do this on another thread while the GPU is busy.
#[cfg(all(windows, feature = "directml"))]
pub struct PreparedImage {
    pixels: Vec<f32>,
    positions: Vec<i64>,
    patches: usize,
    tokens: usize,
}

#[cfg(all(windows, feature = "directml"))]
impl PreparedImage {
    pub fn new(width: u32, height: u32, rgb: impl AsRef<[u8]>) -> Result<Self, String> {
        let input = miele_photo_ai_core::prepare_rgb(width, height, rgb.as_ref())?;
        drop(rgb);
        let (mut pixels, mut positions) = (input.pixel_values, input.pixel_position_ids);
        let tokens = input.soft_tokens;
        let patches = unpadded_patch_count(&positions, tokens)?;
        pixels.truncate(patches * 768);
        positions.truncate(patches * 2);
        Ok(Self {
            pixels,
            positions,
            patches,
            tokens,
        })
    }

    pub fn patches(&self) -> usize {
        self.patches
    }
}

#[derive(Clone, Deserialize)]
pub struct Artifact {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
}
#[derive(Deserialize)]
pub struct Manifest {
    pub files: Vec<Artifact>,
}

pub fn pinned_manifest() -> Manifest {
    serde_json::from_str(PINNED_MANIFEST_JSON).expect("compiled Gemma manifest")
}

fn ordinary(path: &Path, file: bool) -> Result<(), String> {
    for (index, ancestor) in path.ancestors().enumerate() {
        let metadata = fs::symlink_metadata(ancestor).map_err(|e| e.to_string())?;
        if metadata.file_type().is_symlink()
            || (index == 0 && file && !metadata.is_file())
            || ((index != 0 || !file) && !metadata.is_dir())
        {
            return Err("Gemma requires ordinary local paths".into());
        }
    }
    Ok(())
}

pub fn verify_bundle(root: &Path) -> Result<PathBuf, String> {
    verify_bundle_checked(root, |_| Ok(()))
}
pub fn verify_bundle_checked(
    root: &Path,
    check: impl FnMut(Checkpoint) -> Result<(), String>,
) -> Result<PathBuf, String> {
    verify_files(root, check, None).map(|files| files.root)
}

struct VerifiedFiles {
    held: Vec<held::HeldFile>,
    /// The packed text weights of the verified file. Only for an overlapped load
    /// with held files. Otherwise the runtime maps them by itself.
    text_weights: Option<std::sync::Arc<held::Mapping>>,
    root: PathBuf,
    tokenizer: Vec<u8>,
    /// Set instead of `tokenizer` when a helper already parses the verified bytes.
    parsing: Option<overlap::Parsing>,
    inputs: weights::Inputs,
    #[cfg(feature = "diagnostics")]
    artifacts: Vec<startup::verification::Artifact>,
}

/// Only ordinary paths and exactly the listed names. Contents are not read.
fn bundle_layout(root: &Path) -> Result<(PathBuf, Manifest), String> {
    let root = std::path::absolute(root).map_err(|e| e.to_string())?;
    ordinary(&root, false)?;
    let manifest = pinned_manifest();
    if manifest
        .files
        .iter()
        .any(|file| !miele_photo_ai_core::valid_asset_name(&file.path))
    {
        return Err("Invalid pinned Gemma artifact name".into());
    }
    let allowed: std::collections::HashSet<_> =
        manifest.files.iter().map(|f| f.path.as_str()).collect();
    for entry in fs::read_dir(&root).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        if ty.is_dir() && name == "onnx" {
            for child in fs::read_dir(entry.path()).map_err(|e| e.to_string())? {
                let child = child.map_err(|e| e.to_string())?;
                let name = format!("onnx/{}", child.file_name().to_string_lossy());
                if !child.file_type().map_err(|e| e.to_string())?.is_file()
                    || !allowed.contains(name.as_str())
                {
                    return Err("Unlisted Gemma bundle artifact".into());
                }
            }
        } else if !ty.is_file() || !allowed.contains(name.as_str()) {
            return Err("Unlisted Gemma bundle artifact".into());
        }
    }
    Ok((root, manifest))
}

/// One file whose size and SHA-256 match the pinned manifest.
struct VerifiedFile {
    /// Kept open without write sharing, if the host asked and it was possible.
    held: Option<held::HeldFile>,
    #[cfg(feature = "diagnostics")]
    artifact: Option<startup::verification::Artifact>,
}

/// Reads a whole file, and copies its first bytes to `capture` on the way.
fn verify_file(
    root: &Path,
    entry: &Artifact,
    hold: bool,
    mut capture: Option<(&mut Vec<u8>, usize)>,
    read_ahead: bool,
    #[cfg(feature = "diagnostics")] profile: bool,
    check: &mut impl FnMut(Checkpoint) -> Result<(), String>,
) -> Result<VerifiedFile, String> {
    #[cfg(feature = "diagnostics")]
    let mut timer = profile.then(startup::verification::Timer::new);
    // Keep one verification path. In ordinary builds only the operation
    // remains. Error returns still leave verify_file immediately.
    macro_rules! timed {
        ($part:ident, $operation:expr) => {{
            #[cfg(feature = "diagnostics")]
            let start = timer.as_ref().map(|_| std::time::Instant::now());
            let result = $operation;
            #[cfg(feature = "diagnostics")]
            if let (Some(timer), Some(start)) = (&mut timer, start) {
                timer.$part.record(start.elapsed());
            }
            result
        }};
    }
    timed!(check, check(Checkpoint::ArtifactRead)?);
    let path = root.join(&entry.path);
    timed!(path, ordinary(&path, true)?);
    let mut file = timed!(open, {
        let file = held::Opened::open(&path, hold).map_err(|e| e.to_string())?;
        if file.size().map_err(|e| e.to_string())? != entry.bytes {
            return Err(format!("Gemma artifact size mismatch: {}", entry.path));
        }
        file
    });
    if let Some((target, size)) = &mut capture {
        timed!(
            capture,
            target.try_reserve_exact(*size).map_err(|e| e.to_string())?
        );
    }
    let mut hash = Sha256::new();
    let mut bytes = 0u64;
    overlap::read(&mut file, read_ahead, |mut parts| loop {
        timed!(check, check(Checkpoint::ArtifactRead)?);
        #[cfg(feature = "diagnostics")]
        let start = timer.as_ref().map(|_| std::time::Instant::now());
        let part = parts.next().map_err(|e| e.to_string())?;
        let count = part.len();
        #[cfg(feature = "diagnostics")]
        if let (Some(timer), Some(start)) = (&mut timer, start) {
            timer.record_read(start.elapsed(), bytes);
        }
        timed!(check, check(Checkpoint::ArtifactRead)?);
        if count == 0 {
            break Ok(());
        }
        bytes += count as u64;
        if bytes > entry.bytes {
            return Err("Gemma artifact changed during verification".into());
        }
        #[cfg(feature = "diagnostics")]
        let start = timer.as_ref().map(|_| std::time::Instant::now());
        hash.update(part);
        #[cfg(feature = "diagnostics")]
        if let (Some(timer), Some(start)) = (&mut timer, start) {
            timer.hash += start.elapsed();
        }
        if let Some((target, limit)) = &mut capture {
            let take = count.min(*limit - target.len());
            if take > 0 {
                timed!(capture, target.extend_from_slice(&part[..take]));
            }
        }
    })?;
    if bytes != entry.bytes || format!("{:x}", hash.finalize()) != entry.sha256 {
        return Err(format!("Gemma artifact checksum mismatch: {}", entry.path));
    }
    let held = timed!(close, file.into_held());
    Ok(VerifiedFile {
        held,
        #[cfg(feature = "diagnostics")]
        artifact: timer
            .map(|timer| timer.finish(bytes, capture.map_or(0, |(target, _)| target.len()))),
    })
}

// Session construction can consume the exact bytes that passed verification.
// Standalone verification still streams every file without keeping a copy.
fn verify_files(
    root: &Path,
    mut check: impl FnMut(Checkpoint) -> Result<(), String>,
    session: Option<SessionOptions>,
) -> Result<VerifiedFiles, String> {
    check(Checkpoint::VerifyBundle)?;
    let (root, manifest) = bundle_layout(root)?;
    let hold = session.is_some_and(|options| options.hold_files);
    let mut tokenizer = Vec::new();
    let mut inputs = weights::Inputs::default();
    let helpers = session
        .filter(|options| options.overlap_query_load && !options.with_vision)
        .and_then(|_| overlap::Helpers::start(&root, &manifest, hold));
    let mut verified = Vec::with_capacity(manifest.files.len());
    for entry in &manifest.files {
        if helpers.is_some() && overlap::on_helper(&entry.path) {
            continue;
        }
        let capture = match session {
            Some(_) if entry.path == "tokenizer.json" => Some((
                &mut tokenizer,
                usize::try_from(entry.bytes).map_err(|_| "Gemma tokenizer too large")?,
            )),
            Some(options) => inputs.capture(&entry.path, options),
            None => None,
        };
        verified.push(verify_file(
            &root,
            entry,
            hold,
            capture,
            helpers.is_some() && entry.path == weights::TEXT_DATA,
            #[cfg(feature = "diagnostics")]
            session.is_some(),
            &mut check,
        )?);
    }
    // Nothing is returned, and so no graph is loaded, before the helpers' files
    // have passed as well.
    let parsing = match helpers {
        Some(helpers) => Some(helpers.verified(&mut verified, &mut check)?),
        None => None,
    };
    if verified.len() != manifest.files.len() {
        return Err("Incomplete Gemma verification".into());
    }
    let text_weights = session
        .filter(|options| options.stream_text_weights && parsing.is_some())
        .and_then(|_| {
            let mut files = manifest.files.iter().zip(&verified);
            let (_, file) = files.find(|(entry, _)| entry.path == weights::TEXT_DATA)?;
            weights::map_text(file.held.as_ref()?)
        });
    #[cfg(feature = "diagnostics")]
    let artifacts = verified
        .iter_mut()
        .filter_map(|file| file.artifact.take())
        .collect();
    Ok(VerifiedFiles {
        held: verified.into_iter().filter_map(|file| file.held).collect(),
        text_weights,
        root,
        tokenizer,
        parsing,
        inputs,
        #[cfg(feature = "diagnostics")]
        artifacts,
    })
}
