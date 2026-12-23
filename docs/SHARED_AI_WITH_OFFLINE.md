# Open Photo and Offline shared AI

## December 23, 2026 · Reusing completed photo recognition

Offline `a48606b0a7f3151f37de7ea016128c98a9253021` uses unchanged shared engine 0.1.23 at `73e7568c46cba50aaa857bbd4430a036d2b05915`.

With ten competing tasks, searching three already processed photos took 97 ms on average, down from 12.80 s. The mixed workload used 48.8% fewer CPU-seconds and finished 51.4% sooner. Its average CPU utilization rose from 17.08% to 18.00%. These savings depend on reuse. New photos still need full recognition.

### What changed

The optional native worker shares completed results across desktop batches, individual requests and background work on one archive. It holds at most eight 512-float vectors (16 KiB of vector data). No model, thread, indexing or ranking policy changed.

Every request reads the member through the active archive and checks the full file digest. A changed file must decode and match all oriented RGB bytes and dimensions to reuse a result. The worker checks cancellation after each block of up to 4 MiB while hashing files and pixels. Neither is retained. Switching source generation, revoking the archive or unloading the idle model clears cached results.

Individual requests can use spare slots and replace other individual entries. A full desktop batch stays protected. A desktop hit moves to the back of the eviction queue. In the eight-slot regression test the first batch, a batch with one replacement and two repeats required 8, 1, 7 and 0 image calculations with the earlier eviction order. The updated worker requires 8, 1, 0 and 0. The test counts calls with a substitute encoder.

Dropping a single-photo ticket now signals its own active model call. A waiting query can still run after a background photo is decoded. The worker registers the image interruption handle after that query. Only completed results passing the ticket and source checks enter the cache.

### Loaded worker comparison

The generated test `worker::batch_tests::mixed_photo_reuse` searches one photo, processes a second in the background and a third individually, searches all three in a different order, then requests the first individually. The test uses the native worker API. The installed interface does not automatically perform this sequence. The final test also rejects a mismatched ZIP name and index after the timed sequence.

A used the prior worker at `9825e1191f0374548b1600f0805b8a085a34a391` with the timing fixture added. B used the final worker. Each start used the same Windows PC with 12 logical processors, the verified CPU model and generated desktop reference. Each competing task repeatedly hashed a 1 MiB buffer, starting before the worker. The order was A10, A8, A10, B10, B8, B10 with development and screening between builds. Ten-task results average two starts per version and eight-task results cover one each. All reference differences were within 1.2 × 10⁻⁷.

| Measurement | 8 tasks A | 8 tasks B | 10 tasks A | 10 tasks B |
| --- | ---: | ---: | ---: | ---: |
| Overlapping search (s) | 10.845 | 0.098 | 12.798 | 0.097 |
| CPU time for that search (s) | 32.969 | 0.156 | 34.461 | 0.195 |
| CPU use during that search | 25.33% | 13.25% | 22.45% | 16.78% |
| Whole sequence (s) | 39.51 | 18.88 | 52.45 | 25.47 |
| Whole sequence CPU (s) | 104.45 | 53.83 | 107.46 | 55.00 |
| Whole sequence CPU use | 22.03% | 23.76% | 17.08% | 18.00% |
| Peak working set (MiB) | 593.59 | 588.98 | 592.71 | 588.99 |
| Private commit after requests (MiB) | 115.29 | 109.52 | 113.89 | 112.05 |

The worker runs the image model three times instead of six. It still computes the new query. Percentages average process CPU time divided by elapsed time and 12 logical processors per start. Windows CPU counters advance in discrete steps, so percentages over very short searches are approximate.

### Distinct images and verification

A separate ten-task screen used one generated 60 × 80 input across nine sessions. The three-group vision graph averaged 6.70 s and 16.84 CPU-seconds. The pinned nine-group variant with the CPU arena still off took 6.44 s and 17.68 CPU-seconds. Disabling vision memory patterns took 5.97 s and 16.86 CPU-seconds. Both alternatives increased active CPU utilization. The worker kept the original layout and allocation settings.

The final ten-task desktop suite searched eight new generated photos in 49.36 s, including 46.84 s of recognition at 25.95% CPU. Peak working set was 589.65 MiB. Sampled private commit peaked at 333.96 MiB and measured 21.30 MiB five seconds after release. Four archive interruptions, an active inference interruption, switching archives, seven consecutive restarts and all eight reference searches passed. Graph stops took at most 89.69 ms and replacement vision started within 536.05 ms. Separate background and individual photo stops interrupted active recognition within 7.65 and 10.95 ms, respectively. Neither cached a partial result.

Passed 27 ordinary adapter tests, 19 shared library tests, formatting, warnings-denied Clippy and the unbundled release launcher build. The pre-change and final release test executables had SHA-256 `96975C2EB7B49547DD9FCE7DD4D18991471F8A2BE3308125FE88E4C6B71A7B02` and `D5CF0E25E83CF2A833025FCAD1903AE72B2D3ECF7A5D96FCD082F0C015D110E8` respectively. Use the generated desktop batch, `OFFLINE_TEST_GEMMA` and `OP_VARIETY_DIR`. Run the release adapter tests `worker::batch_tests::mixed_photo_reuse` and `worker::batch_tests::cancellation_tests::stop_single_and_background_images` individually with `--ignored --exact --test-threads=1 --nocapture` and external competing tasks.

The ten-task desktop dispatcher matched all eight rankings and displayed scores. The accelerated idle test released and reopened the same archive with fresh recognition. Additional hardware and installed acceptance remain open.

## December 23, 2026 · CPU use during active image recognition

Offline `9825e1191f0374548b1600f0805b8a085a34a391` uses shared engine 0.1.23 at `73e7568c46cba50aaa857bbd4430a036d2b05915`.

The Windows worker keeps its existing four vision threads and three text threads. Tests of a smaller pool and fewer preferred helpers lowered the CPU percentage by slowing recognition. Disabling Windows dynamic priority boosts did not reduce CPU use. Model, memory policy, cache keys and search behavior are unchanged.

### What the measurements cover

Run `scripts/test-native-desktop.ps1 -TestBinary $worker -BackgroundWorkers 10` in Offline using the release test executable, verified bundle and generated eight-photo reference described below. The report separates the cost of processing an image from the first search, which includes model loading, query work, archive access and preprocessing.

| Optional ceiling | Measurement |
| --- | --- |
| `batchVisionCpuPercent` | Worker CPU time divided by elapsed vision time and available logical processors, as a percentage |
| `batchRecognitionMs` | Total time in vision and final image calculations across eight photos |
| `batchRecognitionCpuMs` | Worker CPU time during those same calculations |
| `batchRecognitionCpuPercent` | Worker share of available CPU over those calculations |
| `recognitionMs` | Slowest individual photo across both calculations |
| `cpuPercent` | Worker share of available CPU across the first search |

The report sums microsecond counters before dividing. Startup delays and the idle release period cannot artificially lower active utilization. Review elapsed time and CPU time alongside utilization. A lower percentage alone may mean a slower search.

With competing tasks, `background.Search` reports completed MiB, elapsed milliseconds and aggregate MiB/s for the whole test process, including setup, seven repeat queries and release. Other entries cover the archive, interruption and restart tests separately. Each task repeatedly hashes a 1 MiB buffer outside the worker. A block counts only if it starts and finishes within the measurement window. Initial readiness hashes are excluded. The sampler collects task-local counts after stopping the clock. There are no per-block locks or shared writes. Reports with no competitors or older logs omit these counters. Throughput is specific to this synthetic workload.

### Scheduling experiments

All comparisons used the same 12-logical-processor Windows PC, the pinned model and generated inputs. They were exploratory. None of the experimental scheduling settings is in the worker.

- In two initial ten-task runs with unrelated builds active, putting the vision coordinator below normal priority produced vision times of 19.14 and 13.16 s. We excluded this setting from further testing.
- In three eight-task searches we rotated the settings across photos so every setting processed each photo once. Giving two of three helpers preference reduced recognition CPU from 21.97% to 20.83%, but recognition took 58.87 versus 54.82 s and consumed 147.13 versus 144.56 CPU-seconds. Other builds overlapped this screen. These are sums of matched image timings across runs.
- A separate test used a generated 60 × 80 RGB input. Each setting ran three times per load with a fresh model session. The current setup uses three preferred helpers and a normal coordinator. The other settings also gave the coordinator preference. All vectors matched the control within 0.00001. These are mean vision times and the ratio of summed CPU and wall clocks, excluding startup and the final image calculation.

| Competing tasks | Vision threads with coordinator | Time (s) | CPU (s) | CPU use |
| --- | --- | ---: | ---: | ---: |
| 8 | 4, current | 5.95 | 17.30 | 24.21% |
| 8 | 3, all preferred | 6.34 | 16.88 | 22.17% |
| 8 | 4, all preferred | 5.29 | 17.79 | 28.05% |
| 10 | 4, current | 6.29 | 17.41 | 23.07% |
| 10 | 3, all preferred | 6.50 | 17.20 | 22.06% |
| 10 | 4, all preferred | 5.39 | 18.11 | 28.02% |

### First search with ten competing tasks

Four fresh test processes ran in the order A, B, B, A. A kept automatic Windows priority boosts. B temporarily disabled them on all three helpers during vision. Both retained the explicit foreground priority adjustment. No Cargo builds were observed at the start or end of these runs. Each column averages two starts with the same test executable. CPU percentages are means of the two run percentages.

| Measurement | A | B |
| --- | ---: | ---: |
| First search (s) | 57.81 | 57.10 |
| Recognition (s) | 54.96 | 54.69 |
| Recognition CPU (s) | 146.66 | 146.98 |
| Recognition CPU use | 22.29% | 22.43% |
| First search CPU use | 21.52% | 21.83% |
| Peak working set (MiB) | 590.23 | 590.41 |
| Sampled peak private commit (MiB) | 335.31 | 334.59 |
| Private commit five seconds after release (MiB) | 20.82 | 21.37 |
| Background throughput (MiB/s) | 14,139 | 14,338 |

The two controls differed by 4.53 s in first search time, well above the 0.71 s difference in means. Background throughput varied from 13,622 to 14,712 MiB/s across starts. Neither difference establishes a speed gain. All 32 passes matched the reference within 1.2 × 10⁻⁷. The temporary scheduling test executable had SHA-256 `30AD46BFD3E2C6B9CE0A3AEC6136956B4F08D6F7CF97B309822ADBBB47AF4B4B`.

### Verification after removing the experiments

The rebuilt release test worker (`7732D0C8D0295B84CF57F17E0CE45CFE0A139CF712E73E15AC54281EF241A59B`) passed the ten-task desktop suite. All eight searches matched the generated reference within 1.2 × 10⁻⁷. The first search took 50.56 s, including 48.16 s of recognition at 25.20% CPU. Peak working set reached 591.31 MiB. Sampled private commit peaked at 336.09 MiB and measured 21.21 MiB five seconds after unload. The competing tasks processed 15,943 MiB/s across the search test. This separate run is a functional check under different conditions.

Four interrupted archive reads, an active graph interruption, a switch and seven consecutive restarts passed. The slowest graph stop took 68.27 ms and replacement vision started within 525.29 ms of cancellation. A switched archive produced ranked results in 7.07 s. Verification took at most 708 ms. All 19 shared library, 24 adapter and 17 report tests selected for this checkpoint passed. Cross-device checks, resource budgets and installed acceptance remain open.

## December 23, 2026 · Less waiting in CPU matrix multiplication and attention

Offline `8152f4384dd4c81239bab3eac5098c7f6055251e` pins private library 0.1.23 at `73e7568c46cba50aaa857bbd4430a036d2b05915`. Run the desktop checks from Offline using `docs/NATIVE_PHOTO_ADAPTER.md`.

The optional Windows desktop worker temporarily raises the priority of its three existing vision helpers during explicit recognition. In two starts per build with ten competing tasks, eight photos took 54.03 s to search, down from 62.71 s. With eight tasks the mean fell from 48.70 to 46.61 s. Both comparisons used less total CPU time, with slightly higher utilization while active. Peak working set stayed near 590 MiB. These results cover one Windows PC.

### What changed

An inference operator may need to wait for a helper that Windows has stopped running. In the ten-task trace from the previous checkpoint, ONNX Runtime's main thread recorded 2.42 s of waits during matrix products and 0.68 s during attention. Increasing the coordinator's priority throughout vision had previously added CPU time. This change targets only the helpers that the coordinator waits for.

Private library 0.1.23 at `73e7568c46cba50aaa857bbd4430a036d2b05915` allows a host to provide a thread manager for the existing balanced four-thread vision pool. It requires parallel CPU setup, unpadded inputs and streamed vision weights. Text, smaller pools, the standard loader, larger-block and per-image arena trials and DirectML diagnostics including fallback retain the prior policy. Open Photo's normal inference settings are unchanged.

Offline opts in on Windows. The model session holds a duplicate of each helper's OS handle and joins the actual workers through the runtime. No additional inference threads are created. During an uncached desktop image, after the cancellation and source checks, the worker requests above-normal priority only for normal-priority helpers. All three handles must be available. It rechecks eligibility for four-thread execution, requiring mains power, energy saver off and at least 12 available logical processors. It releases the guard before the final image calculation, or on early return after a stop or error. The guard tries to restore only the priorities it changed. The process, caller, archive handling, background jobs, caches and previous final-stage policy keep their settings.

### Operator measurements

Exploratory tests used a generated 60 × 80 RGB image with 2,394 real patches. The model, float32 arithmetic, patch positions, thread limit and all attention heads stayed intact. A transposed weight layout initially looked faster. On repetition it took 8.21 versus 8.26 s and used more CPU. A tiled AVX2 implementation used 20.55–22.42 CPU-seconds versus 19.02 in the initial control. Reducing the scheduling block size gave 5.69 versus 5.66 s at eight tasks and 7.53 versus 7.59 s at ten across four runs each. We dropped those experiments. A three-thread pool with two helpers given scheduling preference reduced CPU time but slowed eight-task processing to 6.21 s from 5.42 s. Keeping four threads with three preferred helpers took 5.28 s at eight tasks and 5.56 versus 7.30 s at ten, averaging three synthetic trials per setting.

Four separate profiled runs at ten tasks used the original pool, candidate, candidate, original. This prototype gave the helpers scheduling preference at creation in isolated synthetic sessions. The integrated worker scopes the adjustment to active foreground vision. Each trace included 210 fused matrix products and 16 multi-head attention calls. The table sums ONNX Runtime node durations per image and averages two runs per condition. Main-thread wait is a component of operator duration.

| Operator time (s) | Original | Preferred helpers |
| --- | ---: | ---: |
| Fused matrix multiplication | 4.423 | 3.617 |
| Main-thread wait within matrix multiplication | 1.194 | 0.270 |
| Multi-head attention | 1.875 | 1.529 |
| Main-thread wait within attention | 0.300 | 0.015 |

The two operators took about 18% less elapsed time. The reduction in reported waiting accounted for most of the gain. A preference can change how competing applications share CPU time. We did not measure other applications' throughput.

### Integrated search comparison

A was the previous Offline test worker at `722852fccf41420d4504eaea20274eef700fc147`, B was the updated release test worker. Each fresh process used automatic settings on the same Windows PC with 12 logical processors. The sampler started independent CPU tasks and waited for each to hash a 1 MiB buffer. Each process searched eight distinct generated photos up to 25 MP, then repeated seven searches from cache. We ran ABBA at eight competing tasks and BAAB at ten, with no other builds during timing. All 32 B photo encodes reported three adjusted helpers. These are means of two fresh processes per column. Earlier checks at different times had substantially different background speeds.

| Mean across starts | 8 tasks A | 8 tasks B | 10 tasks A | 10 tasks B |
| --- | ---: | ---: | ---: | ---: |
| Archive and decode (s) | 0.45 | 0.46 | 0.51 | 0.50 |
| Preprocessing (s) | 0.22 | 0.22 | 0.24 | 0.24 |
| Model loading (s) | 1.09 | 1.08 | 1.27 | 1.37 |
| Vision (s) | 41.88 | 39.85 | 54.82 | 46.28 |
| Vision CPU (s) | 131.43 | 130.31 | 139.84 | 133.80 |
| Final image calculation (s) | 4.81 | 4.75 | 5.57 | 5.32 |
| Final calculation CPU (s) | 11.71 | 11.48 | 12.39 | 11.77 |
| Mean recognition per image (s) | 5.84 | 5.58 | 7.55 | 6.45 |
| Slowest image within each run (s) | 6.49 | 6.06 | 8.01 | 6.89 |
| Total recognition (s) | 46.69 | 44.60 | 60.39 | 51.60 |
| Recognition CPU (s) | 143.14 | 141.80 | 152.23 | 145.58 |
| First search (s) | 48.70 | 46.61 | 62.71 | 54.03 |
| First search CPU (s) | 145.52 | 144.14 | 154.72 | 148.02 |
| First search CPU utilization (%) | 24.90 | 25.77 | 20.56 | 22.83 |
| Peak working set (MiB) | 590.70 | 588.72 | 590.11 | 590.10 |
| Sampled peak private commit (MiB) | 334.65 | 335.52 | 334.50 | 336.34 |
| Private commit five seconds after release (MiB) | 21.04 | 21.48 | 21.28 | 21.41 |

At ten tasks, vision time fell 15.6% and first search fell 13.8%. At eight tasks these reductions were 4.9% and 4.3%. Total CPU time fell by 6.70 s and 1.38 s respectively. Average CPU utilization, computed per search over all 12 logical processors, rose by 2.27 and 0.87 percentage points. Sampled peak private commit rose by less than 2 MiB. Samples can miss brief spikes and the memory counters overlap.

### Reproduction and checks

Use the verified local bundle, the generated desktop reference and a trusted, locked release test worker as described in Offline. Run the first command for each worker in the orders above with `-BackgroundWorkers 8` or `10`. The second command includes cancellation and archive switching.

```powershell
.\scripts\measure-native-vision-memory.ps1 -CpuOnly -TestBinary $worker -BackgroundWorkers 10
.\scripts\test-native-desktop.ps1 -TestBinary $worker -BackgroundWorkers 10
```

The desktop report records `search.images[].raisedVisionHelpers` only when an adjustment was attempted. Zero means no helper changed. Omission can reflect power policy, an ineligible pool or an older worker. The optional `batchVisionMs` and `batchVisionCpuMs` limits cover the sum of the eight vision stages, excluding the final image-text calculation. There are no default budgets.

| Local input | SHA-256 |
| --- | --- |
| Synthetic reference | `B832CE3BBFEA2E36A2F5C2B8F297EDA4B6BABCAF711FE70DDA796D54538B33C1` |
| Worker A | `C65D85AF67FD08C89093C81D0D125D4B0FC8DB17C2B7D36632C2D1B5B090153D` |
| Worker B | `5B1F79B59DB7D713E465530F17E9F655AD385D70172E91AC8EB3F7CF061BB50E` |

All 64 search passes in the paired comparison matched the reference within 1.2 × 10⁻⁷. In the separate ten-task desktop suite, the worker passed four interrupted ZIP scans, an active inference stop, an archive switch and seven consecutive restarts. The slowest stop took 68.7 ms and replacement vision began within 683 ms. The longest status poll took 0.60 ms. The replacement archive produced ranked results in 7.65 s. The complete search took 54.82 s including 47.45 s of vision. The worker retained 20.95 MiB of private commit five seconds after model release.

With twelve competing tasks, a separate desktop dispatcher check matched all eight rankings and displayed scores. The seven-restart stress check stopped within 108.7 ms and reached replacement vision within 604 ms. All ten vision starts in that test reported three helpers changing from normal priority, including those after cancellation. These measure the worker, not installed UI response.

Passed 19 ordinary and 22 diagnostic shared library unit tests, three admission tests in each mode, 24 Offline adapter tests, 15 report tests, pinned source verification, formatting, warnings-denied Clippy and the locked release launcher build. The adapter tests exercise handle ownership, preserving a non-normal priority, restoration and joining the helpers. Hardware coverage, installed acceptance and resource budgets remain open. No index or default backend changes.

## December 23, 2026 · Per-image recognition under CPU contention

Offline `722852fccf41420d4504eaea20274eef700fc147` continues to use shared library 0.1.22 at `d037c73129a327f41a9ae8535ef97a340753c7a4`. This Open Photo revision adds an opt-in synthetic operator profile under `tests/vision.rs`. Reproduce the desktop checks from Offline using `docs/NATIVE_PHOTO_ADAPTER.md`.

The optional Windows CPU worker now gives its dedicated thread a short priority increase for the final calculation of an uncached photo in a desktop search. Vision keeps its previous scheduling. In two starts per setting the final calculation averaged 124 ms less per photo with eight competing tasks and 166 ms less with ten. First searches averaged 75.83 versus 75.68 s and 88.64 versus 83.65 s respectively. A 14.02 s individual recognition still occurred. The desktop report can check each photo without exposing names.

### Where the time went

With ten competing tasks, the starting 0.1.22 worker took 75.39 s for a first search on eight distinct generated images. Vision accounted for 62.61 s and the final image-text calculation took 8.27 s. Reading the archive, decoding and checking cache keys took 0.68 s in total, preprocessing took 0.30 s, and loading took 3.20 s. Individual recognition times ranged from 7.90 to 9.91 s. The 25 MP input spent 367 ms in archive and decode and had the shortest recognition time. File size alone did not explain the variation.

A separate ONNX Runtime trace used an unpadded, streamed, four-thread CPU session with a synthetic 60 × 80 RGB image and no additional background tasks. The model processed 2,394 patches. Across 4.18 s of recorded vision operator time, feed-forward matrix products took 1.99 s, the 65 square projections took 0.61 s and attention took 1.12 s. Those operations accounted for 89% of vision operator time. The trace identifies expensive operations on this PC. It cannot isolate time spent waiting for the scheduler under load.

With ten competing tasks, a second trace of the same input recorded 11.06 s of vision operator time. Feed-forward matrix products took 5.58 s, square projections 1.87 s and attention 2.80 s, together about 93% of the total. These operations accounted for 6.53 s of the 6.88 s increase. Both traces used the same diagnostic binary, separately from the search timing comparisons. The loaded trace started after ten external tasks each hashed a 1 MiB buffer.

To reproduce the diagnostic from Open Photo, set `OPENPHOTO_GEMMA_BUNDLE` to the verified local bundle and `OPENPHOTO_VISION_TRACE` to a new directory outside the model tree with an existing parent. Run the following from the configured workspace with the native library manifest path in `$native`. The test writes one text trace and one vision trace, only for a generated input.

```powershell
cargo test --release --offline --locked --manifest-path $native --features diagnostics --test vision profile_streamed_vision -- --ignored --test-threads=1
```

### Testing the scheduling tradeoff

We ran fresh, serialized release processes on a Windows PC with 12 logical processors, on mains power. The same generated archive and verified bundle were used throughout. Each competing task hashed a 1 MiB buffer before the worker launched. The worker used four vision threads and three text threads. Each search encoded eight photos once and ran seven repeat queries. All times include scheduling delays. CPU time sums all threads in the worker process. CPU utilization is the mean of the individual percentages over 12 logical processors. Other applications and file caches remained uncontrolled.

A used inherited priority. For the first experiment B raised only the dedicated worker from normal to above normal during the entire uncached image calculation. The caller, process and ONNX Runtime pools retained their priorities. We ran ABBA at eight competing tasks and BAAB at ten. Each column averages two runs.

| Mean across starts | 8 tasks A | 8 tasks B | 10 tasks A | 10 tasks B |
| --- | ---: | ---: | ---: | ---: |
| Archive and decode (s) | 0.64 | 0.55 | 0.67 | 0.55 |
| Preprocessing (s) | 0.29 | 0.24 | 0.31 | 0.24 |
| Model loading (s) | 1.12 | 1.52 | 1.90 | 3.61 |
| Vision (s) | 59.71 | 53.02 | 63.79 | 59.78 |
| Vision CPU (s) | 141.27 | 146.70 | 138.08 | 151.94 |
| Final image calculation (s) | 6.76 | 5.72 | 7.91 | 6.77 |
| Final calculation CPU (s) | 11.59 | 12.29 | 13.48 | 13.20 |
| Mean recognition per image (s) | 8.31 | 7.34 | 8.96 | 8.32 |
| Slowest image within each run (s) | 9.30 | 7.98 | 9.81 | 9.50 |
| Total recognition (s) | 66.47 | 58.75 | 71.70 | 66.55 |
| Recognition CPU (s) | 152.86 | 158.98 | 151.56 | 165.13 |
| First search (s) | 68.81 | 61.42 | 74.93 | 71.32 |
| First search CPU (s) | 155.38 | 161.48 | 154.10 | 167.68 |
| First search CPU utilization (%) | 18.83 | 21.97 | 17.18 | 19.64 |
| Peak working set (MiB) | 589.29 | 589.67 | 590.88 | 588.79 |
| Sampled peak private commit (MiB) | 331.46 | 335.18 | 336.04 | 334.96 |
| Private commit five seconds after release (MiB) | 22.12 | 21.57 | 21.04 | 21.41 |

The wider change cut mean recognition time at both loads, but it added 5.43 and 13.86 CPU-seconds to vision. We rejected that policy. The final calculation alone improved by about a second per batch, with a smaller change in CPU time.

### Limiting the change to the final image calculation

The new B policy requests Windows above-normal priority on the dedicated worker only after the uncached desktop photo reaches `ImageText`. The worker first checks cancellation and ownership. The guard restores normal priority at `ImageFinished` and also drops on an early return, including an interruption. It leaves a pre-existing non-normal priority alone. The request is best effort and uses the same power and processor eligibility as automatic four-thread operation, rechecked per photo. This requires mains power, energy saver off and at least 12 available logical processors.

Archive access, cache hits, preprocessing, the vision graph, typed queries, model setup and runtime pools retain their previous scheduling. Speculative work continues to yield. The change applies to the optional Windows CPU desktop worker. There is no new parallel work, model or cache. The GPU diagnostic stays on its previous policy.

For this second comparison we ran BAAB at eight competing tasks and ABBA at ten. A and B used the same binary in each comparison. A requested the previous behavior through the test override. Each column averages two independent starts. Compare within each workload and experiment. The machine ran at different speeds across the two experiments. The guard was subsequently factored into a separate helper for lifecycle testing, then checked again below.

| Mean across starts | 8 tasks A | 8 tasks B | 10 tasks A | 10 tasks B |
| --- | ---: | ---: | ---: | ---: |
| Archive and decode (s) | 0.64 | 0.58 | 0.98 | 0.77 |
| Preprocessing (s) | 0.31 | 0.32 | 0.40 | 0.33 |
| Model loading (s) | 1.77 | 2.44 | 3.06 | 2.39 |
| Vision (s) | 64.50 | 64.78 | 74.40 | 71.62 |
| Vision CPU (s) | 137.33 | 136.91 | 139.38 | 136.27 |
| Final image calculation (s) | 8.22 | 7.23 | 9.41 | 8.09 |
| Final calculation CPU (s) | 13.30 | 13.44 | 13.16 | 13.30 |
| Mean recognition per image (s) | 9.09 | 9.00 | 10.48 | 9.96 |
| Slowest image within each run (s) | 10.45 | 10.04 | 12.10 | 11.97 |
| Total recognition (s) | 72.72 | 72.00 | 83.81 | 79.70 |
| Recognition CPU (s) | 150.63 | 150.35 | 152.53 | 149.56 |
| First search (s) | 75.83 | 75.68 | 88.64 | 83.65 |
| First search CPU (s) | 153.03 | 152.92 | 155.05 | 152.17 |
| First search CPU utilization (%) | 16.84 | 16.87 | 14.58 | 15.35 |
| Peak working set (MiB) | 589.83 | 590.94 | 590.03 | 591.52 |
| Sampled peak private commit (MiB) | 335.62 | 335.92 | 337.01 | 337.52 |
| Private commit five seconds after release (MiB) | 21.24 | 21.26 | 21.42 | 21.60 |

At eight competing tasks the final calculation averaged 1,027 ms per photo with A and 903 ms with B. At ten it averaged 1,177 ms and 1,011 ms. These are 12% and 14% improvements. Across 16 observations per cell the respective medians fell from 1,014 to 882 ms and from 1,174 to 957 ms. CPU time for this stage rose by about 0.14 CPU-seconds per batch at either load.

Mean first search time barely changed at eight tasks. At ten it fell by 4.99 s, with about 1.33 s of that difference in the changed stage. Most elapsed time was still in vision, where we kept the original settings. The slowest individual recognition with ten tasks actually took 14.02 s with B versus 12.38 s with A. With only two starts per setting this does not establish a consistent reduction in worst-case delays. Peak working set was 1–2 MiB higher on average and CPU utilization during the first search rose up to 0.77 percentage points. Total first-search CPU time remained similar or lower.

### Repeating the desktop checks

Use the synthetic desktop setup documented in Offline, with the verified bundle and the generated eight-photo reference. The normal priority override applies only to the test executable. The first command is A, the second is B. Repeat at eight competing tasks. The third command also checks cancellation, restart, release and archive switching.

```powershell
.\scripts\measure-native-vision-memory.ps1 -CpuOnly -TestBinary $worker -BackgroundWorkers 10 -NormalImagePriority
.\scripts\measure-native-vision-memory.ps1 -CpuOnly -TestBinary $worker -BackgroundWorkers 10
.\scripts\test-native-desktop.ps1 -TestBinary $worker -BackgroundWorkers 10
```

The desktop report contains eight entries in `search.images`, identified by zero-based worker order. It checks stage order and clocks independently of when the caller polls a result. Each item has `archiveDecodeMs`, `preprocessMs`, `visionMs`, `visionCpuMs`, `imageTextMs`, `imageTextCpuMs`, `recognitionMs` and `recognitionCpuMs`. Recognition combines vision and the final image-text calculation. The optional `recognitionMs` ceiling in `-Limits` applies to the slowest combined recognition for a single photo. Reports omit filenames, paths, pixels and vectors. No new default limits apply.

### Final checks

After isolating the priority guard for cancellation tests, we reran the updated desktop suite and the normal-priority control on the final executable with ten competing tasks. These are separate checks outside the averages. B ran first. Its final calculation took 8.21 s across the batch versus 12.50 s for A. Complete first searches took 84.97 versus 86.82 s. CPU time was 157.02 versus 148.20 s and the slowest recognition took 12.55 versus 11.27 s. The control switch confirmed normal priority for all eight images. The change can increase CPU use and does not guarantee faster results for every photo.

The complete run passed four interrupted ZIP scans, an active inference stop, source switching and seven consecutive restarts. The slowest stop took 120.1 ms and replacement vision started within 635.9 ms. Interrupting the final image-text stage took 28.7 ms. Status polling peaked at 1.20 ms. These are worker measurements. Replacement vision is earlier than a ranked result. The worker retained 20.5 MiB of private commit five seconds after release. The three verifications took at most 679.1 ms and passed the local diagnostic thresholds of 30 s in total and 29 s outside reads and hashing.

All 16 comparison processes and both final search runs passed vector checks. A separate desktop dispatcher test under ten competing tasks checked the complete ordering and displayed scores for each of eight queries. The maximum difference was below 1.2 × 10⁻⁷. The following SHA-256 values identify the local inputs.

