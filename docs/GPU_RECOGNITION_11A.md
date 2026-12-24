# GPU photo recognition (Milestone 11A)

December 23, 2026 · [Issue #159](https://github.com/MieleMadness/Open-Photo/issues/159) · Branch `claude/159-gpu-acceleration`, based on `d4ddebc`

On an RTX 3060, DirectML recognizes a photo for search in 0.44 to 0.93 seconds after the first photo. The app's current CPU setting takes about 13 seconds. The vectors match the CPU result within 4.6 × 10⁻⁷, against a limit of 10⁻⁵.

GPU recognition is behind a build feature that is off by default. Ordinary builds still use the CPU.

## Results

Each figure comes from generated photos on one PC. The runs covered eight shapes, including rotated photos and one of 25 megapixels. No native build was running.

| Setting | Runs | First photo | Same shape as the photo before | Different shape | Peak dedicated GPU memory |
| --- | ---: | ---: | ---: | ---: | ---: |
| App default: CPU, one thread | 1, two photos | 13.19 s | 13.07 s (second photo) | not measured | 0 |
| CPU, four threads (the Offline settings) | 1 | 5.37 s | 4.96–5.21 s, all shapes | see left | 0 |
| GPU image model, CPU text model | 1 | 1.56 s | 0.92–1.14 s, all shapes | see left | 571 MiB |
| GPU for both models | 3 | 1.41 to 2.78 s | 0.44–0.45 s | 0.81–0.93 s | 922 MiB |

A photo needs both models: the image model, then a short pass through the text model. DirectML compiles a graph again when the input shape changes, so mixed shapes cost more. Rotating a photo keeps its patch count, so portrait and landscape photos from one camera count as the same shape.

The full GPU mode used 7.3 to 8.0 CPU-seconds for eight photos, including startup. Four CPU threads used 139. The model takes 3.9 to 4.5 s to load on the GPU.

**In the app session.** An optimized build of the app's own recognition session took 461 ms per photo over five photos of the same shape. It used 915 MiB of dedicated GPU memory. Closing the session took 0.31 s and returned that to 0 MiB.

**Search text stays on CPU.** A typed query took 57 to 59 ms on four CPU threads after the first one, and 285 to 434 ms on the GPU, which recompiles for each query length.

### Batches

| Photos per batch | Time per photo, warm | Peak dedicated GPU memory | Private memory |
| ---: | ---: | ---: | ---: |
| 1 | 416–422 ms | 922 MiB | 1,394 MiB |
| 2 | 403–404 ms | 1,709 MiB | 2,219 MiB |
| 4 | 396–398 ms | 2,584 MiB | 3,142 MiB |

One run each. Four photos at a time save about 5% and need nearly three times the GPU memory. The app therefore uses one photo at a time.

### Stop

> **Change of December 24, not measured yet.** A trace shows why Stop took 860 ms. The runtime queues the whole image model on the GPU in about 180 ms and then waits for it in one step of about 345 ms, longer when the GPU is shared. Stop only acts between steps. Private library 0.1.25 leaves one small reshape on the CPU after every second layer, seven in total. Each one waits for the queued GPU work, so Stop should wait for about two layers instead of the whole model. The 500 ms limit is unchanged, and the Stop test now reports every sample before it fails. The numbers below are for version 0.1.24. Speed, accuracy and Stop must be measured again.

| Session | Longest wait after Stop |
| --- | ---: |
| App session, CPU, three stops | 137 ms |
| App session, GPU, three stops | 161 ms |
| Engine only, GPU, batches of one and four, twelve stops | 346 ms |

Pause now interrupts a model that is already running. This applies to CPU builds too, where one photo can take 13 seconds. The same session gave correct results afterwards.

### Under competing GPU load

A second program recognized photos on the same GPU in batches of four. One run each, with the engine only.

| | GPU to itself | Shared GPU |
| --- | ---: | ---: |
| Same shape as the photo before | 0.43–0.44 s | 0.46–1.02 s |
| Different shape | 0.81–0.85 s | 1.37–1.44 s |
| Stop | See above | **860 ms, over the 500 ms limit** |

Accuracy did not change. The Stop test ends at its first miss, so 860 ms is not a known maximum. A Stop waits for GPU work that has already been submitted, and another program can hold that up. The second program was not busy for the whole run, so a game or video export could slow recognition more.

## Targets

| Target | Result |
| --- | --- |
| Less than 1 s per photo on the GPU | Met after the first photo of a session, which takes 1.4 to 2.8 s. Missed when another program uses the GPU heavily, at up to 1.4 s |
| Stretch: 250 ms per photo | Missed. The best result was 396 ms |
| Stop in less than 500 ms | Met with the GPU to itself. Missed on a busy GPU, at 860 ms |
| 10,000 photos in less than 3 hours | Not run. 0.44 to 0.93 s per photo works out to 1.2 to 2.6 hours for recognition alone, without decoding, file checks, OCR or People |

## Is the GPU doing the work?

Yes. An ONNX Runtime trace shows every matrix multiplication in both models on `DmlExecutionProvider`, along with attention and the activations. The CPU handles small shape operations and the packed embedding lookups.

DirectML needed two edits to the models. Both are made in memory and checked against pinned digests, so model files and their verification are unchanged.

- 128 image model reshapes use an attribute that DirectML rejects. The shapes never contain zero, so clearing it changes nothing.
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

Grouping photos by shape could save more than batching, because a changed shape roughly doubles the time. That is an idea, not a tested change.

## CUDA

Do not add CUDA now. DirectML already meets the main target, works across vendors and ships with the app. CUDA was researched only. Nothing was downloaded or run, so its speed with these models is unknown.

- ONNX Runtime has an 8-bit version of the main operation used by these models on CUDA ([commit](https://app.semanticdiff.com/gh/microsoft/onnxruntime/commit/3a7c8b3a5c0df41306d945270ea8c3856bf5eb37)).
- It also needs NVIDIA's CUDA and cuDNN libraries ([install guide](https://onnxruntime.ai/docs/install/)). cuDNN 8 and 9 builds are not interchangeable, and packages since 1.27 default to CUDA 13 ([provider page](https://onnxruntime.ai/docs/execution-providers/CUDA-ExecutionProvider.html)).
- The Windows ONNX Runtime GPU package for Python is about 207 to 210 MB ([1.24.4](https://pypi.org/project/onnxruntime-gpu/1.24.4/)). The size of the NVIDIA libraries was not confirmed.
- It would help NVIDIA owners only, and DirectML would still be needed for everyone else.

The better long-term option to evaluate is Windows ML. Microsoft has moved new development there and keeps DirectML supported ([DirectML](https://learn.microsoft.com/windows/ai/directml)). Windows ML downloads a provider made by each GPU vendor on demand, so the first use needs the internet. Its NVIDIA provider needs Windows 11 24H2, a GeForce RTX 30 series card or newer, and lists driver 32.0.15.5585 with CUDA 12.5 as the recommended minimum ([supported providers](https://learn.microsoft.com/en-in/windows/ai/new-windows-ml/supported-execution-providers)). Check that download against the app's offline promise, and the license terms in Microsoft's third-party notices, first. The terms were not reviewed here.

## Not tested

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
| App session, Stop, memory release and move to CPU | `app_session_uses_gpu_then_moves_to_cpu_once_and_releases_memory`, app built with `gpu-recognition` | Nothing |

Use a release build for the app check. In a debug build, image preparation is slow enough to fail the Stop limit.

Evidence on RYZEN5: `%LOCALAPPDATA%\OpenPhoto\audit-native\m11a-gpu-1223`.
