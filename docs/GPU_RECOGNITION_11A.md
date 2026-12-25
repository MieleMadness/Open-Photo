# GPU photo recognition (Milestone 11A)

December 23, 2026, updated December 24 · [Issue #159](https://github.com/MieleMadness/Open-Photo/issues/159) · Branch `claude/159-160-combined`

On an RTX 3060, DirectML recognizes a photo for search in 0.46 seconds after the first photo, for the common formats. Rare formats take about 0.9 seconds. The app's current CPU setting takes about 13 seconds. The vectors match the CPU result within 4.7 × 10⁻⁷, against a limit of 10⁻⁵.

GPU recognition is behind a build feature that is off by default. Ordinary builds still use the CPU.

## One input shape (December 24)

**What was wrong.** Until this change, almost every photo cost about 0.4 s more than needed. ONNX Runtime keeps the prepared DirectML kernels only for the first input shape of a session. Every other shape is prepared again on every run, even when the photo before had the same shape ([source](https://github.com/microsoft/onnxruntime/blob/main/onnxruntime/core/providers/dml/DmlExecutionProvider/src/MLOperatorAuthorImpl.cpp), `AbiOpKernel::Compute`). The older tables below compare "same shape" with "different shape". Their "same shape" photos were fast because they matched the first photo, not the one before.

**What changed.** On the GPU, both models now get one input size, filled up with masked patches and masked text. It fits photos of up to 266 image tokens: 4:3, 3:2, 16:9, 5:4, 1:1, 2:1 and the phone formats 19.5:9 and 20:9. Larger inputs, such as 16:10 with 273, keep their own size and cost what they did before. When a session starts with such a photo, a small blank picture runs first, so later photos stay fast. The CPU path and the model files are unchanged.

Medians for 20 photos that the session had not seen, each the first of its shape, as generated 12-megapixel JPEG files in an optimized app build:

| PC | Wall time before | Wall time now | CPU time before | CPU time now |
| --- | ---: | ---: | ---: | ---: |
| Quiet | 913 ms | 536 ms | 511 ms | 132 ms |
| All processors busy with another program | 4,330 ms | 953 ms | 731 ms | 180 ms |
| GPU 99 to 100% busy with two other programs | 1,910 ms | 1,465 ms | 550 ms | 136 ms |

Where the time goes now, on a quiet PC:

| Step | Wall time | CPU time before | CPU time now |
| --- | ---: | ---: | ---: |
| Decode the JPEG | 72 ms | 73 ms | 73 ms |
| Resize and cut into patches | 21 ms | 22 ms | 21 ms |
| Image model | 389 ms | 168 ms | 23 ms |
| Text model | 54 ms | 244 ms | 14 ms |

- Four of the 20 photos have a rare format. They still take up to 952 ms on a quiet PC and up to 4.8 s beside a program that uses every processor.
- The remaining wall time in the two models is almost all waiting for the GPU. The waiting thread sleeps. Nearly all CPU time is on the calling thread, so there are no surplus threads and no busy waiting. Decoding is now the largest CPU cost.
- A 4:3 photo takes 455 to 464 ms, against 455 to 474 ms before. Peak GPU memory is 915 to 923 MiB, as before.
- Two runs of the eight benchmark photos differ from the unchanged CPU reference by at most 4.7 × 10⁻⁷. The first photo took 1.34 and 1.46 s. A first photo in a rare format took 2.28 s.
- A search text on the GPU now takes 52 to 53 ms instead of 291 to 375 ms. The app still runs search text on the CPU.

## Results

The tables here and under Batches were measured December 23 with private library 0.1.24. Version 0.1.25 is slightly slower, see [Stop](#stop). Each figure comes from generated photos on one PC. The runs covered eight shapes, including rotated photos and one of 25 megapixels. No native build was running.

| Setting | Runs | First photo | Same shape as the photo before | Different shape | Peak dedicated GPU memory |
| --- | ---: | ---: | ---: | ---: | ---: |
| App default: CPU, one thread | 1, two photos | 13.19 s | 13.07 s (second photo) | not measured | 0 |
| CPU, four threads (the Offline settings) | 1 | 5.37 s | 4.96–5.21 s, all shapes | see left | 0 |
| GPU image model, CPU text model | 1 | 1.56 s | 0.92–1.14 s, all shapes | see left | 571 MiB |
| GPU for both models | 3 | 1.41 to 2.78 s | 0.44–0.45 s | 0.81–0.93 s | 922 MiB |

A photo needs both models: the image model, then a short pass through the text model. DirectML compiles a graph again when the input shape changes, so mixed shapes cost more. Rotating a photo keeps its patch count, so portrait and landscape photos from one camera count as the same shape.

The full GPU mode used 7.3 to 8.0 CPU-seconds for eight photos, including startup. Four CPU threads used 139. The model takes 3.9 to 4.5 s to load on the GPU.

**In the app session.** An optimized build of the app's own recognition session took 461 ms per photo over five photos of the same shape. It used 915 MiB of dedicated GPU memory. Closing the session took 0.31 s and returned that to 0 MiB.

**Search text stays on CPU.** A typed query took 57 to 59 ms on four CPU threads with the model loaded, and 285 to 434 ms on the GPU, which recompiles for each query length. The app uses one thread, see [typed searches](LARGE_LIBRARY_INDEXING_11B.md#typed-searches).

### Batches

| Photos per batch | Time per photo, warm | Peak dedicated GPU memory | Private memory |
| ---: | ---: | ---: | ---: |
| 1 | 416–422 ms | 922 MiB | 1,394 MiB |
| 2 | 403–404 ms | 1,709 MiB | 2,219 MiB |
| 4 | 396–398 ms | 2,584 MiB | 3,142 MiB |

One run each. Four photos at a time save about 5% and need nearly three times the GPU memory. The app therefore uses one photo at a time.

### Stop

Pause interrupts a model that is already running. This applies to CPU builds too, where one photo can take 13 seconds. The same session gives correct results afterwards.

The first table was measured December 24 with private library 0.1.25. The app recognizes one photo at a time. Its Stop delays reached only the first 400 ms of a run. [More samples](#stop-with-more-samples) cover the whole run.

| Longest wait after Stop | GPU to itself | GPU shared with two other programs |
| --- | ---: | ---: |
| One photo, 0.1.24 | 353 ms | not completed; 860 ms on the third sample |
| One photo, 0.1.25 | 18 ms | 60 ms |
| Four photos at once, 0.1.24 | 1,320 ms | not measured |
| Four photos at once, 0.1.25 | 33 ms | **500.5 ms in one of 24 samples**, otherwise up to 199 ms |
| App session, GPU, 0.1.25 | 45 ms | not measured |
| App session, CPU, 0.1.25 | 117 ms | not applicable |

The GPU was 93% busy on average in the shared runs. The 860 ms came from a lighter load, one other program. The 0.1.24 figures with the GPU to itself come from a graph that behaved the same. An earlier version of this document gave 346 ms as the worst case. Its test did not try delays long enough to find the 1,320 ms.

**Cause.** The runtime queues the whole image model on the GPU in about 180 ms, then waits for all of it in one step. Stop only acts between steps, so it had to wait for the rest of the photo.

**Fix.** After each of the first 15 layers, one number goes through a step that DirectML does not have. That step runs on the CPU and must wait for the GPU first. Zero times its result is added back, so the vectors do not change. The trace shows 15 such steps per photo. The first attempt left seven reshapes unchanged to force them onto the CPU. They still ran on DirectML, and Stop did not improve.

**Cost.** Two runs of eight photos took 0.46 to 0.47 s for a repeated shape and 0.87 to 1.05 s for a different one, against 0.44 to 0.45 s and 0.81 to 0.93 s before. The largest difference from the CPU vectors is still 4.6 × 10⁻⁷. GPU memory was not measured again in the benchmark; the app session used 915 MiB as before.

#### Stop with more samples

Stop at evenly spread random moments of the whole run, including the text model. "Other programs" recognize photos on the same GPU without a pause.

| Case | Samples | Median | 99% | Longest | 500 ms or more |
| --- | ---: | ---: | ---: | ---: | ---: |
| One photo, quiet PC | 396 | 11 ms | 34 to 38 ms | 39 ms | 0 |
| One photo, GPU 100% busy, GPU memory nearly full | 199 | 38 to 41 ms | 76 to 83 ms | 127 ms | 0 |
| Four photos, quiet PC, before the shape change | 98 | 39 to 43 ms | 149 to 151 ms | 154 ms | 0 |
| Four photos, GPU 100% busy, memory about half used, before the shape change | 70 | 132 to 143 ms | 297 to 357 ms | 357 ms | 0 |
| Four photos, GPU 100% busy, memory nearly full, before the shape change | 65 | 364 to 486 ms | 667 to 778 ms | **778 ms** | **23** |

**The 500.5 ms miss is real and can be repeated.** It is not fixed. In that last case about a third of the samples miss the limit. It affects only batches of four, which the app never uses.

**Where the time goes.** A kernel trace of the last case shows that every wait of 450 ms or more in the image model was at a stop point, waiting for the GPU to finish one layer. None was in preparation, upload or session work. Such a layer took 560 to 900 ms. The longest waits in the text model were 485 ms for four photos and 129 ms for one.

**Why a layer takes so long.** Other programs use the GPU at the same time, and GPU memory is nearly full at 11.7 of 12 GB. A batch of four needs 2.6 GB and then took about 12 s. With the GPU just as busy but 6.6 GB in use, the same batch took 5.2 s and Stop never passed 357 ms. One photo needs 0.9 GB and stayed at 127 ms or less in both cases. This points to a shortage of GPU memory, with Windows moving data in and out. It is not proven: the other programs also used larger batches in the slow case. The check that separates the two did not run.

More stop points would not help, because the wait is already a single layer. Keep one photo at a time.

### Under competing GPU load

Measured December 23 with 0.1.24. A second program recognized photos on the same GPU in batches of four. One run each, with the engine only.

| | GPU to itself | Shared GPU |
| --- | ---: | ---: |
| Same shape as the photo before | 0.43–0.44 s | 0.46–1.02 s |
| Different shape | 0.81–0.85 s | 1.37–1.44 s |

Accuracy did not change. The second program was not busy for the whole run, so a game or video export could slow recognition more.

## Targets

| Target | Result |
| --- | --- |
| Less than 1 s per photo on the GPU | Met on a quiet PC after the first photo of a session: 0.46 s for common formats and 0.9 s for rare ones, without decoding. Missed when another program uses the GPU heavily, at 1.4 to 1.9 s |
| Stretch: 250 ms per photo | Missed. The best result was 396 ms |
| Stop in less than 500 ms | Met for one photo at a time, which is what the app does, also on a busy GPU. Missed for a batch of four when GPU memory is nearly full, at up to 778 ms |
| 10,000 photos in less than 3 hours | Not run. 0.46 s per photo works out to 1.3 hours for recognition alone, and 0.54 s with decoding to 1.5 hours, for common formats. File checks, OCR and People come on top |

## Is the GPU doing the work?

Yes. An ONNX Runtime trace shows every matrix multiplication in both models on `DmlExecutionProvider`, along with attention and the activations. The CPU handles small shape operations and the packed embedding lookups.

DirectML needed two edits to the models, and Stop needs a third. All are made in memory and checked against pinned digests, so model files and their verification are unchanged.

- 128 image model reshapes use an attribute that DirectML rejects. The shapes never contain zero, so clearing it changes nothing. In a test on December 24, seven of them ran on DirectML with the attribute in place, so this edit may no longer be needed.
- 48 activations in the text model ran on the CPU. They now use their equivalent sigmoid formula.

The saved index key is the same on CPU and GPU. An existing index stays valid, and photos are not recognized again after a switch.

## When the GPU is missing or fails

- **At startup.** Each model falls back to CPU by itself. With an adapter that does not exist, results were bit for bit the same as the normal CPU path.
- **During a photo.** The session is rebuilt once on CPU and the photo is retried. This was tested by calling the recovery code directly. No real device failure was produced.
- **After Stop.** Cancellation is checked before any retry. A stopped load or photo never starts again on CPU.
- **Afterwards.** New sessions stay on CPU for ten minutes, then try the GPU again. `ai_runtime_status` reports why the move happened.
- **CPU only.** Choosing CPU never loads a GPU session.

GPU memory is held only while the index worker has work. When the queue is empty or paused, the worker closes and the memory is released.

## Turn it on or off

    cargo build --features gpu-recognition

With this feature, the existing Automatic setting uses the GPU for photo search indexing and video frames. The CPU setting turns it off at once. Building without the feature removes it completely. Neither step needs a new index.

DirectML picks the high-performance adapter that Windows reports and is not tied to NVIDIA. AMD and Intel adapters have not been tested.

## Which modes are worth offering?

Offer **Automatic** and **CPU only**, which already exist. The one addition worth building is **Background**.

| Mode | Assessment |
| --- | --- |
| Automatic | Recommended default once this feature is accepted. GPU when it works, otherwise CPU |
| CPU only | Keep. It is the way back, and the choice when other programs need the GPU |
| Background | Worth building. Recognize at a slower pace while the PC is in use. Not built or measured |
| GPU preferred | Same behavior as Automatic, because CPU fallback should always remain |
| Performance | Batching saves about 5% for up to 2.6 GiB of GPU memory. Not worth a setting |
| Balanced | One photo at a time is already within 5% of the fastest result |

Grouping photos by shape is no longer useful, because common formats now share one input size.

## CUDA

Do not add CUDA now. DirectML already meets the main target, works across vendors and ships with the app. CUDA was researched only. Nothing was downloaded or run, so its speed with these models is unknown.

- ONNX Runtime has an 8-bit version of the main operation used by these models on CUDA ([commit](https://app.semanticdiff.com/gh/microsoft/onnxruntime/commit/3a7c8b3a5c0df41306d945270ea8c3856bf5eb37)).
- It also needs NVIDIA's CUDA and cuDNN libraries ([install guide](https://onnxruntime.ai/docs/install/)). cuDNN 8 and 9 builds are not interchangeable, and packages since 1.27 default to CUDA 13 ([provider page](https://onnxruntime.ai/docs/execution-providers/CUDA-ExecutionProvider.html)).
- The Windows ONNX Runtime GPU package for Python is about 207 to 210 MB ([1.24.4](https://pypi.org/project/onnxruntime-gpu/1.24.4/)). The size of the NVIDIA libraries was not confirmed.
- It would help NVIDIA owners only, and DirectML would still be needed for everyone else.

The better long-term option to evaluate is Windows ML. Microsoft has moved new development there and keeps DirectML supported ([DirectML](https://learn.microsoft.com/windows/ai/directml)). Windows ML downloads a provider made by each GPU vendor on demand, so the first use needs the internet. Its NVIDIA provider needs Windows 11 24H2, a GeForce RTX 30 series card or newer, and lists driver 32.0.15.5585 with CUDA 12.5 as the recommended minimum ([supported providers](https://learn.microsoft.com/en-in/windows/ai/new-windows-ml/supported-execution-providers)). Check that download against the app's offline promise, and the license terms in Microsoft's third-party notices, first. The terms were not reviewed here.

## Not tested

- After the shape change of December 24: the provider traces, the fallback to CPU, the app session with its memory release, and Stop on a PC with a busy processor. The planned run was stopped because the PC ran low on memory. The results for these in this document are from before that change.
- Other GPUs, PCs without a supported GPU, and low GPU memory. See #127.
- A real driver reset or removed device.
- Long runs and real photo libraries.
- The installed app. This includes its CPU setting and status display.

## Reproduce

Hardware: Ryzen 5 5600G with 12 logical processors, RTX 3060 12 GB, driver 32.0.16.1088. Runtime: `ort` 2.0.0-rc.15 with DirectML. [Provider checks](WINDOWS_PROVIDER_CHECKS.md) record the ONNX Runtime and DirectML versions for that binding.

Set `OPENPHOTO_GEMMA_BUNDLE` to the verified model folder and load the shared build environment. From `crates/miele-photo-ai-native`:

    cargo test --release --offline --locked --features diagnostics --no-run

Then from the repository root, with the path of the built `gpu_benchmark` program:

    .\scripts\measure-gpu-recognition.ps1 -TestBinary <path> -Mode cpu4 -Reference reference.json
    .\scripts\measure-gpu-recognition.ps1 -TestBinary <path> -Mode gpu-full -Reference reference.json
    .\scripts\measure-gpu-recognition.ps1 -TestBinary <path> -Mode gpu-full -Batch 4
    .\scripts\measure-gpu-recognition.ps1 -TestBinary <path> -Test stop_gpu_photo_and_reuse_session

The first command creates the reference file when it is missing. The other modes are `app-cpu` and `gpu-vision`. The script refuses to start beside a native build.

| Check | Ignored test | Also set |
| --- | --- | --- |
| Placement, accuracy, missing adapter, no retry after Stop | `text_provider_parity_and_fallback` in `tests/directml.rs` | `OPENPHOTO_TEXT_TRACE`, a new folder |
| Image model trace and seven more shapes | `vision_provider_parity_and_fallback` | `OPENPHOTO_VISION_TRACE`, a new folder |
| Stop at random moments of a run | `stop_latency_distribution` in `tests/gpu_benchmark.rs` | `OPENPHOTO_STOP_PLAN`, for example `1:same:200,1:new:200` |
| Rare format as the first photo | `rare_first_shape_does_not_slow_down_later_photos` | Nothing |
| CPU and wall time by step | `unseen_photo_cost_by_stage`, app built with `gpu-recognition` | Nothing |
| App session, Stop, memory release and move to CPU | `app_session_uses_gpu_then_moves_to_cpu_once_and_releases_memory`, app built with `gpu-recognition` | Nothing |

Add `-Load cpu` or `-Load gpu -LoadPrograms 2 -LoadBatch 2` to the script to measure beside a generated load. The script starts and ends it. For the app checks also pass the `gpu_benchmark` program as `-LoadBinary`. Two loads with batches of eight fill a 12 GB card.

Use a release build for the app check. In a debug build, image preparation is slow enough to fail the Stop limit.

Evidence on RYZEN5: `%LOCALAPPDATA%\OpenPhoto\audit-native\m11a-gpu-1223`, `m11a-gpu-1224` for version 0.1.25, and `m11a-gpu-1224-swarm` for the shape change (`run1` before, `run2` after).
