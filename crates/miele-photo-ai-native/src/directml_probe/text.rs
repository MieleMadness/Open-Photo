//! Keep the pinned text graph's activations on DirectML.
//! The device has no kernel for ONNX Gelu(tanh), so each of the 48 nodes would
//! otherwise copy its tensor to the host and back.
use super::attention::emit_gelu;
use crate::{
    graph::field,
    weights::{take, TEXT},
};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};

const ACTIVATIONS: usize = 48;
const REWRITTEN: &str = "62de7cb4224e91c1d7a84fe89c2bffbaeebf5e2ed156b5ae136e8bc9eeed05fa";

pub(crate) fn verified_graph(root: &Path) -> Result<Vec<u8>, String> {
    let path = root.join("onnx").join("model_quantized.onnx");
    crate::ordinary(&path, true)?;
    let mut graph = Vec::with_capacity(TEXT.size);
    File::open(path)
        .map_err(|e| e.to_string())?
        .take((TEXT.size + 1) as u64)
        .read_to_end(&mut graph)
        .map_err(|e| e.to_string())?;
    let result = rewrite(&graph)?;
    let digest = format!("{:x}", Sha256::digest(&result));
    if digest != REWRITTEN {
        return Err("Unexpected DirectML text graph".into());
    }
    Ok(result)
}

fn rewrite(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() != TEXT.size || format!("{:x}", Sha256::digest(bytes)) != TEXT.original {
        return Err("Unexpected text graph for DirectML".into());
    }
    let (header, mut model) = bytes.split_at(TEXT.header);
    let graph = replace_activations(take(&mut model, 58)?)?;
    let mut result = header.to_vec();
    result.extend(field(58, &graph));
    result.extend_from_slice(model);
    Ok(result)
}

fn replace_activations(mut nodes: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(nodes.len() * 2);
    let mut count = 0;
    while nodes.first() == Some(&10) {
        let op = take(&mut nodes, 10)?;
        if !op.windows(6).any(|w| w == b"\x22\x04Gelu") {
            out.extend(field(10, op));
            continue;
        }
        let mut rest = op;
        let input = crate::weights::name(&mut rest, 10)?;
        let output = crate::weights::name(&mut rest, 18)?;
        // Require the tanh formula. The exact erf form gives other values.
        if !op
            .windows(20)
            .any(|w| w == b"approximate\x22\x04tanh\xa0\x01\x03")
        {
            return Err("Unexpected text activation for DirectML".into());
        }
        emit_gelu(&mut out, count, input, output);
        count += 1;
    }
    if count != ACTIVATIONS {
        return Err("Unexpected text activations for DirectML".into());
    }
    out.extend_from_slice(nodes);
    Ok(out)
}

#[test]
fn rejects_other_graphs_and_missing_activations() {
    assert!(rewrite(&vec![0; TEXT.size]).is_err());
    assert!(replace_activations(&[]).is_err());
    use crate::graph::pinned_gelu;
    let one = pinned_gelu("x", "y");
    assert!(replace_activations(&one).is_err());
    let all: Vec<u8> = (0..ACTIVATIONS)
        .flat_map(|i| pinned_gelu(&format!("x{i}"), &format!("y{i}")))
        .collect();
    let result = replace_activations(&all).unwrap();
    let count = |op: &str| {
        let tag = field(34, op.as_bytes());
        result.windows(tag.len()).filter(|w| *w == tag).count()
    };
    assert_eq!(
        (count("Gelu"), count("Sigmoid"), count("Constant")),
        (0, 48, 2)
    );
}
