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
const COMPATIBLE: &str = "6cf9e367c240b6969c0ca1da0cf15bde7c8881337cf97192d6b520997845524a";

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
    // zero. Both modes therefore produce the same shapes. Match the complete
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
    for i in offsets {
        graph[i] = 0;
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
fn rejects_unknown_graph_before_editing() {
    let mut bytes = vec![0; SIZE];
    assert!(prepare(&mut bytes).is_err());
    assert!(bytes.iter().all(|&b| b == 0));
    assert!(prepare(&mut bytes[1..]).is_err());
}