| Input | SHA-256 |
| --- | --- |
| Synthetic reference | `B832CE3BBFEA2E36A2F5C2B8F297EDA4B6BABCAF711FE70DDA796D54538B33C1` |
| Wide scheduling experiment, rejected | `41815A22FB10CF66D6CC437DC65CCE202827377FFDA3C64C07D6CD7A75B02EDC` |
| Final-stage comparison | `8ADFA916B9DB5D4E096F15D9A2A125D486D7067BB2D42BBD2D687FB2BA2EC83D` |
| Final test worker | `C65D85AF67FD08C89093C81D0D125D4B0FC8DB17C2B7D36632C2D1B5B090153D` |

All 23 Offline adapter tests and 13 desktop report tests passed. Coverage includes restoration on completion and interruption, cancelled admission, preservation of non-normal priority, invalid timings, interleaved polling and optional limits. The shared vision profile test, formatting, warnings-denied Clippy for the adapter and vision test, and the locked release launcher build passed. Offline still pins the existing 0.1.22 shared engine at `d037c73129a327f41a9ae8535ef97a340753c7a4`. Model inputs, indexes, defaults and release gates are unchanged.

The remaining delay is concentrated in vision matrix multiplication and attention under contention. The work above does not establish installed responsiveness, a resource budget or results on other hardware.

## December 22, 2026 · Reusing verified graph inputs during CPU startup

Offline `665adc4eba0f2fc1c73fca94a6c9c12de8fc6360` uses shared library 0.1.22 at `d037c73129a327f41a9ae8535ef97a340753c7a4`. Run the commands below from Offline with the setup in its `docs/NATIVE_PHOTO_ADAPTER.md`.

The streamed CPU loader now reuses the verified graphs and constants. Each load avoids four file opens and 1,324,284 bytes of repeat reads. Across 32 fresh starts, mean text setup fell by 54 ms at eight competing tasks and 130 ms at ten. Total loading time was mixed and peak working set rose about 1.5 MiB. All 21 updated desktop restarts and 24 search passes succeeded. Under ten competing tasks both complete first searches were slower than the control. No 30-second verification delay recurred. The test report can now flag a stall during any model load, including restarts.

### What changed

The shared loader already reads and checks all 541,792,313 bytes in ten files. Previously, the CPU graph transformations reopened four files to read two graphs and the constants at the start of each external weight file. With both graphs streamed, the loader now keeps the following bytes from verification for setup.

| Input | Graph bytes | Constant bytes |
| --- | ---: | ---: |
| Text | 495,165 | 466,944 |
| Vision | 162,495 | 199,680 |

This avoids four application opens and 1,324,284 bytes of repeat reads per load. Physical disk traffic depends on the OS cache. The buffers live only through setup. Verification alone keeps none of them and each session requests only the streamed graphs it uses. The runtime still accesses embeddings and projection weights externally. The tokenizer continues to use its 32,170,510 verified bytes.

The change preserves file membership, regular path checks, sizes, SHA-256 verification, cancellation and source revocation. Both the original and transformed graphs have pinned digests. The desktop report checks the per-file `captured_bytes` counters and accepts older profiles without the counters. Mixed or incomplete data fails validation. Byte counts describe copies made during verification, not memory held by a ready session.

### Isolated starts

A is the 0.1.21 release test worker and B is 0.1.22. Each start used a fresh process and fresh background tasks on one Windows system with 12 logical processors. We used the same bundle and automatic CPU settings. After four preliminary A runs, the comparison used `ABBABAABBAABABBA` at eight tasks and `BAABABBAABBABAAB` at ten. Each column includes eight observations. Setup stages can overlap. CPU utilization is the mean of each process's CPU time divided by elapsed load time and processor count. File caches, scheduling and unrelated activity were uncontrolled.

| Startup comparison | 8 tasks A | 8 tasks B | 10 tasks A | 10 tasks B |
| --- | ---: | ---: | ---: | ---: |
| Mean verification (ms) | 988.7 | 883.7 | 1007.1 | 1120.6 |
| Mean capture (ms) | 8.0 | 10.7 | 9.9 | 10.3 |
| Mean open and size checks during verification (ms) | 157.7 | 119.9 | 143.4 | 171.1 |
| Mean text graph (ms) | 506.1 | 451.8 | 631.9 | 501.6 |
| Median text graph (ms) | 527.5 | 439.5 | 647.5 | 520.5 |
| Mean vision graph (ms) | 409.8 | 395.8 | 457.4 | 452.6 |
| Median vision graph (ms) | 393.5 | 411.5 | 434.5 | 442.5 |
| Mean tokenizer (ms) | 980.8 | 1026.3 | 1190.9 | 1235.6 |
| Mean setup after verification (ms) | 1360.3 | 1395.4 | 1783.3 | 1721.8 |
| Median setup after verification (ms) | 1344.9 | 1387.0 | 1744.7 | 1563.7 |
| Mean total load (ms) | 2349.0 | 2279.1 | 2790.5 | 2842.4 |
| Median total load (ms) | 2368.7 | 2389.0 | 2818.1 | 2784.7 |
| Slowest total load (ms) | 3111.8 | 3120.7 | 3741.9 | 3833.0 |
| Mean startup CPU time (ms) | 1482.4 | 1476.6 | 1478.5 | 1531.3 |
| Mean startup CPU utilization (%) | 5.4 | 5.7 | 4.7 | 4.6 |
| Mean peak working set (MiB) | 149.0 | 150.5 | 148.7 | 150.3 |
| Mean peak commit (MiB) | 139.2 | 139.8 | 138.7 | 139.9 |
| Mean private commit after release (MiB) | 18.8 | 18.8 | 18.8 | 19.0 |
| Longest sampler interval (ms) | 216 | 378 | 218 | 235 |

Text setup improved in both groups. The vision medians rose slightly and the tokenizer was slower on average. Mean load time fell 70 ms at eight tasks and rose 52 ms at ten. Peak working set rose about 1.5 MiB. The change removes duplicate work but gives no consistent overall latency or CPU reduction. Verification took at most 1.35 s across the 32 starts. The historical 30-second delay occurred during verification, before the eliminated reads. Its cause remains open.

### CPU search and cancellation under load

The first two complete runs used B. Each exercised archive cancellation, source switching, seven consecutive restarts and a full search with seven repeats. All six loads reported exactly the expected capture sizes.

| CPU desktop worker | 8 tasks | 10 tasks |
| --- | ---: | ---: |
| Verification for inference / restart / search (ms) | 888.0 / 1102.5 / 1112.9 | 3062.0 / 1159.7 / 1451.0 |
| Longest single verification callback (ms) | 0.137 | 0.114 |
| Most verification time outside reads and hashing (ms) | 247.7 | 987.9 |
| Slowest replacement ZIP ticket (ms) | 122.5 | 424.7 |
| Single stop (ms) | 3.99 | 33.34 |
| Slowest of seven consecutive stops (ms) | 141.13 | 302.50 |
| Longest wait from stop to replacement vision (ms) | 1398.7 | 1416.3 |
| Longest worker poll (ms) | 13.49 | 6.55 |
| First full search (s) | 81.43 | 115.52 |
| Seven repeat searches (ms) | 139–218 | 193–234 |
| First search CPU time (s) | 147.34 | 175.05 |
| Mean first search CPU utilization (%) | 15.1 | 12.6 |
| Peak search working set (MiB) | 589.0 | 591.4 |
| Sampled peak private commit (MiB) | 330.5 | 336.9 |
| Private commit five seconds after release (MiB) | 21.8 | 20.6 |
| Longest sampler interval (ms) | 337 | 204 |

The slowest verification took 3.062 s. Reads took 1.627 s, opening files and checking sizes took 931 ms, hashing took 447 ms and all host callbacks together took 1.9 ms. No callback exceeded 0.14 ms across these two runs. The largest sampler gap and the slowest file operation need not coincide.

Because the ten-task search took 115.52 s, we repeated the complete suite first with A and then with B at ten tasks. These extra trials used `-Limits @{ verifyMs = 30000; verifyOtherMs = 29000 }` to flag another stall of the historical size. Both passed. Those values are diagnostic thresholds only.

| Ten competing tasks, in run order | B first | A control | B repeat |
| --- | ---: | ---: | ---: |
| First search (s) | 115.52 | 77.96 | 85.01 |
| Model load during search (s) | 3.58 | 1.81 | 2.52 |
| First search CPU time (s) | 175.05 | 161.63 | 155.94 |
| Mean first search CPU utilization (%) | 12.6 | 17.3 | 15.3 |
| Longest verification across the three loads (ms) | 3062 | 984 | 1067 |
| Slowest stop (ms) | 302.50 | 196.12 | 86.76 |
| Slowest replacement vision (ms) | 1416 | 863 | 611 |
| Peak search working set (MiB) | 591.4 | 590.0 | 588.8 |
| Sampled peak private commit (MiB) | 336.9 | 336.2 | 334.9 |
| Private commit five seconds after release (MiB) | 20.6 | 22.1 | 20.9 |

Both B searches took longer than A. Model load accounts for less than two seconds of either difference. The small sample and wide spread leave the effect on complete search speed unresolved. Measure time by image and inference stage under matched contention before attributing the difference to loading or changing the CPU policy.

Across all four desktop suites, 28 consecutive restarts recovered and all 32 search passes matched the reference within 1.2 × 10⁻⁷. The original stall did not recur in 32 comparative startup trials or 12 desktop loads.

### Validation and reproduction

All CPU desktop trials used the verified local model, four automatic inference threads and eight distinct generated images. Each full search compared all image and query vectors with the Open Photo reference and checked rankings. The reference SHA-256 was `B832CE3BBFEA2E36A2F5C2B8F297EDA4B6BABCAF711FE70DDA796D54538B33C1`. No original photos or user indexes were involved.

Use Offline's documented synthetic desktop setup with `OFFLINE_TEST_GEMMA`, `OP_VARIETY_DIR` and a locally built release test binary. For each binary run the first command in the orders above, then run the second for end-to-end coverage. Replace 8 with 10 for the heavier workload.

```powershell
.\scripts\measure-native-vision-memory.ps1 -CpuOnly -StartupOnly -TestBinary $worker -BackgroundWorkers 8
.\scripts\test-native-desktop.ps1 -TestBinary $worker -BackgroundWorkers 8
```

| Release test worker | SHA-256 |
| --- | --- |
| A | `6F15377327B70829D3589A65F8D66456057CA452A7B04D70CACC83AE0FC11EA3` |
| B | `A7B813EADFFC6BBF1A7F2CFC0DC84EA838F0C5393F3D69C8E650817880A1B407` |

The shared library passed 18 ordinary and 21 diagnostic unit tests and three admission tests in each mode. Four additional verified-model tests covered the capture bounds, graph integrity, tokenizer parity and verification timing with cancellation. The DirectML diagnostic matched the CPU reference across seven shapes within 4.93 × 10⁻⁶. An unavailable adapter fell back to CPU. All 12 interruptions across four configurations returned within 38 ms and the sessions remained usable. These isolated interruption tests measure a different workload from desktop cancellation under contention.

Offline passed 21 adapter tests and 11 report tests. Both shared library modes and the adapter passed formatting and warnings-denied Clippy. The locked release launcher built from the local pinned sources. This is one Windows system. Installed responsiveness, hardware coverage and resource acceptance remain open. CPU defaults, existing indexes and release gates are unchanged.

## December 21, 2026 · Model verification without repeated registry locks

Offline `f54c19b29ae77c23a1b3fec4b80907d7b3740044` uses shared library 0.1.21 at `2970e7d390bafce4f973a5cbb74538a8fbea7982`. Reproduction commands are in Offline `docs/NATIVE_PHOTO_ADAPTER.md`.

Offline now checks the admitted ZIP source without taking the registry mutex around each 64 KiB model read. The verified source can still be revoked during loading. The guard passed a test with the registry locked by another thread. The original 30-second delay did not recur in 30 updated loads or 12 controls. Its cause remains unconfirmed. Isolated verification was similar at eight competing tasks and averaged 100 ms longer on the updated diagnostic worker at ten. All 14 consecutive restarts and 16 search passes succeeded. The new timing breakdown separates host callbacks from file checks and open delays.

### Investigation

The previous eight-task restart trial spent 30.019 s verifying a model. Reads accounted for 222 ms and hash updates for 419 ms. The remaining 29.378 s included host checks, checking paths, opening and closing files, saving the verified tokenizer and scheduling delays. The recorded profile did not separate those costs. The Windows System log showed no disk, power or clock events during the twelve-minute window around the test. That does not rule out slow filesystem operations or a process pause.

We found one avoidable wait. The desktop worker looked up the ZIP token in the registry on every model file checkpoint. The adapter repeated the same lookup. Each lookup acquired the registry mutex and cloned a source reference. With ten files, full 64 KiB reads, checks before and after each read including EOF and one check before each file, that gives 16,578 callbacks and 33,156 registry acquisitions. Short reads add more. A different thread holding the registry could block a callback. The sampler's 30-second wait for competing tasks to start happens before launching the worker, so that timer cannot account for time recorded inside verification.

### Change

Offline resolves the verified source at admission and holds a weak reference for the duration of model loading. Each file callback checks ticket and owner cancellation, registry health, workspace generation and revocation of that exact source. It does not take the registry mutex or retain a closed file. All other phases keep full registry lookups, including before verification and at environment creation. Closing the source, resetting the workspace or a failed registry update still prevents use. The change removes this particular wait inside the file loop. Waiting on the registry at admission or other boundaries, an OS read or scheduling delay is still possible.

Shared library 0.1.21 retains file membership, ordinary path, byte count and SHA-256 checks. Session diagnostics divide per-file time outside reads and hashing into the following categories under `loads.<mode>.fileTiming`. Standard builds omit the timers.

| Field | Elapsed work |
| --- | --- |
| `checkMs` | All host callbacks inside file checks |
| `maxCheckMs` | Longest such callback, already included in `checkMs` |
| `pathMs` | Ordinary file and ancestor checks |
| `openMs` | Opening each file and checking its size |
| `captureMs` | Reserving and saving verified tokenizer bytes |
| `closeMs` | Closing the files |
| `residualMs` | Remaining per-file work including hash setup and finalization, bookkeeping and rounding |

`outsideFilesMs` still covers work outside file timers, including the initial directory checks. The report identifies the largest category inside the file with the greatest other time. A tie has no single category. Older workers omit `fileTiming`. Elapsed measurements can include scheduling delays in any category.

### Alternating isolated starts

We compared a saved 0.1.20 release test worker (A) with the new 0.1.21 release test worker (B). Both used the same local verified bundle, four automatic CPU inference threads and a fresh worker process on the same Windows PC with 12 logical processors. Each group started new external CPU work before model verification. File cache and unrelated activity remained uncontrolled. These isolated starts use the direct loader, which previously performed one registry lookup per file callback. A desktop job previously performed two.

The 24 trials used `scripts/measure-native-vision-memory.ps1 -CpuOnly -StartupOnly` with `-BackgroundWorkers` set to eight in order `ABBABAAB`, then ten in order `BAABABBA` followed by `ABBABAAB`. The second ten-task sequence reversed the order after the first showed longer verification on B. Keep both sequences. The numbers in parentheses are starts per column. Dashes indicate missing detail in the previous build.

| Competing tasks | 8 previous (4) | 8 updated (4) | 10 previous (8) | 10 updated (8) |
| --- | ---: | ---: | ---: | ---: |
| Mean verification (ms) | 550.4 | 551.1 | 649.1 | 749.4 |
| Slowest verification (ms) | 611.8 | 589.9 | 952.1 | 1164.2 |
| Mean reads (ms) | 182.2 | 198.2 | 215.8 | 223.5 |
| Mean hash updates (ms) | 291.4 | 284.6 | 330.3 | 379.1 |
| Mean remaining verification (ms) | 76.9 | 68.3 | 103.0 | 146.8 |
| Mean total load (ms) | 1282.3 | 1312.7 | 1624.6 | 1758.3 |
| Slowest total load (ms) | 1479.2 | 1441.1 | 2271.9 | 2652.1 |
| Mean startup CPU time (ms) | 1367.2 | 1367.2 | 1396.5 | 1439.5 |
| Mean peak working set (MiB) | 148.9 | 150.1 | 149.1 | 148.9 |
| Mean private commit after release (MiB) | 18.9 | 18.9 | 18.8 | 19.2 |
| Longest sampler interval (ms) | 164 | 195 | 167 | 172 |
| Mean file callbacks (ms) | — | 0.98 | — | 1.18 |
| Slowest individual callback (ms) | — | 0.017 | — | 0.353 |
| Mean path checks (ms) | — | 15.33 | — | 16.20 |
| Mean open and size checks (ms) | — | 42.72 | — | 114.91 |
| Mean tokenizer capture (ms) | — | 5.12 | — | 6.68 |
| Mean close (ms) | — | 0.68 | — | 0.75 |
| Mean outside file timers (ms) | 1.82 | 1.93 | 2.03 | 1.89 |

Verification took about the same time at eight tasks. With ten tasks the mean increased by 100 ms on the updated diagnostic worker. With the reversed order alone it took 632 ms on the updated worker and 681 ms on the previous one. The overall measurements show no consistent speedup. The heaviest observed file open and size check total was 235.50 ms. The longest individual host callback across the updated isolated starts took 0.353 ms. These observations cannot identify the cause of the earlier 30-second outlier. They also cannot isolate the cost of the new diagnostic clocks from changes in scheduling or filesystem activity.

- Control worker SHA-256 `DAAD3AA60917852BE239580E60ED1EC820484052FD885088DC0298CDE226ACC9`
- Updated worker SHA-256 `6F15377327B70829D3589A65F8D66456057CA452A7B04D70CACC83AE0FC11EA3`

### Full desktop checks

We ran `scripts/test-native-desktop.ps1` on B with eight and ten competing tasks and the same synthetic Open Photo reference as the preceding report. Each workload starts three model processes, one each for an interrupted search with a source switch, seven consecutive restarts on one archive, and a full search with seven repeat queries. Selected intervals are in milliseconds. The longest callback is part of the host total.

| Tasks | Process | Verification | Reads | Hash updates | Host checks | Paths | Open and size | Longest callback |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 8 | inference | 3802.89 | 3438.83 | 300.92 | 2.74 | 15.84 | 32.93 | 0.166 |
| 8 | restart | 487.40 | 158.10 | 277.88 | 1.29 | 18.51 | 22.17 | 0.040 |
| 8 | search | 685.79 | 162.53 | 291.67 | 1.34 | 16.30 | 178.00 | 0.157 |
| 10 | inference | 1582.82 | 400.79 | 495.73 | 1.17 | 42.50 | 613.88 | 0.010 |
| 10 | restart | 1464.96 | 485.53 | 657.25 | 1.27 | 16.45 | 272.29 | 0.024 |
| 10 | search | 577.84 | 216.66 | 303.88 | 1.25 | 20.70 | 18.16 | 0.080 |

The first eight-task process spent 3.44 s reading bytes during 3.80 s of verification. The longest individual read took 20.15 ms. That is a different timing pattern from the original 30 s event. In the ten-task source switch process, 614 ms went to opening files and checking sizes. None of these results identifies a device, driver or system service as a cause.

| Measurement | 8 tasks | 10 tasks |
| --- | ---: | ---: |
| Single stop | 19.48 ms | 26.70 ms |
| Slowest of seven consecutive stops | 142.39 ms | 83.51 ms |
| Slowest retry to replacement vision | 717.47 ms | 938.19 ms |
| First full search | 74.76 s | 77.20 s |
| First search CPU | 146.94 s | 164.86 s |
| Mean first search CPU utilization | 16.4% | 17.8% |
| Peak working set | 590.0 MiB | 591.3 MiB |
| Sampled peak private commit | 338.0 MiB | 335.6 MiB |
| Private commit five seconds after release | 20.9 MiB | 20.7 MiB |

Both source switches and all 14 consecutive restarts recovered. Each of 16 full and repeat search passes matched the reference within 1.2 × 10⁻⁷. No system-wide resource budgets were assumed. A single complete run per load cannot establish changes in speed or resource use.

### Follow-up after the release build

Twelve more fresh starts of B with eight competing tasks took 422–473 ms to verify. The longest individual host callback took 0.069 ms. Opening files and checking sizes took 6.4–29.0 ms in total per run. The longest external sampler interval was 141 ms. These were additional probes to look for another long delay. They are separate from the paired averages.

The 30 updated loads comprise 12 paired starts, six desktop loads and these 12 follow-ups. On the next slow load, compare the complete `verification` breakdown with sampler gaps before changing runtime policy. In particular, compare opens with reads and the largest callback. A long sampler interval need not coincide with the slow stage.

### Validation

Seven Offline host tests passed. The guard was able to check a live source while another thread held the registry mutex. It then rejected closure and workspace reset, including when a separate reader still held the source. A separate test rejected a poisoned registry. The 21 adapter tests include caller cancellation and source closure at the first file checkpoint before any file opens. All seven report tests passed, including simulated 30-second pauses, incomplete counters and compatibility with older workers.

The shared library passed 17 ordinary and 20 diagnostic unit tests, three admission checks in each mode and an additional test with the verified bundle. A deliberately delayed 20 ms callback appeared in the first file's callback time. All ten artifacts and 541,792,313 bytes were accounted for. The test also cancels after the first bounded read before creating the runtime. Formatting of the shared library and adapter, warnings-denied Clippy for both library modes, the Offline host and the adapter, the pinned source checks and the locked release launcher build passed.

This is a local checkpoint on one Windows PC. Default inference, index formats and model assets are unchanged. Hardware coverage, installed application acceptance and the original unexplained stall remain open.

## December 21, 2026 · Repeated restarts under CPU load

Offline `5d2a863cc2b4df67747ef94190e5436be1113a9d` adds `scripts/test-native-desktop.ps1`. Reproduction steps and optional measurement limits are in Offline `docs/NATIVE_PHOTO_ADAPTER.md`.

A new Windows CPU check runs synthetic ZIP cancellation, source switching, seven consecutive restarts and full desktop vector comparisons. Across three loaded runs all 21 consecutive restarts recovered and all 24 search passes matched the Open Photo reference. The slowest repeated interruption took 159.51 ms and the slowest return to image processing took 1.11 s. One verification took 30.02 s, including 29.38 s outside the timed reads and hash updates. The cause remains open. These are measurements on one PC with the same worker. Cross-device and installed acceptance remain open.

### What the desktop check measures

The Offline command `scripts/test-native-desktop.ps1` runs the existing release test worker against the eight-photo Open Photo reference. The worker verifies the model, generated files, decoded orientation and RGB hashes. A full pass compares one query and eight 512-component image vectors with the reference at a tolerance of 1e-5. Seven repeat passes check every image again with a different query. The worker must load just once, encode each image once, release the model and reject requests after closing. The test uses a two-second idle timeout. The application still uses five minutes.

The single interruption test checks stale tickets, a retry, a source switch and the ranking from the replacement archive. The consecutive restart test runs on a separate process and keeps the same archive open. Six requests stop after delays of 40, 125, 250, 500, 250 and 125 ms during vision. A seventh interrupts the image-text calculation. The test checks the final vector, a cached repeat and one model load. Each run reports all seven pairs of timings. Stop ends when the worker observes the interrupted calculation. Retry ends when replacement vision begins. Both start from the same cancellation request.

`ticketMs` measures the worst time from stopping an active ZIP member read to accepting the replacement ticket in a synthetic 60,008-entry archive. `stopMs` and `retryMs` take the worst graph and replacement times across the single stop and seven repeated stops. `pollMaxMs` is the longest poll during the single interruption and switch test. These measure separate events. None measures UI rendering.

`cpuMs` measures worker CPU time on the first full search. `cpuPercent` divides it by elapsed time and the available processor count. `peakWorkingMiB` is the full search process high-water mark. `peakPrivateMiB` is the highest private commit sample across all four processes. Sampling at a nominal 100 ms can miss spikes. `retainedPrivateMiB` is private commit in the full search process five seconds after release. The memory counters overlap.

### Local inputs

All trials ran serially on one Windows PC with 12 logical processors and four automatic CPU inference threads. We used the existing worker from Offline `f90723c27f9e5719d278f228c4b1aef337dae429`, shared package 0.1.20 pinned to Open Photo `3d227eb6781a56c8c1c969996449040a20dd2035`, and the original generated batch through 25 MP. The sampler starts each process after every competing task has hashed a 1 MiB buffer. Filesystem caches, power state and other system activity were uncontrolled. No resource ceilings were supplied.

- Test worker SHA-256 `DAAD3AA60917852BE239580E60ED1EC820484052FD885088DC0298CDE226ACC9`
- Open Photo reference SHA-256 `B832CE3BBFEA2E36A2F5C2B8F297EDA4B6BABCAF711FE70DDA796D54538B33C1`

### Results in execution order

All 12 member interruptions, three source switches and 21 consecutive restarts passed. All three first searches and 21 repeat searches matched with a maximum absolute vector difference of 1.20 × 10⁻⁷ or less. A separate seven-restart test with no added load took 2.28–28.76 ms to stop and 263.58–346.34 ms to resume vision.

| Competing tasks | Eight | Ten | Eight, repeat |
| --- | ---: | ---: | ---: |
| Longest member read drain (ms) | 7.01 | 20.64 | 3.25 |
| Slowest replacement ticket (ms) | 110.78 | 92.16 | 56.41 |
| Single stop (ms) | 18.69 | 17.23 | 14.41 |
| Single retry to vision (ms) | 583.8 | 556.6 | 405.0 |
| Slowest stop of seven (ms) | 159.51 | 155.59 | 32.04 |
| Slowest retry of seven (ms) | 1106.0 | 836.8 | 426.0 |
| Longest switch test poll (ms) | 0.1625 | 0.0312 | 0.1182 |
| Archive switch to ranked result (s) | 12.21 | 11.12 | 7.21 |
| First full search (s) | 76.17 | 83.47 | 52.54 |
| Slowest repeat search (ms) | 273.9 | 245.2 | 138.7 |
| First search CPU (s) | 152.52 | 154.80 | 150.27 |
| First search CPU utilization | 16.7% | 15.5% | 23.8% |
| Peak working set (MiB) | 588.2 | 589.1 | 590.3 |
| Sampled peak private (MiB) | 332.1 | 334.1 | 335.3 |
| Private after release (MiB) | 21.2 | 20.4 | 20.4 |

Single-stop trials missed the longer delays during repeated cancellations. Even the same eight-task workload varied substantially between trials. The first search took 23.63 s less on the repeat while worker CPU time fell only 2.25 s. The runs used the same executable throughout. They establish neither a change in search speed nor a performance budget.

### A long delay during verification

In the first eight-task restart process, loading took 32.364 s. Verification accounted for 30.019 s, with 222 ms in reads, 419 ms updating hashes and 29.378 s elsewhere. The longest read took 30.35 ms. The delay preceded the restart requests. The first report retained only the aggregate breakdown. It cannot pinpoint a file, system call or cause, or establish whether this was the same problem as the earlier 7.47 s delay.

For the ten-task run we added `outsideFilesMs` for work outside individual file timers and `maxFileOtherMs` for the largest remaining time in any one file. `maxFileOtherIndex` is the zero-based manifest position, using the first in case of ties. These times are part of `otherMs`. They can include directory and metadata checks, open and close, cancellation callbacks, copying and scheduling delays. All three ten-task verifications took 850–1,005 ms.

The final sampler also measures the longest gap between its own samples in each process. Six isolated starts at eight tasks took 1.243–1.982 s. Verification took 519–741 ms and the longest sampling intervals were 139–155 ms. On the last full check the gaps peaked at 126 ms for archive cancellation, 142 ms for switching, 350 ms for restarts and 147 ms for searches. This measures sampler cadence. It cannot establish the duration of a particular worker pause. The verification stall did not recur in those follow-ups.

### Validation and remaining work

Four Node tests cover the reader, resource ceilings, command exit codes and rejection of incomplete or inconsistent evidence. A forced one-second timeout stopped the generated test worker. The final check ran end to end with eight competing tasks. The earlier runs used the same Rust worker with fewer sampler fields as described above. No runtime, model pin, index, desktop version or release gate changed. Check the next stall with the added timing breakdown and compare on additional Windows hardware. Installed application testing and resource acceptance remain separate.

## December 21, 2026 · Stop during ZIP member reads and measure model verification

Offline `f90723c27f9e5719d278f228c4b1aef337dae429` uses shared library 0.1.20 at `3d227eb6781a56c8c1c969996449040a20dd2035`. See Offline `docs/NATIVE_PHOTO_ADAPTER.md` for the reproduction commands.

Offline now checks Stop while reading a selected ZIP member, including while decompressing it. In 12 trials on a generated 60,008-entry ZIP, interrupted reads returned within 12.8 ms and a replacement scan produced a ticket within 106 ms. In the two tests with eight and ten competing tasks, active inference stopped in 24.9 and 25.2 ms. The replacement image calculations began in 458 and 435 ms. Seven separate restarts on one archive took 6.6–75.4 ms to interrupt and 404–609 ms to resume image calculations. All eight full searches and 56 repeat queries matched the reference within 1.2 × 10⁻⁷. First-search times were mixed and CPU time was slightly higher. The earlier 7.47 s verification delay did not recur. Shared library 0.1.20 adds diagnostic timings to help investigate future stalls. Cross-device and installed acceptance remain open.

### ZIP cancellation

Stopping during candidate selection already interrupted the ZIP parser. Reading a selected member still parsed the directory and read the image while holding the source file lock. The next search could wait for that work, including when a vector was cached.

The native worker now polls the ticket and source generation during member reads and seeks. It also checks the verified handle for revocation. The reader requests at most 64 KiB at a time from both the ZIP and the decompressor. Checking both sides matters when a short compressed stream expands into a large payload. Desktop batches recheck ownership before treating a failed read as an unreadable photo. Direct and background photo tickets use the same interruptible path. The adapter keeps the original verified handle and validates the member, index and CRC. The 4 MiB input and 25 MP image limits still apply. Cache hits still read the verified bytes. The ordinary gallery keeps its original read path.

These are cooperative checks. Stop can still wait on a file lock held by unrelated work, an operating system read already in progress, the image decoder or a model construction step. The bounds apply to bytes requested, without a fixed deadline for completion.

### Generated directory and active inference

The directory test created 60,000 text entries followed by eight photo candidates. We stopped during selection and separately during a selected member read. The member tests used delays of 0, 2, 5 and 10 ms. For the member test the timer started when the blocking reader first polled for cancellation. After setting the flag we timed the return from the interrupted read, then immediately requested another scan using the same verified handle. Time to the next ticket includes both steps. This archive-only test uses synthetic placeholders, with no model inference.

| Competing tasks | Member read returned after Stop | Stop to replacement ticket | Fresh scan to ticket |
| ---: | ---: | ---: | ---: |
| 0 | 0.12–2.95 ms | 38.17–56.59 ms | 37.62–55.05 ms |
| 8 | 0.13–3.63 ms | 52.20–59.13 ms | 55.51–59.19 ms |
| 10 | 0.85–12.78 ms | 60.43–105.10 ms | 59.60–70.46 ms |

The separate inference test used the verified model and two generated ZIPs with the same member name but different photos. Each workload ran once. All competing tasks were external to the worker. The test required actual interruption, rejected stale tickets, checked the replacement ranking and verified release on close.

| Competing tasks | Longest cancel call | Stop to graph end | Stop to retry vision | Switch to new vision | Poll p95 | Longest poll | Close to release |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 8 | 18.8 µs | 24.9 ms | 458 ms | 365 ms | 16.2 µs | 0.45 ms | 447 ms |
| 10 | 21.8 µs | 25.2 ms | 435 ms | 284 ms | 17.0 µs | 3.37 ms | 439 ms |

The graph timings begin at the cancellation request. The ZIP return times start at the flag change. These separate tests measure different stages of a search. A ticket means the worker accepted a new search. After switching archives, the first ranked result took 8.78 s with eight competing tasks and 8.69 s with ten.

