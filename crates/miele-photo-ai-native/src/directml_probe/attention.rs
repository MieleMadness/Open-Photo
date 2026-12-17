//! Bound attention memory and keep the pinned vision activation on DirectML.
//! This encodes a few exact ONNX messages, never parses arbitrary model data.
use sha2::{Digest, Sha256};

const GROUPS: u8 = 3;
const LAYERS: usize = 16;
const TILED: &str = "2b4654b3d772cfa123e6cd8f40f67582ea89ffaf4e3c8c766eb68978b2f7d11c";

// Length-delimited protobuf fields in ModelProto, GraphProto and NodeProto.
fn field(tag: u8, bytes: &[u8]) -> Vec<u8> {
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

fn integer(name: &str, value: u8) -> Vec<u8> {
    let mut attr = field(10, name.as_bytes());
    // AttributeProto.i (one byte) and type INT.
    attr.extend([24, value, 160, 1, 2]);
    field(42, &attr)
}

fn node(op: &str, inputs: &[&str], outputs: &[&str], attributes: &[u8]) -> Vec<u8> {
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
    if op == "MultiHeadAttention" {
        bytes.extend(field(58, b"com.microsoft"));
    }
    field(10, &bytes)
}

fn attention(query: &str, key: &str, value: &str, output: &str) -> Vec<u8> {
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

fn pinned_gelu(input: &str, output: &str) -> Vec<u8> {
    // Require the exact tanh approximation. Never substitute this for erf GELU.
    let attr = field(42, b"\n\x0bapproximate\x22\x04tanh\xa0\x01\x03");
    node("Gelu", &[input], &[output], &attr)
}

fn scalar(name: &str, value: f32) -> Vec<u8> {
    let mut attr = field(10, b"value_float");
    attr.push(21); // AttributeProto.f
    attr.extend(value.to_le_bytes());
    attr.extend([160, 1, 1]); // type FLOAT
    node("Constant", &[], &[name], &field(42, &attr))
}

// DirectML falls back to the host for this graph's ONNX Gelu(tanh).
// Keep its formula on device using (1 + tanh(z)) / 2 = sigmoid(2z).
// Each output is x * sigmoid(2 * sqrt(2/pi) * (x + 0.044715 * x^3)).
fn emit_gelu(bytes: &mut Vec<u8>, layer: usize, x: &str, out: &str) {
    if layer == 0 {
        bytes.extend(scalar("g_cubic", 0.044715));
        bytes.extend(scalar("g_twice", 1.595_769_2)); // 2 * sqrt(2/pi) as f32
    }
    let mut emit = |op: &str, args: &[&str], suffix: &str| {
        let name = format!("{out}_{suffix}");
        bytes.extend(node(op, args, &[&name], &[]));
        name
    };
    let square = emit("Mul", &[x, x], "square");
    let cube = emit("Mul", &[&square, x], "cube");
    let scaled = emit("Mul", &[&cube, "g_cubic"], "scaled");
    let sum = emit("Add", &[x, &scaled], "sum");
    let arg = emit("Mul", &[&sum, "g_twice"], "arg");
    let gate = emit("Sigmoid", &[&arg], "sigmoid");
    bytes.extend(node("Mul", &[x, &gate], &[out], &[]));
}

fn take_node<'a>(rest: &'a [u8], expected: &[u8], dest: &mut Vec<u8>) -> Result<&'a [u8], String> {
    let offset = rest
        .windows(expected.len())
        .position(|v| v == expected)
        .ok_or("Unexpected DirectML vision layer")?;
    dest.extend_from_slice(&rest[..offset]);
    Ok(&rest[offset + expected.len()..])
}

// Each query row attends independently to ALL keys and values. The graph
// has no causal mask, cache or dropout. Only split the query sequence axis.
// Every accepted patch count is a multiple of nine (including padded 2520).
fn replace_layers(mut rest: &[u8]) -> Result<Vec<u8>, String> {
    let mut rewritten = Vec::with_capacity(rest.len());
    for layer in 0..LAYERS {
        let [query, key, value] = [3, 4, 5].map(|i| format!("view_{}", 7 * layer + i));
        let output = if layer == 0 {
            "multi_head_attention".to_owned()
        } else {
            format!("multi_head_attention_{layer}")
        };
        let original = attention(&query, &key, &value, &output);
        rest = take_node(rest, &original, &mut rewritten)?;

        let parts: Vec<_> = (0..GROUPS).map(|i| format!("part_{query}_{i}")).collect();
        let mut attrs = integer("axis", 1);
        attrs.extend(integer("num_outputs", GROUPS));
        let names: Vec<_> = parts.iter().map(String::as_str).collect();
        rewritten.extend(node("Split", &[&query], &names, &attrs));
        let mut results = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            let result = format!("part_{output}_{i}");
            rewritten.extend(attention(part, &key, &value, &result));
            results.push(result);
        }
        let inputs: Vec<_> = results.iter().map(String::as_str).collect();
        rewritten.extend(node("Concat", &inputs, &[&output], &integer("axis", 1)));

        let x = format!("linear_{}", 7 * layer + 5);
        let activation = if layer == 0 {
            "gelu".to_owned()
        } else {
            format!("gelu_{layer}")
        };
        rest = take_node(rest, &pinned_gelu(&x, &activation), &mut rewritten)?;
        emit_gelu(&mut rewritten, layer, &x, &activation);
    }
    rewritten.extend_from_slice(rest);
    Ok(rewritten)
}

pub(super) fn tile(graph: &[u8]) -> Result<Vec<u8>, String> {
    // Only called after both upstream hash checks. Replace ModelProto.graph
    // (field 7), preserving the model metadata and both opset imports.
    const START: usize = 23;
    const END: usize = START + 162_447;
    let body = graph.get(START..END).ok_or("Truncated DirectML graph")?;
    let mut result = graph[..19].to_vec();
    result.extend(field(58, &replace_layers(body)?));
    result.extend_from_slice(&graph[END..]);
    if format!("{:x}", Sha256::digest(&result)) != TILED {
        return Err("Unexpected tiled DirectML graph".into());
    }
    Ok(result)
}

#[test]
fn rejects_missing_layers_and_modified_model() {
    assert!(tile(&[]).is_err());
    assert!(replace_layers(&[]).is_err());
    let mut body = Vec::new();
    for i in 0..16 {
        let [q, k, v] = [3, 4, 5].map(|n| format!("view_{}", 7 * i + n));
        let suffix = if i == 0 {
            String::new()
        } else {
            format!("_{i}")
        };
        body.extend(attention(
            &q,
            &k,
            &v,
            &format!("multi_head_attention{suffix}"),
        ));
        assert!(replace_layers(&body).is_err());
        body.extend(pinned_gelu(
            &format!("linear_{}", 7 * i + 5),
            &format!("gelu{suffix}"),
        ));
    }
    let tiled = replace_layers(&body).unwrap();
    for (op, count) in [
        ("MultiHeadAttention", 48),
        ("Split", 16),
        ("Concat", 16),
        ("Sigmoid", 16),
        ("Constant", 2),
        ("Gelu", 0),
    ] {
        let tag = field(34, op.as_bytes());
        assert_eq!(
            tiled.windows(tag.len()).filter(|w| *w == tag).count(),
            count
        );
    }
    let mut model = vec![0; 23];
    model.extend(body);
    model.resize(162_495, 0);
    assert_eq!(tile(&model).unwrap_err(), "Unexpected tiled DirectML graph");
    model[25] ^= 1;
    assert_eq!(
        tile(&model).unwrap_err(),
        "Unexpected DirectML vision layer"
    );
}
