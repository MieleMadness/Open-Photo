//! CPU projections for the pinned Q8 text and vision models. Decode one weight
//! matrix when its activation is ready, then let ORT run float32 MatMul.
mod text;
mod vision;
use super::graph::{field, integer, node};
use ort::{
    operator::{
        ComputeContext, Kernel, KernelContext, Operator, OperatorDomain, OperatorInput,
        OperatorOutput,
    },
    session::{builder::SessionBuilder, Session},
    value::TensorElementType::{Float32, Uint8},
    Error,
};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};

pub(super) const DOMAIN: &str = "org.openphoto";
struct PinnedGraph {
    size: usize,
    header: usize,
    projections: usize,
    original: &'static str,
    streamed: &'static str,
}

const TEXT: PinnedGraph = PinnedGraph {
    size: 495_165,
    header: 15,
    projections: 146,
    original: "d06edd601f851c633a2519304cbeb8dc6170d7ceb61b436625c17fb9b6e74953",
    streamed: "0e2a4248bc98edbb01ccc80323adbcad78dd6561683c33ebae1d463c4abb9ab3",
};
const VISION: PinnedGraph = PinnedGraph {
    size: 162_495,
    header: 19,
    projections: 113,
    original: "bb0de2df53a2448a32dc7908a187c168c8afd514d4d6f674f7f46024875fa4e3",
    streamed: "202d7812646e2b1b5aaab2218101320d04e9ddbf87b767dc58f442456c16574b",
};
const BLOCK: usize = 32;
const INVALID: &str = "Unexpected Gemma Q8 projection";

pub(super) fn load(
    builder: SessionBuilder,
    folder: &Path,
    name: &str,
    unpadded: bool,
    per_image_arena: bool,
) -> Result<Session, String> {
    // The full bundle has already been verified. Check the exact bytes we use
    // again before transforming them. Keep external initializers on disk.
    let pin = match name {
        "model_quantized.onnx" => &TEXT,
        "vision_encoder_quantized.onnx" => &VISION,
        _ => return Err(INVALID.into()),
    };
    let path = folder.join(name);
    super::ordinary(&path, true)?;
    let mut bytes = Vec::with_capacity(pin.size);
    File::open(path)
        .map_err(|e| e.to_string())?
        .take((pin.size + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let graph = rewrite(&bytes, pin)?;
    let ops = OperatorDomain::new(DOMAIN).map_err(|e| e.to_string())?;
    let (graph, ops) = if name == "model_quantized.onnx" {
        (
            text::combine(&graph, folder)?,
            ops.add(text::UnpackText).map_err(|e| e.to_string())?,
        )
    } else {
        (graph, ops.add(UnpackQ8).map_err(|e| e.to_string())?)
    };
    let (graph, ops) = if unpadded && name == "vision_encoder_quantized.onnx" {
        (
            vision::compact(&graph, per_image_arena)?,
            ops.add(vision::Rotate).map_err(|e| e.to_string())?,
        )
    } else {
        (graph, ops)
    };
    let mut builder = builder
        .with_operators(ops)
        .map_err(|e| e.to_string())?
        .with_config_entry(
            "session.model_external_initializers_file_folder_path",
            folder.to_str().ok_or("Invalid model folder")?,
        )
        .map_err(|e| e.to_string())?;
    builder
        .commit_from_memory(&graph)
        .map_err(|e| e.to_string())
}

// Only length-delimited fields with short tags in the hash-checked graph.
// No generic model importer. Limit lengths to three varint bytes.
fn take<'a>(rest: &mut &'a [u8], tag: u8) -> Result<&'a [u8], &'static str> {
    let mut input = rest.strip_prefix(&[tag]).ok_or(INVALID)?;
    let mut len = 0usize;
    for shift in [0, 7, 14] {
        let (&byte, tail) = input.split_first().ok_or(INVALID)?;
        len |= usize::from(byte & 127) << shift;
        input = tail;
        if byte < 128 {
            let (value, remaining) = input.split_at_checked(len).ok_or(INVALID)?;
            *rest = remaining;
            return Ok(value);
        }
    }
    Err(INVALID)
}

fn name<'a>(rest: &mut &'a [u8], tag: u8) -> Result<&'a str, &'static str> {
    std::str::from_utf8(take(rest, tag)?).map_err(|_| INVALID)
}