### Verification diagnostics and CPU startup

In the previous comparison a single run took 7.47 s to verify the bundle. Shared library 0.1.20 records the elapsed time for each of the ten verified files in diagnostic session builds. The startup JSON's `verification.artifacts` list follows the compiled manifest order. It contains byte counts, elapsed read and hash-update times, remaining time, and the longest read duration and byte offset. The final EOF read can start at file length. No local paths, ZIP members, content or digests are included. Normal releases omit the timers. The checksums, cancellation boundaries and file limits remain unchanged.

We compared the previous test worker A (Offline `9db40c8b227e953090961edc21d09adf59989bf1`, shared library 0.1.19) and B (0.1.20, Open Photo `3d227eb6781a56c8c1c969996449040a20dd2035`) on the same Windows computer with 12 logical processors. Each trial started a fresh release test process after eight or ten competing tasks each hashed one 1 MiB buffer. Automatic selection used four CPU vision threads and three text threads. We left other activity and the operating system file cache in place. CPU utilization is the mean of worker CPU seconds divided by elapsed seconds and 12 processors. The process memory counters overlap.

| 8 runs per column | 8 tasks A | 8 tasks B | 10 tasks A | 10 tasks B |
| --- | ---: | ---: | ---: | ---: |
| Mean bundle verification and admission | 0.462 s | 0.452 s | 0.531 s | 0.545 s |
| Mean model load | 1.056 s | 1.034 s | 1.225 s | 1.290 s |
| Median model load | 1.053 s | 1.045 s | 1.210 s | 1.253 s |
| Slowest model load | 1.104 s | 1.129 s | 1.374 s | 1.516 s |
| Mean startup CPU time | 1.361 s | 1.336 s | 1.377 s | 1.369 s |
| Mean startup CPU utilization | 10.8% | 10.8% | 9.4% | 8.9% |
| Mean peak working set at readiness | 149.2 MiB | 149.4 MiB | 149.7 MiB | 149.8 MiB |
| Mean peak commit at readiness | 138.8 MiB | 139.5 MiB | 139.0 MiB | 139.0 MiB |
| Mean private commit after release | 18.8 MiB | 18.9 MiB | 18.5 MiB | 18.9 MiB |

All 16 updated startup profiles accounted for 541,792,313 bytes. The comparison reader's cumulative verification and admission checkpoint includes work up to environment startup. The new nested measurements time the bundle verification itself. Read and hash times include scheduling delays. Other time includes directory checks, opening and closing files, cancellation checks, tokenizer capture, hash finalization and rounding.

| Competing tasks | Mean verification | Mean reads | Mean hash updates | Mean other time | Slowest verification | Longest individual read |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 8 | 452.12 ms | 157.33 ms | 262.16 ms | 32.63 ms | 480.29 ms | 2.81 ms |
| 10 | 544.82 ms | 188.15 ms | 300.85 ms | 55.82 ms | 628.90 ms | 9.67 ms |

At eight tasks the longest read was in the vision weights at offset 53,477,376. At ten it was in the text weights at offset 190,840,832. The prior stall did not recur during isolated startup. These timings cannot distinguish a slow device from a scheduled-out thread. The diagnostic build loaded 22 ms faster on average at eight tasks and 65 ms slower at ten. Mean startup CPU time was slightly lower and peak working set changed by less than 1 MiB. The samples do not establish a startup speedup.

### Complete desktop searches

Each fresh CPU worker handled a generated ZIP with eight distinct photos up to 25 MP followed by seven repeat queries. The private memory sampler checks every 100 ms and may miss brief peaks. Peaks at readiness include fixture preparation. We measured private commit again five seconds after the model was released on a shortened test timer. The production idle timeout remains five minutes.

| 2 runs per column | 8 tasks A | 8 tasks B | 10 tasks A | 10 tasks B |
| --- | ---: | ---: | ---: | ---: |
| Mean bundle verification and admission | 0.526 s | 0.587 s | 0.506 s | 0.638 s |
| Mean model load | 1.372 s | 1.323 s | 1.371 s | 1.594 s |
| Slowest model load | 1.666 s | 1.430 s | 1.504 s | 1.906 s |
| Mean startup CPU time | 1.484 s | 1.516 s | 1.445 s | 1.422 s |
| Mean startup CPU utilization | 9.3% | 9.6% | 8.9% | 7.7% |
| Mean peak working set at readiness | 157.5 MiB | 157.5 MiB | 157.5 MiB | 157.5 MiB |
| Mean peak commit at readiness | 152.5 MiB | 152.5 MiB | 152.4 MiB | 152.5 MiB |
| Mean recognition | 56.45 s | 54.12 s | 65.56 s | 66.00 s |
| Mean first search | 58.93 s | 56.47 s | 68.32 s | 68.84 s |
| Mean first search CPU time | 153.59 s | 154.99 s | 157.25 s | 157.96 s |
| Mean first search CPU utilization | 22.0% | 23.0% | 19.2% | 19.2% |
| Mean peak working set | 591.0 MiB | 590.6 MiB | 591.4 MiB | 590.9 MiB |
| Mean sampled peak private commit | 335.8 MiB | 332.9 MiB | 335.9 MiB | 333.2 MiB |

With eight competing tasks, first searches took 65.26 and 52.61 s for A and 61.40 and 51.54 s for B. With ten they took 67.86 and 68.77 s for A and 65.48 and 72.20 s for B. Mean CPU time rose by 1.40 and 0.71 s respectively. Sampled peak private commit was about 3 MiB lower. Private commit five seconds after release ranged from 20.3 to 21.3 MiB for A and 20.9 to 21.6 MiB for B. Two runs per build at each load are too few to conclude that speed or memory use improved.

The four new full-search profiles accounted for every byte of the bundle. The slowest verification took 794.46 ms. The longest individual read took 14.18 ms in the vision weights at offset 159,514,624. Keep investigating if the earlier stall returns. A process restart does not clear the operating system cache.

### Validation

Offline passed 21 adapter tests, 15 host tests for archive access and media, and both comparison script tests. The adapter tests include dropping a ticket inside the ZIP directory parser, a valid animated PNG and the inclusive 20,000-pixel side limit on both axes. Stored and deflated members both stopped mid-read and returned the complete bytes on retry. The sampler rejected all 12 invalid combinations of cancellation with other modes or missing CPU selection.

In a separate series with no added background load, six vision interruptions and one image-text interruption on the same archive took 6.6–75.4 ms to stop and 404–609 ms to reach vision again. All eight desktop ranking passes matched. With a two-second test timer, the model released after 2.20 s and reopened on the same archive.

Open Photo’s interruption test now starts its cancellation timer immediately before requesting termination and stops it on return from inference, before joining the stop thread. The earlier timer included the preceding vision pass and the deliberate 50 ms delay. This test-only change is separate from the library pin. On the rerun across four CPU configurations, all 12 interrupted calculations ended and the session could be used again. In one image-text trial, 11.35 s elapsed before Stop and 2.45 ms after it. Across the four trials per stage, Stop to return took 2.93–21.14 ms for queries, 6.50–23.17 ms for vision and 2.45–25.04 ms for image-text. The termination call itself took at most 1.9 µs.

The DirectML probe verified 336 attention groups and 112 activations on the GPU across seven generated image shapes. The maximum absolute difference from CPU was 4.93 × 10⁻⁶. With an unavailable GPU, the fallback used CPU and the first shape differed by 3.26 × 10⁻⁷. Cancellation before the fallback attempt passed.

The pin preparation script verified both committed source trees. The native library passed 17 regular and 20 diagnostic unit tests, three admission tests in each mode, and focused verification cancellation, accounting and tokenizer parity checks. Four Open Photo host checks passed. The adapter, ZIP reader and shared library passed formatting checks. Warnings-denied Clippy passed on the host with native search, the adapter and both shared build modes. The locked release launcher built locally. Tests used generated media only. The desktop versions, default CPU selection, vector indexes and release gates are unchanged.

## December 20, 2026 · CPU tokenizer initialization under load

Offline `9db40c8b227e953090961edc21d09adf59989bf1` uses shared library 0.1.19 at `f2006a1867138d068cd0eca033d5c4fe01a4acaf`. See Offline `docs/NATIVE_PHOTO_ADAPTER.md` for the sampling procedure and reproduction commands.

The shared tokenizer now reads the pinned merge pairs directly from the bytes checked during model verification. Across 48 fresh starts on one Windows PC, mean tokenizer setup fell 28% with eight competing tasks and 30% with ten. Mean model load fell 18% and 17%. Startup CPU time fell 9–11% and peak working set at readiness fell 36%. Utilization during the shorter load rose by less than one percentage point. In 16 full searches, mean first search time was 0.2–0.7% longer. CPU time was slightly lower and peak working set was within 1 MiB of the previous build. One 7.47 s verification delay remains unexplained. Cross-device and installed acceptance remain open.

### What changed

The earlier typed BPE loader still accepted both legacy strings and pairs in the merge list. Its format detection buffered 514,906 entries before building the model. In two isolated release probes the previous tokenizer process peaked at 195 MiB. Reading ordered pairs directly reduced that peak to 108 MiB. A separate comparison of six starts per parser averaged 188 ms parsing with a growing vocabulary map and 176 ms with capacity reserved for the 262,144 verified entries. We kept the reservation.

Session loading now saves the tokenizer bytes during the existing size and checksum checks. This avoids reopening a 32,170,510-byte file. It also ensures the parser uses the verified contents. The loader releases the input after parsing and before building the reverse vocabulary and merge map. Standalone verification streams the file as before. The engine uses the existing tokenizers library to build the BPE model and pipeline, with all 24 added token IDs checked against the vocabulary. This path is specific to the pinned bundle. No permanent cache, new dependencies or scheduling changes were introduced.

### Isolated startup under load

The control (A) used Offline `3f9b16aa63192530ca6635373929710a37334841` with shared library 0.1.18. The updated worker (B) used 0.1.19 from Open Photo `f2006a1867138d068cd0eca033d5c4fe01a4acaf`. Both locked release test executables used the same filename in separate directories. The Windows PC has a Ryzen 5 5600G with 12 logical processors. Both workers automatically selected four vision threads and three text threads. Each run started eight or ten tasks hashing 1 MiB buffers. After each completed a buffer a fresh CPU-only worker opened the generated archive. The isolated tests loaded the model with foreground settings and released it without inference. Other programs and the system file cache remained active.

Text, vision and tokenizer setup overlap after model verification and runtime initialization. For B, copying tokenizer bytes is charged to verification. A reads the input again during tokenizer setup. Total load and startup CPU time include verification in both builds. CPU utilization averages each run's CPU seconds divided by elapsed seconds and 12 logical processors. Working set and commit come from overlapping Windows counters. Each process contributes one sample.

| 8 starts per build at 8 tasks and 16 at 10 | 8 tasks A | 8 tasks B | 10 tasks A | 10 tasks B |
| --- | ---: | ---: | ---: | ---: |
| Mean tokenizer setup | 0.847 s | 0.612 s | 0.930 s | 0.652 s |
| Median tokenizer setup | 0.819 s | 0.596 s | 0.938 s | 0.669 s |
| Tokenizer sample standard deviation | 0.137 s | 0.055 s | 0.141 s | 0.065 s |
| Slowest tokenizer setup | 1.152 s | 0.721 s | 1.200 s | 0.793 s |
| Mean model load | 1.500 s | 1.237 s | 1.675 s | 1.396 s |
| Median model load | 1.404 s | 1.239 s | 1.695 s | 1.426 s |
| Model load sample standard deviation | 0.315 s | 0.077 s | 0.263 s | 0.193 s |
| Slowest model load | 2.263 s | 1.351 s | 2.001 s | 1.837 s |
| Mean verification and admission | 0.520 s | 0.515 s | 0.580 s | 0.602 s |
| Mean setup after verification | 0.981 s | 0.723 s | 1.096 s | 0.794 s |
| Mean text graph | 0.282 s | 0.254 s | 0.341 s | 0.350 s |
| Mean vision graph | 0.246 s | 0.244 s | 0.298 s | 0.284 s |
| Mean startup CPU time | 1.621 s | 1.469 s | 1.636 s | 1.450 s |
| Mean startup CPU utilization | 9.2% | 9.9% | 8.3% | 8.8% |
| Mean peak working set by readiness | 237.0 MiB | 151.9 MiB | 237.2 MiB | 151.2 MiB |
| Mean peak commit by readiness | 241.0 MiB | 139.6 MiB | 241.2 MiB | 139.0 MiB |
| Mean private commit immediately after release | 18.9 MiB | 19.0 MiB | 19.1 MiB | 18.8 MiB |

At eight and ten competing tasks, mean tokenizer setup fell by 28% and 30%. Its sample standard deviation fell by 60% and 54%. Tokenizer setup still took longest of the three parallel stages in all 48 runs. Mean verification and admission changed by −5 ms and +22 ms. Mean total load fell by 18% and 17%.

CPU time to readiness fell by 9% and 11%. Average utilization during that shorter interval increased by 0.7 and 0.5 percentage points. Peak working set at readiness fell by 36% and peak commit by 42%. Private commit immediately after release stayed close to 19 MiB.

### First searches in the desktop worker

Each test used a fresh process and the same generated ZIP of eight distinct images up to 25 MP. It checked every image vector and query against the reference and repeated seven queries with the same session. Readiness peaks include fixture preparation. The worker peak includes recognition. The private memory sampler runs every 100 ms and can miss brief peaks. The last reading follows model release by five seconds. The test uses a shortened idle timeout. Production still uses five minutes.

| 4 runs per column | 8 tasks A | 8 tasks B | 10 tasks A | 10 tasks B |
| --- | ---: | ---: | ---: | ---: |
| Mean tokenizer setup | 0.935 s | 0.695 s | 0.849 s | 0.717 s |
| Median tokenizer setup | 0.901 s | 0.712 s | 0.835 s | 0.676 s |
| Tokenizer sample standard deviation | 0.151 s | 0.092 s | 0.123 s | 0.136 s |
| Slowest tokenizer setup | 1.128 s | 0.782 s | 1.005 s | 0.907 s |
| Mean model load | 1.707 s | 1.432 s | 1.604 s | 3.215 s |
| Median model load | 1.723 s | 1.439 s | 1.553 s | 1.651 s |
| Model load sample standard deviation | 0.287 s | 0.236 s | 0.336 s | 3.369 s |
| Slowest model load | 1.958 s | 1.713 s | 2.027 s | 8.262 s |
| Mean verification and admission | 0.649 s | 0.558 s | 0.568 s | 2.304 s |
| Mean setup after verification | 1.057 s | 0.874 s | 1.037 s | 0.911 s |
| Mean text graph | 0.329 s | 0.324 s | 0.297 s | 0.347 s |
| Mean vision graph | 0.300 s | 0.269 s | 0.265 s | 0.355 s |
| Mean startup CPU time | 1.730 s | 1.508 s | 1.656 s | 1.535 s |
| Mean startup CPU utilization | 8.6% | 8.9% | 8.8% | 6.7% |
| Mean peak working set by readiness | 238.3 MiB | 158.3 MiB | 238.4 MiB | 158.4 MiB |
| Mean peak commit by readiness | 242.6 MiB | 152.5 MiB | 242.5 MiB | 152.5 MiB |
| Mean recognition | 58.32 s | 58.74 s | 72.75 s | 71.64 s |
| Recognition sample standard deviation | 2.44 s | 4.92 s | 6.19 s | 2.88 s |
| Mean recognition CPU time | 151.35 s | 151.02 s | 158.22 s | 155.56 s |
| Mean recognition CPU utilization | 21.7% | 21.5% | 18.2% | 18.1% |
| Mean first search | 61.16 s | 61.28 s | 75.58 s | 76.11 s |
| Median first search | 61.97 s | 59.84 s | 76.34 s | 76.36 s |
| First search sample standard deviation | 2.53 s | 5.04 s | 6.53 s | 1.07 s |
| Slowest first search | 63.23 s | 68.39 s | 82.58 s | 77.05 s |
| Mean repeat query | 147 ms | 125 ms | 148 ms | 158 ms |
| Mean first search CPU time | 154.21 s | 153.58 s | 160.98 s | 158.21 s |
| Mean first search CPU utilization | 21.0% | 21.0% | 17.8% | 17.3% |
| Mean worker peak working set | 591.5 MiB | 591.0 MiB | 592.2 MiB | 592.5 MiB |
| Mean sampled peak private commit | 333.8 MiB | 332.5 MiB | 334.6 MiB | 335.0 MiB |
| Mean private commit five seconds after release | 21.2 MiB | 20.8 MiB | 21.1 MiB | 21.1 MiB |

In complete searches, mean tokenizer setup improved by 26% at eight tasks and 15% at ten. Average setup after verification fell at both loads. Mean first search time increased by 0.12 s and 0.53 s. Recognition took 58–73 s on average and the outcome changed with trial order. At eight competing tasks the first four runs favored A by 3.63 s and the reverse group favored B by 3.39 s. At ten tasks the first group favored B by 3.77 s and the reverse group favored A by 4.84 s. All runs are included.

At ten tasks, B took 7.468 s to verify the bundle in one run. That process spent 609 ms building the tokenizer and 8.262 s loading the model overall. Its startup CPU time was 1.563 s. This delay raised mean model load for B to 3.215 s against 1.604 s for A. The median rose by 98 ms. The recording identifies the verification phase but cannot isolate the cause.

To check the delay, we repeated the isolated ten-task test in reverse order. Verification took 459–760 ms across those 16 starts. Mean tokenizer time fell from 834 to 617 ms and total load from 1.489 to 1.301 s. In the original ten-task group the same measures fell from 1,026 to 686 ms and from 1.862 to 1.490 s. The startup table pools both ten-task groups. A single machine and small samples do not establish how often a verification stall will occur.

The release worker used slightly less CPU time across the first search. Whole-search utilization stayed level at eight tasks and fell by 0.5 percentage points at ten. Peak working set during the full test changed by less than 1 MiB. Recognition still sets the process peak and dominates first-search latency. These results support the tokenizer change for startup time and memory. They do not establish faster complete searches.

### Individual full searches in order within each load

| Tasks | Build | Tokenizer (s) | Verification and admission (s) | Model load (s) | Recognition (s) | First search (s) | First search CPU (s) |
| ---: | :---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 8 | A | 0.981 | 0.831 | 1.950 | 59.03 | 62.14 | 153.05 |
| 8 | B | 0.748 | 0.514 | 1.425 | 55.93 | 58.49 | 152.27 |
| 8 | B | 0.675 | 0.675 | 1.713 | 65.59 | 68.39 | 154.38 |
| 8 | A | 0.821 | 0.532 | 1.497 | 54.94 | 57.47 | 153.88 |
| 8 | B | 0.782 | 0.570 | 1.454 | 54.52 | 57.05 | 152.20 |
| 8 | A | 0.808 | 0.515 | 1.422 | 60.75 | 63.23 | 152.50 |
| 8 | A | 1.128 | 0.719 | 1.958 | 58.56 | 61.80 | 157.41 |
| 8 | B | 0.575 | 0.475 | 1.137 | 58.90 | 61.19 | 155.47 |
| 10 | B | 0.907 | 0.573 | 1.681 | 72.62 | 75.91 | 156.89 |
| 10 | A | 0.879 | 0.529 | 1.715 | 75.02 | 77.93 | 159.59 |
| 10 | A | 1.005 | 0.772 | 2.027 | 79.27 | 82.58 | 167.23 |
| 10 | B | 0.722 | 0.621 | 1.620 | 74.16 | 77.05 | 165.08 |
| 10 | A | 0.720 | 0.469 | 1.284 | 64.56 | 67.06 | 154.25 |
| 10 | B | 0.631 | 0.553 | 1.297 | 72.27 | 74.67 | 153.50 |
| 10 | B | 0.609 | 7.468 | 8.262 | 67.49 | 76.80 | 157.39 |
| 10 | A | 0.791 | 0.500 | 1.391 | 72.15 | 74.74 | 162.84 |

### Validation

The shared library passed 19 unit tests and three admission tests. The small parser fixture checks ordered pairs and rejects legacy merge strings, duplicate vocabulary entries, unsupported model settings, inconsistent added token IDs and invalid UTF-8. The verified bundle test compared the captured bytes with the original input and checked complete BPE model equality, including both vocabularies, merge ranks and output IDs. Added tokens, multiscript and paired text, image placeholders, special tokens, offsets and decoding agreed with the generic loader.

Open Photo passed four host tests plus a generated-image cancellation and session reuse test using the verified model. All four native interruption and reuse tests passed. DirectML placement and CPU fallback passed with maximum vector differences below 5 × 10⁻⁶ across the seven generated shapes. Offline passed 18 unit tests.

The separate cancellation run used four external and four internal competing tasks. Cancel returned within 411 µs, the running graph stopped after 25.7 ms and replacement vision started after 432 ms. A source switch reached vision in 318 ms. Across 291 polls the 95th percentile was 15 µs and the maximum was 249 µs. Seven same-archive interruptions took 6.8–20.4 ms with replacement vision in 308–341 ms. Desktop rankings matched the reference. The model released in 2.15 s on a two-second test timer and reopened successfully.

All 16 full searches and 112 repeat queries passed with a maximum absolute reference difference below 1.2 × 10⁻⁷. The source preparation script checked the committed tree and the adapter build verified the tokenizer source digest. Formatting, warnings-denied Clippy, both reader tests and the locked release launcher build passed. The reader also accepted all 48 earlier startup and full-search logs. Other hardware, packaging and installed application acceptance remain open.

## December 20, 2026 · CPU vision graph initialization under load

Offline `3f9b16aa63192530ca6635373929710a37334841` uses shared library 0.1.18 at `39157c0700bbe48aa91961e9307a38bd7bbb3bc0`. See Offline `docs/NATIVE_PHOTO_ADAPTER.md` for the sampling procedure and reproduction commands.

The streamed CPU vision model now reads 65 constants together and shares one external range across 113 projections. Across 32 isolated starts on one Windows PC with eight and ten competing tasks, mean vision initialization fell 79% and 84%. Total model load fell 13% and 21%, and startup CPU time fell 24% and 27%. Peak working set at readiness rose about 1 MiB. Across 16 full searches, mean first search time changed by less than 0.5%, CPU utilization held near the previous level and peak working set fell 2–4 MiB. The slowest complete searches took longer. Cross-device and installed acceptance remain open.

### What changed

A local runtime trace spent 503 ms of a 618 ms vision session preparing initialized tensors. With grouped weights this took 12 ms of 125 ms. These are two diagnostic runs. The synthetic image vector matched the control exactly. The timings below use the adapter without the trace.

The streamed CPU graph now exposes eight external tensors in place of 411. The loader reads 65 small constants in one 195 KiB block and keeps seven embedding tensors unchanged. The 113 sets of weights, scales and zero points occupy one contiguous 175,269,888-byte range. The text and vision loaders share the descriptor checks and decoder. Each projection depends on its activation and expands directly into the runtime output when needed. The text graph keeps its existing digest.

The loader checks the verified source and intermediate graphs, then validates the expected names, shapes, types, offsets and lengths before grouping. Each final vision variant has a separate digest that covers the inline constants. The worker creates no new model files or persistent caches. The DirectML vision graph, unstreamed sessions, thread policy, archive admission and cancellation checks are unchanged.

### Isolated startup under load

The control (A) used Offline `cbb292580117a62dc23346efdbcc15ec7ab29ada` with shared library 0.1.17. The updated worker (B) used 0.1.18 from Open Photo `39157c0700bbe48aa91961e9307a38bd7bbb3bc0`. Each locked release test executable ran under the same filename in its own directory. This Windows PC has a Ryzen 5 5600G with 12 logical processors. Both workers automatically selected four vision threads and three text threads. Each run started eight or ten independent tasks hashing 1 MiB buffers. Once each task completed one buffer, a new CPU-only worker opened the generated archive, verified the model and loaded it with foreground settings. The isolated test released it without inference. The operating system's file cache and other applications stayed active.

Graph times include transformation and session construction. Text, vision and tokenizer setup overlap after verification and runtime initialization. CPU time covers the worker's threads from the start of verification through readiness. Utilization is the mean of each run's CPU seconds divided by elapsed seconds and 12 logical processors. Peak working set and peak commit come from process counters through readiness and overlap. The last row measures private commit immediately after release. Each sample is a fresh process.

| Eight fresh starts per column | 8 tasks A | 8 tasks B | 10 tasks A | 10 tasks B |
| --- | ---: | ---: | ---: | ---: |
| Mean vision graph initialization | 1.052 s | 0.220 s | 1.361 s | 0.224 s |
| Vision graph sample standard deviation | 0.187 s | 0.035 s | 0.238 s | 0.019 s |
| Median vision graph initialization | 0.991 s | 0.230 s | 1.374 s | 0.217 s |
| Slowest vision graph initialization | 1.461 s | 0.267 s | 1.729 s | 0.263 s |
| Mean model load | 1.615 s | 1.408 s | 1.995 s | 1.566 s |
| Model load sample standard deviation | 0.234 s | 0.214 s | 0.247 s | 0.190 s |
| Median model load | 1.528 s | 1.396 s | 2.036 s | 1.606 s |
| Slowest model load | 2.144 s | 1.876 s | 2.374 s | 1.835 s |
| Mean verification and admission | 0.471 s | 0.506 s | 0.518 s | 0.567 s |
| Mean setup after verification | 1.144 s | 0.902 s | 1.477 s | 1.000 s |
| Setup sample standard deviation | 0.196 s | 0.126 s | 0.242 s | 0.141 s |
| Mean tokenizer construction | 0.817 s | 0.806 s | 0.906 s | 0.878 s |
| Mean text graph construction | 0.242 s | 0.265 s | 0.269 s | 0.290 s |
| Mean startup CPU time | 2.162 s | 1.633 s | 2.244 s | 1.639 s |
| Mean startup CPU utilization | 11.3% | 9.8% | 9.5% | 8.8% |
| Mean peak working set by model readiness | 235.9 MiB | 237.0 MiB | 236.2 MiB | 237.1 MiB |
| Mean peak commit by model readiness | 240.0 MiB | 241.0 MiB | 240.1 MiB | 241.1 MiB |
| Mean private commit immediately after release | 19.0 MiB | 18.9 MiB | 19.0 MiB | 19.1 MiB |

Mean vision startup fell by 79% at eight tasks and 84% at ten. Its sample standard deviation fell by 81% and 92% respectively. The slowest updated vision startup took 267 ms, below the fastest control at 905 ms. Vision took longest among the three parallel stages in every control. The tokenizer took longest in all 16 updated starts. This overlap limited the reduction in mean total load to 13% and 21%.

Mean startup CPU time fell by 24% and 27%. Mean utilization fell at both loads. Peak working set and peak commit each increased by about 1 MiB at readiness, under 0.5%. Mean private commit immediately after release stayed within 0.1 MiB of the previous worker.

### First searches in the desktop worker

Each worker searched the same generated ZIP of eight distinct images up to 25 MP, checked the query and each image vector against the reference and ran seven more queries. Readiness peaks include earlier fixture preparation. Process peaks cover the full worker run. The 100 ms private memory sampler can miss brief peaks. The final reading is five seconds after release using the shorter test timeout. The production timeout remains five minutes.

We ran four fresh workers per build at each load. A is the previous release test worker and B uses shared library 0.1.18.

| Desktop searches | 8 tasks A | 8 tasks B | 10 tasks A | 10 tasks B |
| --- | ---: | ---: | ---: | ---: |
| Mean vision graph initialization | 1.121 s | 0.205 s | 2.529 s | 0.388 s |
| Vision graph sample standard deviation | 0.277 s | 0.039 s | 1.413 s | 0.141 s |
| Median vision graph initialization | 1.078 s | 0.192 s | 1.931 s | 0.398 s |
| Slowest vision graph initialization | 1.445 s | 0.261 s | 4.636 s | 0.548 s |
| Mean model load | 1.706 s | 1.962 s | 3.322 s | 2.017 s |
| Model load sample standard deviation | 0.356 s | 1.416 s | 1.340 s | 0.598 s |
| Median model load | 1.657 s | 1.267 s | 2.748 s | 2.083 s |
| Mean setup after verification | 1.222 s | 0.836 s | 2.686 s | 1.356 s |
| Mean verification and admission | 0.484 s | 1.125 s | 0.636 s | 0.660 s |
| Mean tokenizer construction | 0.792 s | 0.737 s | 0.992 s | 1.092 s |
| Mean startup CPU time | 2.207 s | 1.629 s | 2.316 s | 1.641 s |
| Mean startup CPU utilization | 11.0% | 8.7% | 6.4% | 7.2% |
| Mean peak working set by model readiness | 237.8 MiB | 238.3 MiB | 237.6 MiB | 238.4 MiB |
| Mean peak commit by model readiness | 241.9 MiB | 242.4 MiB | 241.7 MiB | 242.8 MiB |
| Mean recognition time | 55.71 s | 55.45 s | 75.80 s | 77.26 s |
| Recognition sample standard deviation | 3.71 s | 6.42 s | 4.94 s | 8.72 s |
| Mean recognition CPU time | 153.52 s | 152.36 s | 160.77 s | 161.24 s |
| Mean recognition CPU utilization | 23.0% | 23.1% | 17.7% | 17.5% |
| Mean first search | 58.49 s | 58.44 s | 80.40 s | 80.72 s |
| Median first search | 58.09 s | 56.16 s | 79.11 s | 77.56 s |
| First search sample standard deviation | 4.16 s | 5.64 s | 4.25 s | 8.15 s |
| Slowest first search | 63.34 s | 66.73 s | 86.56 s | 92.58 s |
| Mean repeat query | 122 ms | 120 ms | 176 ms | 222 ms |
| Mean first search CPU time | 156.84 s | 155.03 s | 164.21 s | 163.99 s |
| Mean first search CPU utilization | 22.4% | 22.2% | 17.0% | 17.0% |
| Mean worker peak working set | 592.7 MiB | 590.9 MiB | 594.1 MiB | 590.3 MiB |
| Mean sampled peak private commit | 334.1 MiB | 333.8 MiB | 335.0 MiB | 333.1 MiB |
| Mean private commit five seconds after release | 21.3 MiB | 21.4 MiB | 21.6 MiB | 21.2 MiB |

In the complete searches the mean vision initialization time fell by 82% and 85% at eight and ten tasks. Even the slowest updated vision graph (548 ms) beat the fastest previous graph (884 ms). The medians for total model load improved at both loads. One eight-task run spent 3.12 s in verification before the new code ran. This put the mean total load at 1.962 s, up from 1.706 s, even though mean setup after verification fell from 1.222 s to 0.836 s. At ten tasks, one control spent 4.636 s in vision setup.

We repeated the first four trials at each load in reverse order because recognition varied. The first groups favored the control on total search time by 1.11 s and 3.04 s. The reversed groups favored the update by 1.21 s and 2.40 s. The table retains every trial. The mean first search changed by less than 0.5% in both workloads. The updated worker had a lower median but higher variability and a slower worst run in each group of eight. Recognition took most of the time. Repeat queries also varied, averaging 46 ms longer at ten tasks. The measurements support faster and more consistent vision initialization. They do not establish a speedup for the whole search or predict rare stalls on other machines.

The updated worker spent 26–29% less CPU time during model load in these searches. Utilization during the shorter load rose by 0.8 percentage points at ten tasks. Over the full first search, mean CPU time fell slightly and utilization was similar. Peak working set fell by 1.8–3.8 MiB, sampled peak private commit fell by 0.4–1.9 MiB and retained private commit stayed near 21 MiB.

