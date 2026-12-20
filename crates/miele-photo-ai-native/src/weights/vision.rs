//! Reduce scratch space on the verified, unpadded CPU vision path only.
//! Source, streamed intermediate and final graph bytes are pinned separately.
use super::{
    name, take, ComputeContext, Digest, Error, Float32, Kernel, KernelContext, Operator,
    OperatorInput, OperatorOutput, Sha256,
};
use crate::graph::{attention, field, integer, node, pinned_gelu};

const INVALID: &str = "Unexpected Gemma CPU vision layer";
const COMPACT: &str = "3613118f45b90729725c49df7415fd0e121be030c2602de48135e8b3baf10985";
const PER_IMAGE: &str = "ca2dcdb128c8052759869ad9afeddde3b82cb17f8c443b92f79014eb2a05e87f";

// The full set of input nodes is pinned. Retain names and check arity and type
// when consuming the two runs of nodes that change in each encoder layer.
fn read<'a, const N: usize>(
    graph: &mut &'a [u8],
    kind: &str,
) -> Result<([&'a str; N], &'a str), &'static str> {
    let mut op = take(graph, 10)?;
    let mut inputs = [""; N];
    for input in &mut inputs {
        *input = name(&mut op, 10)?;
    }
    let output = name(&mut op, 18)?;
    let _name = name(&mut op, 26)?;
    if name(&mut op, 34)? != kind {
        return Err(INVALID);
    }
    Ok((inputs, output))
}

fn copy_node(graph: &mut &[u8], out: &mut Vec<u8>) -> Result<(), &'static str> {
    out.extend(field(10, take(graph, 10)?));
    Ok(())
}

fn compact_attention(graph: &mut &[u8], out: &mut Vec<u8>) -> Result<(), &'static str> {
    let ([q, _], _) = read(graph, "Gather")?;
    let ([_, cos], _) = read(graph, "Mul")?;
    let ([k, _], _) = read(graph, "Gather")?;
    read::<2>(graph, "Mul")?;
    let ([v, _], _) = read(graph, "Pad")?;
    let ([_, sin], _) = read(graph, "Mul")?;
    read::<2>(graph, "Mul")?;
    read::<2>(graph, "Reshape")?;
    read::<2>(graph, "Add")?;
    read::<2>(graph, "Add")?;
    read::<3>(graph, "Pad")?;
    read::<2>(graph, "Concat")?;
    read::<2>(graph, "Reshape")?;
    read::<2>(graph, "Reshape")?;
    let ([query, key, value], _) = read(graph, "MultiHeadAttention")?;
    read::<2>(graph, "Reshape")?;
    read::<5>(graph, "Slice")?;
    let ([_, shape], output) = read(graph, "Reshape")?;

    // Each real patch has four zero key-mask channels. The corresponding
    // value channels are zero and the output slice discards them. Preserve
    // all 12 heads, scale 1 and every query/key pair, using 64 lanes per head.
    out.extend(node("Rotate64", &[q, cos, sin], &[query], &[]));
    out.extend(node("Rotate64", &[k, cos, sin], &[key], &[]));
    out.extend(node("Reshape", &[v, shape], &[value], &[]));
    out.extend(attention(query, key, value, output));
    Ok(())
}

fn matmul(x: &str, weights: &str, y: &str) -> Vec<u8> {
    node("FusedMatMul", &[x, weights], &[y], &integer("transB", 1))
}

