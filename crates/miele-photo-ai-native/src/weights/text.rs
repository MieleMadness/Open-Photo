//! The 146 streamed text projections occupy one contiguous range of the
//! verified external data file. Expose that range once and decode only the
//! current matrix. The token embeddings and other initializers stay separate.
use super::{
    field, name, node, take, ComputeContext, Error, Float32, Kernel, KernelContext, Operator,
    OperatorInput, OperatorOutput, Sha256, Uint8, BLOCK, INVALID, TEXT,
};
use crate::graph::{attribute, number};
use sha2::Digest;

// Byte offset after the constants and the three embedding tensors.
const START: usize = 155_656_192;
const LENGTH: usize = 313_724_928 - START;
const BYTES_PER_BLOCK: usize = BLOCK + size_of::<f32>() + 1;
const SOURCE: &str = "text_projection_bytes";
const PACKED: &str = "1577e6d0f459db523ee3090593847b06d53dfe009b1de2f2e3eb5c306b5fc5c4";

// Reconstruct the exact expected TensorProto, including the external
// location, offset and length. Fail closed on gaps, overlaps or reordering.
fn external(key: &str, shape: &[usize], ty: u8, offset: usize, length: usize) -> Vec<u8> {
    let mut tensor = Vec::new();
    for &dim in shape {
        tensor.extend(number(8, dim));
    }
    tensor.extend([16, ty]);
    tensor.extend(field(66, key.as_bytes()));
    for (key, value) in [
        ("location", "model_quantized.onnx_data"),
        ("offset", &offset.to_string()),
        ("length", &length.to_string()),
    ] {
        let mut pair = field(10, key.as_bytes());
        pair.extend(field(18, value.as_bytes()));
        tensor.extend(field(106, &pair));
    }
    tensor.extend([112, 1]); // TensorProto.data_location = EXTERNAL
    tensor
}

// Only the first two dimensions of the pinned weight tensors, both < 16384.
fn dimension(rest: &mut &[u8]) -> Result<usize, &'static str> {
    let [8, first, tail @ ..] = *rest else {
        return Err(INVALID);
    };
    *rest = tail;
    if *first < 128 {
        return Ok(usize::from(*first));
    }
    let (&second, tail) = tail.split_first().ok_or(INVALID)?;
    if second >= 128 {
        return Err(INVALID);
    }
    *rest = tail;
    Ok(usize::from(first & 127) + (usize::from(second) << 7))
}

fn projection(
    tensors: &mut &[u8],
    names: [&str; 3],
    offset: usize,
) -> Result<Matrix, &'static str> {
    let weight = take(tensors, 42)?;
    let mut shape = weight;
    let rows = dimension(&mut shape)?;
    let groups = dimension(&mut shape)?;
    let matrix = Matrix::new(offset, rows, groups, LENGTH)?;
    let bytes = matrix.blocks * BLOCK;
    let start = START + offset;
    if weight != external(names[0], &[rows, groups, BLOCK], 2, start, bytes)
        || take(tensors, 42)?
            != external(
                names[1],
                &[rows, groups],
                1,
                start + bytes,
                matrix.blocks * 4,
            )
        || take(tensors, 42)?
            != external(
                names[2],
                &[rows, groups],
                2,
                start + bytes + matrix.blocks * 4,
                matrix.blocks,
            )
    {
        return Err(INVALID);
    }
    Ok(matrix)
}

// The 149 small external float tensors precede the embedding table in
// file order. Read this bounded prefix once and use TensorProto.raw_data.
// Only the pinned layout is supported. Preserve the existing inline values.
const CONSTANT_BYTES: usize = 466_944;

fn constants(tensors: &mut &[u8], data: &[u8]) -> Result<Vec<u8>, &'static str> {
    let mut prefix = field(18, take(tensors, 18)?);
    let mut offset = 0;
    let mut count = 0;
    // The first 214 initializers are 65 inline values and 149 external constants.
    for _ in 0..214 {
        let tensor = take(tensors, 42)?;
        if !tensor.ends_with(&[112, 1]) {
            prefix.extend(field(42, tensor));
            continue;
        }
        let mut tail = tensor;
        let mut shape = vec![dimension(&mut tail)?];
        if tail.first() == Some(&8) {
            shape.push(dimension(&mut tail)?);
        }
        let len = 4 * shape.iter().product::<usize>();
        tail = tail.strip_prefix(&[16, 1]).ok_or(INVALID)?;
        let key = name(&mut tail, 66)?;
        if tensor != external(key, &shape, 1, offset, len) {
            return Err(INVALID);
        }
        let raw = data.get(offset..offset + len).ok_or(INVALID)?;
        let mut inline = tensor[..tensor.len() - tail.len()].to_vec();
        inline.extend(field(74, raw));
        prefix.extend(field(42, &inline));
        offset += len;
        count += 1;
    }
    if count != 149 || offset != CONSTANT_BYTES {
        return Err(INVALID);
    }
    // Preserve all three external tensors of the token embedding table.
    for _ in 0..3 {
        prefix.extend(field(42, take(tensors, 42)?));
    }
    Ok(prefix)
}