### Individual full searches in order within each load

| Tasks | Build | Vision setup (s) | Verification and admission (s) | Model load (s) | Recognition (s) | First search (s) | First search CPU (s) |
| ---: | :---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 8 | A | 0.884 | 0.436 | 1.390 | 52.09 | 54.44 | 155.06 |
| 8 | B | 0.193 | 0.454 | 1.229 | 55.07 | 57.24 | 155.38 |
| 8 | B | 0.191 | 0.466 | 1.303 | 52.77 | 55.09 | 153.63 |
| 8 | A | 0.897 | 0.446 | 1.428 | 53.27 | 55.67 | 157.27 |
| 8 | B | 0.261 | 3.120 | 4.084 | 49.51 | 54.71 | 154.02 |
| 8 | A | 1.258 | 0.515 | 1.887 | 60.14 | 63.34 | 159.97 |
| 8 | A | 1.445 | 0.540 | 2.118 | 57.34 | 60.51 | 155.05 |
| 8 | B | 0.173 | 0.461 | 1.230 | 64.46 | 66.73 | 157.09 |
| 10 | B | 0.206 | 0.459 | 1.255 | 89.91 | 92.58 | 169.91 |
| 10 | A | 1.620 | 0.703 | 2.470 | 82.85 | 86.56 | 173.63 |
| 10 | A | 1.854 | 0.726 | 2.712 | 75.55 | 79.47 | 163.94 |
| 10 | B | 0.378 | 0.641 | 1.871 | 76.21 | 79.53 | 165.63 |
| 10 | A | 4.636 | 0.509 | 5.322 | 72.14 | 78.74 | 162.13 |
| 10 | B | 0.419 | 0.765 | 2.295 | 71.53 | 75.19 | 159.55 |
| 10 | B | 0.548 | 0.777 | 2.645 | 71.39 | 75.59 | 160.89 |
| 10 | A | 2.008 | 0.606 | 2.785 | 72.64 | 76.84 | 157.16 |

### Validation

The shared library passed 19 unit and three admission tests. Synthetic descriptors exercised both layouts, including nonadjacent, reordered and truncated data. A separate bundle test rejected a truncated prefix, a single-byte change in memory and the wrong final digest for each compact variant. The test used the original verified model files without changing them.

For seven generated shapes, padded CPU streaming matched the original exactly. Compact, per-image and larger-block results differed by at most 1.31 × 10⁻⁶. DirectML differences were at most 4.93 × 10⁻⁶, within the 10⁻⁵ limit. Traces confirmed DirectML placement, 1,168 text projections on CPU and all 113 streamed vision projections on CPU after a failed adapter request. All four interruption and reuse tests, four Open Photo host tests and 18 Offline unit tests passed.

In a separate cancellation test with four external and four internal competing tasks, all three cancel calls returned within 0.6 ms. The active graph stopped in 8.0 ms and the replacement reached vision in 515 ms. Switching source reached vision in 317 ms. The 338 polls had a 95th percentile of 27.3 µs and a maximum of 5.04 ms. Rankings matched the reference and the short idle test released the model in 2.16 s before a successful reopen.

Seven same-archive restarts initially took 423–581 ms to reach replacement vision. Archive reading and decoding alone averaged 315 ms. A separate comparison ran the same test in A, B, B, A order with no added background workers. Each test checks six vision interruptions and one image-text interruption, a single model load, no publication of cancelled results and successful reuse. Across 14 restarts per build, median interruption was 12.6 ms for A and 12.5 ms for B. Median time to replacement vision was 360 ms for A and 357 ms for B. The means were 355 ms and 360 ms, with archive reading and decoding averaging 246 ms for both. These tests reuse the session and do not repeat model initialization.

All 16 full searches and 112 repeat queries passed with a maximum absolute reference difference below 1.2 × 10⁻⁷. Pin verification covered the committed tree and the build checked the updated source digests. Formatting, warnings-denied Clippy, the locked release launcher build and both reader tests passed. The reader also accepted all 44 logs from the previous comparison. These are local checks on one computer. Other hardware, packaging and installed application acceptance remain open.

## December 20, 2026 · CPU text graph initialization under load

Offline `cbb292580117a62dc23346efdbcc15ec7ab29ada` uses shared library 0.1.17 at `ecce426fc0a4757b9d2327a4eb397164325b1c2f`. See Offline `docs/NATIVE_PHOTO_ADAPTER.md` for the sampling procedure and reproduction commands.

The shared CPU text graph now reads its small constants together and shares one external range for the 146 projection matrices. In 32 fresh model starts on one Windows PC, mean text initialization fell 83% at both eight and ten competing tasks. Total model load fell 15–16%, startup CPU time fell 26% and peak working set at readiness stayed near 236 MiB. In 12 full desktop searches, CPU time per search was similar and peak working set stayed within about 2 MiB of the previous build. Average CPU utilization during the shorter first searches rose by 1.8 and 0.3 percentage points respectively. Cross-device timing and installed acceptance remain open.

### Finding the bottleneck

On this Windows PC the existing streamed text graph exposed 590 external tensors to ONNX Runtime. A diagnostic trace took 981 ms to build the text session, including 810 ms between the runtime messages about saving initialized tensors. This stage prepares weights for the session. It does not save a model to disk. A separate local probe tried the runtime's basic, extended and layout optimization levels, disabling optimizations and disabling prepacking. The results ranged from 970 to 1,143 ms for text setup. Both default trials took about 1,124 ms. All eight generated query vectors matched exactly in that screen.

The 146 projections use 438 consecutive weight, scale and zero-point tensors in the same file. One combined external byte range cut the traced weight setup to 237 ms. Reading the 149 small constants in one 456 KiB prefix brought that stage down to 8 ms. The text graph then took 169–224 ms in four probes, including one trace. The three token embedding tensors stay external. These exploratory probes guided the implementation. They are separate from the comparisons below.

### What changed

The loader checks the original graph and the existing streamed graph before transforming them. For each matrix, it checks the names, types, shapes, locations, offsets and lengths of all three tensors in order. All 146 must cover the expected 158,068,736 bytes with no gaps or overlaps. The final graph includes the small constants and the descriptor for that external range. Its SHA-256 digest must match a separate pin before session creation.

The activation dependency still delays decoding until each layer needs its weights. The CPU kernel uses checked slices of the shared range, reads the little-endian scales directly and applies the same affine calculation in 32-value blocks. No second copy of the large weight file is created. The original model files, embedding format, bundle verification, cancellation checks, thread counts, CPU allocator, tokenizer and cache limits are unchanged. The transformation applies only when the host selects streamed CPU text weights. Open Photo's default session keeps its previous loading policy.

### Isolated startup under load

The previous worker (A) was Offline `924132765b8e4233eb4df1542983584861e31d7c` with 0.1.16. The new worker (B) uses 0.1.17 at Open Photo `ecce426fc0a4757b9d2327a4eb397164325b1c2f`. Both release library test executables used identical filenames in separate directories and the same instrumentation. The Windows PC had a Ryzen 5 5600G with 12 logical processors on mains power. Both workers selected four CPU threads for vision and three for text. Each trial started a new set of external tasks hashing 1 MiB buffers, waited for all tasks to finish one buffer and then started a fresh worker. Other programs were active. The system file cache was left alone.

Each isolated trial connected a generated archive, loaded the verified model with foreground options and released it without inference. The text graph measurement includes preparation and native session construction. It runs concurrently with vision setup and tokenization. Total model load includes verification, runtime initialization and all three components. The component times overlap. Sample standard deviations use one observation per process.

Startup CPU seconds include all process threads between verification start and readiness. Percentages are the mean of per-run CPU seconds divided by elapsed seconds and 12 logical processors. Windows process peak counters run through readiness. Working set and private commit overlap. The last row uses current private commit just after release.

| Eight fresh starts per column | 8 tasks A | 8 tasks B | 10 tasks A | 10 tasks B |
| --- | ---: | ---: | ---: | ---: |
| Mean text graph initialization | 1.331 s | 0.230 s | 1.759 s | 0.291 s |
| Text graph sample standard deviation | 0.196 s | 0.030 s | 0.433 s | 0.044 s |
| Median text graph initialization | 1.228 s | 0.235 s | 1.611 s | 0.304 s |
| Slowest text graph initialization | 1.671 s | 0.275 s | 2.625 s | 0.346 s |
| Mean model load | 1.872 s | 1.585 s | 2.389 s | 1.998 s |
| Model load sample standard deviation | 0.204 s | 0.188 s | 0.537 s | 0.368 s |
| Median model load | 1.774 s | 1.634 s | 2.169 s | 1.972 s |
| Slowest model load | 2.217 s | 1.825 s | 3.381 s | 2.726 s |
| Mean verification and admission | 0.455 s | 0.462 s | 0.513 s | 0.487 s |
| Mean setup after verification | 1.417 s | 1.124 s | 1.876 s | 1.511 s |
| Setup sample standard deviation | 0.200 s | 0.169 s | 0.471 s | 0.356 s |
| Mean tokenizer construction | 0.814 s | 0.778 s | 0.876 s | 0.827 s |
| Mean vision graph construction | 0.966 s | 1.025 s | 1.287 s | 1.385 s |
| Mean startup CPU time | 2.832 s | 2.100 s | 2.863 s | 2.113 s |
| Mean startup CPU utilization | 12.7% | 11.1% | 10.3% | 9.0% |
| Mean peak working set by model readiness | 237.2 MiB | 236.3 MiB | 237.4 MiB | 236.3 MiB |
| Mean peak commit by model readiness | 241.5 MiB | 240.3 MiB | 241.7 MiB | 240.3 MiB |
| Mean private commit immediately after release | 18.8 MiB | 19.0 MiB | 19.1 MiB | 19.5 MiB |

| Group | Text graph, ms in run order | Model load, ms in run order |
| --- | --- | --- |
| 8 tasks A | 1671 · 1204 · 1610 · 1166 · 1231 · 1224 · 1316 · 1225 | 2217 · 1737 · 2165 · 1689 · 1791 · 1757 · 1867 · 1752 |
| 8 tasks B | 234 · 239 · 236 · 190 · 198 · 275 · 208 · 260 | 1773 · 1825 · 1685 · 1336 · 1346 · 1676 · 1449 · 1592 |
| 10 tasks A | 1989 · 2625 · 2017 · 1442 · 1720 · 1387 · 1387 · 1502 | 2804 · 3381 · 2759 · 1986 · 2297 · 1924 · 1920 · 2042 |
| 10 tasks B | 346 · 315 · 311 · 331 · 253 · 238 · 232 · 298 | 2726 · 2168 · 2009 · 2174 · 1626 · 1641 · 1700 · 1936 |

Mean text graph construction fell 83% at both loads. Even the slowest updated text setup (346 ms) finished faster than the fastest control (1,166 ms). The longest component was the text graph in all 16 control starts and the vision graph in all 16 updated starts. Overlap with that graph limits the effect on wall time. Total model load improved by 15–16%, and its sample standard deviation fell in both groups.

Startup CPU time fell by 26% with lower average CPU utilization. Peak working set and commit at readiness each moved down about 1 MiB. Private commit immediately after release moved up by less than half a MiB. All measurements are from one machine with other activity. No unusually long bundle verification stall occurred in these isolated samples.

### First searches in the desktop worker

Each run started a fresh worker on the same generated ZIP with eight distinct images through 25 MP. The first search verified the query and all eight image vectors. Seven follow-up queries checked reuse. Readiness counters include earlier fixture preparation. The process peak covers the whole run. Sampled private commit uses a 100 ms interval, so short peaks can be missed. The last row is measured five seconds after the short test timeout released the model. The production idle timeout remains five minutes.

We started with two searches per build and workload. In the first ten-task group, mean time through the verification checkpoint was 1.232 s for A and 0.544 s for B. Both controls were slower before either graph loader ran. We therefore repeated the ten-task group in reverse order, for four starts per build in total. The table keeps all runs. Neither group is large enough for a reliable estimate of rare stalls.

| Desktop searches | 8 tasks A | 8 tasks B | 10 tasks A | 10 tasks B |
| --- | ---: | ---: | ---: | ---: |
| Mean text graph initialization | 1.763 s | 0.220 s | 3.210 s | 0.307 s |
| Text graph sample standard deviation | 0.613 s | 0.001 s | 1.391 s | 0.066 s |
| Median text graph initialization | 1.763 s | 0.220 s | 3.135 s | 0.290 s |
| Slowest text graph initialization | 2.196 s | 0.220 s | 4.871 s | 0.397 s |
| Mean model load | 2.511 s | 1.573 s | 4.900 s | 3.451 s |
| Model load sample standard deviation | 0.904 s | 0.155 s | 1.875 s | 1.210 s |
| Mean startup CPU time | 3.211 s | 2.180 s | 2.988 s | 2.285 s |
| Mean startup CPU utilization | 11.1% | 11.6% | 5.9% | 5.9% |
| Mean peak working set by model readiness | 238.4 MiB | 237.5 MiB | 238.6 MiB | 237.7 MiB |
| Mean peak commit by model readiness | 242.8 MiB | 241.6 MiB | 243.0 MiB | 241.8 MiB |
| Mean recognition time | 52.85 s | 48.82 s | 70.50 s | 70.07 s |
| Mean first search | 56.42 s | 51.34 s | 76.80 s | 74.83 s |
| First search sample standard deviation | 3.07 s | 3.31 s | 11.67 s | 3.57 s |
| Slowest first search | 58.59 s | 53.68 s | 87.20 s | 78.90 s |
| Mean repeat query | 106 ms | 122 ms | 155 ms | 155 ms |
| Mean first search CPU time | 154.84 s | 152.10 s | 161.53 s | 162.36 s |
| Mean first search CPU utilization | 22.9% | 24.7% | 17.8% | 18.1% |
| Mean worker peak working set | 592.9 MiB | 593.8 MiB | 594.9 MiB | 592.7 MiB |
| Mean sampled peak private commit | 334.5 MiB | 333.2 MiB | 335.4 MiB | 333.5 MiB |
| Mean private commit five seconds after release | 21.9 MiB | 22.0 MiB | 21.1 MiB | 21.7 MiB |

| Tasks | Build | Text setup (s) | Model load (s) | Recognition (s) | First search (s) | First search CPU (s) |
| ---: | :---: | ---: | ---: | ---: | ---: | ---: |
| 8 | A | 1.329 | 1.872 | 51.38 | 54.25 | 151.58 |
| 8 | B | 0.220 | 1.463 | 46.60 | 49.00 | 151.25 |
| 8 | B | 0.219 | 1.682 | 51.05 | 53.68 | 152.95 |
| 8 | A | 2.196 | 3.150 | 54.31 | 58.59 | 158.11 |
| 10 | B | 0.264 | 2.414 | 71.90 | 75.58 | 161.31 |
| 10 | A | 3.751 | 5.175 | 80.50 | 87.20 | 164.00 |
| 10 | A | 4.871 | 6.775 | 75.70 | 84.33 | 165.47 |
| 10 | B | 0.316 | 3.270 | 73.94 | 78.90 | 168.70 |
| 10 | A | 2.518 | 5.347 | 67.72 | 74.25 | 159.58 |
| 10 | B | 0.252 | 2.932 | 66.22 | 70.24 | 158.63 |
| 10 | B | 0.397 | 5.188 | 68.20 | 74.61 | 160.78 |
| 10 | A | 1.701 | 2.301 | 58.09 | 61.40 | 157.08 |

The new text graph was ready in 219–397 ms on all six updated first searches. The previous graph took 1.33–4.87 s. In the updated ten-task trial with the longest model load, the vision graph took 4.37 s and the text graph took 397 ms. Vision setup now takes the most time after verification.

Mean first search fell by 5.08 s at eight competing tasks and 1.97 s at ten. The second ten-task group reversed the result for the complete search. A averaged 67.83 s and B averaged 72.43 s in that group, compared with 85.77 s and 77.24 s in the first group. Recognition times and verification delays varied. Across all eight ten-task searches, the difference in mean verification and admission alone was 0.67 s. The new code runs after that checkpoint. The data support a clear text graph improvement and do not establish a repeatable whole-search speedup.

Mean CPU time per first search fell by 2.74 s with eight tasks and rose by 0.82 s with ten. CPU utilization was higher during the shorter searches. The change leaves scheduling and inference thread counts unchanged. Worker peak working set changed by less than 1% under both loads.

### Validation

The shared library passed 19 unit tests and three admission tests. New cases check offset arithmetic, malformed dimensions, noncontiguous or reordered tensors, truncation and decoding from an unaligned byte offset. A separate test on the verified graph rejected a truncated constants buffer and a one-byte change in memory. The model files remained untouched.

The first DirectML placement assertion still looked for the previous CPU operator name. The trace showed all 1,168 operations under the new name. The revised test checks the provider and both inputs including the shared 158,068,736-byte range, rejects the previous operator in the text graph and requires all 146 projections on each of eight calls. A fresh run passed placement and invalid-adapter fallback. Seven generated CPU shapes agreed with the reference within 1.31 × 10⁻⁶. The DirectML difference stayed within 4.93 × 10⁻⁶. Both were below the 10⁻⁵ tolerance. All four interruption and reuse cases, four Open Photo host tests and 18 Offline unit tests passed.

The separate loaded cancellation check used four external and four internal tasks. Cancel returned in at most 20.4 µs, the running graph stopped after 6.5 ms and the replacement reached vision in 455 ms. A source switch reached vision in 361 ms. Seven separate interruptions took 4.3–20.8 ms with replacement vision starting in 290–314 ms. Desktop rankings matched the reference and the idle test released the worker after 2.17 s on a two-second timeout before reopening it. These checks are excluded from the timing tables.

The largest absolute reference difference over the desktop searches was below 1.2 × 10⁻⁷. The source preparation script checks the complete pinned tree. The adapter build also checks the new text module. Formatting, warnings-denied Clippy, the locked native launcher release build and both benchmark reader tests passed. The reader accepted the 44 earlier startup and search logs. Other hardware and installed application acceptance remain open.

## December 20, 2026 · CPU model startup under heavy load

Offline `924132765b8e4233eb4df1542983584861e31d7c` uses shared library 0.1.16 at `f7b615e9f4ae4c86d5445164a99f12136ce82eef`. See Offline `docs/NATIVE_PHOTO_ADAPTER.md` for the sampling procedure and reproduction commands.

The shared engine now loads the verified BPE tokenizer directly. Across 32 isolated starts on one PC, startup sample standard deviation fell from 285 to 232 ms with eight competing tasks and from 802 to 258 ms with ten. Startup CPU time fell about 20% and peak working set fell about 153 MiB. In 12 complete desktop searches the model also started more consistently, with lower CPU utilization during startup. Mean first searches were faster, but total search times varied more and mean CPU utilization over the whole search rose by about half a percentage point. Cross-device timing and installed acceptance remain open.

### What changed

Shared library 0.1.16 at Open Photo `f7b615e9f4ae4c86d5445164a99f12136ce82eef` loads the pinned Gemma tokenizer through the tokenizers library's concrete BPE type. The generic model loader builds an intermediate JSON value to choose a model. The pinned file already fixes that choice. Avoiding the extra copy matters here because the file has 262,144 vocabulary entries and 514,906 merges. The library reads the same pipeline and converts the result to the existing tokenizer type. No derived files or new caches are created.

This applies to both hosts after bundle verification. File length, checksum and archive checks remain in place. The same checks for cancellation and the same model lease still surround setup. Thread counts, priority, providers, inference graphs, image preprocessing, vector format, cache size and idle release are unchanged. The prior per-image arena and larger vision blocks remain test options.

### Isolated startup

The benchmark used a Ryzen 5 5600G Windows PC with 12 logical processors on mains power. A is Offline `9064c7e1daacfaf124df08cd98c3750bb7d9240b`, using the generic loader in 0.1.15. B uses 0.1.16. Both optimized test workers have the same filename in separate directories, the same instrumentation, and the automatic four-thread desktop CPU policy. Each invocation starts eight or ten new external tasks that repeatedly hash 1 MiB buffers. All tasks must complete one buffer before the new worker starts.

Each of 32 isolated processes connects a small synthetic archive, loads the verified model with foreground options and releases it. Wall time ends at the model-ready checkpoint. CPU time covers verification and construction across process threads. CPU utilization is the mean of each trial's CPU seconds divided by its elapsed seconds and 12 processors. Windows reports process peak working set and peak commit through readiness. The two memory counters overlap. The final row measures current private commit immediately after dropping the model.

Model setup includes the environment, text graph, vision graph and tokenizer after the verification checkpoint. The graph and tokenizer timings overlap and cannot be added. Each process contributes one value per metric. Other programs were active and the Windows file cache was left in its normal state. A fresh process does not guarantee a cold disk read.

| Eight fresh starts per column | 8 tasks A | 8 tasks B | 10 tasks A | 10 tasks B |
| --- | ---: | ---: | ---: | ---: |
| Mean model load | 2.412 s | 2.358 s | 3.787 s | 2.759 s |
| Model load sample standard deviation | 0.285 s | 0.232 s | 0.802 s | 0.258 s |
| Median model load | 2.396 s | 2.400 s | 3.871 s | 2.707 s |
| Slowest model load | 2.778 s | 2.705 s | 4.963 s | 3.288 s |
| Mean verification and admission | 0.499 s | 0.563 s | 0.587 s | 0.570 s |
| Mean setup after verification | 1.913 s | 1.795 s | 3.199 s | 2.189 s |
| Setup sample standard deviation | 0.261 s | 0.165 s | 0.721 s | 0.245 s |
| Mean tokenizer construction | 1.723 s | 0.942 s | 2.023 s | 0.996 s |
| Tokenizer sample standard deviation | 0.160 s | 0.097 s | 0.131 s | 0.067 s |
| Mean text graph construction | 1.733 s | 1.654 s | 2.989 s | 2.031 s |
| Mean vision graph construction | 1.116 s | 1.226 s | 1.889 s | 1.323 s |
| Mean startup CPU time | 3.674 s | 2.957 s | 3.725 s | 2.988 s |
| Mean startup CPU utilization | 12.8% | 10.5% | 8.5% | 9.1% |
| Mean peak working set by model readiness | 390.5 MiB | 237.4 MiB | 391.3 MiB | 237.6 MiB |
| Mean peak commit by model readiness | 383.2 MiB | 241.7 MiB | 383.7 MiB | 241.8 MiB |
| Mean private commit immediately after release | 19.9 MiB | 19.2 MiB | 19.7 MiB | 19.0 MiB |

| Group | Load seconds in measurement order within the group |
| --- | --- |
| 8 tasks A | 2.778 · 2.631 · 2.280 · 2.512 · 2.024 · 2.093 · 2.706 · 2.271 |
| 8 tasks B | 2.389 · 2.516 · 2.341 · 2.441 · 2.705 · 2.411 · 2.073 · 1.985 |
| 10 tasks A | 4.355 · 4.375 · 4.963 · 3.836 · 3.906 · 2.532 · 3.352 · 2.971 |
| 10 tasks B | 2.644 · 2.952 · 2.501 · 2.769 · 2.579 · 3.288 · 2.770 · 2.570 |

At eight tasks the median was almost unchanged and the slowest start improved by 73 ms. At ten tasks, the slowest start improved by 1.68 s. The mean tokenizer time fell by 45% and 51% respectively. On every updated isolated start the text graph took longer than the tokenizer. Faster tokenization therefore saves less wall time than its individual timing might suggest. Under ten tasks the graphs also finished sooner, with variation in how much CPU time was available to them.

Startup CPU time fell by about one fifth in both groups. Average CPU utilization fell by 2.3 percentage points at eight tasks and rose by 0.6 points at ten because the process finished sooner. Peak working set fell by about 153 MiB and peak commit by about 142 MiB through readiness. The measurement did not reproduce the 21 s pre-environment delay in the earlier scheduling study. That delay is still possible during verification.

### Complete searches

Each new process starts a desktop search in the generated archive of eight distinct photos up to 25 MP. It compares the first query and all images with reference vectors and then verifies seven warm searches. We used two starts per build at eight tasks. With ten tasks we added a second group in reverse order after a 79.88 s search, giving four starts per build. That search took 2.83 s to load and 75.81 s in recognition. All results are included.

The columns for readiness capture process peaks up to that point, including fixture preparation. The worker peak working set covers the whole process. The private commit sampler polls every 100 ms and can miss short peaks. The final private memory sample is taken five seconds after release using a two-second idle timeout. The production timeout stays at five minutes.

| Desktop searches | 8 tasks A | 8 tasks B | 10 tasks A | 10 tasks B |
| --- | ---: | ---: | ---: | ---: |
| Mean model load | 2.174 s | 2.151 s | 3.520 s | 2.967 s |
| Model load sample standard deviation | 0.249 s | 0.068 s | 0.748 s | 0.299 s |
| Mean startup CPU time | 3.523 s | 2.992 s | 3.738 s | 2.973 s |
| Mean startup CPU utilization | 13.6% | 11.6% | 9.1% | 8.4% |
| Mean peak working set by model readiness | 391.8 MiB | 238.5 MiB | 391.9 MiB | 238.4 MiB |
| Mean peak commit by model readiness | 384.4 MiB | 242.9 MiB | 384.4 MiB | 242.8 MiB |
| Mean recognition time | 54.77 s | 53.52 s | 68.89 s | 67.37 s |
| Mean first search | 57.95 s | 56.67 s | 73.66 s | 71.49 s |
| First search sample standard deviation | 1.37 s | 2.12 s | 4.80 s | 5.63 s |
| Slowest first search | 58.92 s | 58.17 s | 80.57 s | 79.88 s |
| Mean repeat query | 115 ms | 122 ms | 137 ms | 145 ms |
| Mean first search CPU time | 154.77 s | 154.02 s | 158.98 s | 158.35 s |
| Mean first search CPU utilization | 22.3% | 22.7% | 18.0% | 18.5% |
| Mean worker peak working set | 599.4 MiB | 593.3 MiB | 599.5 MiB | 594.2 MiB |
| Mean sampled peak private commit | 364.6 MiB | 335.4 MiB | 359.9 MiB | 335.3 MiB |
| Mean private commit five seconds after release | 22.3 MiB | 22.1 MiB | 22.0 MiB | 21.6 MiB |

| Tasks | Build | Startup (s) | Recognition (s) | First search (s) | First search CPU (s) |
| ---: | :---: | ---: | ---: | ---: | ---: |
| 8 | A | 2.349 | 55.54 | 58.92 | 155.56 |
| 8 | B | 2.102 | 52.06 | 55.17 | 153.64 |
| 8 | B | 2.199 | 54.98 | 58.17 | 154.41 |
| 8 | A | 1.998 | 54.00 | 56.97 | 153.98 |
| 10 | B | 2.985 | 65.17 | 69.27 | 157.50 |
| 10 | A | 3.441 | 66.58 | 71.08 | 163.61 |
| 10 | A | 2.588 | 66.21 | 69.86 | 158.47 |
| 10 | B | 2.828 | 75.81 | 79.88 | 157.73 |
| 10 | A | 4.407 | 74.49 | 80.57 | 157.13 |
| 10 | B | 3.376 | 64.52 | 69.01 | 159.03 |
| 10 | B | 2.680 | 63.97 | 67.79 | 159.14 |
| 10 | A | 3.644 | 68.27 | 73.13 | 156.72 |

During full searches, the new loader reduced startup time variation and startup CPU utilization under both workloads. The text graph took longer than the tokenizer in every updated run. The graph and tokenizer load in parallel. On these runs, graph setup is the main remaining cost after verification.

The first four ten-task searches averaged 70.47 s on A and 74.58 s on B. The next four averaged 76.85 s on A and 68.40 s on B. The slowest runs on both builds spent over 74 s on recognition alone. Across the two workloads mean first search improved by 1.28 s and 2.17 s, but the sample standard deviation of whole-search time increased and warm queries averaged 7–8 ms longer. The data support a startup improvement. They give limited evidence about how consistently recognition or later searches will finish.

CPU seconds per first search decreased slightly while the average percentage of CPU in use during those shorter searches rose by about 0.4–0.5 percentage points. Peak working set for the full process decreased by 5–6 MiB because image recognition still determines the overall peak. Sampled peak private commit fell by 25–29 MiB. The prior thread, scheduling and allocator settings remain in effect.

### Validation

The concrete and generic loaders matched on the full token-to-ID vocabulary. Eight generated strings with and without special tokens gave identical token IDs, token text, offsets, special token masks and decoded output. Cases included whitespace, combining characters, multilingual text, emoji and special tokens. A small fixture checks merges and rejection of an unexpected model type.

The shared library passed 19 unit and admission tests, all four interruption and reuse cases and the DirectML placement and CPU fallback check. Four Open Photo host tests and 18 Offline tests passed. All eight generated images in each full search were compared with their pinned reference vectors.

The largest absolute difference in the desktop runs was 1.20 × 10⁻⁷ or less at a tolerance of 10⁻⁵. Open Photo also cancelled a generated query and image, then reused the session successfully. Offline passed the separate desktop ranking test and released the model after 2.19 s using the short idle timeout before reopening it.

In a separate cancellation check with four external and four internal background tasks, the graph stopped in 7.0 ms and the replacement reached vision in 407 ms. In another test seven real interruptions took 6.3–21.6 ms and replacement vision began in 309–364 ms. The cancellation and reuse tests are functional checks. They are excluded from the performance tables.

Source preparation, Rust formatting, warnings-denied Clippy, the locked native launcher release build and both benchmark reader tests passed. These checks used local generated inputs. Other hardware and installed application acceptance remain open.

## December 20, 2026 · CPU vision scheduling under heavy load

Offline `a6512fdfab4c831fbee68ce027727ef559cb0dbf` uses shared library 0.1.15 at `f41e88bbb6ffdd07ae9e72590a691ca5838db744`. See Offline `docs/NATIVE_PHOTO_ADAPTER.md` for the sampling procedure and reproduction commands.

Keep the existing CPU scheduling policy. Across 16 fresh CPU searches on one PC, larger vision work blocks reduced mean first-search time from 77.37 to 72.51 s with eight competing tasks and from 85.18 to 83.80 s with ten. First-search sample standard deviation rose from 4.88 to 8.93 s and from 0.77 to 5.24 s respectively. Average CPU utilization rose slightly and mean peak working set stayed near 600 MiB. Offline exposes the alternative only in tests. Cross-device and installed checks remain open.

### Scheduling a CPU search

The comparison uses shared library 0.1.15 at Open Photo `f41e88bbb6ffdd07ae9e72590a691ca5838db744`. It tests the size of the work assignments in the four-thread CPU vision pool. The baseline uses ONNX Runtime's dynamic block base of four. The candidate uses two. This gives each thread more work per assignment while the runtime can still make the final assignments smaller. The aim was to reduce time spent sharing out work when other programs compete for CPU.

Text keeps three threads and base four on this policy. Neither version changes thread priority, processor affinity, idle spinning, model verification, graph contents, precision, patch count, cache limits or the CPU allocator. The one- and two-thread policies, Open Photo defaults, DirectML diagnostics including fallback, and the per-image arena experiment retain their existing scheduling. No models or output vectors are saved by the comparison.

### Screening

Initial probes used a separate copy of the local shared package with the pinned bundle and generated RGB inputs. Only the probe process tried processor placement hints, restricted sets of processors or brief spinning. We left those settings out of both launchers. Under ten competing tasks, the small processor-placement trials took 8.76–12.73 s per image versus 8.02 s in the control. Brief waits before sleeping took 8.22–8.63 s and slightly more CPU time. In another trial with eight tasks, parallel execution of independent graph operations used 25.98 CPU-seconds per image versus 19.31 in the control.

