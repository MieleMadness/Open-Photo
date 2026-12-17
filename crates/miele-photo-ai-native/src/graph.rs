// Length-delimited protobuf fields in ModelProto, GraphProto and NodeProto.
pub(super) fn field(tag: u8, bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let mut len = bytes.len();
    while len >= 128 {
        out.push((len as u8) | 128);
        len >>= 7;
    }
    out.push(len as u8);
    out.extend_from_slice(bytes);
    out
}

pub(super) fn integer(name: &str, value: u8) -> Vec<u8> {
    let mut attr = field(10, name.as_bytes());
    // AttributeProto.i (one byte) and type INT.
    attr.extend([24, value, 160, 1, 2]);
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
        "UnpackQ8" | "Rotate64" => bytes.extend(field(58, super::weights::DOMAIN.as_bytes())),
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
