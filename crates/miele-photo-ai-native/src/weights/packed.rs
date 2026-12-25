//! Merge adjacent external projections in the verified CPU graphs. Keep the
//! embeddings separate and decode a single matrix when its activation is ready.
use super::{
    ahead::Mapped, field, name, node, take, ComputeContext, Error, Float32, Kernel, KernelContext,
    Operator, OperatorInput, OperatorOutput, PinnedGraph, Sha256, Uint8, BLOCK, INVALID, TEXT,
    VISION,
};
use crate::graph::{attribute, number};
use ort::value::TensorValueType;
use sha2::Digest;

const BYTES_PER_BLOCK: usize = BLOCK + size_of::<f32>() + 1;

// The constant prefix includes existing inline values. The embedding tensors
// between this prefix and the projection range remain external and unchanged.
pub(super) struct Layout {
    pub(super) pin: &'static PinnedGraph,
    file: &'static str,
    prefix_tensors: usize,
    external_constants: usize,
    pub(super) constant_bytes: usize,
    embedding_tensors: usize,
    start: usize,
    length: usize,
    source: &'static str,
    op: &'static str,
    digest: &'static str,
    /// Learns where the runtime put the packed weights.
    pub(super) mapped: Option<Mapped>,
}

pub(super) const TEXT_LAYOUT: Layout = Layout {
    pin: &TEXT,
    file: "model_quantized.onnx_data",
    prefix_tensors: 214,
    external_constants: 149,
    constant_bytes: 466_944,
    embedding_tensors: 3,
    start: 155_656_192,
    length: 313_724_928 - 155_656_192,
    source: "text_projection_bytes",
    op: "UnpackTextQ8",
    digest: "1577e6d0f459db523ee3090593847b06d53dfe009b1de2f2e3eb5c306b5fc5c4",
    mapped: None,
};