A further ten-task screen repeated patch counts across four generated shapes. Skipping memory patterns on both graphs lowered mean time but increased CPU use. Larger vision blocks gave recognition times of 8.56, 8.67, 9.10 and 8.59 s with about 2.27 active processors versus 2.28 in the control. These probes shared a process and selected the candidate. Only the fresh processes below measure first searches.

### Eight freshly started tasks

These are worker measurements on one Ryzen 5 5600G Windows PC with 12 logical processors. Each of the 16 fresh processes searched the same eight distinct generated images, then ran seven repeat queries. The sampler started new competing tasks before each process. Other programs were active on the PC. The trials used one release executable, the same automatic four-thread policy and the same pinned model. A is the existing policy. B is the larger-block candidate. Compare runs only within a given workload. Four starts per setting give limited evidence about the slowest searches.

| Four starts per policy | A · Base 4 | B · Base 2 |
| --- | ---: | ---: |
| Mean recognition | 66.70 s | 64.99 s |
| Recognition sample standard deviation | 11.37 s | 9.88 s |
| Slowest recognition | 77.18 s | 73.86 s |
| Pooled standard deviation for the same photo | 1.514 s | 1.668 s |
| Mean first search | 77.37 s | 72.51 s |
| First-search sample standard deviation | 4.88 s | 8.93 s |
| Median first search | 75.64 s | 76.16 s |
| Slowest first search | 84.44 s | 78.45 s |
| Mean model load | 9.40 s | 6.31 s |
| Mean verification and admission | 6.87 s | 3.53 s |
| Verification and admission sample standard deviation | 9.49 s | 2.28 s |
| Mean remaining model setup | 2.53 s | 2.78 s |
| Mean repeat query | 143 ms | 128 ms |
| Mean recognition CPU time | 152.75 s | 151.04 s |
| Mean recognition CPU use | 19.5% | 19.7% |
| Mean first-search CPU time | 157.82 s | 156.18 s |
| Mean first-search CPU use | 17.1% | 18.2% |
| Mean peak working set | 598.2 MiB | 597.2 MiB |
| Mean sampled peak private commit | 367.2 MiB | 371.1 MiB |
| Mean private commit after warm searches | 117.8 MiB | 116.4 MiB |
| Mean private commit five seconds after release | 22.0 MiB | 22.5 MiB |

| Run | Policy | Verification (s) | Recognition (s) | First search (s) | Recognition CPU (s) | Peak working set (MiB) | Peak sampled private commit (MiB) |
| ---: | :---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | A | 21.10 | 50.69 | 74.55 | 150.05 | 599.1 | 354.9 |
| 2 | B | 5.85 | 50.84 | 59.26 | 148.41 | 599.2 | 366.4 |
| 3 | B | 0.53 | 73.86 | 78.45 | 151.05 | 595.5 | 377.6 |
| 4 | A | 2.52 | 77.18 | 84.44 | 152.47 | 599.3 | 380.9 |
| 5 | B | 3.16 | 67.68 | 75.27 | 152.95 | 599.7 | 379.3 |
| 6 | A | 1.66 | 71.25 | 76.72 | 152.59 | 598.8 | 367.9 |
| 7 | A | 2.20 | 67.66 | 73.76 | 155.88 | 595.4 | 365.2 |
| 8 | B | 4.57 | 67.57 | 77.05 | 151.73 | 594.5 | 361.1 |

Under eight background tasks, recognition varied less in total and more for a given photo. The whole first search varied more. The candidate's mean first search was 4.86 s faster, yet its median was 0.52 s slower. Verification and initial admission took 21.10 s on the first control start and 5.85 s on the next candidate start, while recognition took 50.69 and 50.84 s. Across all four starts per setting, a 3.34 s difference in mean time before the environment checkpoint accounts for most of the mean first-search gap. That checkpoint precedes configuration of the vision pool. The scheduling change cannot explain this part of the difference. All runs remain in the table.

### Ten freshly started tasks

| Four starts per policy | A · Base 4 | B · Base 2 |
| --- | ---: | ---: |
| Mean recognition | 78.31 s | 76.52 s |
| Recognition sample standard deviation | 1.17 s | 4.72 s |
| Slowest recognition | 79.74 s | 83.32 s |
| Pooled standard deviation for the same photo | 0.861 s | 0.918 s |
| Mean first search | 85.18 s | 83.80 s |
| First-search sample standard deviation | 0.77 s | 5.24 s |
| Median first search | 85.01 s | 82.76 s |
| Slowest first search | 86.24 s | 90.91 s |
| Mean model load | 5.30 s | 5.75 s |
| Mean verification and admission | 0.56 s | 0.75 s |
| Verification and admission sample standard deviation | 0.06 s | 0.23 s |
| Mean remaining model setup | 4.75 s | 5.00 s |
| Mean repeat query | 157 ms | 157 ms |
| Mean recognition CPU time | 153.67 s | 155.16 s |
| Mean recognition CPU use | 16.4% | 16.9% |
| Mean first-search CPU time | 158.80 s | 160.32 s |
| Mean first-search CPU use | 15.5% | 16.0% |
| Mean peak working set | 599.5 MiB | 599.7 MiB |
| Mean sampled peak private commit | 372.2 MiB | 360.5 MiB |
| Mean private commit after warm searches | 120.2 MiB | 118.1 MiB |
| Mean private commit five seconds after release | 22.1 MiB | 22.1 MiB |

| Run | Policy | Verification (s) | Recognition (s) | First search (s) | Recognition CPU (s) | Peak working set (MiB) | Peak sampled private commit (MiB) |
| ---: | :---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | B | 0.96 | 75.39 | 84.21 | 150.17 | 599.1 | 353.8 |
| 2 | A | 0.60 | 78.59 | 84.47 | 148.42 | 599.0 | 367.7 |
| 3 | A | 0.59 | 77.96 | 86.24 | 158.92 | 599.5 | 369.3 |
| 4 | B | 0.55 | 72.44 | 78.74 | 153.27 | 599.0 | 368.0 |
| 5 | A | 0.48 | 79.74 | 84.80 | 157.31 | 599.5 | 379.0 |
| 6 | B | 0.55 | 74.94 | 81.32 | 157.17 | 601.3 | 355.5 |
| 7 | B | 0.93 | 83.32 | 90.91 | 160.05 | 599.3 | 364.9 |
| 8 | A | 0.54 | 76.94 | 85.23 | 150.02 | 600.1 | 372.7 |

Under ten competing tasks, larger work blocks reduced the mean by 1.38 s, but the slowest first search took 90.91 s against 86.24 s for the control. Recognition varied more both across whole batches and for the same photo. Mean first-search CPU use rose by 0.5 percentage points. The 11.7 MiB decrease in sampled peak private commit did not repeat at eight tasks. These runs give no consistent reason to change the default. Future comparisons should retain the load checkpoints, use fresh processes in alternating order and check for both unusually slow model verification and unusually slow image recognition.

### Validation

Shared checks passed for 18 unit and admission tests, the four interruption and reuse policies, and the seven generated image shapes. The maximum CPU difference from the reference with larger blocks was 1.31 × 10⁻⁶ at a tolerance of 10⁻⁵. DirectML placement and CPU fallback passed with differences within 4.93 × 10⁻⁶. Four Open Photo host tests and 18 standard Offline tests passed.

With the larger blocks and four background hashers inside the test plus four external hashers, cancellation returned within 31 µs. The graph stopped in 23.6 ms and replacement vision began in 489 ms. The switch to another archive took 340 ms to start vision. The 343 status polls had a 95th percentile of 20.6 µs. These numbers describe one separate stress check. Its internal hashers contribute to process counters, so the tables exclude it.

The restart test now starts the worker with a complete desktop search on another photo. Its previous standalone query created a warm session before the desktop policy could be selected. The test still drops the completed ticket during the replacement, verifies a single load and checks the exact encode count. All seven restarts passed on the existing policy and with the larger blocks. The larger-block run interrupted six vision searches and one final image-text calculation in 2.7–44.2 ms, with replacement vision starting in 306–377 ms. Separate checks passed for all eight desktop rankings and a release after 2.13 s with a two-second test timeout, followed by a successful reload. The production idle timeout remains five minutes.

The locked release build, pinned source preparation, Rust formatting and Clippy passed. The benchmark reader passed the synthetic statistics test and both groups of real logs. It rejects inconsistent timings, mismatched photos, mixed overrides within a group and unequal background workloads. It reports missing verification checkpoints as unavailable for older logs.

## December 20, 2026 · First CPU search timing variation

Offline `5c53200e50b18ff379146e98a630ccf7340a5cbf` uses shared library 0.1.14 at `3ad19dfbca16c4b9b01499109ba67be7619e075c`. See Offline `docs/NATIVE_PHOTO_ADAPTER.md` for the timings, scripts and reproduction steps.

**Keep the existing CPU allocation policy.** The experiment cut recognition CPU time by 2.9% across four fresh starts per build under eight competing tasks. Its elapsed times varied more. The standard deviation of recognition rose from 2.10 to 4.79 s. The same photos also varied more between runs. Mean CPU utilization and peak memory rose slightly. The prototype stays behind a test switch in Offline. Neither launcher enables it.

### What changed

The optional desktop worker uses the runtime's CPU arena for one vision call at a time on the existing four-thread policy. The arena lets operators reuse temporary memory. Each call asks the runtime to release unused regions when the graph returns. Its output uses a separate allocation of 512 floats per soft token. This keeps a small result from holding a whole region open during that release. Memory patterns are off for this graph because patch counts vary.

Each feed-forward layer now processes nine groups of rows on this path. One soft token represents nine real patches, so the groups are equal even for unusual aspect ratios. At 2,394 patches, a 3,072-channel output occupies 3.12 MiB per group instead of 9.35 MiB. Every attention query still sees all keys. Decoded weight matrices are shared across the groups. The library checks the original graph, the streamed graph and the exact transformed bytes with separate hashes. No model files, saved vectors or index keys change.

The new policy applies when a foreground desktop batch creates a CPU session with streamed weights, unpadded input and four threads. Automatic selection still requires mains power, energy saver off and at least 12 logical processors. Warm sessions keep their original configuration. Background loads, smaller thread counts, the text graph, explicit test policies, DirectML probes and Open Photo defaults retain their prior allocation behavior. The worker keeps its normal priority and sleeping thread pools.

Text and vision can require different runtime options. Each request prepares both cancellation handles before publication. Stop signals both, including a graph that has yet to start. A replacement gets fresh handles. Archive admission, post-inference checks, the eight-image cache and the five-minute idle timeout stay in place.

### Eight fresh competitors

| Across four starts per build | A · 0.1.12 | B · 0.1.14 |
| --- | ---: | ---: |
| Mean recognition | 53.59 s | 52.01 s |
| Recognition sample standard deviation | 2.10 s | 4.79 s |
| Slowest recognition | 55.23 s | 56.59 s |
| Pooled standard deviation for the same photo | 0.580 s | 0.816 s |
| Mean first search | 57.00 s | 55.16 s |
| First-search sample standard deviation | 2.09 s | 4.89 s |
| Median first search | 57.86 s | 56.17 s |
| Mean model load | 2.33 s | 2.13 s |
| Mean repeat query | 111 ms | 119 ms |
| Mean recognition CPU time | 149.90 s | 145.55 s |
| Mean recognition CPU use | 23.3% | 23.5% |
| Mean first-search CPU time | 154.58 s | 150.36 s |
| Mean first-search CPU use | 22.6% | 22.8% |
| Mean peak working set | 598.7 MiB | 602.0 MiB |
| Mean sampled peak private commit | 355.4 MiB | 369.3 MiB |
| Mean private commit after warm searches | 120.1 MiB | 129.7 MiB |
| Mean private commit five seconds after release | 22.2 MiB | 21.6 MiB |

| Run | Build | Recognition (s) | First search (s) | Recognition CPU (s) | Peak working set (MiB) | Peak sampled private commit (MiB) |
| ---: | :---: | ---: | ---: | ---: | ---: | ---: |
| 1 | A | 54.53 | 57.84 | 148.92 | 596.3 | 354.9 |
| 2 | B | 45.26 | 48.33 | 144.14 | 601.3 | 367.8 |
| 3 | B | 52.90 | 55.91 | 144.84 | 602.1 | 387.6 |
| 4 | A | 54.08 | 57.89 | 149.48 | 599.8 | 341.5 |
| 5 | B | 53.28 | 56.43 | 146.78 | 602.9 | 370.8 |
| 6 | A | 55.23 | 58.38 | 150.67 | 598.5 | 356.7 |
| 7 | A | 50.53 | 53.88 | 150.50 | 600.3 | 368.6 |
| 8 | B | 56.59 | 59.95 | 146.42 | 601.8 | 350.9 |

A single fast run contributes to the candidate's lower mean and wider range. The measured worst case also increased. Four starts per version on one PC cannot predict the slowest searches on other machines. The first diagnostic search on this machine, outside this series, took 91.89 s with 82.49 s spent on recognition. CPU availability changed during development, so that observation is excluded from the paired comparison.

A local copy of the sampler recorded time, working set and private commit with each sample for both builds. Within the 15–35 s window after process start, away from startup and the last 25 MP image, the average of the four sampled private peaks fell from 339.5 to 265.4 MiB. Sampled working set peaks in this window fell from 598.7 to 571.4 MiB. This exploratory interval explains where scratch reuse helps. The full-process figures in the table include loading, host work, decoding, warm queries and teardown.

### Ten fresh competitors

Four additional fresh processes used the same final 0.1.14 test executable, with per-image reuse on, off, off and on. All four started ten new hash tasks. Default recognition took 64.00 and 64.06 s. Per-image reuse took 63.44 and 59.93 s. The mean first search fell from 68.19 to 65.56 s and recognition CPU time from 155.25 to 148.09 s. Mean recognition utilization went from 20.2% to 20.0%. Mean peak working set rose from 599.4 to 602.0 MiB and sampled peak private commit from 348.8 to 367.6 MiB. The pooled standard deviation for an individual photo increased from 0.224 to 0.611 s. This two-start check per policy showed a CPU-time saving and no evidence of steadier timing.

### Verification

The seven CPU image shapes stayed within 1.31 × 10⁻⁶ of the reference. The eight-photo ZIP and query differences stayed within 1.20 × 10⁻⁷. DirectML placement, invalid-adapter CPU fallback and cancellation before retry passed. The largest DirectML difference was 4.93 × 10⁻⁶. All comparisons kept the 10⁻⁵ tolerance.

The shared interruption test now uses one runtime environment per process. The short warm query could finish before the 50 ms delayed stop. The test uses a longer generated query for the interruption only and still requires a runtime termination error and successful reuse. It passed in all three policies.

In the candidate build, with four hash tasks inside the test process and four outside, cancel returned within 18.2 µs. The graph stopped after 33.4 ms, replacement vision began after 502 ms and closure released the session in 468 ms. In a separate seven-restart test, interruption took 5.3–41.3 ms and replacement vision began after 285–480 ms. Ranking and idle reopen checks passed. In 129 searches without added contention, process memory matched at all four warm block boundaries. After 300.36 s idle, private commit fell from 129.3 to 21.4 MiB and stayed there five seconds later.

Passed 17 shared tests, four Open Photo host tests, 18 Offline tests, the extra checks above, formatting, lint with warnings denied and the locked CPU launcher build. The log reader reproduced known sample variances and rejected six mismatched or incomplete cases. Installed responsiveness, other hardware, aggregate budgets and release checks remain open.

## December 20, 2026 · CPU startup with new background tasks

Offline `bf0485211ef6eb5b530106fbdaf9488bd475af2a` uses this revision. Reproduction steps are in Offline `docs/NATIVE_PHOTO_ADAPTER.md`.

The optional Offline worker uses private engine 0.1.12 at Open Photo `6901249abcb79b2908fafc3fff0e621aba09302e`. The comparison worker uses 0.1.11 at Offline `12f5d96501e7bbc985b92e7a6fd2faf8569e9522`. The control build adds only startup timing to the test harness.

### Startup and CPU work

When a desktop search starts a new session on a host already eligible for four inference threads, the worker opts into concurrent CPU setup. The power policy still requires mains power without energy saver and at least 12 logical processors. The engine verifies all ten pinned files and initializes the host environment before setup. The original 64 KiB reads and cancellation callbacks are unchanged.

On the calling thread, the worker checks admission to the text, vision and tokenizer stages before starting any of them. At most two temporary helpers prepare the text and vision graphs while the caller constructs the tokenizer. If a helper cannot start, the caller does its work. Both helpers are joined before returning a result or error. The caller rechecks cancellation and the archive source before accepting a successful load. A cancellation during native construction still waits for the in-flight setup to finish. Smaller thread budgets, background jobs, Open Photo defaults and DirectML probes retain sequential setup. Test logs now report cumulative load checkpoints. Component timings can overlap.

With streamed Q8 weights on x86-64, the engine detects AVX2 at runtime and lets the compiler vectorize the same 32-value block calculation. Other hosts use the portable code. Both produce the same float32 results for the tested blocks. The helpers exit after startup. The worker saves no new weights or search results. Inference thread limits, scheduling priority, image resolution and the previous three groups of feed-forward rows are unchanged.

### Diagnostic observations

Early runs on this busy PC took 113 and 117 s. In one, bundle verification took 16.8 s of 26.9 s startup. Concurrent builds and the changing system load made these unsuitable controls. The matched runs began after the local builds and other test jobs for this checkpoint ended. Separate tests confirmed that verification elapsed time varied much more than its CPU time. Larger reads of 256 KiB and 1 MiB did not show consistent savings. The worker retains the original checks and read size.

An isolated trial with three starts per mode and the same 256 KiB experimental buffer averaged 9.53 s sequentially and 4.75 s with overlapping setup. Both used about four CPU-seconds per start. Another four-process trial with two synthetic images per process put the maximum startup working set at 389 MiB sequentially and 390 MiB with overlapping setup. The paired calculation test gave identical output vectors in the portable and vectorized trials. The worker comparison below uses the normal read size and no profiler.

### Eight matched first searches

Four fresh CPU-only worker processes ran per build on December 20 on one Windows PC with a Ryzen 5 5600G and 12 logical processors. The first set ran previous, updated, updated, previous. The second reversed that order. Each process handled the same eight distinct generated images including a 25 MP JPEG, followed by seven more queries. Each invocation of the Windows sampler created eight new SHA-256 tasks outside the search process, each with a 1 MiB buffer. Existing machine activity varied substantially. Compare the builds within this series, separately from the December 17 timings.

| Mean unless marked | Previous | Updated |
| --- | ---: | ---: |
| Model load including verification | 10.89 s | 6.55 s |
| Median model load | 10.87 s | 4.87 s |
| Verification and initial checks | 1.73 s | 2.66 s |
| Remaining runtime and model setup | 9.17 s | 3.89 s |
| First search | 92.49 s | 90.35 s |
| Median first search | 91.44 s | 91.23 s |
| First search CPU time | 162.41 s | 160.52 s |
| Active processors during first search | 1.76 | 1.79 |
| Active processors during recognition | 1.97 | 1.90 |
| Repeat search mean / median | 294 / 285 ms | 172 / 168 ms |
| Peak process working set | 596.5 MiB | 599.7 MiB |
| Sampled peak private commit | 368.9 MiB | 367.6 MiB |
| Private commit after warm searches | 115.6 MiB | 117.6 MiB |
| Private commit five seconds after release | 22.6 MiB | 22.2 MiB |

The previous first searches took 98.92, 88.15, 89.38 and 93.50 s. The updated ones took 99.56, 91.05, 91.42 and 79.37 s. Model load ranged from 8.48 to 13.37 s before and 3.51 to 12.94 s after. The slowest updated load spent 8.48 s reaching the environment checkpoint. Recognition includes vision and the final image calculation. It averaged 79.89 s before and 82.07 s after, absorbing part of the startup savings. The first set was slower overall with the update and the second faster. A 2.3% lower first-search mean with nearly equal medians does not establish a consistent speedup. The 40% reduction in mean load time and 42% reduction across 28 repeat queries per build were larger.

Active processors are process CPU seconds divided by elapsed seconds for the specified work, averaged across the four runs. First-search CPU use went from about 14.7% to 14.9% of machine capacity, while recognition went from 16.4% to 15.9%. Peak working set rose 3.2 MiB. Total first-search CPU time and sampled peak private memory were slightly lower. All query and image differences remained within 1.20 × 10⁻⁷ of the reference.

### Correctness and cancellation

All seven CPU image shapes matched the reference within 1.31 × 10⁻⁶. DirectML stayed within 4.93 × 10⁻⁶ and invalid-adapter fallback within 3.26 × 10⁻⁷. All stayed below the original 10⁻⁵ limit. Query and image calculations remained reusable after interruption.

With four competing tasks in the cancellation test process and four outside it, cancel returned in at most 23 µs, the interrupted graph stopped in 21 ms and replacement vision started in 617 ms. Closing the archive released the session in 416 ms. Another seven same-archive restarts interrupted in 3.4–56.4 ms, with replacement vision after 340–579 ms. Distinct ranking and idle close/reopen checks passed. These are worker timings, excluding the installed UI.

In the separate 129-search CPU run the first search finished in 58.34 s without added synthetic contention. Over four blocks of 32 repeats, working set and private commit varied by less than 0.11 MiB at block boundaries. The worker released the model after 300.34 s. Private commit was 22.1 MiB at release and five seconds later. The working set at that point was 14.2 MiB, which also depends on Windows paging.

Local verification passed for 16 shared package tests, CPU parity, GPU placement and fallback, interruption and reuse, 4 Open Photo host tests, 18 standard Offline tests, the targeted archive checks above, formatting, release lint and the locked CPU launcher build. Tests used generated images on one PC. Timing consistency on other hardware, installed responsiveness and release validation remain open.

## December 17, 2026 · CPU-only photo recognition under load

Offline `12f5d96501e7bbc985b92e7a6fd2faf8569e9522` uses this revision. Reproduction steps are in Offline `docs/NATIVE_PHOTO_ADAPTER.md`.

Offline uses private library 0.1.11 at Open Photo `73c551b8ccdc05dbb40032ee1bafd1a5d8917406`. The control is Offline `f05f8f418bd06f9ca3f3e19e144f3f3b49cad454` with library 0.1.10. Both keep all original image patches and the same 512-value embedding space. The model files, bundle verification, archive admission, priority, thread limits and idle policy are unchanged.

### How the CPU worker saves memory

A local trace showed a large part of the working set in temporary tensors. The new path processes the independent feed-forward rows of each vision layer in three groups. It decodes each matrix once and reuses it across the groups. The largest intermediate previously held 3,072 floats per patch for the entire image. At 2,394 patches that is 28.05 MiB for one array, now 9.35 MiB per group.

Each query still attends to the full image. The host supplies the original patch positions and the library verifies that every retained position is valid and all removed positions are padding. The padding mask is therefore zero for all keys. The CPU graph drops the four redundant channels per head and combines the rotary position gather, two multiplications and addition into a single pass. All 12 attention heads and the scale are preserved.

These changes require both unpadded input and the CPU streamed vision option. The new graph is built in memory and checked against a third SHA-256 after the original and streamed graphs pass their checks. It also applies to CPU fallback. DirectML vision, padded inputs and Open Photo defaults are unchanged.

### Six competing CPU tasks

Four fresh release test processes ran in previous, updated, updated, previous order on a 12-logical-processor Ryzen 5 5600G Windows PC. Six dedicated threads outside the search process each hashed 1 MiB buffers with SHA-256. Every search worker verified the same bundle and processed eight distinct generated photos including a 25 MP JPEG, followed by seven more queries on the same archive. Each process ran its normal CPU thread policy without profiling or an accelerator. The same file name was used in separate directories.

| Mean | Previous | Updated |
| --- | ---: | ---: |
| Both first searches | 51.41, 52.52 s | 48.74, 49.79 s |
| First search | 51.97 s | 49.26 s |
| First search CPU time | 155.23 s | 146.54 s |
| Vision elapsed per photo | 5.25 s | 4.88 s |
| CPU time per photo including final calculation | 18.89 s | 17.77 s |
| Active processors during vision | 3.31 | 3.35 |
| Active processors during both recognition stages | 3.19 | 3.21 |
| Active processors during first search | 2.99 | 2.98 |
| Repeat search mean / median | 184 / 184 ms | 173 / 182 ms |
| Peak working set | 652 MiB | 592 MiB |
| Working set after warm searches | 451 MiB | 451 MiB |
| Private commit after warm searches | 115.4 MiB | 115.8 MiB |
| Working set five seconds after release | 39.9 MiB | 40.1 MiB |
| Private commit five seconds after release | 22.3 MiB | 22.4 MiB |

For each process, active processors equal process CPU seconds divided by elapsed seconds across the same stages. All query and image results stayed within 1.20 × 10⁻⁷ of the reference. The first search was 5% faster and recognition used 6% fewer CPU-seconds per photo. Concurrent CPU use was nearly unchanged as the work finished sooner.

### Eight competing CPU tasks

Keeping eight dedicated hashing threads running across a control and an updated process gave first searches of 63.26 and 60.18 s. The mean repeat was 204 and 173 ms. Both used the equivalent of 2.82 logical processors across recognition. First-search CPU time went from 163.69 to 156.50 s. Peak working set went from 654 to 598 MiB.

The measurement script instead started eight fresh hashing tasks in PowerShell runspaces for every process. The first four runs were updated, previous, previous, updated. A second set reversed the order. The second set began after an independent endurance process had finished its searches and entered the idle period. In the first set the mean first search slowed from 58.72 to 65.40 s. In the second it improved from 55.18 to 54.38 s. The table includes all eight runs.

| Mean unless marked | Previous | Updated |
| --- | ---: | ---: |
| First search | 56.95 s | 59.89 s |
| First search CPU time | 161.77 s | 155.40 s |
| CPU time per photo including final calculation | 19.66 s | 18.88 s |
| Active processors during vision | 3.15 | 2.88 |
| Active processors during both recognition stages | 3.04 | 2.78 |
| Active processors during first search | 2.84 | 2.62 |
| Repeat search mean / median | 185 / 183 ms | 204 / 187 ms |
| Peak working set | 652 MiB | 597 MiB |
| Sampled peak private commit | 467 MiB | 348 MiB |
| Private commit after warm searches | 117.4 MiB | 118.3 MiB |
| Private commit five seconds after release | 22.6 MiB | 22.3 MiB |

Across both sets, recognition utilization dropped from 25.3% to 23.2% of this PC's logical processor capacity, a relative decrease of 8.4%. Peak working set fell 8.5% and sampled peak private commit fell 25%. The full first search averaged 5.2% longer. All vectors stayed within 1.20 × 10⁻⁷. Small samples, scheduling variation and other activity on one PC limit comparisons across series. The tests show consistent savings in peak working set and CPU time. They do not establish that the new path maintains latency under every heavy workload.

### Correctness and alternatives

All seven generated CPU shapes, including 1×72 and 280×1, matched the original padded reference within 1.31 × 10⁻⁶. The DirectML diagnostic stayed within 4.93 × 10⁻⁶ and the invalid-adapter CPU fallback was within 3.26 × 10⁻⁷. The existing acceptance limit is 10⁻⁵. The differences mean the new calculation is not bit-identical. The streamed session accepted new work after interruption at query, vision and final calculation stages.

A separate synthetic test with six competing tasks compared three and two threads for the final image calculation while keeping four for vision. Two threads reduced active processors for that stage from 2.16 to 1.70 but increased its mean elapsed time from 0.72 s to 0.93 s. The combined stages averaged 5.76 s with three threads and 6.10 s with two. Using nine groups across the feed-forward stage instead of three also took longer in the small trial. We kept the three groups and existing thread counts.

An isolated screen on two generated images under eight competing threads also tried two groups and more aggressive dynamic scheduling. With two groups, vision used 3.37 logical processors on average versus 3.17 for three, and each temporary row group was larger. Changing the dynamic block base from four to eight added CPU time to the three-group case. These are exploratory measurements, separate from the matched worker tests.

### Cancellation, lifetime and validation

In the CPU cancellation test, four hashing tasks ran inside the test process and four ran externally. The longest cancel call took 41 µs. The graph stopped 6.2 ms after the request and the replacement reached vision in 447 ms. After switching archives, new vision started in 333 ms. Closing the archive released the session in 370 ms. A separate seven-restart CPU test without added load recorded 3.7–14.4 ms to interruption and 325–346 ms to the next vision stage. Distinct rankings and releasing and reopening the same source passed.

The sustained CPU test ran 129 searches without added contention during the queries. The first search took 33.56 s and the four blocks of 32 warm queries had medians of 122, 102, 102 and 122 ms. At each checkpoint private commit was 116.8 MiB and the working set varied by only 4 KiB. The model released after 300.24 s. Private commit settled at 22.7 MiB and the working set at 40.5 MiB, unchanged through the five-second sample.

Local checks passed for 13 shared package tests, seven CPU shapes, DirectML placement and fallback, streamed interruption, four Open Photo host tests, 18 standard Offline tests, the focused synthetic archive tests above, formatting, locked native lint and the CPU launcher release build. The sampler arithmetic also passed an unequal-duration example with unrelated query work excluded. No personal archives, installed UI or release validation were involved.

## December 17, 2026 · Lower CPU use during search

Offline `f05f8f418bd06f9ca3f3e19e144f3f3b49cad454` uses this revision. Reproduction steps are in Offline `docs/NATIVE_PHOTO_ADAPTER.md`.

The optional Offline worker uses private library 0.1.10 at Open Photo `047232507409b1a68f9571010cbd45ee5c6b188a`. The earlier worker `300bf575646fb75aa750e121f0c55436f2db4719` keeps the same scheduling policy and serves as the control. Open Photo itself still uses its existing defaults. Normal searches in both applications use CPU recognition. DirectML remains a Windows test option.

A previous CPU trace showed the text model spending most of its time in quantized matrix multiplication. That graph runs on every query and again after each new photo, including GPU-assisted searches. The new option changes 146 projections in the text graph. Each group of 32 unsigned bytes has its own scale and zero point. A session-local CPU operator computes `(byte - zero) * scale` directly into a float32 matrix. The runtime then multiplies the activation by the transposed matrix. Making the activation a dependency prevents the runtime from expanding all weights in advance. There is no cache of unpacked model weights or queries.

The verified source graph and resulting in-memory graph each have an exact SHA-256 check. The bundle, weight files, image preprocessing, archive access, index keys, thread counts, priority and idle release policy are unchanged. In the seven-shape DirectML trace, all 1,168 projection decodes ran on CPU. The query matched the original results exactly. The largest image deviation with GPU vision was 4.93 × 10⁻⁶ within the 10⁻⁵ limit. Invalid-adapter fallback matched CPU exactly. The isolated library test also interrupted queries, vision and the final image graph and reused the session.

An alternative using a separate scale for each row produced matching results but raised the process peak working set from 579 to 1,090 MiB in an exploratory multi-session run. The activation-dependent version kept the high-water mark near 583 MiB in the same experiment. We rejected the high-memory version.

The CPU-only vision graph uses the same decoding method for 113 projections. DirectML vision is unchanged. In an isolated vision trial under six competing tasks, four baseline calls averaged 5.33 s and 18.71 CPU-seconds versus 5.04 s and 17.55 CPU-seconds with the change. Without added contention the averages were 4.79 and 4.51 s. The two synthetic shapes produced identical normalized vectors. The CPU and GPU paths use the same updated query and final image calculation. With the final library, all seven CPU image shapes matched the original model exactly.

