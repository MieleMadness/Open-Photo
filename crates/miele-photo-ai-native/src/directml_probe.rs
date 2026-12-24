//! Opt-in DirectML compatibility for the pinned image encoder and text graph.
mod attention;
mod text;
pub(super) use text::verified_graph as verified_text_graph;

use ort::{
    ep::directml::PerformancePreference,
    session::{builder::SessionBuilder, Session},
};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

const NAME: &str = "vision_encoder_quantized.onnx";
const SIZE: usize = 162_495;
const ORIGINAL: &str = "bb0de2df53a2448a32dc7908a187c168c8afd514d4d6f674f7f46024875fa4e3";
const COMPATIBLE: &str = "0c7df5b8f4a241a17826555e2e2203ae222a674a4d8a8598a04c822bd1a60618";

/// The runtime can only stop between graph nodes. DirectML nodes return as soon
/// as their work is queued, so the whole encoder is queued in a moment and Stop
/// then waits for all of it. A node on the CPU needs its input back first, which
/// waits for the queued work. The last reshape of a layer's attention carries
/// one small tensor, so leave it on the CPU after every second layer.
fn stays_on_cpu(reshape: usize) -> bool {
    const PER_LAYER: usize = 8;
    let layer = reshape / PER_LAYER;
    reshape % PER_LAYER == PER_LAYER - 1 && layer % 2 == 1 && layer != 15
}

pub(super) fn verified_graph(root: &Path) -> Result<Vec<u8>, String> {
    let path = root.join("onnx").join(NAME);
    super::ordinary(&path, true)?;
    let mut graph = Vec::with_capacity(SIZE);
    File::open(path)
        .map_err(|e| e.to_string())?
        .take((SIZE + 1) as u64)
        .read_to_end(&mut graph)
        .map_err(|e| e.to_string())?;
    prepare(&mut graph)?;
    attention::tile(&graph)
}

fn prepare(graph: &mut [u8]) -> Result<(), String> {
    if graph.len() != SIZE || format!("{:x}", Sha256::digest(&*graph)) != ORIGINAL {
        return Err("Unexpected vision graph for DirectML probe".into());
    }
    // DirectML rejects Reshape allowzero=1. All 128 affected nodes in this
    // exact graph use val_18, val_225, val_271 or val_287. Their shapes contain
    // positive batch and patch counts, positive constants or inferred -1, never
    // zero. Both modes therefore produce the same shapes, and the few nodes left
    // unchanged as stop points give the same result on the CPU. Match the complete
    // serialized attribute and pin the transformed bytes independently.
    const ATTRIBUTE: &[u8] = b"\n\x09allowzero\x18\x01\xa0\x01\x02";
    let offsets: Vec<_> = graph
        .windows(ATTRIBUTE.len())
        .enumerate()
        .filter(|(_, v)| *v == ATTRIBUTE)
        .map(|(i, _)| i + b"\n\x09allowzero\x18".len())
        .collect();
    if offsets.len() != 128 {
        return Err("Unexpected vision reshape attributes".into());
    }
    for (reshape, i) in offsets.into_iter().enumerate() {
        if !stays_on_cpu(reshape) {
            graph[i] = 0;
        }
    }
    if format!("{:x}", Sha256::digest(&*graph)) != COMPATIBLE {
        return Err("Unexpected DirectML vision graph".into());
    }
    Ok(())
}

pub(super) fn load(
    builder: SessionBuilder,
    root: &Path,
    graph: &[u8],
    adapter: super::GpuAdapter,
    profile: Option<PathBuf>,
) -> Result<Session, String> {
    let folder = root.join("onnx");
    let gpu = ort::ep::DirectML::default();
    let gpu = match adapter {
        super::GpuAdapter::Index(index) => gpu.with_device_id(index),
        super::GpuAdapter::HighPerformance => {
            gpu.with_performance_preference(PerformancePreference::HighPerformance)
        }
    };
    let cpu = ort::ep::CPU::default().with_arena_allocator(false);
    let mut builder = builder
        .with_parallel_execution(false)
        .map_err(|e| e.to_string())?
        .with_memory_pattern(false)
        .map_err(|e| e.to_string())?
        .with_config_entry(
            "session.model_external_initializers_file_folder_path",
            folder.to_str().ok_or("Invalid model folder")?,
        )
        .map_err(|e| e.to_string())?
        .with_execution_providers([
            gpu.build().error_on_failure(),
            cpu.build().error_on_failure(),
        ])
        .map_err(|e| e.to_string())?;
    if let Some(path) = profile {
        builder = builder.with_profiling(path).map_err(|e| e.to_string())?;
    }
    builder.commit_from_memory(graph).map_err(|e| e.to_string())
}

#[test]
fn stop_points_are_two_layers_apart() {
    let kept: Vec<_> = (0..128).filter(|&i| stays_on_cpu(i)).collect();
    assert_eq!(kept, [15, 31, 47, 63, 79, 95, 111]);
}

#[test]
fn rejects_unknown_graph_before_editing() {
    let mut bytes = vec![0; SIZE];
    assert!(prepare(&mut bytes).is_err());
    assert!(bytes.iter().all(|&b| b == 0));
    assert!(prepare(&mut bytes[1..]).is_err());
}