pub(super) fn vision_layout(unpadded: bool, per_image_arena: bool) -> Layout {
    Layout {
        pin: &VISION,
        file: "vision_encoder_quantized.onnx_data",
        prefix_tensors: 118,
        external_constants: 65,
        constant_bytes: 199_680,
        embedding_tensors: 7,
        start: 19_958_784,
        length: 195_228_672 - 19_958_784,
        source: "vision_projection_bytes",
        op: "UnpackVisionQ8",
        digest: match (unpadded, per_image_arena) {
            (false, _) => "325f4da742e78ce3905cd12b202c9920f4c1adb104deaf4fcee8f08e77988d88",
            (true, false) => "a30a08b812a3df0c612ae1ed6b555c3807b84b9c266c4f39f9da49dbc3740b2c",
            (true, true) => "e03878044e626164f03b6ee873c81c16a47f374a9b50f4e80513e965919d9845",
        },
        mapped: None,
    }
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

impl Layout {
    // Reconstruct the exact expected TensorProto, including the external
    // location, offset and length. Fail closed on gaps, overlaps or reordering.
    fn external(
        &self,
        key: &str,
        shape: &[usize],
        ty: u8,
        offset: usize,
        length: usize,
    ) -> Vec<u8> {
        let mut tensor = Vec::new();
        for &dim in shape {
            tensor.extend(number(8, dim));
        }
        tensor.extend([16, ty]);
        tensor.extend(field(66, key.as_bytes()));
        for (key, value) in [
            ("location", self.file),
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

    fn projection(
        &self,
        tensors: &mut &[u8],
        names: [&str; 3],
        offset: usize,
    ) -> Result<Matrix, &'static str> {
        let weight = take(tensors, 42)?;
        let mut shape = weight;
        let rows = dimension(&mut shape)?;
        let groups = dimension(&mut shape)?;
        let matrix = Matrix::new(offset, rows, groups, self.length)?;
        let bytes = matrix.blocks * BLOCK;
        let start = self.start + offset;
        if weight != self.external(names[0], &[rows, groups, BLOCK], 2, start, bytes)
            || take(tensors, 42)?
                != self.external(
                    names[1],
                    &[rows, groups],
                    1,
                    start + bytes,
                    matrix.blocks * 4,
                )
            || take(tensors, 42)?
                != self.external(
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

    // Read the small float tensors from the bounded prefix as TensorProto.raw_data.
    fn constants(&self, tensors: &mut &[u8], data: &[u8]) -> Result<Vec<u8>, &'static str> {
        let mut prefix = field(18, take(tensors, 18)?);
        let mut offset = 0;
        let mut count = 0;
        for _ in 0..self.prefix_tensors {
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
            if tensor != self.external(key, &shape, 1, offset, len) {
                return Err(INVALID);
            }
            let raw = data.get(offset..offset + len).ok_or(INVALID)?;
            let mut inline = tensor[..tensor.len() - tail.len()].to_vec();
            inline.extend(field(74, raw));
            prefix.extend(field(42, &inline));
            offset += len;
            count += 1;
        }
        if count != self.external_constants || offset != self.constant_bytes {
            return Err(INVALID);
        }
        for _ in 0..self.embedding_tensors {
            prefix.extend(field(42, take(tensors, 42)?));
        }
        Ok(prefix)
    }

    // Called only after verifying both the original and streamed graph hashes.
    pub(super) fn combine(
        &self,
        model: &[u8],
        folder: &std::path::Path,
        constants: &[u8],
    ) -> Result<Vec<u8>, String> {
        // The runtime still resolves external ranges relative to this folder.
        crate::ordinary(&folder.join(self.file), true)?;
        self.assemble(model, constants)
    }

    fn assemble(&self, model: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
        if data.len() != self.constant_bytes {
            return Err(INVALID.into());
        }
        let (header, mut rest) = model.split_at_checked(self.pin.header).ok_or(INVALID)?;
        let mut nodes = take(&mut rest, 58)?;
        let mut tensors = nodes;
        while tensors.first() == Some(&10) {
            take(&mut tensors, 10)?;
        }
        let prefix = self.constants(&mut tensors, data)?;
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
            let matrix = self.projection(&mut tensors, keys, offset)?;
            let mut attrs = attribute("offset", offset);
            attrs.extend(attribute("rows", matrix.rows));
            attrs.extend(attribute("groups", matrix.groups));
            // Keep the activation dependency so the runtime cannot eagerly
            // expand all matrices before the first layer executes.
            graph.extend(node(self.op, &[self.source, activation], &[output], &attrs));
            offset = matrix.end();
            count += 1;
        }
        if count != self.pin.projections || offset != self.length || tensors.first() == Some(&42) {
            return Err(INVALID.into());
        }
        graph.extend(prefix);
        graph.extend(field(
            42,
            &self.external(self.source, &[self.length], 2, self.start, self.length),
        ));
        graph.extend_from_slice(tensors);
        let mut result = header.to_vec();
        result.extend(field(58, &graph));
        result.extend_from_slice(rest);
        if format!("{:x}", Sha256::digest(&result)) != self.digest {
            return Err(INVALID.into());
        }
        Ok(result)
    }
}

impl Operator for Layout {
    type Kernel<'a> = Matrix;
    fn name(&self) -> &str {
        self.op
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
        if let Some(mapped) = &self.mapped {
            if let Ok(weights) = ctx.constant_input::<TensorValueType<u8>>(0) {
                mapped.record(weights.try_extract_tensor::<u8>()?.1);
            }
        }
        #[cfg_attr(not(feature = "diagnostics"), allow(unused_mut))]
        let mut matrix = Matrix::new(read("offset")?, read("rows")?, read("groups")?, self.length)
            .map_err(Error::new)?;
        #[cfg(feature = "diagnostics")]
        {
            matrix.mapped = self.mapped.clone();
        }
        Ok(matrix)
    }
}

pub(super) struct Matrix {
    offset: usize,
    rows: usize,
    groups: usize,
    blocks: usize,
    length: usize,
    #[cfg(feature = "diagnostics")]
    mapped: Option<Mapped>,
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
            length,
            #[cfg(feature = "diagnostics")]
            mapped: None,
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
        if shape[..] != [self.length as i64] {
            return Err(Error::new(INVALID));
        }
        // The helper reads this memory, so it must be what the runtime uses.
        #[cfg(feature = "diagnostics")]
        if self.mapped.as_ref().is_some_and(|mapped| !mapped.is(bytes)) {
            return Err(Error::new("The runtime moved the text weights"));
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
        for layout in [TEXT_LAYOUT, vision_layout(true, false)] {
            let tensors = |shift| {
                let mut list = field(
                    42,
                    &layout.external("w", &[2, 3, BLOCK], 2, layout.start, 192),
                );
                list.extend(field(
                    42,
                    &layout.external("s", &[2, 3], 1, layout.start + 192 + shift, 24),
                ));
                list.extend(field(
                    42,
                    &layout.external("z", &[2, 3], 2, layout.start + 216, 6),
                ));
                list
            };
            let valid = tensors(0);
            let mut bytes = valid.as_slice();
            let matrix = layout.projection(&mut bytes, ["w", "s", "z"], 0).unwrap();
            assert!(bytes.is_empty());
            assert_eq!(matrix.end(), 222);
            assert!(layout
                .projection(&mut tensors(1).as_slice(), ["w", "s", "z"], 0)
                .is_err());
            assert!(layout
                .projection(&mut valid.as_slice(), ["w", "z", "s"], 0)
                .is_err());
            assert!(layout
                .projection(&mut &valid[..valid.len() - 1], ["w", "s", "z"], 0)
                .is_err());
        }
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
            (TEXT_LAYOUT.length - 36, 1, 1),
            (usize::MAX, 2, 3),
            (0, usize::MAX, 2),
            (1, 1, usize::MAX),
        ] {
            assert!(Matrix::new(offset, rows, groups, TEXT_LAYOUT.length).is_err());
        }
        for mut input in [&[8, 128][..], &[8, 128, 128], &[16, 1]] {
            assert!(dimension(&mut input).is_err());
        }
    }

    #[test]
    #[ignore = "verified local graphs and external weights, in-memory mutations only"]
    fn only_verified_constants_can_be_inlined() {
        use std::io::Read;
        let root = std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap();
        let folder = crate::verify_bundle(std::path::Path::new(&root))
            .unwrap()
            .join("onnx");
        let check = |layout: &Layout, model: &[u8]| {
            let mut data = vec![0; layout.constant_bytes];
            std::fs::File::open(folder.join(layout.file))
                .unwrap()
                .read_exact(&mut data)
                .unwrap();
            layout.assemble(model, &data).unwrap();
            assert!(layout.assemble(model, &data[1..]).is_err());
            data[layout.constant_bytes - 1] ^= 1;
            assert!(layout.assemble(model, &data).is_err());
        };
        let bytes = std::fs::read(folder.join("model_quantized.onnx")).unwrap();
        check(&TEXT_LAYOUT, &super::super::rewrite(&bytes, &TEXT).unwrap());

        let bytes = std::fs::read(folder.join("vision_encoder_quantized.onnx")).unwrap();
        let padded = super::super::rewrite(&bytes, &VISION).unwrap();
        check(&vision_layout(false, false), &padded);
        for arena in [false, true] {
            let compact = super::super::vision::compact(&padded, arena).unwrap();
            check(&vision_layout(true, arena), &compact);
            let layout = vision_layout(true, !arena);
            let mut data = vec![0; layout.constant_bytes];
            std::fs::File::open(folder.join(layout.file))
                .unwrap()
                .read_exact(&mut data)
                .unwrap();
            assert!(layout.combine(&compact, &folder, &data).is_err());
        }
    }
}
