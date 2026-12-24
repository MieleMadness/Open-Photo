#![cfg(all(windows, feature = "diagnostics"))]
use miele_photo_ai_native::{Checkpoint, GpuAdapter, Session, SessionOptions};
use std::{path::PathBuf, time::Instant};

#[test]
#[ignore = "verified local bundle and DirectML hardware, synthetic inputs only"]
fn vision_provider_parity_and_fallback() {
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap());
    let env = ort::init()
        .with_name("Vision probe")
        .with_telemetry(false)
        .build()
        .unwrap();
    let opts = SessionOptions::new(true, 4)
        .unwrap()
        .with_balanced_cpu_scheduling()
        .with_parallel_cpu_load()
        .with_unpadded_vision()
        .without_cpu_arena();
    let shapes = [
        (32, 32),
        (64, 8),
        (3, 4),
        (1, 72),
        (280, 1),
        (9, 16),
        (2, 3),
    ];
    let mut reference = Vec::<Vec<f32>>::new();
    let mut query = Vec::new();
    for adapter in [None, Some(0), Some(i32::MAX)] {
        let options = adapter.map_or(opts, |i| {
            opts.with_streamed_text_weights()
                .with_streamed_vision_weights()
                .with_directml_vision_probe(i)
        });
        let mut session = if let Some(index) = adapter {
            let mut target = PathBuf::from(std::env::var_os("OPENPHOTO_VISION_TRACE").unwrap());
            if index == i32::MAX {
                target.push("fallback");
            }
            Session::load_profiled(&root, options, || Ok(env.clone()), &target)
        } else {
            Session::load(&root, options, || Ok(env.clone()))
        }
        .unwrap();
        assert_eq!(session.has_directml_vision(), adapter == Some(0));
        let actual = session.query("a colorful landscape").unwrap();
        if adapter.is_none() {
            query = actual;
        } else {
            assert_eq!(actual, query);
        }
        for (index, (w, h)) in shapes.into_iter().enumerate() {
            let rgb: Vec<_> = (0..w * h * 3)
                .map(|i| ((i * 71 + index as u32 * 3) % 256) as u8)
                .collect();
            let started = Instant::now();
            let result = session.image_rgb(w, h, &rgb).unwrap();
            assert_eq!(result.len(), 512);
            assert!(result.iter().all(|x| x.is_finite()));
            if adapter.is_none() {
                reference.push(result);
            } else {
                let delta = result
                    .iter()
                    .zip(&reference[index])
                    .map(|(x, y)| (x - y).abs())
                    .fold(0.0_f32, f32::max);
                println!(
                    "adapter {adapter:?} {w}x{h} {:?} delta {delta:e}",
                    started.elapsed()
                );
                assert!(delta <= 1e-5);
            }
            if adapter == Some(i32::MAX) {
                break;
            }
        }
        if adapter == Some(i32::MAX) {
            // An unavailable adapter must use the checked CPU decoder for every projection.
            let paths = session.finish_profiles().unwrap();
            let vision: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&paths[1]).unwrap()).unwrap();
            let mut unpacked = 0;
            for event in vision.as_array().unwrap() {
                let args = &event["args"];
                assert_ne!(args["provider"], "DmlExecutionProvider");
                assert_ne!(args["op_name"], "UnpackQ8");
                if args["op_name"] == "UnpackVisionQ8" {
                    assert_eq!(args["provider"], "CPUExecutionProvider");
                    let inputs = args["input_type_shape"].as_array().unwrap();
                    assert_eq!(inputs.len(), 2);
                    assert_eq!(inputs[0]["uint8"], serde_json::json!([175_269_888]));
                    assert!(inputs[1]["float"].is_array());
                    unpacked += 1;
                }
            }
            assert_eq!(unpacked, 113);
        }
        if adapter == Some(0) {
            let paths = session.finish_profiles().unwrap();
            let read = |i: usize| -> serde_json::Value {
                serde_json::from_slice(&std::fs::read(&paths[i]).unwrap()).unwrap()
            };
            let text = read(0);
            assert!(text
                .as_array()
                .unwrap()
                .iter()
                .all(|event| event["args"]["provider"] != "DmlExecutionProvider"));
            // One query plus seven image-text runs, each using all projections.
            let mut unpacked = 0;
            for event in text.as_array().unwrap() {
                let args = &event["args"];
                assert_ne!(args["op_name"], "UnpackQ8");
                if args["op_name"] == "UnpackTextQ8" {
                    assert_eq!(args["provider"], "CPUExecutionProvider");
                    let inputs = args["input_type_shape"].as_array().unwrap();
                    assert_eq!(inputs.len(), 2);
                    assert_eq!(inputs[0]["uint8"], serde_json::json!([158_068_736]));
                    assert!(inputs[1]["float"].is_array());
                    unpacked += 1;
                }
            }
            assert_eq!(unpacked, (1 + shapes.len()) * 146);
            let vision = read(1);
            let mut activations = 0;
            let mut copied_bytes = 0u64;
            // Points where Stop can take effect while the GPU is working.
            let mut stop_points = 0;
            // Each attention group must keep the full keys and values.
            let mut groups = 0;
            for event in vision.as_array().unwrap() {
                let args = &event["args"];
                match args["op_name"].as_str() {
                    Some("Gelu") => {
                        // Only one number may take this way.
                        assert_eq!(args["provider"], "CPUExecutionProvider");
                        assert_eq!(
                            args["input_type_shape"][0]["float"],
                            serde_json::json!([1, 1, 1])
                        );
                        stop_points += 1;
                    }
                    Some("FastGelu") => panic!("Unexpected vision activation"),
                    Some("Sigmoid") => {
                        assert_eq!(args["provider"], "DmlExecutionProvider");
                        activations += 1;
                    }
                    Some("MemcpyToHost" | "MemcpyFromHost") => {
                        let bytes = args["activation_size"]
                            .as_str()
                            .unwrap()
                            .parse::<u64>()
                            .unwrap();
                        // A full [1, patches, 3072] feed-forward tensor must never
                        // cross to the host. Smaller embedding transfers are expected.
                        assert_ne!(args["input_type_shape"][0]["float"][2], 3072);
                        copied_bytes += bytes;
                    }
                    _ => {}
                }
                if args["op_name"] != "MultiHeadAttention" {
                    continue;
                }
                assert_eq!(args["provider"], "DmlExecutionProvider");
                let inputs = &args["input_type_shape"];
                let rows = |i: usize| inputs[i]["float"][1].as_u64().unwrap();
                // Up to 266 tokens every photo has one shape, which DirectML
                // prepares only once. A larger one keeps its own.
                assert!((798..=840).contains(&rows(0)));
                assert_eq!(rows(0) * 3, rows(1));
                assert_eq!(rows(1), rows(2));
                groups += 1;
            }
            println!("DirectML attention groups {groups}, GPU activations {activations}, copy bytes {copied_bytes}, stop points {stop_points}");
            assert_eq!(stop_points, shapes.len() * 15);
            assert_eq!(activations, shapes.len() * 16);
            assert_eq!(groups, shapes.len() * 16 * 3);
        }
    }
    let mut attempts = 0;
    let cancelled = Session::load_checked(
        &root,
        opts.with_directml_vision_probe(i32::MAX),
        || Ok(env.clone()),
        |point| {
            if point == Checkpoint::LoadVision {
                attempts += 1;
                if attempts == 2 {
                    return Err("cancel before CPU retry".into());
                }
            }
            Ok(())
        },
    );
    assert!(matches!(cancelled,Err(e) if e=="cancel before CPU retry"));
}

