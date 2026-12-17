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
        "UnpackQ8" => bytes.extend(field(58, super::text_weights::DOMAIN.as_bytes())),
        _ => {}
    }
    field(10, &bytes)
}