// Called only after verifying both the original and streamed graph hashes.
pub(super) fn combine(model: &[u8], folder: &std::path::Path) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let path = folder.join("model_quantized.onnx_data");
    crate::ordinary(&path, true)?;
    let mut data = vec![0; CONSTANT_BYTES];
    std::fs::File::open(&path)
        .and_then(|mut file| file.read_exact(&mut data))
        .map_err(|e| e.to_string())?;
    assemble(model, &data)
}

fn assemble(model: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() != CONSTANT_BYTES {
        return Err(INVALID.into());
    }
    let (header, mut rest) = model.split_at_checked(TEXT.header).ok_or(INVALID)?;
    let mut nodes = take(&mut rest, 58)?;
    let mut tensors = nodes;
    while tensors.first() == Some(&10) {
        take(&mut tensors, 10)?;
    }
    let prefix = constants(&mut tensors, data)?;
    let mut graph = Vec::with_capacity(nodes.len() + prefix.len());
    let mut offset = 0;
    let mut count = 0;
    while nodes.first() == Some(&10) {
        let mut op = take(&mut nodes, 10)?;
        if !op.windows(8).any(|b| b == b"UnpackQ8") {
            graph.extend(field(10, op));
            continue;
        }
        let keys = [name(&mut op, 10)?, name(&mut op, 10)?, name(&mut op, 10)?];
        let activation = name(&mut op, 10)?;
        let output = name(&mut op, 18)?;
        let _id = name(&mut op, 26)?;
        if name(&mut op, 34)? != "UnpackQ8" {
            return Err(INVALID.into());
        }
        let matrix = projection(&mut tensors, keys, offset)?;
        let mut attrs = attribute("offset", offset);
        attrs.extend(attribute("rows", matrix.rows));
        attrs.extend(attribute("groups", matrix.groups));
        // Keep the activation dependency so the runtime cannot eagerly
        // expand all matrices before the first layer executes.
        graph.extend(node(
            "UnpackTextQ8",
            &[SOURCE, activation],
            &[output],
            &attrs,
        ));
        offset = matrix.end();
        count += 1;
    }
    if count != TEXT.projections || offset != LENGTH || tensors.first() == Some(&42) {
        return Err(INVALID.into());
    }
    graph.extend(prefix);
    graph.extend(field(42, &external(SOURCE, &[LENGTH], 2, START, LENGTH)));
    graph.extend_from_slice(tensors);
    let mut result = header.to_vec();
    result.extend(field(58, &graph));
    result.extend_from_slice(rest);
    if format!("{:x}", Sha256::digest(&result)) != PACKED {
        return Err(INVALID.into());
    }
    Ok(result)
}

pub(super) struct UnpackText;
impl Operator for UnpackText {
    type Kernel<'a> = Matrix;
    fn name(&self) -> &str {
        "UnpackTextQ8"
    }
    fn inputs(&self) -> impl IntoIterator<Item = OperatorInput> {
        [Uint8, Float32].map(OperatorInput::required)
    }
    fn outputs(&self) -> impl IntoIterator<Item = OperatorOutput> {
        [OperatorOutput::required(Float32)]
    }
    fn create_kernel<'a>(&self, ctx: &KernelContext<'a>) -> ort::Result<Matrix> {
        let read = |key: &str| {
            ctx.get::<i64>(key)
                .and_then(|n| usize::try_from(n).ok())
                .ok_or_else(|| Error::new(INVALID))
        };
        Matrix::new(read("offset")?, read("rows")?, read("groups")?, LENGTH).map_err(Error::new)
    }
}

pub(super) struct Matrix {
    offset: usize,
    rows: usize,
    groups: usize,
    blocks: usize,
}

impl Matrix {
    fn new(offset: usize, rows: usize, groups: usize, length: usize) -> Result<Self, &'static str> {
        let blocks = rows.checked_mul(groups).ok_or(INVALID)?;
        if blocks == 0 || blocks > length.checked_sub(offset).ok_or(INVALID)? / BYTES_PER_BLOCK {
            return Err(INVALID);
        }
        Ok(Self {
            offset,
            rows,
            groups,
            blocks,
        })
    }

    fn end(&self) -> usize {
        self.offset + self.blocks * BYTES_PER_BLOCK
    }

    fn decode(&self, bytes: &[u8], output: &mut [f32]) -> ort::Result<()> {
        let data = bytes
            .get(self.offset..self.end())
            .ok_or_else(|| Error::new(INVALID))?;
        let (weights, rest) = data.split_at(self.blocks * BLOCK);
        let (scales, zeros) = rest.split_at(self.blocks * 4);
        // Read little-endian floats directly, without a cast or a scratch buffer.
        super::unpack_rows(
            weights,
            scales
                .as_chunks::<4>()
                .0
                .iter()
                .copied()
                .map(f32::from_le_bytes),
            zeros,
            output,
        )
    }
}