### GPU-assisted search under heavy CPU load

The first eight GPU runs compared the control with private library 0.1.9 at `8eaf0c2bb80ec14939a4f65553a12306273cdc33`. The subsequent CPU-only vision change leaves these GPU-assisted calculations unchanged. The two optimized test binaries used the same name in separate directories. Eight other tasks continuously hashed 1 MiB buffers in the measurement process. A fresh worker loaded the verified model, processed the same eight generated photos up to 25 MP and ran seven more distinct queries. The order was control, updated, updated, control, then updated, control, control, updated. No profiler ran during the comparisons.

| Average unless marked | Previous worker | Streamed text weights |
| --- | ---: | ---: |
| First search | 20.44 s | 17.10 s |
| First search median | 18.20 s | 16.94 s |
| First search CPU time | 25.33 s | 19.49 s |
| Active processors during first search | 1.28 | 1.14 |
| Active processors during recognition | 1.58 | 1.31 |
| CPU time per photo across both graphs | 2.41 s | 1.76 s |
| Active processors during query calculation | 2.41 | 1.43 |
| Mean repeat search | 407 ms | 188 ms |
| CPU time for all eight searches | 31.98 s | 21.25 s |
| Peak process working set | 658 MiB | 657 MiB |
| Sampled dedicated / shared graphics peaks | 573 / 49 MiB | 573 / 49 MiB |
| Private commit after warm queries | 960 MiB | 964 MiB |
| Private commit on release | 287 MiB | 295 MiB |
| Private commit five seconds later | 49.0 MiB | 49.0 MiB |
| Working set five seconds later | 79.1 MiB | 79.0 MiB |

Active processors are process CPU seconds divided by elapsed seconds in the same intervals, averaged across workers. Recognition includes vision and final image processing. The previous checkpoint reported vision alone as recognition. That stage used 0.37 active processors in both builds. CPU utilization fell 17% across the two graphs together and 11% across the first search. First-search CPU time fell 23% and all eight searches used 34% less CPU time. First-search times were 27.99, 17.36, 18.21 and 18.19 s before, then 16.68, 17.19, 18.37 and 16.16 s with the update. A 12.83 s model load raised the first control mean. The median improved 7%. All results were within 7.81 × 10⁻⁷ of the references.

The tests ran on one Windows PC with 12 logical processors and an RTX 3060. Memory categories overlap. The graphics sampler waits 100 ms between observations and can miss short peaks.

### Confirmation on the final library

A second comparison on 0.1.10 used control, updated, updated, control under eight competing tasks. The two first searches went from 21.42 and 22.91 s to 19.59 and 22.13 s. All vectors remained within 7.81 × 10⁻⁷. These four processes independently reproduced the lower CPU utilization and faster repeat searches.

| Mean | Previous worker | Final worker |
| --- | ---: | ---: |
| First search | 22.16 s | 20.86 s |
| First search CPU time | 26.55 s | 20.19 s |
| Active processors during first search | 1.20 | 0.97 |
| Active processors during recognition | 1.44 | 1.21 |
| Active processors during query calculation | 2.36 | 1.09 |
| Mean repeat search | 461 ms | 235 ms |
| CPU time for all eight searches | 33.93 s | 22.00 s |
| Peak process working set | 664 MiB | 661 MiB |
| Sampled dedicated / shared graphics peaks | 573 / 49 MiB | 573 / 49 MiB |
| Private commit after warm queries | 955 MiB | 967 MiB |
| Private commit on release | 283 MiB | 292 MiB |
| Private commit five seconds later | 48.8 MiB | 48.8 MiB |
| Working set five seconds later | 78.7 MiB | 79.2 MiB |

This works out to 16% lower utilization during recognition and 19% lower utilization during the first search. CPU time for the full batch fell 35%. Private commit was slightly higher when warm and immediately after unloading. Graphics memory, peak working set and retained memory five seconds later were similar. The run-to-run variation in model load time makes the exact change in first search speed uncertain.

### CPU-only launcher under six competing tasks

One trial with only the text change cut repeat queries from 406 to 188 ms but the first search went from 55.72 to 58.08 s. We therefore evaluated the CPU vision change too. The final comparison ran updated, control, control, updated with the same input and a fresh process each time. The first searches took 59.38 and 59.11 s before, 51.45 and 52.60 s after. All results matched the reference to within 5.56 × 10⁻¹⁷.

| Mean | Previous worker | Updated worker |
| --- | ---: | ---: |
| First search | 59.25 s | 52.02 s |
| First search CPU time | 171.01 s | 153.76 s |
| Active processors during first search | 2.89 | 2.96 |
| Active processors during recognition | 3.09 | 3.14 |
| Active processors during query calculation | 2.38 | 1.37 |
| Mean repeat search | 444 ms | 188 ms |
| CPU time for all eight searches | 178.01 s | 155.45 s |
| Peak working set | 632 MiB | 652 MiB |
| Working set after warm queries | 451 MiB | 450 MiB |
| Private commit after warm queries | 115.7 MiB | 115.6 MiB |
| Working set five seconds after release | 40.1 MiB | 40.1 MiB |
| Private commit five seconds after release | 22.3 MiB | 22.4 MiB |

The CPU-only worker finished the first search 12% sooner with 10% less processor time. Query calculation used 42% fewer active processors. During the first search, average CPU utilization rose slightly from 24.05% to 24.63% of machine capacity and the peak working set grew by 20 MiB. Warm and idle memory were similar.

We kept the existing thread limits. A two-thread trial used 1.30 processors on average but took 111.30 s for the first search and peaked at 652 MiB. The public configuration accepts one, two or four threads, so we also used an isolated copy of the vision experiment to compare four, three, three and four threads under six competing tasks. Two generated shapes per session gave identical vectors. The three-thread runs averaged 2.39 active processors and 7.92 s per vision call versus 3.17 and 5.67 s with four. One three-thread session took 26.73 s to load the model. Even the fastest three-thread vision call took longer than every four-thread call in that small sample.

### Interruption and correctness

With four competing SHA-256 tasks in the test process and four outside, the slowest cancel call returned in 31 µs. The in-flight graph ended in 103 ms on CPU and 106 ms on DirectML. The replacement reached vision in 711 and 596 ms respectively. Closing the archive released the session in 467 and 588 ms. A separate GPU test without added contention exercised seven same-archive restarts. Interruption took 1.4–282.3 ms and replacement vision started after 355–649 ms. One stop arrived after vision and interrupted the final calculation. Ranking, release and reopen checks passed.

A separate 129-search GPU run began without added load. The first search took 12.40 s. In four blocks of 32 warm searches the medians were 122, 122, 122 and 142 ms. At every block boundary the working set was 517.5 MiB and private commit was 969.0 MiB. The other stress tests started once this session was idle. The worker released the model after 300.43 s. Private commit fell to 281.8 MiB immediately and 48.6 MiB within three seconds. The working set settled at 78.9 MiB. There was no progressive growth at these checkpoints.

Local validation passed for all ten standard shared library tests, CPU and GPU comparisons, fallback and interruption, four Open Photo host tests, 18 standard Offline adapter tests, the focused archive tests above, locked release lint checks and the CPU launcher build. Both measurement script modes were exercised. In the additional CPU-only script check with six PowerShell background tasks, the child used CPU even with an inherited DirectML setting. Its first search took 58.42 s and its peak working set was 651 MiB. All tests used generated media. Interactive use in the installed app, other devices and release validation remain open.

## December 17, 2026 · Searches under CPU contention

Offline `300bf575646fb75aa750e121f0c55436f2db4719` keeps the shared library at 0.1.8. See the Offline adapter report for reproduction.

The optional Windows photo worker used to lower its own priority at startup. That included the thread driving model load and foreground searches. Explicit desktop batches now retain their inherited priority. Other jobs, including speculative photos, still lower a normally scheduled worker. A guard restores that change at the end of the job, including error paths. A test covers the transition from background to desktop work and preservation of non-default priorities. No work is raised above its inherited priority. The UI thread, runtime pool settings, power policy, archive verification, cache lifetime and model are unchanged.

### Windows measurements

The control is Offline `c57821403310888492a77cc1b8a9e81384c32760`. Both optimized test executables used the same name in separate directories. Each process checked the same eight distinct generated photos including a 25 MP JPEG and seven follow-up queries on a 12-logical-processor Windows PC with an RTX 3060. Timings include model verification. Active processors mean process CPU seconds divided by elapsed seconds. The computer also had other activity, so these are small local samples.

Four fresh processes ran in control, updated, updated, control order with eight hashing tasks outside the worker. These tasks used PowerShell runspaces in the sampler process. The script waits for each task to hash its first 1 MiB and checks that all ran through worker exit. Sampling waits 100 ms between observations and can miss brief peaks.

| GPU-assisted diagnostic | Previous | Updated |
| --- | ---: | ---: |
| Both first searches | 84.48, 87.87 s | 20.56, 18.67 s |
| First search CPU time | 26.02 s | 25.65 s |
| First search active logical processors | 0.30 | 1.31 |
| Recognition active logical processors | 0.17 | 0.37 |
| Repeat search mean / median | 702 / 685 ms | 459 / 442 ms |
| Process peak working set | 656 MiB | 660 MiB |
| Sampled peak dedicated / shared graphics | 573 / 49 MiB | 573 / 49 MiB |
| Working set after five seconds unloaded | 80.1 MiB | 79.7 MiB |
| Private commit after five seconds unloaded | 50.1 MiB | 49.3 MiB |

Both controls stalled. One took 20.78 s to load and 3.71 s per vision call. The other took 68.93 s just to load. The updated loads took 6.60 and 5.22 s. Peak usage and idle memory were similar. All vectors matched the reference within 7.81 × 10⁻⁷. The faster searches used similar total CPU time over a shorter interval, so concurrent CPU utilization increased. Recognition in the new GPU tests averaged about 3.1% of machine capacity. The effect on unrelated interactive work needs installed testing. These four runs do not predict a general speedup factor.

### Other trials

In a preliminary four-process experiment with eight external SHA-256 tasks, the same test executable alternated between the two scheduling policies in updated, control, control, updated order. First searches averaged 28.27 s at lowered priority and 19.82 s at inherited priority. The two policies both consumed about 25.8 CPU-seconds per search. Shorter elapsed time increased average CPU use during those searches from 0.91 to 1.30 active processors. The old policy had a slow repeat series averaging 1.63 s. Separate trials with two inference threads gave mixed results and included searches of 36–47 s at inherited priority. We kept the existing thread counts.

### CPU-only launcher and correctness

With six external SHA-256 tasks, one CPU-only run per build took 55.46 s before and 50.89 s after. Total process CPU time was 165.95 and 165.50 s. Average utilization increased from 2.99 to 3.25 logical processors. Repeat queries averaged 365 ms in both runs. Peak working set was 636 and 631 MiB and private commit at five seconds after release was 22.3 and 22.8 MiB. One pair is insufficient to establish a typical gain. The normal launcher still uses CPU recognition.

With background workers disabled, one GPU-assisted pair took 12.99 s before and 13.48 s after, with repeat means of 284 and 316 ms. Private commit after five seconds was 48.8 and 49.1 MiB. This run showed no unloaded speed advantage.

With four in-process and four external hashing tasks, Stop interrupted CPU recognition in 11.7 ms and GPU-assisted recognition in 11.1 ms. Replacement recognition started after 677 and 700 ms respectively. Switching archives and closing the active source passed. In the separate seven-stop GPU run, timed interruptions ranged from 1 to 242 ms. The late image-text interruption took 7.8 ms. Restart variability remains open. The eight desktop rankings, 18 focused tests, formatting, warnings-denied lint and release launcher build passed. The measurements cover generated data on one PC. Installed behavior and cross-device validation remain open.

## December 17, 2026 · Memory after model unload

Offline `c57821403310888492a77cc1b8a9e81384c32760` keeps the existing Open Photo library at `23362d97520f19d809c693ea1450bd86922b83c4`. Reproduction steps and alternative measurements are in `docs/NATIVE_PHOTO_ADAPTER.md` in Offline.

The previous 295 MiB figure described private commit immediately after the session was released. In a control run with 100 ms observations, commit fell from 298 to 53 MiB about 2.9 seconds later with no intervention. The source stayed connected. The earlier figure overstates longer idle retention on this PC. The time and size of this drop can vary by device.