fn rewrite(bytes: &[u8], pin: &PinnedGraph) -> Result<Vec<u8>, String> {
    if bytes.len() != pin.size || format!("{:x}", Sha256::digest(bytes)) != pin.original {
        return Err(INVALID.into());
    }
    // Preserve the header, all unrelated nodes, initializers and opsets.
    let (header, mut model) = bytes.split_at(pin.header);
    let mut graph = take(&mut model, 58)?;
    let mut out = Vec::with_capacity(graph.len());
    let mut count = 0;
    while graph.first() == Some(&10) {
        let mut op = take(&mut graph, 10)?;
        if !op
            .windows(b"MatMulNBits".len())
            .any(|w| w == b"MatMulNBits")
        {
            out.extend(field(10, op));
            continue;
        }
        let x = name(&mut op, 10)?;
        let weights = name(&mut op, 10)?;
        let scales = name(&mut op, 10)?;
        let zeros = name(&mut op, 10)?;
        let y = name(&mut op, 18)?;
        let _original_name = name(&mut op, 26)?;
        if name(&mut op, 34)? != "MatMulNBits" {
            return Err(INVALID.into());
        }
        // The activation is a dependency, not an operand of the decoder.
        // Without it ORT can expand every matrix before the first layer.
        let decoded = format!("decoded_weight_{count}");
        out.extend(node(
            "UnpackQ8",
            &[weights, scales, zeros, x],
            &[&decoded],
            &[],
        ));
        out.extend(node(
            "FusedMatMul",
            &[x, &decoded],
            &[y],
            &integer("transB", 1),
        ));
        count += 1;
    }
    out.extend_from_slice(graph);
    let mut result = header.to_vec();
    result.extend(field(58, &out));
    result.extend_from_slice(model);
    let mut opset = field(10, DOMAIN.as_bytes());
    opset.extend([16, 1]); // OperatorSetIdProto.version
    result.extend(field(66, &opset));
    if count != pin.projections || format!("{:x}", Sha256::digest(&result)) != pin.streamed {
        return Err(INVALID.into());
    }
    Ok(result)
}

struct UnpackQ8;
impl Operator for UnpackQ8 {
    type Kernel<'a> = Self;
    fn name(&self) -> &str {
        "UnpackQ8"
    }
    fn inputs(&self) -> impl IntoIterator<Item = OperatorInput> {
        [Uint8, Float32, Uint8, Float32].map(OperatorInput::required)
    }
    fn outputs(&self) -> impl IntoIterator<Item = OperatorOutput> {
        [OperatorOutput::required(Float32)]
    }
    fn create_kernel<'a>(&self, _: &KernelContext<'a>) -> ort::Result<Self> {
        Ok(Self)
    }
}

impl Kernel for UnpackQ8 {
    fn compute(&mut self, ctx: &ComputeContext) -> ort::Result<()> {
        let invalid = || Error::new(INVALID);
        let weights = ctx.input(0)?.ok_or_else(invalid)?;
        let scales = ctx.input(1)?.ok_or_else(invalid)?;
        let zeros = ctx.input(2)?.ok_or_else(invalid)?;
        let (shape, weights) = weights.try_extract_tensor::<u8>()?;
        let (s, scales) = scales.try_extract_tensor::<f32>()?;
        let (z, zeros) = zeros.try_extract_tensor::<u8>()?;
        let &[rows, groups, width] = &shape[..] else {
            return Err(invalid());
        };
        if width != BLOCK as i64 || s[..] != [rows, groups] || z[..] != s[..] {
            return Err(invalid());
        }
        let columns = groups.checked_mul(width).ok_or_else(invalid)?;
        let mut out = ctx.output(0, [rows, columns])?.ok_or_else(invalid)?;
        let (_, output) = out.try_extract_tensor_mut::<f32>()?;
        unpack(weights, scales, zeros, output)
    }
}