// Feed-forward rows are independent. Limit the 3072-channel intermediates
// to one group of patches. Decode each weight matrix only once.
fn feed_forward(graph: &mut &[u8], out: &mut Vec<u8>, groups: u8) -> Result<(), &'static str> {
    copy_node(graph, out)?; // gate weights
    let ([input, gate], _) = read(graph, "FusedMatMul")?;
    copy_node(graph, out)?; // up weights
    let ([_, up], _) = read(graph, "FusedMatMul")?;
    read::<1>(graph, "Gelu")?;
    read::<2>(graph, "Mul")?;
    let ([bytes, scales, zeros, _], down) = read(graph, "UnpackQ8")?;
    let (_, output) = read::<2>(graph, "FusedMatMul")?;
    let parts: Vec<_> = (0..groups).map(|i| format!("{input}_part_{i}")).collect();
    let inputs: Vec<_> = parts.iter().map(String::as_str).collect();
    let mut attrs = integer("axis", 1);
    attrs.extend(integer("num_outputs", groups));
    out.extend(node("Split", &[input], &inputs, &attrs));
    let mut results = Vec::new();
    for (i, x) in parts.iter().enumerate() {
        let a = format!("{x}_gate");
        let g = format!("{x}_gelu");
        let b = format!("{x}_up");
        let product = format!("{x}_product");
        let y = format!("{x}_down");
        out.extend(matmul(x, gate, &a));
        out.extend(pinned_gelu(&a, &g));
        out.extend(matmul(x, up, &b));
        out.extend(node("Mul", &[&g, &b], &[&product], &[]));
        if i == 0 {
            // Delay expansion until a product is ready, as in the full graph.
            out.extend(node(
                "UnpackQ8",
                &[bytes, scales, zeros, &product],
                &[down],
                &[],
            ));
        }
        out.extend(matmul(&product, down, &y));
        results.push(y);
    }
    let outputs: Vec<_> = results.iter().map(String::as_str).collect();
    out.extend(node("Concat", &outputs, &[output], &integer("axis", 1)));
    Ok(())
}

pub(super) fn compact(model: &[u8], per_image_arena: bool) -> Result<Vec<u8>, String> {
    // Keep the original graph for hosts without per-image reuse. Smaller
    // groups avoid a large arena extension on common patch counts.
    let (groups, expected) = if per_image_arena {
        (9, PER_IMAGE)
    } else {
        (3, COMPACT)
    };
    let (header, mut rest) = model
        .split_at_checked(super::VISION.header)
        .ok_or(INVALID)?;
    let mut graph = take(&mut rest, 58)?;
    let mut out = Vec::with_capacity(graph.len());
    let mut layers = 0;
    while graph.first() == Some(&10) {
        let mut peek = graph;
        let next = take(&mut peek, 10)?;
        // val_232 is the constant lane permutation for rotary embeddings.
        if next.windows(7).any(|w| w == b"val_232") {
            compact_attention(&mut graph, &mut out)?;
            // Preserve output projection, residual and both normalizations.
            for _ in 0..5 {
                copy_node(&mut graph, &mut out)?;
            }
            feed_forward(&mut graph, &mut out, groups)?;
            layers += 1;
        } else {
            copy_node(&mut graph, &mut out)?;
        }
    }
    out.extend_from_slice(graph);
    let mut result = header.to_vec();
    result.extend(field(58, &out));
    result.extend_from_slice(rest);
    if layers != 16 || format!("{:x}", Sha256::digest(&result)) != expected {
        return Err(INVALID.into());
    }
    Ok(result)
}