impl Kernel for Matrix {
    fn compute(&mut self, ctx: &ComputeContext) -> ort::Result<()> {
        let input = ctx.input(0)?.ok_or_else(|| Error::new(INVALID))?;
        let (shape, bytes) = input.try_extract_tensor::<u8>()?;
        if shape[..] != [LENGTH as i64] {
            return Err(Error::new(INVALID));
        }
        let mut out = ctx
            .output(0, [self.rows as i64, (self.groups * BLOCK) as i64])?
            .ok_or_else(|| Error::new(INVALID))?;
        let (_, output) = out.try_extract_tensor_mut::<f32>()?;
        self.decode(bytes, output)
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_projection_requires_three_adjacent_ranges() {
        let tensors = |shift| {
            let mut list = field(42, &external("w", &[2, 3, BLOCK], 2, START, 192));
            list.extend(field(
                42,
                &external("s", &[2, 3], 1, START + 192 + shift, 24),
            ));
            list.extend(field(42, &external("z", &[2, 3], 2, START + 216, 6)));
            list
        };
        let valid = tensors(0);
        let mut bytes = valid.as_slice();
        let matrix = projection(&mut bytes, ["w", "s", "z"], 0).unwrap();
        assert!(bytes.is_empty());
        assert_eq!(matrix.end(), 222);
        assert!(projection(&mut tensors(1).as_slice(), ["w", "s", "z"], 0).is_err());
        assert!(projection(&mut valid.as_slice(), ["w", "z", "s"], 0).is_err());
        assert!(projection(&mut &valid[..valid.len() - 1], ["w", "s", "z"], 0).is_err());
    }

    #[test]
    fn packed_decode_matches_separate_tensors_at_nonzero_offset() {
        let weights: Vec<_> = (0..=255u8).collect();
        let scales = [0.001_f32, 0.02, 0.125, 0.375, 0.5, 0.708, 0.9, 1.0];
        let zeros = [255, 1, 2, 3, 112, 127, 0, 128];
        let mut data = vec![42; 7];
        data.extend_from_slice(&weights);
        data.extend(scales.into_iter().flat_map(f32::to_le_bytes));
        data.extend(zeros);
        let matrix = Matrix::new(7, 2, 4, data.len()).unwrap();
        let mut expected = [0.0; 256];
        let mut actual = [0.0; 256];
        super::super::unpack(&weights, &scales, &zeros, &mut expected).unwrap();
        matrix.decode(&data, &mut actual).unwrap();
        assert_eq!(actual, expected);
        data.pop();
        assert!(matrix.decode(&data, &mut actual).is_err());
        assert_eq!(actual, expected);
    }

    #[test]
    fn malformed_ranges_fail_before_output_allocation() {
        for (offset, rows, groups) in [
            (0, 0, 1),
            (0, 1, 0),
            (LENGTH - 36, 1, 1),
            (usize::MAX, 2, 3),
            (0, usize::MAX, 2),
            (1, 1, usize::MAX),
        ] {
            assert!(Matrix::new(offset, rows, groups, LENGTH).is_err());
        }
        for mut input in [&[8, 128][..], &[8, 128, 128], &[16, 1]] {
            assert!(dimension(&mut input).is_err());
        }
    }

    #[test]
    #[ignore = "verified local text graph and external weights, in-memory mutations only"]
    fn only_verified_constants_can_be_inlined() {
        use std::io::Read;
        let root = std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap();
        let folder = crate::verify_bundle(std::path::Path::new(&root))
            .unwrap()
            .join("onnx");
        let bytes = std::fs::read(folder.join("model_quantized.onnx")).unwrap();
        let model = super::super::rewrite(&bytes, &TEXT).unwrap();
        let mut data = vec![0; CONSTANT_BYTES];
        std::fs::File::open(folder.join("model_quantized.onnx_data"))
            .unwrap()
            .read_exact(&mut data)
            .unwrap();
        assert!(assemble(&model, &data).is_ok());
        assert!(assemble(&model, &data[..CONSTANT_BYTES - 1]).is_err());
        data[CONSTANT_BYTES - 1] ^= 1;
        assert!(assemble(&model, &data).is_err());
    }
}