fn unpack(weights: &[u8], scales: &[f32], zeros: &[u8], output: &mut [f32]) -> ort::Result<()> {
    unpack_rows(weights, scales.iter().copied(), zeros, output)
}

fn unpack_rows(
    weights: &[u8],
    scales: impl ExactSizeIterator<Item = f32>,
    zeros: &[u8],
    output: &mut [f32],
) -> ort::Result<()> {
    if weights.len() != output.len()
        || scales.len() != zeros.len()
        || scales.len().checked_mul(BLOCK) != Some(weights.len())
    {
        return Err(Error::new(INVALID));
    }
    // ORT's single-use matrices dominate this pass. Keep the same arithmetic
    // on all hosts and let the compiler widen the 32-byte blocks on AVX2.
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: the feature was detected on this host. Both paths operate
        // on the same checked slices with no special alignment requirement.
        unsafe { unpack_avx2(weights, scales, zeros, output) };
        return Ok(());
    }
    decode(weights, scales, zeros, output);
    Ok(())
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn unpack_avx2(
    weights: &[u8],
    scales: impl Iterator<Item = f32>,
    zeros: &[u8],
    output: &mut [f32],
) {
    decode(weights, scales, zeros, output);
}

#[inline(always)]
fn decode(weights: &[u8], scales: impl Iterator<Item = f32>, zeros: &[u8], output: &mut [f32]) {
    // Each output row has one affine scale and zero point per 32 columns.
    // Write straight into ORT's output. No extra copies or persistent buffers.
    for (((src, dst), scale), &zero) in weights
        .as_chunks::<BLOCK>()
        .0
        .iter()
        .zip(output.as_chunks_mut::<BLOCK>().0)
        .zip(scales)
        .zip(zeros)
    {
        for j in 0..BLOCK {
            dst[j] = (f32::from(src[j]) - f32::from(zero)) * scale;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_and_zero_points_change_at_block_boundaries() {
        let mut out = [0.0; 64];
        let weights = std::array::from_fn::<_, 64, _>(|i| (i * 4) as u8);
        unpack(&weights, &[0.5, 0.25], &[255, 0], &mut out).unwrap();
        assert_eq!(
            [out[0], out[31], out[32], out[63]],
            [-127.5, -65.5, 32.0, 63.0]
        );
    }

    #[test]
    fn dispatched_decode_matches_portable_for_every_byte() {
        let bytes = std::array::from_fn::<_, 256, _>(|i| i as u8);
        let zeros = [0, 32, 95, 100, 115, 209, 211, 255];
        let scales = [0.001, 0.03, 0.05, 0.2, 0.25, 0.709, 0.123, 1.0];
        let mut expected = [0.0; 256];
        let mut actual = [0.0; 256];
        decode(&bytes, scales.into_iter(), &zeros, &mut expected);
        unpack(&bytes, &scales, &zeros, &mut actual).unwrap();
        assert_eq!(actual, expected);
    }

    #[test]
    fn inconsistent_blocks_rejected_before_writing() {
        let mut out = [1.0; BLOCK];
        assert!(unpack(&[0; 31], &[1.0], &[0], &mut out).is_err());
        assert!(unpack(&[0; BLOCK], &[1.0], &[], &mut out).is_err());
        assert!(unpack(&[0; BLOCK], &[], &[], &mut out).is_err());
        assert_eq!(out, [1.0; BLOCK]);
    }

    #[test]
    fn only_the_pinned_model_can_be_rewritten() {
        for pin in [&TEXT, &VISION] {
            assert!(rewrite(&vec![0; pin.size], pin).is_err());
        }
        for mut bytes in [&[10, 1][..], &[10, 128, 128, 128], &[11, 0]] {
            assert!(take(&mut bytes, 10).is_err());
        }
    }
}