pub(super) struct Rotate;
impl Operator for Rotate {
    type Kernel<'a> = Self;
    fn name(&self) -> &str {
        "Rotate64"
    }
    fn inputs(&self) -> impl IntoIterator<Item = OperatorInput> {
        [Float32; 3].map(OperatorInput::required)
    }
    fn outputs(&self) -> impl IntoIterator<Item = OperatorOutput> {
        [OperatorOutput::required(Float32)]
    }
    fn create_kernel<'a>(&self, _: &KernelContext<'a>) -> ort::Result<Self> {
        Ok(Self)
    }
}
impl Kernel for Rotate {
    fn compute(&mut self, ctx: &ComputeContext) -> ort::Result<()> {
        let invalid = || Error::new(INVALID);
        let src = ctx.input(0)?.ok_or_else(invalid)?;
        let cos = ctx.input(1)?.ok_or_else(invalid)?;
        let sin = ctx.input(2)?.ok_or_else(invalid)?;
        let (shape, src) = src.try_extract_tensor::<f32>()?;
        let (c, cos) = cos.try_extract_tensor::<f32>()?;
        let (s, sin) = sin.try_extract_tensor::<f32>()?;
        let &[1, n, 12, 64] = &shape[..] else {
            return Err(invalid());
        };
        if c[..] != [1, n, 1, 64] || s[..] != c[..] {
            return Err(invalid());
        }
        let mut out = ctx.output(0, [1, n, 768])?.ok_or_else(invalid)?;
        let (_, dst) = out.try_extract_tensor_mut::<f32>()?;
        rotate(src, cos, sin, dst)
    }
}

// The graph already signs the sine factors. Swap the two 16-lane halves
// within each spatial axis before multiplying, with no materialized gather.
fn rotate(src: &[f32], cos: &[f32], sin: &[f32], dst: &mut [f32]) -> ort::Result<()> {
    if src.len() != dst.len()
        || cos.len() != sin.len()
        || !cos.len().is_multiple_of(64)
        || cos.len().checked_mul(12) != Some(src.len())
    {
        return Err(Error::new(INVALID));
    }
    for (((input, output), cs), sn) in src
        .as_chunks::<768>()
        .0
        .iter()
        .zip(dst.as_chunks_mut::<768>().0)
        .zip(cos.as_chunks::<64>().0)
        .zip(sin.as_chunks::<64>().0)
    {
        for (x, y) in input
            .as_chunks::<64>()
            .0
            .iter()
            .zip(output.as_chunks_mut::<64>().0)
        {
            for offset in [0, 32] {
                for j in offset..offset + 16 {
                    y[j] = x[j] * cs[j] + x[j + 16] * sn[j];
                    y[j + 16] = x[j + 16] * cs[j + 16] + x[j] * sn[j + 16];
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_matches_gather_with_broadcast_signed_factors() {
        let src: Vec<_> = (0..2 * 768).map(|v| v as f32 - 512.).collect();
        let cos: Vec<_> = (0..128).map(|v| v as f32 / 128.).collect();
        let sin: Vec<_> = (0..128).map(|v| (v as f32 - 76.) / 128.).collect();
        let mut dst = vec![0.; src.len()];
        rotate(&src, &cos, &sin, &mut dst).unwrap();
        for (i, actual) in dst.iter().enumerate() {
            let p = i / 768 * 64 + i % 64;
            // val_232 exchanges the low and high halves of each 32-lane axis.
            assert_eq!(*actual, src[i] * cos[p] + src[i ^ 16] * sin[p]);
        }
    }

    #[test]
    fn malformed_rotation_never_writes_partial_output() {
        let mut out = [42.; 768];
        assert!(rotate(&[0.; 768], &[0.; 63], &[0.; 64], &mut out).is_err());
        assert!(rotate(&[0.; 768], &[0.; 64], &[0.; 64], &mut out[..767]).is_err());
        assert!(rotate(&[0.; 756], &[0.; 63], &[0.; 63], &mut out[..756]).is_err());
        assert_eq!(out, [42.; 768]);
    }

    #[test]
    fn truncated_or_changed_graph_is_rejected() {
        assert!(compact(&[], false).is_err());
        let mut model = vec![0; super::super::VISION.header];
        model.extend(field(58, &node("Gather", &["q", "val_232"], &["x"], &[])));
        for arena in [false, true] {
            assert!(compact(&model, arena).is_err());
        }
        let bad = node("Mul", &["x", "y"], &["z"], &[]);
        assert!(read::<2>(&mut bad.as_slice(), "Gather").is_err());
        assert!(read::<1>(&mut bad.as_slice(), "Mul").is_err());
    }
}