After a successfully loaded model releases its graphs and tokenizer, the optional Windows adapter now asks the [default process heap to return unused pages](https://learn.microsoft.com/en-us/windows/win32/api/heapapi/nf-heapapi-heapsetinformation) before admitting another model. This is one best-effort request on teardown. The heap is shared with the rest of this process. The change keeps the existing allocator, avoids touching other heaps and leaves the working set limit alone. It adds no wait to the worker. The five-minute timeout, scheduling, model bundle, private library 0.1.8, indexes and archive checks are unchanged. Only the Windows tests opt into GPU recognition.

### How to read the comparison

The release test now records memory immediately and after one, three and five seconds with the archive still open. Only the test observer sleeps. The control uses the same extra readings without the cleanup request. Both builds used the same local model, eight distinct generated photos up to 25 MP and seven follow-up queries per fresh process. We ran control, updated, updated, control with no added work and the opposite order with two concurrent tasks hashing 1 MiB buffers. Results below are averages on one 12-logical-processor Windows PC with an RTX 3060. Working set is physical process memory. Private commit includes memory that can be backed by the page file. The columns for different types of memory overlap and should not be summed.

| Measurement | Control | Cleanup on unload |
| --- | ---: | ---: |
| Private commit after warm queries | 961.7 MiB | 959.2 MiB |
| Private commit immediately and at 1 s | 294.3 MiB | 292.4 MiB |
| Private commit at 3 s and 5 s | 54.0 MiB | 49.2 MiB |
| Working set immediately and at 1 s | 134.2 MiB | 134.1 MiB |
| Working set at 3 s and 5 s | 81.4 MiB | 79.4 MiB |
| Process peak working set | 664.0 MiB | 659.3 MiB |
| Sampled peak dedicated / shared graphics | 572.8 / 48.7 MiB | 572.8 / 48.7 MiB |
| First search without added work | 15.20 s | 15.76 s |
| First search with two competing tasks | 15.36 s | 15.26 s |
| First search overall | 15.28 s | 15.51 s |
| First search CPU time | 21.64 s | 22.07 s |
| Active logical processors during first search | 1.415 | 1.421 |
| Active logical processors during recognition | 0.323 | 0.313 |
| Recognition per image | 582 ms | 568 ms |
| Repeat search mean / median | 351 / 355 ms | 336 / 325 ms |

Five seconds after release, private commit fell 9% and the working set fell 2.5%. The updated range was 48.7–49.7 MiB of private commit versus 50.8–60.2 MiB. The large drop between one and three seconds occurred in both builds. The first search was 0.23 s (1.5%) slower on average. Its range was 14.60–16.32 s versus 13.57–16.83 s. The cleanup occurs after the timed searches. This small sample cannot establish identical performance. All vectors agreed with the reference within 7.81 × 10⁻⁷ against a 10⁻⁵ tolerance.

### Idle, closure and cancellation

The full idle test ran 129 searches with one model load and eight image calculations. Across four blocks of 32 repeat queries, the medians were 365–375 ms. Warm private commit varied by 48 KiB. The model released after 300.34 s without closing the archive. Private commit went from 954.2 MiB while warm to 282.0 MiB on release and 49.3 MiB at both three and five seconds. Working set went from 512.7 to 128.2 to 79.5 MiB.

The same CPU-only test ran once per build. Five seconds after unload, private commit went from 28.6 to 22.6 MiB and working set from 42.1 to 41.5 MiB. The first search took 48.64 and 49.84 s respectively. Recognition used 3.61 and 3.56 active logical processors. These single observations need replication.

Both CPU and GPU tests confirmed that idle release and closing a reloaded archive each triggered cleanup once. Cancelled admission skipped cleanup. GPU ranking and all seven interruption tests passed. Six timed restarts interrupted the graph in 1–261 ms and reached replacement vision in 588–853 ms. The extra final-stage stop interrupted in 18 ms. With two and four competing tasks, Stop interrupted recognition in 9.0 and 9.2 ms and replacement vision started after 621 and 695 ms. Closing a source mid-search released its model in 590 and 597 ms. Keep restart variability, installed behavior, representative archive budgets and other devices open.

## December 16, 2026 · Fewer transfers during GPU recognition

Offline `f0d672b0c2056d6dc646701a8099ece622ee6df5` pins this revision. See `docs/NATIVE_PHOTO_ADAPTER.md` there for reproduction and the four-cycle memory test.

The Windows diagnostic now uses private Open Photo library 0.1.8 at `23362d97520f19d809c693ea1450bd86922b83c4`. The 0.1.7 trace showed a round trip through the CPU for a 3,072-channel activation in each of the 16 vision layers. The test path now computes the same tanh approximation of GELU with an equivalent sigmoid expression on DirectML. It checks the exact source operators and final graph digest. The three attention groups, original model files, full resolution, CPU text graph, saved indexes and normal CPU builds are unchanged.

Seven shapes on a GeForce RTX 3060 (driver 610.88) produced 112 GPU activations and 336 GPU attention calls. The sum of tensor sizes on explicit copy events fell from 6,117,913,888 to 94,631,200 bytes (98.45%). This counts runtime copy events. Actual bus traffic was not measured. No full-width feed-forward tensor went back to the CPU. The largest absolute difference from CPU was 4.93 × 10⁻⁶ within the existing 10⁻⁵ tolerance. The invalid adapter case matched CPU exactly and cancellation prevented a retry.

A separate FastGelu trial exceeded the error tolerance and was discarded. Five attention groups offered no memory advantage in the smaller tests. Nine used less graphics memory with longer recognition times, so the diagnostic keeps three.

### Matched desktop worker comparisons

Each test process loaded one model, encoded the same eight generated images including a 25 MP JPEG and made seven repeat queries. The saved local release tests were the original GPU version 0.1.6 (Offline `9f5f89c07b0df040031931e59a66f96060d2f9d3`), 0.1.7 with smaller attention groups (Offline `11f7b0018d6b08bebaea7200904d7c2c0cabcaa6`) and 0.1.8 with the new activation. We ran 7, 8, 6, 6, 8, 7, then 8, 6, 7, 7, 6, 8 with two external tasks hashing 1 MiB buffers throughout the second set. The existing Windows sampler measured each process separately. Profile tracing was off.

| Measurement | Original GPU 0.1.6 | Smaller groups 0.1.7 | New 0.1.8 |
| --- | ---: | ---: | ---: |
| First search, no added work | 17.47 s | 18.29 s | 15.86 s |
| First search, competing work | 18.98 s | 19.41 s | 18.12 s |
| First search mean | 18.23 s | 18.85 s | 16.99 s |
| First search median | 18.19 s | 19.00 s | 16.32 s |
| Vision time per photo | 826 ms | 841 ms | 623 ms |
| Vision active logical processors | 0.64 | 0.69 | 0.36 |
| First search active logical processors | 1.44 | 1.43 | 1.42 |
| First search CPU seconds | 26.20 | 27.01 | 24.15 |
| Repeat search median | 406 ms | 376 ms | 367 ms |
| Repeat search mean | 400 ms | 384 ms | 432 ms |
| Sampled dedicated graphics peak | 1,208 MiB | 572 MiB | 573 MiB |
| Sampled shared graphics peak | 107 MiB | 107 MiB | 49 MiB |
| Sampled peak private commit | 1,795 MiB | 1,141 MiB | 1,105 MiB |
| Process peak working set | 714 MiB | 712 MiB | 668 MiB |
| Working set after short idle release | 189 MiB | 191 MiB | 134 MiB |
| Private commit after short idle release | 216 MiB | 220 MiB | 295 MiB |

Measurements are means unless marked otherwise. Active processors are aggregate process CPU seconds divided by elapsed seconds for the indicated intervals on one 12-logical-processor PC. Peak memory figures use overlapping accounting categories and should not be added. The 100 ms sampler can miss short peaks.

Compared with 0.1.7, recognition used 48% less active CPU capacity while whole-search utilization changed little. First searches used 11% less CPU time and finished 10% sooner on average. The new first searches took 16.40 and 15.32 s without added work, then 20.00 and 16.23 s under load. The repeat queries reuse image vectors and still run on CPU. Their median was similar, but slower repeats of up to 959 ms increased the mean. The new diagnostic retained less physical memory and more private commit after release. Keep the latter and delayed repeats under review.

### Reuse and responsiveness

The archive-switch test forced 20 image encodes in one session. Compared with 0.1.7 the updated worker finished four passes in 33.54 s versus 38.65 s. Vision used 2.61 versus 9.83 CPU seconds. The desktop dispatcher returned the expected rankings and scores across eight queries. All reference comparisons stayed within tolerance.

A separate 129-search run loaded one model and encoded eight distinct images once. Across four 32-query blocks median times were 366–386 ms. Private commit varied by 40 KiB. After 300.27 seconds idle with the archive connected the model released. Working set fell from 516 to 129 MiB and private commit from 960 to 298 MiB.

### Cancellation timing

A stop scheduled for 500 ms initially failed a test because vision finished at 374 ms and the final image calculation had begun. The test previously required vision to be the active stage. The revised check accepts an intervening vision completion only if a real interruption follows before replacement inference. It keeps all six stop times and verifies zero cancelled image encodes. It also stops a seventh search 40 ms after vision finishes. A unit test rejects a replacement that starts without interruption. Fixture cleanup still verifies the generated ZIP before removal and avoids a second panic during unwinding.

Both CPU and GPU passed the seven-stop sequence with one retained model, one successful photo encode and a cached follow-up. In the final run the GPU timed interruptions ranged from 2 to 501 ms with replacement vision at 568–1,079 ms. CPU interruptions took 3–35 ms with replacement vision at 565–602 ms. The explicit final-stage interruption took 22 ms on GPU-assisted search and 26 ms on CPU. In separate GPU tests with two and four competing tasks, Stop interrupted the graph in 7.0 and 7.5 ms and replacement vision started after 592 and 748 ms. The longer GPU interruption in the restart sequence remains a concern. Source switching, stale requests, closure and reload passed.

Four model loads and releases in the same process left 301, 293, 311 and 301 MiB of private commit immediately after idle eviction. After worker drop the corresponding figures were 296, 287, 302 and 296 MiB. Retained commit showed no steady increase over four cycles. Warm commit rose from 961 to 1,003 MiB and the idle working set rose from 137 to 148 MiB. Longer lifetime testing is still needed.

## December 16, 2026 · Lower peak graphics memory for image recognition

Offline `11f7b0018d6b08bebaea7200904d7c2c0cabcaa6` pins this revision and provides `scripts/measure-native-vision-memory.ps1`. See its `docs/NATIVE_PHOTO_ADAPTER.md` for the local commands.

The Windows test path in private library 0.1.7 at Open Photo `1d804d8c6e2d60ff954be4032b1f714a4484245b` splits each vision attention operation into three groups. Every query row still compares with the full set of keys and values. With at most 2,520 patches, a single group handles at most 840 query rows. The groups rejoin in their original order. This needs no changes to photo resolution, preprocessing, stored vectors or model files. Both applications continue to run Gemma on CPU.

The diagnostic checks the original bundle, the DirectML-compatible graph, all 16 attention nodes and the final in-memory graph digest. Tests reject missing layers and changed graph bytes. The seven-shape trace on an RTX 3060 (driver 610.88) verified 336 DirectML attention calls with one-third query length and full keys and values. The maximum absolute difference from CPU was 4.28 × 10⁻⁶ within the 10⁻⁵ limit. An invalid adapter retried on CPU with an exact match. Cancellation before retry passed.

### Comparing release test processes

Each fresh worker loaded one model, processed eight distinct synthetic photos including a 25 MP JPEG, then ran seven repeat searches. The original 0.1.6 DirectML test at Offline `9f5f89c07b0df040031931e59a66f96060d2f9d3` is the control. Windows samples for each worker cover the search and the shortened idle interval, with a 100 ms wait between samples. Samples can miss brief peaks. The working set high-water mark comes from the process itself. Dedicated graphics memory, shared graphics memory, private commit and resident memory are different measures and must not be summed.

We compared eight searches per build across four ordered sets. With A as the control and B as the new diagnostic, the order was ABBA without added work, BAAB under load, BAAB without added work and ABBA under load. Two external workers continuously hashed 1 MiB buffers in the loaded sets. All 16 runs matched the reference to within 6.67 × 10⁻⁷. The dispatcher returned the expected order and displayed scores for all eight queries.

| Across all sets | Previous GPU test | Three groups |
| --- | ---: | ---: |
| Sampled peak dedicated graphics memory | 1,208 MiB | 572 MiB |
| Sampled peak shared graphics memory | 107 MiB | 107 MiB |
| Sampled peak private commit | 1,791 MiB | 1,157 MiB |
| Private commit after the repeat queries | 1,647 MiB | 1,013 MiB |
| Peak process working set | 710 MiB | 715 MiB |
| Working set after idle release | 191 MiB | 190 MiB |
| Vision active logical processors | 0.59 | 0.59 |
| First search active logical processors | 1.39 | 1.32 |
| First search CPU seconds | 23.82 | 25.31 |
| First search median | 17.45 s | 18.23 s |
| First search mean | 17.11 s | 19.18 s |
| First search mean without added work | 16.49 s | 18.26 s |
| First search mean with two other tasks | 17.73 s | 20.10 s |
| Repeat search median | 366 ms | 365 ms |
| Repeat search mean | 372 ms | 411 ms |

Times and memory are means unless marked otherwise. Active processors are aggregate process CPU time divided by elapsed time for the given stage on this 12-logical-processor PC. The dedicated GPU peak fell 53% and private commit fell 35%. Physical working set and shared GPU memory barely changed. Recognition CPU utilization held steady. Longer searches used 6% more total CPU time. The first-search median rose 4.5% and the mean rose 12%. One loaded run took 26.33 s and included repeat queries up to 1.87 s. The data include that run. Faster first searches than the earlier CPU-only trials remain evident on this machine, but matching the original GPU timing remains open.

### Stability and alternatives

Four five-image passes alternating between two generated archives required 20 encodes in one model session per build. Private commit after each pass stayed within 1 MiB of 1,012 MiB in the updated test. Peak dedicated memory was again 572 MiB. The four searches took 42.14 s before and 46.81 s after, including 4.24 s and 7.18 s for loading. Vision alone took 12.44 s and 12.48 s over the last three passes.

Six stops and restarts on the same source interrupted the updated graph in 2–103 ms and reached replacement vision in 579–724 ms. Stop interrupted recognition in 20 and 32 ms with two and four competing tasks respectively. Replacement vision started after 703 ms and 1.06 s. Stale results, archive switching, source closure, shortened idle release and reload checks passed.

In separate four-image experiments, two groups needed about 694 MiB compared with 570 MiB for three. Two groups sometimes ran faster but showed no consistent advantage. Nine groups saved more memory but increased processing time in the initial comparison. Fixing the input to the maximum length raised memory use. Three groups preserve the dynamic image length and divide every supported patch count evenly.

These are local worker measurements. Keep the diagnostic separate from the applications pending broader hardware, fallback, latency, memory and installed acceptance.

## December 16, 2026 · Windows image recognition experiment

Offline `9f5f89c07b0df040031931e59a66f96060d2f9d3` pins the shared revision. See its `docs/NATIVE_PHOTO_ADAPTER.md` for test commands.

The shared library 0.1.6 at Open Photo `df3a848904efb2ab6f33d800eb9bd7cdf7de7f00` adds a DirectML test for the Gemma vision encoder. Only Windows tests opt in. Both applications still use CPU for Gemma, including the optional Offline launcher. The experiment does not change weights, the input resolution, on-disk graphs, archive access, existing indexes or cache keys.

The original graph fails DirectML setup at a Reshape operation. After verifying the complete bundle, the diagnostic checks a second exact graph hash, changes 128 `allowzero` attributes in memory and checks the output hash. The four affected shape expressions cannot contain zero for valid batches and patches. Unknown graphs fail closed. Text stays on CPU. A failed provider setup checks cancellation before one fresh CPU attempt. An interrupted inference is never replayed. Offline's comparison fails on a silent CPU fallback.

The SDK profile recorded 5,026 DirectML vision kernel events and none for text on a GeForce RTX 3060, driver 610.88. Across seven generated shapes the largest absolute difference from CPU was 4.28 × 10⁻⁶, within the 10⁻⁵ threshold. An invalid adapter yielded an exact CPU match on the fallback case. Cancelling before retry prevented the second load. These tests do not cover an independently unsupported Windows device.

### Synthetic archive results

On one Windows PC with 12 logical processors, each release test used a fresh process, one verified model load, eight distinct generated photos including a 25 MP JPEG, and seven subsequent searches over the same images. Both series used CPU, GPU, GPU, CPU order. The second series ran while two external workers hashed 1 MiB buffers. Every run matched all 512 values of every reference within 10⁻⁵. The maximum GPU difference was 6.67 × 10⁻⁷. The dispatcher also returned the expected rankings and displayed scores for all eight queries.

| Measurement | CPU | DirectML vision | CPU with load | DirectML vision with load |
| --- | ---: | ---: | ---: | ---: |
| Vision active logical processors | 2.59 | 0.60 | 3.49 | 0.64 |
| Vision time per photo | 5.63 s | 0.75 s | 4.95 s | 0.76 s |
| First photo returned | 9.49 s | 5.74 s | 9.77 s | 6.50 s |
| First search, eight photos | 56.27 s | 14.86 s | 50.34 s | 17.08 s |
| First search process CPU time | 134.38 s | 20.22 s | 158.94 s | 23.93 s |
| First search active logical processors | 2.39 | 1.36 | 3.16 | 1.40 |
| Repeat search | 306 ms | 288 ms | 334 ms | 366 ms |

Active logical processors are total process CPU seconds divided by total elapsed seconds for the indicated intervals. Times are means. Individual first-search times in run order were 73.26, 15.10, 14.62 and 39.29 s without added work, then 50.89, 16.54, 17.62 and 49.80 s under load. The first CPU run was unusually slow. Even the quickest CPU run took more than twice as long as the slowest GPU run. Repeat queries reuse the photo vectors and still run on CPU. These are worker measurements and exclude the installed interface.

Across four batches per setting, vision utilization fell from 3.01 to 0.62 logical processors (79%). First-search CPU time fell from 146.66 to 22.07 CPU seconds (85%). Process CPU time excludes GPU work. Energy use remains unmeasured.

### Resource costs and interruption

Mean peak process working set rose from 631 to 713 MiB. After warm queries the mean private commit rose from 114 to 1,641 MiB. After the shortened idle release the mean working set was 40 versus 190 MiB. A separate passing GPU batch sampled the test process’s Windows GPU Process Memory counters 148 times with nonzero usage. Sampled peaks were 1,208 MiB dedicated and 107 MiB shared. These memory measures overlap and should not be added.

With two and four competing hash workers, Stop interrupted the GPU graph in 9.1 ms in each trial. The new vision call began after 587 and 734 ms. Switching archives, rejecting stale results, closing a source and reloading after idle all passed. Six same-archive interruptions took 3–140 ms. Replacement vision started after 615–784 ms with one retained model and only one finished photo. In a separate six-restart CPU control, interruption took 2–36 ms and replacement vision started after 569–682 ms. GPU acceleration improved first searches but gave no consistent restart advantage.

A separate CPU-only experiment compared the current four vision and three text threads with and without dynamic work blocks. Eight vision calls per setting averaged 4.96 s with dynamic blocks and 4.68 s without them, with matching results. Disabling dynamic blocks increased active vision CPU use from 3.42 to 3.60 logical processors. The desktop CPU policy stays unchanged.

Keep the experiment out of normal builds pending hardware, memory, fallback, interruption and installed responsiveness acceptance.

## December 16, 2026 · Active CPU use during photo search

Offline `7176e9a45fdf7f2c127da0fc4bd3a56a088f6bce` uses the following policy. See Offline’s `docs/NATIVE_PHOTO_ADAPTER.md` for the comparison commands.

Offline’s optional desktop worker uses the private 0.1.5 engine at Open Photo `67891641a5c7fd7ff4bb0fdb2da5b9dcff3a0c21`. Where the previous policy selected four threads, `with_balanced_cpu_scheduling()` keeps four for vision and uses three for the text graph that runs both queries and the final image calculation. Both runtime pools use dynamic block sizing with base 4. Other configurations, including the one- and two-thread policies, Open Photo defaults, power checks, model, preprocessing, arena setting and embedding key are unchanged. An exploratory three-thread vision setting slowed image processing, so the worker keeps its existing vision limit. No processor affinity changes are applied.

### Measurements

Each fresh release test process loaded the verified model once, encoded eight distinct synthetic images, then ran seven more queries over those images. On one 12-logical-processor Windows PC the order was original, new, new, original. The original used four threads throughout and the runtime’s default block sizing. Active CPU is measured as process CPU seconds divided by elapsed seconds. A value of three means the equivalent of three logical processors busy across the interval. Windows test counters now isolate the query, vision and final image stages. The first-search rows also include loading and host work.

| Measurement | Original | New |
| --- | ---: | ---: |
| Query stage active processors | 3.40 | 2.65 |
| Vision stage active processors | 3.47 | 3.57 |
| Final image stage active processors | 3.34 | 2.62 |
| All model stages during first search | 3.45 | 3.42 |
| First search active processors | 3.25 | 3.20 |
| First search elapsed | 46.42 s | 44.55 s |
| First search process CPU time | 150.91 s | 142.72 s |
| Mean peak working set | 630 MiB | 632 MiB |
| Repeat search elapsed | 320 ms | 373 ms |

Stage values are the mean of the two runs’ CPU-to-wall ratios for that stage. First-search active processors use the aggregate CPU-to-wall ratio. Most processing time is in vision. The approximately 22% lower CPU use in the two text stages translated to a 1.5% reduction across the first search. The four first searches took 42.28, 41.61, 47.49 and 50.55 seconds. Machine load varied. The small timing differences do not establish a general speed increase.

### Repeat queries

The smaller pool added 53 ms on average to repeat queries in the direct worker test. Without added load all 14 repeats with the new setting took 303–427 ms. The desktop client now checks at 200, 450 and 600 ms before the previous 800 ms backoff. Simulated requests ready at 303 and 427 ms were collected on the second poll at 450 ms instead of 600 ms. A search still pending at 450 ms incurs one extra request. The progress cadence after a completed image stays unchanged. Timings exclude actual WebView transport and rendering.

### Competing CPU work

Two other tasks continuously hashed 1 MiB buffers outside the search process. In the first pair, the original and new first searches took 47.13 and 44.99 s. In the reverse pair, new and original took 46.86 and 42.65 s. Mean active processors fell from 3.233 to 3.135 under load, while mean elapsed time rose from 44.89 to 45.93 s. Warm searches under load averaged 287 and 402 ms respectively.

Giving the ordinary and loaded comparisons equal weight (four batches per setting), first searches averaged 45.65 and 45.24 s. Active processors decreased from 3.242 to 3.169 across first searches and from 3.47 to 3.38 during model calculations. Query utilization fell from 3.36 to 2.53 and final image utilization fell from 3.34 to 2.62. Vision remained near 3.5. Average process CPU time fell from 148.02 to 143.34 CPU-s.

Repeat calculations averaged 304 and 388 ms overall. All 28 original repeat timings fell between 200 and 600 ms. With the new setting 25 of 28 fell between 200 and 450 ms, two between 450 and 600 ms and one took 642 ms. Applying the client’s timer schedule to these worker times with zero messaging delay gives estimated mean collection at 495 ms instead of 600 ms. The slowest new example would wait until 1,400 ms. This estimate is separate from installed performance.

### Correctness and responsiveness

Every synthetic batch matched the Open Photo reference within 1e-5 with one model load and eight encodes. The native dispatcher returned the expected order and displayed scores for all eight queries. Six same-source restarts on a 25 MP photo reached replacement vision in 508–533 ms. Stop interrupted inference in 59 and 21 ms with two and four competing hash workers. Replacement vision started after 749 and 561 ms respectively. Source switches, stale requests, source closure and shortened idle release and reload all passed.

Also passed the shared library tests, seven-shape comparison and interruption checks, four Open Photo Gemma tests, 16 Offline adapter tests, 26 focused client tests, native lint, TypeScript, the frontend build and the optional launcher release build. Installed acceptance and representative hardware and archive budgets remain open. #129 remains blocked. No push or remote CI.

## December 16, 2026 · Skipping unused vision patches

Open Photo shared package `44d600a2b407d85f188442887e10c83ea27d3aa9` and Offline `a23ccca86afed70e7cf84acc6a37dbdee45219b8`. See Offline’s `docs/NATIVE_PHOTO_ADAPTER.md` for reproduction steps.

The optional desktop worker uses private native library 0.1.4 at Open Photo `44d600a2b407d85f188442887e10c83ea27d3aa9`. The worker opts into `with_unpadded_vision()` on the same verified CPU model. It preserves the original resize, every real 16×16 RGB patch, position order and soft token count. The library checks the count against the coordinate pairs before shortening the two inputs along the dynamic patch axis. Only trailing positions marked (-1, -1) are dropped. A black patch with valid coordinates remains. No change to the embedding key, thread limits, power checks, CPU memory arena setting, archive ownership or saved indexes. Open Photo keeps full input length by default.

The eight synthetic images needed 18,693 real patches out of 20,160 available, avoiding 1,467 padding positions (7.3%). Savings depend on aspect ratio. There are no patches to skip when the image fills the entire budget. Full-length and shortened inference matched exactly across all 512 values for seven synthetic shapes in the shared-library test, including a square, a narrow panorama and a full-budget image.

### First searches over eight distinct synthetic photos

Four Windows release processes per setting, each with one model load and eight encodes. The order was full, shortened, shortened, full, then the reverse. The second group used the same compiled test executable directly. Automatic selection gave four inference threads on 12 logical processors throughout. CPU-s measures process CPU time, including loading, ZIP reads, decoding and inference. Mean active processors is total process CPU time divided by elapsed time. Each row shows both runs per setting for that group, or all four per setting for the combined result.

| Group | Full elapsed | Shortened elapsed | Full CPU-s | Shortened CPU-s |
| --- | ---: | ---: | ---: | ---: |
| First | 44.99 s | 47.29 s | 152.14 | 155.82 |
| Reverse | 41.07 s | 39.32 s | 137.94 | 130.37 |
| Combined | 43.03 s | 43.30 s | 145.04 | 143.09 |

Without added load the combined mean used 1.3% less CPU time and took 0.6% longer. Mean active processors fell from 3.371 to 3.304 and mean peak working set from 641 to 631 MiB. Warm queries averaged 286 ms at both settings. The two rounds moved in opposite directions. Host activity varied enough that the timings do not establish a general speed or CPU advantage. All image and query vectors stayed within the Open Photo tolerance of 1e-5.

### Load and responsiveness

With two separate CPU tasks continuously hashing 1 MiB buffers, the first search went from 47.48 s and 155.92 CPU-s to 43.02 s and 138.42 CPU-s. This single pair saved 11.2% of search CPU time. Average CPU use while active fell from 3.284 to 3.218 logical processors. The hash workers ran outside the measured process.

The reverse pair ran during heavier contention. Overall Windows CPU load reached 93% in a sample. Shortened input took 67.55 s and 162.20 CPU-s, then full length took 81.32 s and 177.08 CPU-s. That saved 8.4% of total search CPU time. Average active CPU use rose from 2.178 to 2.401 logical processors for shortened input in this pair. Both pairs finished faster with less total CPU time, but active utilization did not consistently fall. These are observations on one machine. Avoid using them as a fixed budget.

The native desktop dispatcher reported the first completed image after 7.52 s and all eight ranked results after 36.61 s. Every query returned the expected order and displayed scores. Six same-source restarts on a 25 MP image reached replacement inference in 455–568 ms. With two and four competing hash workers, active inference stopped after 23 and 32 ms, and replacements reached vision after 510 and 575 ms respectively. Both switch and revocation tests passed. A shortened idle test released and reloaded the model with matching results. These timings exclude installed UI transport and rendering.

Passed the 0.1.4 padding and admission tests, real graph interruption and seven-shape comparison, four ordinary Open Photo Gemma tests, 16 ordinary Offline adapter tests, the focused native lint checks and the optional launcher release build. The exploratory processor affinity tests affected temporary test processes only. No production affinity changes. Keep representative device and archive resource acceptance and installed testing open. #129 remains blocked. No push or remote CI.

## December 16, 2026 · Distinct photo inference

Offline `eefec66561b66b649e05e2daa5518aa43dc8386b` retains the shared 0.1.3 engine. See Offline’s `docs/NATIVE_PHOTO_ADAPTER.md` for the test procedure.

On a plugged-in Windows PC with 12 logical processors, eight distinct synthetic photos took 40.29 s on average, down from 63.59 s. The model took 4.58 s per photo, down from 7.46 s. Total first-search CPU time rose 15.3% while peak working set stayed near 640 MiB. Offline selects four threads when loading the model on Windows with at least 12 logical processors available, mains power and energy saver off. Other configurations retain the previous limits. The comparison used four independent release test processes in the order 2, 4, 4, 2. Each loaded the model once, encoded eight images and checked all eight image and query vectors against Open Photo within 1e-5. The model times include the vision and image-text stages.

In a separate loaded comparison, two background tasks in another process continuously hashed 1 MiB buffers with SHA-256. The eight-photo first search took 66.99 s at two threads and 44.57 s on automatic (four). Search process CPU time rose from 125.05 to 148.72 CPU-s. Both runs matched the reference and peaked near 640 MiB. These were single runs in that order. With the background tasks stopped, six rapid cancellations of a 25 MP image reached replacement image processing in 469–554 ms. Only one encode completed.

### Automatic desktop checks

The worker selected four threads on this PC. A separate test through the native dispatcher reported its first completed photo at 7.70 s and all eight results at 39.78 s. It checked ordered paths and formatted scores against the reference vectors for all eight queries, with no skips, one model load and eight encodes. The direct worker test took 41.36 s for its first search. Its maximum component difference across the eight searches was 5.56e-17 or less. Working set fell to 40 MiB after the shortened two-second idle interval. A separate idle test confirmed a fresh thread selection on reload and matching vectors.

| Competing hash workers | Stop to interruption | Stop to replacement image processing | Native poll p95 | Close to release |
| ---: | ---: | ---: | ---: | ---: |
| 2 | 18 ms | 503 ms | 22.5 µs | 367 ms |
| 4 | 48 ms | 579 ms | 19 µs | 406 ms |

The cancellation tests exercised an active 25 MP photo, an immediately cancelled queued request, a late Stop, switching archives and source closure. Timings exclude UI transport. The four-thread policy was exercised on mains power. Smaller and power-limited configurations were checked through the selection logic. A physical battery transition was not tested.

All 16 ordinary adapter tests, formatting, warnings-denied Clippy and the optional launcher release build passed locally. The shared model and native package pin did not change. Installed acceptance and representative hardware and archive resource limits remain open. #129 remains blocked. No push or remote CI.

## December 16, 2026 · ZIP scan cancellation and sustained search

Offline `d9dc63af1317bfc2a2dafb1e9fdc6f10c8111ad2` retains the shared 0.1.3 engine. See Offline's `docs/NATIVE_PHOTO_ADAPTER.md` for reproduction commands.

The desktop client reserves a host-issued ID before requesting a ZIP scan. The reservation itself performs no ZIP or model work. Once the ID is known, Stop can interrupt a scan or a progress request. The host checks for cancellation while parsing the directory and visiting entries, then checks the reservation again before handing off to the model worker. A cancelled scan cannot start inference or displace a newer search. The updated client and optional host must be built together.

The host now skips unrelated names using the central directory before constructing individual readers. It still validates previewable paths, duplicate names, sizes and indices. In a generated ZIP with 60,000 text entries followed by eight photo candidates, the median of three scans fell from 47.85 ms to 37.34 ms. Stop at 0, 2, 5 and 10 ms was acknowledged in 5.1–7.3 µs. The cancelled request returned in 0.24–3.05 ms. These timings cover the native dispatcher and exclude UI transport, rendering and model inference.

With two competing CPU workers, Stop interrupted active image inference in 69 ms. The replacement reached image inference in 0.688 s. Switching ZIPs returned the correct ranked result in 8.58 s and closing the source released the session in 0.357 s.

A separate release-mode run on the unchanged model worker exercised the normal five-minute idle timeout. The first search across eight distinct synthetic photos took 63.79 s and 118.80 CPU-seconds. Across four blocks of 32 additional searches, median times were 385.7–386.2 ms and the slowest query took 488.6 ms. All 129 searches matched the Open Photo reference within 1e-5, using one model load and eight photo encodes. Working set held near 447 MiB across the four blocks and fell to 40 MiB after 300.15 s idle. This test bypasses the desktop request layer. It does not establish faster model inference on distinct photos.

Passed 87 ordinary host tests, 16 adapter tests and 24 focused frontend tests with simulated desktop messaging. Warnings-denied Clippy, the standard host check, TypeScript, the production frontend build and the optional native release build passed. The shared model pin, CPU settings, eight-photo cap and saved indexes are unchanged. Installed acceptance and representative archive resource budgets remain open. #129 remains blocked. No push or remote CI.

## December 16, 2026 · First search CPU and ZIP access

Offline `1261eeadc3c2e4cc87893250afdd72fdc754006c` follows the separate host lint cleanup `2aaa78efb52184559d06e1d587d1b606747bf22f` and retains shared engine 0.1.3 at `5906728b341f978e58e07e778c4b67660e60044a`.

The optional desktop worker compares SHA-256 over the oriented dimensions and every RGB byte when file hashes differ. Exact matches within one registered archive reuse the successful vector. Each file retains its own result position. The worker still checks cancellation during hashing and revalidates members on cache hits. The cache remains bounded to eight files. No pixels or queries are saved. The new ZIP reader retains read-ahead across redundant seeks only while it holds the verified file lock.

| Synthetic Windows release test | Before | After | CPU before | CPU after |
| --- | ---: | ---: | ---: | ---: |
| First search, four JPEGs and four comment-only copies | 81.91 s | 44.60 s | 146.08 s | 79.69 s |
| Eight registered reads from 25,000 ZIP entries, median of three | 2.457 s | 0.125 s | 2.406 s | 0.125 s |

The mixed test uses four generated JPEGs, including a 25 MP image, and four copies with comment-only edits. All eight files have different hashes. The worker needed four image inferences instead of eight. It kept all eight result positions and one model load. The second query reused all eight entries. A repeat with both changes took 43.60 s and 75.47 CPU-seconds for the first search. Every 512-component vector matched the Open Photo reference within 1e-5.

The ZIP test times eight distinct PNG reads and header checks over a generated 25,000-entry archive. It excludes archive registration, candidate selection, inference and rendering. Each read must return the exact original bytes. A wrong member/index pair and a closed token must fail. The three trials ranged from 2.383–2.524 s before buffering and 0.123–0.130 s after.

With two competing hash workers the native dispatcher acknowledged Stop in 18 µs. Image inference stopped in 71 ms and replacement image inference began after 0.746 s. The correct ranked result arrived 9.28 s after switching sources. Closure released the model in 0.401 s. These are local observations on a single Windows PC using synthetic data. Wall time varies with other activity. Installed responsiveness and representative resource budgets remain open.

Eight distinct synthetic photos still required eight inferences. With both changes, the first search took 80.53 s and 143.61 CPU-seconds. The next seven queries took 0.406 s median. Peak working set was 641 MiB and fell to 42 MiB after the shortened idle period. All reference vectors matched within 1e-5. The previous two-thread runs took 64–91 s on this host. The extra pixel hash costs a pass over each new image. No speedup is established for distinct images in small archives.

The synthetic Open Photo provider profile passed in CPU and automatic modes, with zero vector difference. Quantized matrix multiplication and attention accounted for roughly 92% of the vision kernel time. Offline passed 84 ordinary host tests and 15 ordinary adapter tests, including seek behavior, changed orientation, dimensions, single-pixel differences, cancellation and invalidation. Both crates passed warnings-denied Clippy. The optional launcher built in release mode. The shared engine pin, model, thread policy, standard launcher and saved indexes are unchanged. #129 remains blocked. No push or remote CI.

For reproduction, see Offline's `docs/NATIVE_PHOTO_ADAPTER.md` and the Gemma profile instructions in [Windows provider checks](WINDOWS_PROVIDER_CHECKS.md).

## December 16, 2026 · Memory and CPU policy for Offline searches

Open Photo shared engine 0.1.3 `5906728b341f978e58e07e778c4b67660e60044a`. Offline adapter `873a061aeb0ac8c93f9a6256efe64c610e2d309f`.

The optional Offline worker releases full-size RGB storage after preprocessing and disables the CPU memory arena for its two model graphs. It selects two inference threads with at least eight available logical processors and one otherwise, including unknown capacity. A single worker still owns one model session. Open Photo's default settings, source checks, model, caches and saved indexes are unchanged.

On this 12-logical-processor Windows machine, the automatic run took 64.08 s for eight uncached synthetic photos and 0.386 s median for seven follow-up queries. The same build forced to one thread took 123.34 s and 0.691 s. A separate two-thread run took 90.88 s and 0.568 s. Total CPU time across the batch ranged from 123.91 to 164.45 s on two threads versus 124.95 s on one. Wall time improved, but CPU savings are unproven.

Warm working set fell from 924 MiB on the earlier build to 449 MiB with automatic settings. Peak fell from 1,069 to 643 MiB. A two-thread control retaining the arena held 926 MiB and peaked at 1,071 MiB. All four new batch runs matched the Open Photo reference within 1e-5 and released the session after the shortened idle period.

| Threads | CPU arena | First search | Warm median | Process CPU | Warm working set | Warm private | Peak working set |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | Off | 123.34 s | 0.691 s | 124.95 s | 448 | 112 | 643 |
| 2 | Off | 90.88 s | 0.568 s | 164.45 s | 453 | 112 | 642 |
| 2 | On | 77.05 s | 0.470 s | 145.42 s | 926 | 770 | 1071 |
| Auto (2) | Off | 64.08 s | 0.386 s | 123.91 s | 449 | 113 | 643 |

Memory is in MiB. CPU time includes all threads in the test process. The times are single observations. For the commands and model setup see Offline's `docs/NATIVE_PHOTO_ADAPTER.md`.

Under two competing hash workers, the one- and two-thread runs acknowledged Stop in 47 and 29 µs. Replacement image inference began after 1.10 s and 0.59 s respectively. Switching archives took 16.03 s and 8.85 s to return the correct ranked result. Both tests verified interruption on Stop, switch and close, rejected stale tickets and loaded the model once. Six same-archive restarts on a 25 MP photo reached replacement image inference in 0.56–0.74 s with automatic settings. Only one image completed encoding. These timings exclude the installed UI.

The shared engine test confirmed owned pixel release before vision, interruption of all three model stages and session reuse. Three shared tests, four Open Photo Gemma tests and thirteen Offline adapter tests passed, along with formatting, warnings-denied Clippy and the optional launcher's release build. Installed responsiveness, representative archives and resource budgets remain open. #129 remains blocked. Local checkpoints only, with no push or remote CI.

## December 16, 2026 · Interrupting a running search

Open Photo shared native library 0.1.2 `9df10b02d3514f9e85f8181481790043bf3b6dd4`. Offline adapter `8a5ad0b2a3c8723f33fc7de3e7950c7bf159a3a5`.

The optional Offline desktop worker can interrupt a running model call on Stop, archive switch or closure. Each search has its own handle. A late Stop cannot cancel its replacement. The model session stays warm for retries. Model loading, ZIP reads and decoding still use checkpoints. Open Photo's existing callers keep their current behavior.

Restart measures Stop to the start of replacement image inference, including a queued cancellation, a new query and photo preparation. The previous measurements used the December 15 build. With two competing CPU hash workers, the default one-thread runs took 1.45–2.28 s (median 1.54 s across four runs, previously 26.51 s in one run). The interrupted calculation ended in 25–85 ms. The two- and four-thread trials took 0.78 and 0.71 s. Measurements cover the native dispatcher on one Windows machine and exclude the installed UI.

All nine dispatcher trials passed, including the unloaded controls. Each verified actual interruption on Stop, switch and close, rejection of stale results, the new ZIP's reference score and one model load. Six consecutive same-archive restarts on a 25 MP photo took 1.07–1.59 s to reach image inference. Only one image finished encoding. The cached result and all eight synthetic photo and query vectors matched the reference within 1e-5.

The shared CPU test interrupted query, vision and image-text inference and reused the session. Three ordinary shared tests, four Open Photo Gemma tests and twelve Offline adapter tests passed. Formatting, warnings-denied Clippy and the optional launcher's release build passed. The model, single-thread default, standard launcher and indexes are unchanged. Installed responsiveness, representative archives and resource limits remain open. No publication or remote CI. #129 remains blocked.

| CPU threads | Competing hash workers | Previous restart | New restart | Stop to interruption | Switch to ranked result | Close to model release | Native poll p95 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 2 | 26.51 s | 1.516 s | 74 ms | 23.82 s | 658 ms | 47.5 µs |
| 2 | 2 | 13.98 s | 0.777 s | 34 ms | 11.53 s | 550 ms | 42.6 µs |
| 4 | 2 | 11.53 s | 0.705 s | 39 ms | 7.82 s | 442 ms | 41.3 µs |
| 1 | 0 | 20.47 s | 1.091 s | 173 ms | 17.06 s | 507 ms | 37.1 µs |
| 2 | 0 | 10.73 s | 0.651 s | 74 ms | 8.69 s | 428 ms | 36.6 µs |
| 4 | 0 | 5.07 s | 0.520 s | 39 ms | 5.22 s | 430 ms | 38.2 µs |

The table shows one run per configuration. See Offline's `docs/NATIVE_PHOTO_ADAPTER.md` for the three additional default trials and reproduction commands.

## December 15, 2026 · Responsiveness and cancellation under load

Offline `0aba12507a62afce891d11a410dde2b6516ed65e` sends Stop for a known ticket while its progress request is in flight. A late success or failure can no longer delay cancellation. The initial start reply still supplies the ticket ID.

The optimized `cancellation_under_load` test used two synthetic ZIPs with different JPEGs under the same path. It stopped 250 ms into the vision graph, cancelled a queued job, retried, switched archives during inference and then closed a source mid-search. Each competing CPU thread continuously hashed a 1 MiB buffer. Stop measures native dispatch. Retry runs from Stop until replacement vision inference starts. Switch runs until the ranked result. Poll times exclude rendering and WebView transport.

| CPU threads | Hash workers | Stop | Retry to vision | Switch to result | Close to release | Poll p95 | Slowest poll |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0 | 30.9 µs | 20.47 s | 36.05 s | 12.73 s | 40.4 µs | 0.66 ms |
| 1 | 2 | 37.7 µs | 26.51 s | 49.91 s | 23.04 s | 30.1 µs | 5.21 ms |
| 2 | 0 | 16.6 µs | 10.73 s | 28.26 s | 15.96 s | 34.4 µs | 1.15 ms |
| 2 | 2 | 19.4 µs | 13.98 s | 31.20 s | 14.81 s | 28.8 µs | 6.86 ms |
| 4 | 0 | 24.3 µs | 5.07 s | 12.23 s | 4.69 s | 34.7 µs | 0.36 ms |
| 4 | 2 | 18.8 µs | 11.53 s | 20.03 s | 9.41 s | 41.5 µs | 4.01 ms |

All six optimized trials passed. The native dispatcher rejected cancelled and superseded tickets. Only the replacement ZIP produced a completed image result. Each run used one model load. These single observations per configuration include machine scheduling noise. The pinned model finishes a running graph before noticing cancellation. The default stays at one thread pending a broader CPU and responsiveness review.

Both delayed-poll tests failed before the frontend fix and passed afterward. All 26 focused frontend tests, 11 ordinary adapter tests, formatting, warnings-denied Clippy, TypeScript and the Vite production build passed. The frontend tests used simulated IPC. Installed WebView responsiveness, representative archives and resource limits remain open.

## December 14, 2026 · Optimized archive search

Offline `e27efee8adcd76c655938269b98cd8cd2b1976e2` ran the optimized `uncached_archive_switches` test with the same Open Photo batch and model. Each fresh process performed four five-photo searches in A → B → A → B order. Only the ignored test reads `OFFLINE_TEST_INTRA_THREADS`. See Offline's `docs/NATIVE_PHOTO_ADAPTER.md` for reproduction steps.

| CPU threads | Four searches | Process CPU | Mean vision stage per image | Peak working set |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 272.57 s | 271.06 s | 11.92 s | 1,119,313,920 bytes |
| 2 | 147.20 s | 282.47 s | 6.34 s | 1,120,174,080 bytes |
| 4 | 87.94 s | 313.63 s | 3.67 s | 1,122,705,408 bytes |

All 60 fresh image vectors and 12 query vectors matched Open Photo within 5.56e-17 against a 1e-5 tolerance. Each process loaded the model once, rejected prior tickets and released its model within 364 ms of closing the archives. With one thread the vision stage used 238.39 s of 272.57 s. Archive reads, hashing, decoding and preprocessing together took about 1.20 s across 20 images.

Four threads cut elapsed time by 68% with 16% more CPU time than one thread. Two threads cut elapsed time by 46% with 4% more CPU time. These are sequential synthetic runs on one Windows PC. The default remains one thread. Compare responsiveness, cancellation and concurrent workloads before changing the CPU policy. Representative archives and installed acceptance remain open.

The 11 ordinary adapter tests, formatting, warnings-denied Clippy and the locked release build of the optional launcher passed. The launcher was not installed or run.

## December 14, 2026 · Uncached archive changes

Offline `c83f0b5f3d766b2b94c32801b8463591663b0ca1` ran `uncached_archive_switches` with Open Photo’s generated full batch. The two ZIPs used identical paths and indices with different JPEGs and a shared PNG. A → B → A → B took 103.73, 107.24, 84.29 and 81.75 seconds per five-photo search. The working set after each pass ranged from 972.9 to 974.1 MB.

The Windows debug test passed in 378.96 s. All 20 fresh image vectors and four query vectors matched the Open Photo CPU reference within 5.56e-17 against 1e-5. The worker loaded the model once and rejected the previous ticket after each switch. Peak working set reached 1,126,309,888 bytes. Closing both archives released the model in 385 ms and reduced working set to 47,734,784 bytes. The closed source rejected further queries.

Eleven ordinary adapter tests, formatting and warnings-denied Clippy passed. This run covers two synthetic ZIPs and eight unique photos. Five-photo searches still took over a minute. Optimized build performance, representative archives and installed budgets remain open.

## December 14, 2026 · Sustained searches and normal idle release

Offline `ff3d392f8d287a3ebdbc708a8d750cbde97fceaa` used the generated batch from Open Photo `4b551d937650d8be74212759ff34dfb4ee789bd5`. To reproduce, use the full batch setup below and run `sustained_archive_search` instead of `full_batch_archive_parity`.

The opt-in Windows CPU worker passed 129 searches on eight distinct synthetic ZIP photos with one model load and eight image encodes. Each query and all eight returned vectors matched the Open Photo reference within 1e-5. The first search took 150.78 s in a debug build. Medians for four groups of 32 repeat searches ranged from 814 to 873 ms. Private bytes remained at 806,117,376 at all four checkpoints. The process working set fell from 973,266,944 to 47,542,272 bytes after 300.28 s idle with the archive still connected. The complete run took 575.25 s.

The shorter batch test also passed in a separate process during the idle period. All 11 ordinary adapter tests, formatting and warnings-denied Clippy passed. The repeated searches used the same eight images. Sustained uncached inference, representative archive budgets and installed acceptance remain open.

## December 14, 2026 · Full desktop batch comparison

Set `OPENPHOTO_GEMMA_BUNDLE` to the verified CPU model directory. Set `OP_VARIETY_DIR` to a nonexistent child of an existing scratch directory outside the model. Run the following from Open Photo in the native development shell.

    cargo test --locked --manifest-path src-tauri/Cargo.toml --lib full_batch_archive_reference -- --ignored --nocapture --test-threads=1

The generator writes seven JPEGs with EXIF orientations 2 through 8, a transparent PNG and a `desktop-batch-v1` reference. The largest JPEG starts at 6250 × 4000 pixels, exactly the 25 MP host limit. Each image has a different RGB hash. The existing three-image comparison still uses its original format. The new Windows debug run took 198.56 s including fixture generation and bundle verification. Peak process working set reached 1,130,074,112 bytes.

Keep the same output directory. In Offline set `OFFLINE_TEST_GEMMA` to the same CPU model, then run the following from its project root.

    cargo test --locked --manifest-path crates/offline-native-ai/Cargo.toml --lib full_batch_archive_parity -- --ignored --nocapture --test-threads=1

Offline `1f7ea4b5f3854be501c1f11664a7412fad00a424` checked the ZIP member bytes, dimensions and decoded RGB hashes. Its CPU worker compared each 512-component result from each query against the reference. A separate test checked pixel placement for all eight EXIF orientations. The Open Photo profile guard, 11 ordinary Offline adapter tests and Clippy with warnings denied in both projects passed.

On this Windows debug run, all eight decoded images matched exactly. Every component of the eight query vectors and 64 image results matched within 5.56e-17 against a tolerance of 1e-5. One model load and eight image encodes served all eight searches. The first search took 173.42 s. The next seven took 1.06–1.16 s each. The test took 202.43 s overall, including preparation.

Offline's process working set peaked at 1,127,665,664 bytes. With the idle period shortened to two seconds, the worker released its lease after 2.22 s while the archive stayed connected. Working set dropped from 975,790,080 to 49,065,984 bytes and private bytes from 807,403,520 to 25,559,040. This measures one synthetic worker run. The installed launcher, normal five-minute timer, longer sessions and representative archive budgets remain open.

## December 14, 2026 · Desktop session lifetime

Offline local `aa8da84c2af41d769aa8787683bd4bb334bb60f8` now releases the model session and archive-bound image vectors after five minutes without work. The timer starts when processing finishes. The worker blocks without periodic checks while unloaded. Source revocation still wins over any queued request. A subsequent valid search reloads the verified model automatically. The first search after a long pause can take longer.

Eleven focused native tests, Clippy and the optional launcher build passed. The separate accelerated CPU test released its one-session lease after 2.17 s with a two-second idle limit. With the archive still open, the next request reloaded the model, repeated image inference and matched both reference vectors within 1e-5. This does not measure OS memory reclamation. The separate generated desktop dispatcher test finished in 131.26 s under the existing 300 s limit alongside Open Photo CPU work and Windows 4K playback. Seven identical 24 MP PNGs ranked in 43.15 s, with an unreadable eighth entry skipped. Changing the query took 1.20 s. Three different smaller images took 55.71 s and 1.00 s on repeat. Returning to the initial source required new image inference. Cancellation and archive isolation passed.

The ordinary launcher, host-owned archive admission and model pin are unchanged. Installed checks, sustained resource limits, broader parity and fallback remain open.

## December 13, 2026 · Desktop worker progress

Offline local `6fde32ecb8801e4781faf67c27f1039fdb75b7f8` runs a full desktop comparison on one worker ticket. It checks the active archive before processing and delivering results, and keeps skipped entries ordered. The interface polls for progress with a 200–800 ms delay and wakes on cancellation. Eleven native and 21 frontend tests passed, including a full batch without polling, skip ordering, failure, cancellation and the adaptive progress timer. Clippy, the optional launcher build and TypeScript passed. The generated CPU dispatcher test passed twice during concurrent Open Photo inference and 4K playback (153.84 s and 137.49 s, within the original 300 s deadline). It ranked seven byte-identical 24 MP PNGs with one inference and skipped the invalid entry. The repeat search with a different query took 1.00 s in both runs, compared with 2.41 s at the previous checkpoint. The three distinct smaller images took 70.01 s in the second trial and 0.80 s on repeat. These timings use a 200 ms test poll. The interface’s adaptive delay and installed performance require separate acceptance.

During the 30-clip project trial, the dispatcher completed in 113.29 s. All five Open Photo image/query pairs stayed within 1e-5 of the reference. These were synthetic CPU tests through the native dispatcher and a simulated editor bridge.

The standard launcher, host-selected archive limit, source verification and stored indexes are unchanged. Installed desktop acceptance, parity across more inputs, sustained resource use and Windows fallback remain open.

## December 13, 2026 · Desktop image reuse and AI scheduling

Offline local `144351444d24f1c9ae90bb228dd226d1808e8d74` keeps up to eight successful image vectors in the optional desktop worker. Each request still reads the selected entry through the verified handle and compares the digest of the compressed photo. Switching sources invalidates the in-memory cache. No pixels, queries, paths or persistent indexes are cached.

Nine adapter tests, Clippy, the opt-in launcher build and the generated desktop dispatcher test passed. The isolated test ranked seven byte-identical 24 MP PNGs with one image inference in 39.41 s including startup, skipped a malformed entry and completed another search in 2.61 s. A second archive with three different images needed three additional image inferences. Repeating that search took 1.40 s and returning to the original source required fresh inference. Cancellation passed.

During the 4K trial with both apps' CPU workers, the same generated dispatcher test finished in 113.18 s within the unchanged 300 s deadline. The first ranking and new query took 35.33 s and 2.41 s. The three distinct images took 50.29 s, then 1.40 s with a different query. The timing of these repeated images does not predict throughput on unique 24 MP collections.

Open Photo's opt-in generated parity probe now checks playback priority for the query as well as the image. Set `OPENPHOTO_TEST_STAGE_TIMING=1` for model and inference timestamps in that test. The timed trials exercise Gemma on CPU. The face, OCR and video sampling paths have separate tests. Installed integration, broader archives, sustained resource limits, hardware fallback and release approval remain open.

## December 13, 2026 · Opt-in Offline desktop integration

Offline ffa6806491694fa4b43d98c3ecbff7548b1f0a39 installs a provider only in its separate native desktop launcher. The Tauri command uses the same verified ZIP registry as the gallery. It selects up to eight JPEG or PNG entries and returns progress and ranked matches to Local AI search. Stop drops the active ticket. Switching source invalidates obsolete requests, and page reload clears the session. The dedicated worker requests below-normal Windows priority. The default build keeps existing search providers. The 512-component native vectors stay in memory and separate from saved text indexes.

The synthetic controller test compared seven 24 MP images against the Open Photo reference score, skipped an unreadable entry and excluded the ninth. It passed twice under the 300 s limit. Seven adapter, 14 archive and media, and 26 frontend checks passed along with Clippy, TypeScript, the launcher build and the production frontend bundle. Headless Edge used simulated replies to exercise progress, stop and retry at 460 and 960 pixels. The native dispatcher and renderer were tested separately. See Offline docs/NATIVE_PHOTO_ADAPTER.md for setup.

The Open Photo harness sent seven playback priority signals while the two native CPU test processes were active. They finished in 147.54 and 133.01 s including model loading and final verification. All ten generated 24 MP image and query pairs matched within 1e-5. Peak observed process working set was 1,064,325,120 bytes. The final 24 seconds of continuous playback ran after the CPU processes finished.

See [the playback measurements](PROJECT_EXECUTION_PIPELINE.md). Keep installed WebView2, representative archives and sustained CPU and memory acceptance open. No index migration, packaging, model publication or default activation.

## December 13, 2026 · Source lookup during model startup

Open Photo's five generated 24 MP image and search pairs matched all reference components within 1e-5. The largest observed absolute difference was 2.78e-17. The CPU process completed in 177.32 s including load and verification, with a sampled peak working set of 1,065,336,832 bytes. The harness forwarded five playback requests while the worker was live. Native reopen measurements overlapped model startup. Playback continued after the model process exited. See [the timing and idle comparison](PROJECT_EXECUTION_PIPELINE.md).

Offline now passes the validated JPEG or PNG buffer directly from the registered archive to native inference. The desktop response keeps its MIME type and Base64 payload. A separate 4 MiB padded PNG read profile in the desktop library averaged 158.05 ms before and 10.45 ms after in debug over ten reads each. The comparison excludes pixel decoding and inference. See Offline's docs/NATIVE_PHOTO_ADAPTER.md for the worker evidence.

Keep the desktop worker integration, representative archives, sustained performance and installed memory checks open.

## December 13, 2026 · Editing with active CPU inference

Open Photo retained the existing native model and admission policy. Offline remained at 443709d13a40746775c171fbe73be84f3611148f. The generated playback harness forwarded priority requests to the native CPU test. The initial two five-pair Open Photo runs matched all reference components within tolerance in 255.64 and 321.93 seconds. These timings include model load and final verification. The Offline archive-switch deadline is a separate test.

The final comparison reversed the order of the short trials. A second Open Photo model process was still finishing its five-pair run during most short starts, so absolute timings differ between batches. The long run used one active Open Photo CPU process at a time. The first five-pair run finished in 263.85 s, including startup and final model verification. Its replacement received playback signals during the last part of the long trial. Background work continued throughout. These debug comparisons do not establish an installed indexing rate.

See [the measured startup and playback results](PROJECT_EXECUTION_PIPELINE.md). The native test exercises checkpoint scheduling but does not replace installed-app acceptance or establish the final resource budget.

## December 13, 2026 · Worker lifetime and editor recovery

Offline `443709d13a40746775c171fbe73be84f3611148f` atomically swaps the registered owner and clears the waiting request. The worker keeps one verified model for its registry and bundle. Old tickets, members and active work remain subject to cancellation. Decoded content stays local to a request. Closed sources release the idle session. The first repeat of large_worker_switches passed in 139.79 s with the existing 300 s deadline. The query after returning to the first source took 1.06 s. A second run overlapped the 4K playback test. The three warm pairs took 18.41–22.70 s and the return query took 1.01 s. The stale member produced the same error as a direct read against the new source. The switch test and the idle revocation test passed together in 160.01 s.

Open Photo now checks the playback deadline during background semantic model loading and between inference stages for both photos and videos. A worker snapshots the current deadline, sleeps in slices of at most 25 ms and stops waiting when cancelled or when a foreground search is queued. A graph call already underway can still finish. Direct searches and database commits do not enter this wait.

For a standalone test process only, OPENPHOTO_TEST_PLAYBACK_STDIN enables one-byte playback events on standard input in the ignored concurrent_large_source_parity test. Send byte 1 for each video_playback_priority invocation from the generated clip harness. Each accepted signal is logged. Keep the test isolated from other tests that read stdin. The shipping command and the test use the same gate. See [playback evidence](PROJECT_EXECUTION_PIPELINE.md).

## December 13, 2026 · Editing while indexing

The video editor has no index dashboard. While the editor is open and no separate media detail is selected, useAiIndex stops its passive reporting timer. Configuration, direct requests, explicit refreshes, retries and background AI keep their existing lifetimes. Leaving the editor requests a current full report for that workspace before resuming normal polling. The fake-timer test covers three minutes of editing, an explicit refresh, return to the library and the next scheduled poll. Opening or closing the editor does not itself issue a pause or reconfigure command.

See the [4K comparison](PROJECT_EXECUTION_PIPELINE.md). The browser used a simulated desktop bridge. Real Open Photo and Offline CPU probes were scheduled sequentially to fit the available memory on a busy PC. This differs from the earlier simultaneous two-worker trials. The first two 24 MP Open Photo image/query pairs took 50.38 and 39.04 seconds. The third took 308.73 seconds. The fourth and fifth took 267.72 and 182.73 seconds respectively. All five comparisons stayed within 2.78e-17 of the CPU reference. Elapsed times include other system load. Follow up on worker progress under contention and verify installed playback and resource limits before signing off.

## December 13, 2026 · Opening a verified video during AI processing

The native OpenSource action holds media priority while opening a project. This defers new background AI units without interrupting active inference or preventing explicit searches. On Windows the editor hashes through a read-only handle held until source resolution. It still checks the registered root, validated path, asset size, SHA-256 and the physical file identity through both live handles. If exclusive read sharing or identity comparison is unavailable, the normal second hash remains. There is no persisted verification cache or change to export checks.

For the ignored opening_video_profile test, point OPENPHOTO_TEST_VIDEO_DIR at an isolated folder containing a generated motion.mp4. The test uses an in-memory project database and alternates normal resolution, handle reuse, reuse and normal resolution. The 540,562,848-byte fixture took 25.73 and 24.47 seconds for full rechecks versus 14.47 and 13.22 seconds with reuse in the first run. The second step on the verified path took about 2 ms. Debug timings include probing and hashing. They do not predict installed startup time.

Windows background indexing now requests below-normal scheduling for a CPU worker at its default priority while it owns a background permit. The worker restores the original priority before releasing the permit. A non-default priority stays untouched, and unsupported platforms use the same admission logic as before. This applies to the calling thread only. Explicit searches and unrelated processes keep their scheduling. An active inference is never forcibly stopped.

Alongside the [continuous video comparison](PROJECT_EXECUTION_PIPELINE.md), the generated 541 MB verification test averaged 44.78 s with a second hash and 27.57 s with the held handle at normal indexing priority. Both use the same new binary with the reuse option changed in the probe. Source verification, Open Photo 24 MP image and query inference and Offline archive switching ran in separate processes. The browser used a simulated bridge and could not signal those workers. The experiment measures contention on a single Windows PC. Installed playback, the desktop worker lifetime and representative archive budgets remain open.

With the scheduling change, repeated verification took 43.21 and 31.16 s versus 21.13 and 18.73 s with reuse, averaging 37.18 and 19.93 s respectively. Verification started alongside the AI workers and ended before the last browser sample finished. Both CPU workloads were still active at browser completion. Results can vary with other activity and OS caching. The 24 MP CPU image and query comparisons passed for Open Photo and Offline `ff6c4aa3d227e11847f5896cb216f781fc7fdd7a` with a maximum component delta of 2.78e-17.

## December 13, 2026 · Decoded image parity and 24 MP memory

Open Photo now consumes an owned RGB8 image during Gemma preparation. An already RGB 6000 × 4000 frame avoids a 72,000,000-byte copy. Other formats still convert to RGB. In the two-process [4K trial](PROJECT_EXECUTION_PIPELINE.md), the recorded Open Photo peak working set fell from 1,136,324,608 to 1,064,099,840 bytes. This is one paired observation with debug binaries, not a memory ceiling. Both processes stayed active through the browser samples. Both passed five-pair Open Photo and archive switching Offline checks against the same large reference with a maximum component error of 2.78e-17. Offline's three warm early queries completed in 1.33–1.55 seconds in the updated run.

To compare new encoded fixtures, set OPENPHOTO_GEMMA_BUNDLE to the verified CPU bundle. Set OP_VARIETY_DIR to a nonexistent child of an existing scratch directory outside the bundle. Run

    cargo test --locked --manifest-path src-tauri/Cargo.toml --lib varied_archive_reference -- --ignored --nocapture --test-threads=1

Keep OP_VARIETY_DIR, point OFFLINE_TEST_GEMMA at the same bundle and run Offline's ignored varied_archive_worker_parity from its native AI crate. Offline `ff6c4aa3d227e11847f5896cb216f781fc7fdd7a` built a temporary ZIP from the same bytes, checked registered archive access, compared dimensions and RGB hashes and ran its worker. A rotated 4032 × 3024 JPEG, mirrored 4097 × 513 JPEG and transparent 1537 × 2049 PNG matched exactly after decoding. All 3,072 components across three images and three text queries were within 1.39e-17 of the reference, below 1e-5. The fixtures cover CPU consistency. Desktop worker integration, representative archive loads and installed budgets remain open.

## December 13, 2026 · Cold playback during concurrent CPU inference

The opt-in Open Photo test ai_gemma::profile_tests::concurrent_large_source_parity uses OPENPHOTO_GEMMA_BUNDLE and an existing synthetic OPENPHOTO_LARGE_REPORT from large_source_reference. It checks the model key, generated RGB hash and both 512-component vectors against the reference for five passes. A single vision session retains the residency permit and releases inference admission between units. The test has no write path to the model or reference. Offline `1cf3ad0c46dc690cb207100ad1bd71eda1caecb7` ran tests::large_worker_switches against the same reference in a separate process.

In the first production frontend trial both engines were running when playback tests began and ended. Open Photo completed five 24 MP pairs in 19.24–26.58 s each. Its process peak working set reached 1,135,910,912 bytes. Offline returned three early queries in 1.36–2.27 s from pair submission. Both tests passed with maximum absolute difference 2.78e-17 against 1e-5. The opt-in test repeats one gradient. Treat these as debug workload observations. Desktop integration and representative archive budgets remain open.

The index dashboard sends the last full generation and revision on active polls. For the same enabled workspace and unchanged running worker, the native command returns the media priority flag without opening the databases or enumerating media. The next active poll at or after 12 seconds requests a full report even without progress. Worker completion, generation changes, new revisions, manual refresh and failure pages require full reads. Reports retain the revision from before the read so updates racing the database scan trigger another refresh.

See [editor measurements](PROJECT_EXECUTION_PIPELINE.md). The playback harness models progress over a simulated desktop bridge. The native workload ran independently, so the browser timings cannot measure the savings from the report change.

## December 13, 2026 · Search latency while editing

Offline `1cf3ad0c46dc690cb207100ad1bd71eda1caecb7` checks for one pending same-owner query between decoding a speculative image and starting model inference. The worker keeps its single CPU session and one waiting slot. Source changes, cancellation and ticket replacement are checked independently. After serving a query it can resume with the same decoded image. A later query can still wait for running inference.

Two independent debug processes stressed this machine concurrently with six generated 4K starts in headless Edge. Each processed the same 24 MP gradient and three warm query pairs. In the baseline the last operation was the query and the pairs completed in 22.12–24.54 s. The first updated trial returned queries in 1.48–1.64 s from pair submission, with both results available in 21.17–22.74 s. Maximum component difference stayed at 2.78e-17. Each process reported an observed peak working set around 1.06 GB at browser completion. The two-process load is a test configuration. There is no change to the per-process model limit or the installed Offline backend.

Open Photo delays new background units for 1.5 s on opening, playing, buffering or seeking. Bursts are coalesced at the UI and the deadline expires without any release message. Search remains eligible and active inference can finish. The browser trial uses a mock desktop bridge. Native tests separately verify deadline renewal, overlap with exports, search admission and expiry. Desktop integration, installed budgets and representative media remain open.

A repeat with the final frontend returned the six queries in 1.68–2.03 s, with both results in 22.15–24.40 s. Both workers also passed source switching and vector checks. These are observations on one computer, with variable contention.

## December 13, 2026 · Editing during CPU indexing

Open Photo prioritizes photo previews and copies, video preview work and export across overlapping jobs. A running AI unit finishes normally. Background and batch units check for media activity again when acquiring inference capacity. Direct search keeps its existing admission path. The dashboard explains this pause. Index reports group saved items by root in one pass, retaining separate totals for overlapping roots. The counts-only debug probe measured 149 ms for 50,000 entries across 100 roots, excluding database reads.

Offline `781c42811f3baec63c9846908afd4e35d8df8198` gives queries and explicitly requested photos priority over one queued speculative photo. The displaced ticket reports deferral and its owner can resubmit. A running photo can still delay a query. Three warm photo/query pairs completed in 16.32, 17.29 and 15.57 s in the [concurrent playback trial](PROJECT_EXECUTION_PIPELINE.md). Maximum vector component difference stayed at 2.78e-17 against 1e-5. The worker's observed peak working set at the end of browser testing was 1,064,935,424 bytes. Both processes ran on one Windows PC. The repeated generated image and simulated desktop bridge leave representative workloads, desktop ownership and installed resource budgets open for #128.

## December 13, 2026 · Large photo and archive switching

Offline `f9564606da692b5101eefe05ed37dfcf125590aa` can change the registered source on the same worker thread. It drops pending work, invalidates old tickets and retires the previous graphs before starting inference for the new archive. Dropping a queued ticket also makes room for the next request. The desktop caller still owns registration and closure.

Open Photo generated a 6000 × 4000 RGB gradient. Offline generated the same image and read it from a verified synthetic PNG archive under its existing 4 MiB member and 25 MP decode limits. RGB hashes matched. Reference file SHA-256 was `d9b3c9ff77669b18491a78e22da7f98b247abe59cfbc0e1261509dbdb075d797`. Maximum absolute difference across the image and query vectors was 2.78e-17 against 1e-5. The worker switched A → B during loading, rejected both old tickets, then returned B → A while a second large photo was in flight. A separate small-image test checked idle release.

| Debug process on this PC | Observation |
| --- | --- |
| Open Photo CPU image after model load | 14.39 s |
| Open Photo peak working set | 878,190,592 bytes |
| Offline switch, load and process large image | 30.44 s |
| Offline switch back, load and query | 16.72 s |
| Offline observed peak working set | 807,182,336 bytes |

The time intervals include different work. These single runs establish a local reference. Keep [#128](https://github.com/MieleMadness/Open-Photo/issues/128) open for desktop ownership, installed memory and latency budgets and sustained mixed workloads. Keep existing encrypted indexes and the default backend unchanged.

For reproduction, set `OPENPHOTO_LARGE_REPORT` to a new report path outside the model directory. Set `OPENPHOTO_GEMMA_BUNDLE` in Open Photo and `OFFLINE_TEST_GEMMA` in Offline to the verified local bundle. Run these commands in their respective worktrees.

```powershell
cargo test --offline --locked --manifest-path src-tauri/Cargo.toml --lib ai_gemma::profile_tests::large_source_reference -- --ignored --exact --test-threads=1 --nocapture
cargo test --offline --locked --manifest-path crates/offline-native-ai/Cargo.toml --lib tests::large_worker_switches -- --ignored --exact --test-threads=1 --nocapture
```

## December 13, 2026 · Background worker

Offline `70479b305cdad17135c58c2b54240aef1b900115` on `codex/milestone-11-native-0363` adds an opt-in background worker around the pinned adapter. One running request and one queue slot bound an individual worker. The caller can drop tickets or the worker to cancel at checkpoints. A closed source invalidates buffered results and releases the idle session. The ordinary desktop backend and encrypted indexes are unchanged.

Five adapter tests passed with two optional probes excluded. The separate worker test compared a generated red square and matching query to the existing Open Photo CPU reference within 1e-5 per component. A repeat run finished in 30.19 seconds and reached a sampled peak working set of 736,874,496 bytes for the debug test process. Formatting and warnings-denied Clippy passed. This single-machine test does not establish the installed budget. Verify desktop workspace ownership, repeated switching, representative resource limits and rollback before activation.

## December 12, 2026 — Offline native photo consumer

The owner authorized starting [milestone 11](https://github.com/MieleMadness/Open-Photo/issues/128) while [milestone 10](https://github.com/MieleMadness/Open-Photo/issues/127) stays blocked on an unsupported Windows machine. This work uses the CPU-only Gemma path. No hardware or release check was waived.

| Verified input | Revision |
| --- | --- |
| Open Photo 0.56.166, local integration/milestone-9-p0 | `dbb63be4f624ac08b52d61d1e561b69558c6eb41` |
| Offline 0.36.3 base, codex/offline-integration | `544d73d1138fbd03a3c4a21a9280bad26d8a3e6a` |
| Offline adapter, local codex/milestone-11-native-0363 | `4f27aeb458c6dfb2ee9bb86cfce48bf5724bb4b5` |
| Pinned private core 0.1.0 and native 0.1.1 | Open Photo `97670100cf46894288837c40f76fa18a031d7f8b` |

The original 0.26 comparison below is historical. The active Offline checkout advanced during testing. The first isolated 0.36.2 consumer passed at `c6d27e9349b97516a907ca0abedc03fee33b6338`. The 0.36.3 rerun updated only the host version in the separate consumer lock. Offline 0.36.4 (`806da4953`) subsequently changed the Windows test host and version metadata without changing `src-tauri/src`. Reconcile the latest branch before integration. The existing checkout was left untouched.

Offline's `scripts/prepare-native-ai.mjs` reads only the pinned Git objects from a local checkout or full mirror. The package trees match the current Open Photo sources. No source fork, absolute dependency path, model download or package publication is needed. A modified scratch copy was rejected. The consumer build also checks both Cargo manifests, both Rust libraries and the Gemma asset registry by SHA-256.

The `offline-native-ai` consumer depends on Offline's opt-in native host interface. Offline owns the verified ZIP handle, session token, member name/index checks, JPEG/PNG admission, 4 MiB and 25 MP limits, cancellation and any future storage. The consumer applies orientation, checks the source throughout inference and admits one CPU session with one intra-op thread. The 512-component native results stay in memory with a separate space identifier. No desktop command, default backend, encryption, existing 768-value index, app lockfile or approval was changed.

### Local verification

Rust and Cargo 1.99.1 on Windows x64, cached dependencies, pinned bundle. Exact Rust 1.92 was not tested. Open Photo's `native_cpu_phase_profile` generated three synthetic RGB cases and queries with repeated encodes. Report `m11-open-photo-dbb63be4f.json` has SHA-256 `26c045cad24ef999158cb2cf62b975da0631c5e38f9ac45eaf27bc54e97f7fd8`. See `docs/NATIVE_PHOTO_ADAPTER.md` on the Offline branch for commands.

- Offline decoded a red square, landscape gradient and checkerboard from a generated ZIP. All RGB hashes matched. The maximum absolute component delta for three images and three queries was 2.78e-17 against a 1e-5 limit.
- The probe rejected a second session, canceled after vision inference, reused the session and suppressed a late query after source closure. The synthetic archive and model hashes were checked again. Peak working set for the 0.36.3 debug test process was 942,014,464 bytes. This is a single process observation, not an installed memory budget.
- Both host revisions passed 81 native tests with two optional tests ignored. The 0.36.3 adapter passed four ordinary tests plus the separate inference test. Adapter Clippy with warnings denied, formatting and diff checks passed.

Keep #128 in progress for the worker integration and resource review. The normal desktop build continues using its existing backends. Test encrypted persistence, isolation and rollback under #129 before any migration. No personal data, remote CI, packaging or release was involved.

## Historical checkpoint — local 0.56.145

## Recommendation

Prioritize one shared AI engine now. Freeze its contract, extract the deterministic code, finish runtime/cancellation/resource behavior once, then connect Offline through a small native adapter. Neither entire application needs to be finished first. One source of algorithm fixes, model-space rules and synthetic regression fixtures should reduce repeated development/debugging and token use after the initial extraction. App integration, archive safety, encryption and release acceptance still need separate verification; no numerical cost saving is promised.

## Inspected implementations

Open Photo was inspected at `a2e08d8735def12fdf8d62431328acf49a5da380` (0.56.144). Offline's relevant source files were verified against `e952664d1e2b46a892da4061bbe734eef30b3b42` in `MieleMadness/offline`, branch `feature/face-person-names-0.26.0`. Offline was inspected read-only; no Offline files/settings/archives were changed or tests rerun here. Selected file hashes and exact-head matches are retained in the workspace's `audit-output/offline-shared-ai-audit.json`.

| Area | Open Photo | Offline at the inspected snapshot |
| --- | --- | --- |
| Gemma runtime | Native Rust ORT rc.15 with pinned q8 ONNX text/vision artifacts | MediaPipe Universal Embedder 1.2.2 adapter; local Ollama fallback |
| Bundled Gemma readiness | Existing pinned ten-file bundle tested with native synthetic inference | `models/approved-embeddinggemma2.json` still `pending-verification` for the LiteRT/MediaPipe bundle |
| Saved vector contract | Native 768 output truncated/renormalized to 512; revision/preprocess/decoder-policy keys | MediaPipe photo/text vectors are 768; model-revision binding in encrypted indexes |
| Media admission | Original filesystem source identity, decode/orientation and 50 MP limits | Owner-bound original ZIP/member checks, JPEG/PNG, 4 MiB and 25 MP bounds |
| Storage/publication | Private application databases and AI-generation/source-version fences | Family/workspace encryption, optimistic revisions and archive/model/page contexts |
| Faces | Native YuNet 2026may + SFace | ONNX Runtime Web, YuNet 2023mar + SFace |

The SFace artifact hash matches across both registries, but detector versions and runtime/preprocessing differ. This is an opportunity for shared alignment/normalization fixtures later, not permission to mix saved face vectors or person data. Sharing a model family name or dimensions alone is not proof of vector-space equivalence.

## Implemented first extraction

`crates/miele-photo-ai-core` version 0.1.0 is a private, dependency-free Rust library. Open Photo consumes it via an exact-version relative Cargo dependency; its duplicate Gemma numeric implementation was removed. The package owns canonical query formatting, bounded RGB patch/position preparation, the reference-compatible affine sampler and native-output validation/512-value normalization. It accepts already oriented RGB bytes, so it has no Tauri, decoder, file, ZIP, database, profile or runtime dependencies. Standalone consumer tests compile without either app.

Offline's `src-tauri/src/ai_pack.rs::clean_name` rules were adapted into the common `valid_asset_name` helper. Open Photo now applies those canonical naming checks to its compiled model manifest before reading assets. Checksums/publisher approval remain separate; Offline's pending model approval was not changed or bypassed.

The core's 50 MP ceiling does not relax Offline's stricter 25 MP/4 MiB limits. Open Photo retains all decoder/orientation, pinned-artifact and source/publication guards, model key, one-thread CPU setting and existing caches. The package includes no model weights and performs no network/filesystem/database access. Host-specific security checks stay outside it.

## What should be reused next

1. The subsequent [0.56.146 extraction](SHARED_NATIVE_AI_0_56_146.md) moves pinned ONNX sessions, tokenization and bundle verification into a native package using this core. It accepts a host-owned ORT environment and bounded thread options, with cooperative cancellation callbacks. The [0.56.147 follow-up](GEMMA_GENERATION_CHECKPOINTS_0_56_147.md) connects background-photo generations to those callbacks. The [0.56.148 follow-up](GEMMA_SEARCH_CHECKPOINTS_0_56_148.md) connects workspace foreground query cancellation as well. Other admission paths and aggregate resource policy remain next. Keep Tauri commands, data paths and app-state locks outside the package; avoid starting a second native Gemma fork in Offline.
2. Connect an Offline native adapter after synthetic parity and resource acceptance. Keep Offline's existing archive/member/owner validation before decoding and its encrypted per-family storage afterward. Rebuild into a separately identified 512-value native space; preserve existing 768-value encrypted indexes. Never relabel or truncate saved vectors to pretend they came from the new backend. Offline's text-document batching/prefix path also needs explicit coverage; the current core supplies search-query formatting, not its complete text-indexing service.
3. Pin both app dependencies to the same reviewed package revision/version at an authorized publication checkpoint. The core currently lives in Open Photo and Offline does not consume it yet. Do not commit a developer-specific absolute sibling path or copy source into both repos. A dedicated shared repository/package can follow once a second adapter proves the boundary; no repo/package publication occurred here.
4. Share identical content-addressed model files/fixtures where distribution policy allows. Retain independent private indexes, keys and family/profile data. Common code does not require a shared mutable AI service, profile store or embedding database.

Offline's encrypted paging/revision validation is useful as a storage design reference, and its bounded ZIP reader is already the correct host boundary for imported photos. These should remain app-owned rather than being imported wholesale into Open Photo's filesystem media workflow. The same applies to Open Photo's XMP/source-generation publication protections: share cancellation contracts, retain app-owned commit decisions.

## Compatibility and validation limits

The pure core declares Rust 1.77 and uses no production dependencies; validation uses the installed 1.99.1 workspace toolchain, not a separately installed MSRV toolchain. Offline declared Rust 1.77.2 at the audited snapshot; the tooling follow-up below raises its requirement to 1.92. The inspected installed `ort` rc.15 manifest requires Rust 1.92 and `image` 0.25.10 requires 1.88. A full native adapter migration must still align dependencies and verify that backend against the declared minimum; current shared-core portability is not proof of full native-backend compatibility.

The first extraction is not a finished cross-app inference integration. Runtime/session loading, model manifests, active cancellation and resource scheduling remain in Open Photo for the next extraction. Offline's encryption and AI approval gates remain intact. GPU, real-library quality/resource, Windows installer/offline acceptance and authorized exact-head CI remain separate release gates. No push, PR, remote CI or merge is part of this checkpoint.

Final local verification: **five standalone core consumer tests passed**; **857 Open Photo native tests passed, 13 ignored**, no failures (60.53 seconds). The separate native red-image/query comparison passed its unchanged reference tolerance and exact input hashes. A second actual native probe performed six image and nine query encodes across three generated cases; all saved image/query vectors matched the pre-extraction baseline exactly (maximum component delta 0, minimum cosine 1), with identical model/fixture keys. This checks behavior preservation, not cross-build performance or representative accuracy.

Core and app Clippy on all targets with warnings denied, TypeScript `--noEmit`, Rust formatting, PowerShell parsing, version alignment and Git whitespace checks passed. All 68 original mixed-worktree preservation hashes were unchanged. App/workflow versions are 0.56.145; the core has its separate 0.1.0 API version. No frontend source/IPC shape changed, so frontend tests/production build were not repeated. No Offline build/test, personal-library inference or new model download occurred.

Workspace evidence: `audit-output/shared-photo-core-tests-final2-0.56.145.log`, `shared-photo-native-final-0.56.145.log`, `shared-photo-inference-0.56.145.log`, `shared-photo-core-clippy-final-0.56.145.log`, `shared-photo-native-clippy-final-0.56.145.log`, `shared-photo-core-comparison-v1.json` and `offline-shared-ai-audit.json`. Actual inference/profile reports are under the existing D: generated Gemma evaluation root (`results-v1/windows-shared-core-inference-v1.json`, `shared-core-profile-v1` and `shared-core-comparison-v1.json`). Earlier diagnostic/failed-attempt logs remain separate. Source fingerprints for profiling now include the shared package so later comparisons cannot silently omit changed core code.

## Subsequent toolchain alignment

At the user's explicit request, Offline commit `8ce4ca68129b96e1a60999417cfc7692c0c998e4` raises its declared minimum to Rust 1.92, updates prerequisites and records compiler/Cargo versions in its on-demand Windows CI. Local Rust/Cargo 1.99.1 passed 53 native tests, with two optional Ollama tests ignored. Exact Rust 1.92 compiler acceptance was not run. No compiler/model download, AI-backend/index migration, app-version change or remote CI occurred. Offline remains v0.26.0 on its existing MediaPipe/Ollama paths; native shared-session adoption is still the next development step. The initial read-only source audit above remains a historical record of the earlier head.
