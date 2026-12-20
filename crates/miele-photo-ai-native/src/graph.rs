// The pinned graphs use one-byte tags for these fields. Lengths, dimensions
// and positive integer attributes can take more than one varint byte.
pub(super) fn number(tag: u8, mut value: usize) -> Vec<u8> {
    let mut out = vec![tag];
    while value >= 128 {
        out.push(value as u8 | 128);
        value >>= 7;
    }
    out.push(value as u8);
    out
}

pub(super) fn field(tag: u8, bytes: &[u8]) -> Vec<u8> {
    let mut out = number(tag, bytes.len());
    out.extend_from_slice(bytes);
    out
}

pub(super) fn integer(name: &str, value: u8) -> Vec<u8> {
    attribute(name, usize::from(value))
}

pub(super) fn attribute(name: &str, value: usize) -> Vec<u8> {
    let mut attr = field(10, name.as_bytes());
    attr.extend(number(24, value));
    attr.extend([160, 1, 2]); // AttributeProto.type = INT
    field(42, &attr)
}

pub(super) fn node(op: &str, inputs: &[&str], outputs: &[&str], attributes: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for input in inputs {
        bytes.extend(field(10, input.as_bytes()));
    }
    for output in outputs {
        bytes.extend(field(18, output.as_bytes()));
    }
    bytes.extend(field(26, format!("node_{}", outputs[0]).as_bytes()));
    bytes.extend(field(34, op.as_bytes()));
    bytes.extend(attributes);
    match op {
        "MultiHeadAttention" | "FusedMatMul" => bytes.extend(field(58, b"com.microsoft")),
        "UnpackQ8" | "UnpackTextQ8" | "UnpackVisionQ8" | "Rotate64" => {
            bytes.extend(field(58, super::weights::DOMAIN.as_bytes()))
        }
        _ => {}
    }
    field(10, &bytes)
}

pub(super) fn attention(query: &str, key: &str, value: &str, output: &str) -> Vec<u8> {
    // Preserve the original scale (float32 1.0), head count and domain.
    let mut attrs = field(42, b"\n\x05scale\x15\0\0\x80\x3f\xa0\x01\x01");
    attrs.extend(integer("num_heads", 12));
    node(
        "MultiHeadAttention",
        &[query, key, value],
        &[output],
        &attrs,
    )
}

pub(super) fn pinned_gelu(input: &str, output: &str) -> Vec<u8> {
    // Require the exact tanh approximation. Never substitute this for erf GELU.
    let attr = field(42, b"\n\x0bapproximate\x22\x04tanh\xa0\x01\x03");
    node("Gelu", &[input], &[output], &attr)
}