/// Both graphs on the GPU, checked by a kernel trace. Then the same setup with
/// an adapter that does not exist, and a cancellation that must not retry.
#[test]
#[ignore = "verified local bundle and DirectML hardware, synthetic inputs only"]
fn text_provider_parity_and_fallback() {
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap());
    let traces = PathBuf::from(std::env::var_os("OPENPHOTO_TEXT_TRACE").unwrap());
    let env = ort::init()
        .with_name("Text provider check")
        .with_telemetry(false)
        .build()
        .unwrap();
    let cpu = SessionOptions::new(true, 4)
        .unwrap()
        .with_balanced_cpu_scheduling()
        .with_unpadded_vision()
        .with_streamed_text_weights()
        .with_streamed_vision_weights()
        .without_cpu_arena();
    let gpu = |adapter| cpu.with_directml_vision(adapter).with_directml_text();
    let rgb: Vec<u8> = (0..96 * 64 * 3).map(|i| (i * 71 % 256) as u8).collect();
    let run = |session: &mut Session| {
        [
            session.query("a colorful landscape").unwrap(),
            session.image_rgb(96, 64, &rgb).unwrap(),
        ]
    };
    let mut session = Session::load(&root, cpu, || Ok(env.clone())).unwrap();
    let status = session.gpu_status();
    assert!(!status.vision && !status.text && status.fallback.is_none());
    let reference = run(&mut session);
    drop(session);
    let close = |actual: &[Vec<f32>; 2]| {
        for (a, b) in actual.iter().zip(&reference) {
            assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-5));
        }
    };

    let mut session = Session::load_profiled(
        &root,
        gpu(GpuAdapter::HighPerformance),
        || Ok(env.clone()),
        &traces,
    )
    .unwrap();
    let status = session.gpu_status();
    assert!(status.vision && status.text && status.fallback.is_none());
    close(&run(&mut session));
    let mut on_gpu = [0u64; 2];
    for (graph, path) in session.finish_profiles().unwrap().iter().enumerate() {
        let trace: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let mut time = std::collections::BTreeMap::<(String, String), (u64, u64)>::new();
        for event in trace.as_array().unwrap() {
            let args = &event["args"];
            let (Some(provider), Some(op)) = (args["provider"].as_str(), args["op_name"].as_str())
            else {
                continue;
            };
            let entry = time.entry((provider.into(), op.into())).or_default();
            entry.0 += 1;
            entry.1 += event["dur"].as_u64().unwrap();
            if provider == "DmlExecutionProvider" {
                on_gpu[graph] += 1;
            }
            // The heavy projections must never fall back to host kernels.
            if op.starts_with("MatMul") {
                assert_eq!(provider, "DmlExecutionProvider", "graph {graph} {op}");
            }
        }
        println!("graph {graph} {time:?}");
    }
    assert!(on_gpu.iter().all(|&count| count > 100), "{on_gpu:?}");
    drop(session);

    let missing = gpu(GpuAdapter::Index(i32::MAX));
    let mut session = Session::load(&root, missing, || Ok(env.clone())).unwrap();
    let status = session.gpu_status();
    assert!(!status.vision && !status.text && status.fallback.is_some());
    println!("fallback reason: {:?}", status.fallback);
    // CPU after a failed GPU setup is the ordinary CPU path, bit for bit.
    assert_eq!(run(&mut session), reference);
    drop(session);

    let mut attempts = 0;
    let cancelled = Session::load_checked(
        &root,
        missing,
        || Ok(env.clone()),
        |point| {
            assert_ne!(point, Checkpoint::LoadVision);
            if point == Checkpoint::LoadText {
                attempts += 1;
                if attempts == 2 {
                    return Err("cancel before CPU retry".into());
                }
            }
            Ok(())
        },
    );
    assert!(matches!(cancelled, Err(e) if e == "cancel before CPU retry"));
    assert_eq!(attempts, 2);
}
