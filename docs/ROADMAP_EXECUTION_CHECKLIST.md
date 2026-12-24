# Open Photo numbered development checklist

## December 23, 2026 · Reusing completed photo recognition

Offline `a48606b0a7f3151f37de7ea016128c98a9253021` uses unchanged shared engine 0.1.23 at `73e7568c46cba50aaa857bbd4430a036d2b05915`.

With ten competing tasks, searching three already processed photos took 97 ms on average, down from 12.80 s. The mixed workload used 48.8% fewer CPU-seconds and finished 51.4% sooner. Its average CPU utilization rose from 17.08% to 18.00%. These savings depend on reuse. New photos still need full recognition. See the [comparison and cancellation checks](SHARED_AI_WITH_OFFLINE.md).

## December 23, 2026 · CPU use during active image recognition

Offline `9825e1191f0374548b1600f0805b8a085a34a391` uses shared engine 0.1.23 at `73e7568c46cba50aaa857bbd4430a036d2b05915`.

The Windows worker keeps its existing four vision threads and three text threads. Tests of a smaller pool and fewer preferred helpers lowered the CPU percentage by slowing recognition. Disabling Windows dynamic priority boosts did not reduce CPU use. Model, memory policy, cache keys and search behavior are unchanged. See [measurements and limits](SHARED_AI_WITH_OFFLINE.md).

The rebuilt release test worker (`7732D0C8D0295B84CF57F17E0CE45CFE0A139CF712E73E15AC54281EF241A59B`) passed the ten-task desktop suite. All eight searches matched the generated reference within 1.2 × 10⁻⁷. The first search took 50.56 s, including 48.16 s of recognition at 25.20% CPU. Peak working set reached 591.31 MiB. Sampled private commit peaked at 336.09 MiB and measured 21.21 MiB five seconds after unload. The competing tasks processed 15,943 MiB/s across the search test. This separate run is a functional check under different conditions.

Four interrupted archive reads, an active graph interruption, a switch and seven consecutive restarts passed. The slowest graph stop took 68.27 ms and replacement vision started within 525.29 ms of cancellation. A switched archive produced ranked results in 7.07 s. Verification took at most 708 ms. All 19 shared library, 24 adapter and 17 report tests selected for this checkpoint passed. Cross-device checks, resource budgets and installed acceptance remain open.

## December 23, 2026 · Less waiting in CPU matrix multiplication and attention

Offline `8152f4384dd4c81239bab3eac5098c7f6055251e` pins private library 0.1.23 at `73e7568c46cba50aaa857bbd4430a036d2b05915`. Run the desktop checks from Offline using `docs/NATIVE_PHOTO_ADAPTER.md`.

The optional Windows desktop worker temporarily raises the priority of its three existing vision helpers during explicit recognition. In two starts per build with ten competing tasks, eight photos took 54.03 s to search, down from 62.71 s. With eight tasks the mean fell from 48.70 to 46.61 s. Both comparisons used less total CPU time, with slightly higher utilization while active. Peak working set stayed near 590 MiB. These results cover one Windows PC.

## December 23, 2026 · Per-image recognition under CPU contention

Offline `722852fccf41420d4504eaea20274eef700fc147` continues to use shared library 0.1.22 at `d037c73129a327f41a9ae8535ef97a340753c7a4`. This Open Photo revision adds an opt-in synthetic operator profile under `tests/vision.rs`. Reproduce the desktop checks from Offline using `docs/NATIVE_PHOTO_ADAPTER.md`.

The optional Windows CPU worker now gives its dedicated thread a short priority increase for the final calculation of an uncached photo in a desktop search. Vision keeps its previous scheduling. In two starts per setting the final calculation averaged 124 ms less per photo with eight competing tasks and 166 ms less with ten. First searches averaged 75.83 versus 75.68 s and 88.64 versus 83.65 s respectively. A 14.02 s individual recognition still occurred. The desktop report can check each photo without exposing names.

## December 22, 2026 · Reusing verified graph inputs during CPU startup

Offline `665adc4eba0f2fc1c73fca94a6c9c12de8fc6360` uses shared library 0.1.22 at `d037c73129a327f41a9ae8535ef97a340753c7a4`. Reproduction commands are in Offline `docs/NATIVE_PHOTO_ADAPTER.md`.

The streamed CPU loader now reuses the verified graphs and constants. Each load avoids four file opens and 1,324,284 bytes of repeat reads. Across 32 fresh starts, mean text setup fell by 54 ms at eight competing tasks and 130 ms at ten. Total loading time was mixed and peak working set rose about 1.5 MiB. All 21 updated desktop restarts and 24 search passes succeeded. Under ten competing tasks both complete first searches were slower than the control. No 30-second verification delay recurred. The test report can now flag a stall during any model load, including restarts.

## December 21, 2026 · Model verification without repeated registry locks

Offline `f54c19b29ae77c23a1b3fec4b80907d7b3740044` uses shared library 0.1.21 at `2970e7d390bafce4f973a5cbb74538a8fbea7982`. Reproduction commands are in Offline `docs/NATIVE_PHOTO_ADAPTER.md`.

Offline now checks the admitted ZIP source without taking the registry mutex around each 64 KiB model read. The verified source can still be revoked during loading. The guard passed a test with the registry locked by another thread. The original 30-second delay did not recur in 30 updated loads or 12 controls. Its cause remains unconfirmed. Isolated verification was similar at eight competing tasks and averaged 100 ms longer on the updated diagnostic worker at ten. All 14 consecutive restarts and 16 search passes succeeded. The new timing breakdown separates host callbacks from file checks and open delays.

## December 21, 2026 · Repeated restarts under CPU load

Offline `5d2a863cc2b4df67747ef94190e5436be1113a9d` adds `scripts/test-native-desktop.ps1`. Reproduction steps and optional measurement limits are in Offline `docs/NATIVE_PHOTO_ADAPTER.md`.

A new Windows CPU check runs synthetic ZIP cancellation, source switching, seven consecutive restarts and full desktop vector comparisons. Across three loaded runs all 21 consecutive restarts recovered and all 24 search passes matched the Open Photo reference. The slowest repeated interruption took 159.51 ms and the slowest return to image processing took 1.11 s. One verification took 30.02 s, including 29.38 s outside the timed reads and hash updates. The cause remains open. These are measurements on one PC with the same worker. Cross-device and installed acceptance remain open.

## December 21, 2026 · Stop during ZIP member reads and measure model verification

Offline `f90723c27f9e5719d278f228c4b1aef337dae429` uses shared library 0.1.20 at `3d227eb6781a56c8c1c969996449040a20dd2035`. See Offline `docs/NATIVE_PHOTO_ADAPTER.md` for the reproduction commands.

Offline now checks Stop while reading a selected ZIP member, including while decompressing it. In 12 trials on a generated 60,008-entry ZIP, interrupted reads returned within 12.8 ms and a replacement scan produced a ticket within 106 ms. In the two tests with eight and ten competing tasks, active inference stopped in 24.9 and 25.2 ms. The replacement image calculations began in 458 and 435 ms. Seven separate restarts on one archive took 6.6–75.4 ms to interrupt and 404–609 ms to resume image calculations. All eight full searches and 56 repeat queries matched the reference within 1.2 × 10⁻⁷. First-search times were mixed and CPU time was slightly higher. The earlier 7.47 s verification delay did not recur. Shared library 0.1.20 adds diagnostic timings to help investigate future stalls. Cross-device and installed acceptance remain open.

## December 20, 2026 · CPU tokenizer initialization under load

Offline `9db40c8b227e953090961edc21d09adf59989bf1` uses shared library 0.1.19 at `f2006a1867138d068cd0eca033d5c4fe01a4acaf`. See Offline `docs/NATIVE_PHOTO_ADAPTER.md` for the sampling procedure and reproduction commands.

The shared tokenizer now reads the pinned merge pairs directly from the bytes checked during model verification. Across 48 fresh starts on one Windows PC, mean tokenizer setup fell 28% with eight competing tasks and 30% with ten. Mean model load fell 18% and 17%. Startup CPU time fell 9–11% and peak working set at readiness fell 36%. Utilization during the shorter load rose by less than one percentage point. In 16 full searches, mean first search time was 0.2–0.7% longer. CPU time was slightly lower and peak working set was within 1 MiB of the previous build. One 7.47 s verification delay remains unexplained. Cross-device and installed acceptance remain open.

## December 20, 2026 · CPU vision graph initialization under load

Offline `3f9b16aa63192530ca6635373929710a37334841` uses shared library 0.1.18 at `39157c0700bbe48aa91961e9307a38bd7bbb3bc0`. See Offline `docs/NATIVE_PHOTO_ADAPTER.md` for the sampling procedure and reproduction commands.

The streamed CPU vision model now reads 65 constants together and shares one external range across 113 projections. Across 32 isolated starts on one Windows PC with eight and ten competing tasks, mean vision initialization fell 79% and 84%. Total model load fell 13% and 21%, and startup CPU time fell 24% and 27%. Peak working set at readiness rose about 1 MiB. Across 16 full searches, mean first search time changed by less than 0.5%, CPU utilization held near the previous level and peak working set fell 2–4 MiB. The slowest complete searches took longer. Cross-device and installed acceptance remain open.

## December 20, 2026 · CPU text graph initialization under load

Offline `cbb292580117a62dc23346efdbcc15ec7ab29ada` uses shared library 0.1.17 at `ecce426fc0a4757b9d2327a4eb397164325b1c2f`. See Offline `docs/NATIVE_PHOTO_ADAPTER.md` for the sampling procedure and reproduction commands.

The shared CPU text graph now reads its small constants together and shares one external range for the 146 projection matrices. In 32 fresh model starts on one Windows PC, mean text initialization fell 83% at both eight and ten competing tasks. Total model load fell 15–16%, startup CPU time fell 26% and peak working set at readiness stayed near 236 MiB. In 12 full desktop searches, CPU time per search was similar and peak working set stayed within about 2 MiB of the previous build. Average CPU utilization during the shorter first searches rose by 1.8 and 0.3 percentage points respectively. Cross-device timing and installed acceptance remain open.

## December 20, 2026 · CPU model startup under heavy load

Offline `924132765b8e4233eb4df1542983584861e31d7c` uses shared library 0.1.16 at `f7b615e9f4ae4c86d5445164a99f12136ce82eef`. See Offline `docs/NATIVE_PHOTO_ADAPTER.md` for the sampling procedure and reproduction commands.

The shared engine now loads the verified BPE tokenizer directly. Across 32 isolated starts on one PC, startup sample standard deviation fell from 285 to 232 ms with eight competing tasks and from 802 to 258 ms with ten. Startup CPU time fell about 20% and peak working set fell about 153 MiB. In 12 complete desktop searches the model also started more consistently, with lower CPU utilization during startup. Mean first searches were faster, but total search times varied more and mean CPU utilization over the whole search rose by about half a percentage point. Cross-device timing and installed acceptance remain open.

## December 20, 2026 · CPU vision scheduling under heavy load

Offline `a6512fdfab4c831fbee68ce027727ef559cb0dbf` uses shared library 0.1.15 at `f41e88bbb6ffdd07ae9e72590a691ca5838db744`. See Offline `docs/NATIVE_PHOTO_ADAPTER.md` for the sampling procedure and reproduction commands.

Keep the existing CPU scheduling policy. Across 16 fresh CPU searches on one PC, larger vision work blocks reduced mean first-search time from 77.37 to 72.51 s with eight competing tasks and from 85.18 to 83.80 s with ten. First-search sample standard deviation rose from 4.88 to 8.93 s and from 0.77 to 5.24 s respectively. Average CPU utilization rose slightly and mean peak working set stayed near 600 MiB. Offline exposes the alternative only in tests. Cross-device and installed checks remain open.

## December 20, 2026 · First CPU search timing variation

Offline `5c53200e50b18ff379146e98a630ccf7340a5cbf` uses shared library 0.1.14 at `3ad19dfbca16c4b9b01499109ba67be7619e075c`. See Offline `docs/NATIVE_PHOTO_ADAPTER.md` for the timings, scripts and reproduction steps.

The nine-group CPU vision experiment used 2.9% less recognition CPU time with eight new background tasks. Mean recognition fell from 53.59 to 52.01 s, but sample standard deviation rose from 2.10 to 4.79 s and the slowest run took 56.59 versus 55.23 s. The same photos varied more between starts. Mean recognition utilization changed from 23.3% to 23.5% and peak working set from 598.7 to 602.0 MiB. A separate ten-task check also saved CPU time with wider variation. Keep the existing launcher behavior. The new allocator is available only in Offline tests. Cross-device timing and installed acceptance remain open.

## December 20, 2026 · First CPU search under load

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. For eligible foreground CPU searches, the optional Offline worker now prepares the two graphs and tokenizer together after verification. Across eight matched runs with eight newly started competing tasks each, model load fell from 10.89 to 6.55 s and repeat queries from 294 to 172 ms. First searches averaged 92.49 s before and 90.35 s after, with nearly unchanged medians. First-search CPU time fell 1.2%, average utilization rose from 14.7% to 14.9% and peak working set rose 3.2 MiB to 599.7 MiB. Timing consistency, other hardware and installed acceptance remain open. See [measurements](SHARED_AI_WITH_OFFLINE.md). #127 and #129 remain blocked.

## December 17, 2026 · CPU-only recognition memory

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. The optional Offline CPU worker now processes feed-forward rows in three groups. With six continuous background tasks, peak working set fell from 652 to 592 MiB and the first search improved from 51.97 to 49.26 s with nearly unchanged active CPU use. With eight freshly started tasks, recognition utilization fell 8.4% and peak private commit fell from 467 to 348 MiB, but first searches averaged 59.89 s versus 56.95 s. A separate pair with eight continuous tasks was faster. Keep latency under variable load, other hardware and installed responsiveness open. See [measurements](SHARED_AI_WITH_OFFLINE.md). #127 and #129 remain blocked.

## December 17, 2026 · CPU use during photo searches

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. The optional Offline search worker decodes compressed model weights as needed. Under eight competing tasks, the Windows GPU test used 16% less CPU during recognition and averaged 20.86 s for the first search and 235 ms for repeats, down from 22.16 s and 461 ms. Peak working set stayed near 660 MiB and retained private commit near 49 MiB. The regular CPU-only path under six competing tasks finished 12% sooner with 10% less CPU time but first-search utilization rose from 24.05% to 24.63% and peak working set rose from 632 to 652 MiB. These are small synthetic samples on one PC. Installed responsiveness and other hardware remain open. See [measurements](SHARED_AI_WITH_OFFLINE.md). #127 and #129 remain blocked.

## December 17, 2026 · Photo searches under CPU contention

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. Under eight competing tasks, the GPU diagnostic completed first searches in 18.7–20.6 s. Both controls stalled for much longer. A separate trial averaged 28.3 s before and 19.8 s after. The normal CPU-only pair with six competing tasks took 55.5 and 50.9 s. Total CPU time and retained memory were similar, with higher CPU utilization while running. Keep installed responsiveness and other devices open. See [measurements](SHARED_AI_WITH_OFFLINE.md). #127 and #129 remain blocked.

## December 17, 2026 · Memory after model unload

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. The optional Windows adapter requests memory back once the model unloads. In eight matched GPU tests, private commit five seconds later averaged 49.2 MiB, down from 54.0 MiB. Most of the earlier 295 MiB reading cleared within three seconds even without a change. First search averaged 15.51 s versus 15.28 s and recognition used 0.313 versus 0.323 logical processors. Both apps keep CPU recognition by default. Installed budgets, other devices and timing under heavy load remain open. See the [unload measurements](SHARED_AI_WITH_OFFLINE.md). #127 and #129 remain blocked.

## December 16, 2026 · Image transfers during recognition

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. The Windows test kept the full-width vision activation on the GPU. Compared with 0.1.7, average first-search time fell from 18.85 to 16.99 seconds and active recognition CPU use fell 48%. Peak dedicated graphics memory stayed near 573 MiB. Keep slower repeat queries under load, cancellation variability and higher private commit after release open for review. Both applications still run Gemma on CPU. See the [comparison and lifetime tests](SHARED_AI_WITH_OFFLINE.md). #127 and #129 remain blocked.

## December 16, 2026 · Memory use during GPU recognition

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. [GPU memory tests](SHARED_AI_WITH_OFFLINE.md) reduced sampled peak dedicated graphics memory from 1,208 to 572 MiB with unchanged recognition CPU utilization. First searches took 4.5% longer at the median and 12% longer on average than in the earlier GPU test. Keep speed and hardware acceptance open. Both applications still use CPU for Gemma. #127 and #129 remain blocked.

## December 16, 2026 · Image recognition on Windows

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. [Test results](SHARED_AI_WITH_OFFLINE.md) show substantially lower CPU utilization and faster first searches in a DirectML diagnostic on one machine. Memory costs and restart timing require further evaluation. Keep Gemma on CPU in the applications. #127 still needs an independently unsupported device. #129 remains blocked.

## December 16, 2026 · Active CPU use during photo search

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. [Stage measurements](SHARED_AI_WITH_OFFLINE.md) show a 2.3% decrease in active CPU use over eight first searches on one Windows PC. A smaller text pool slowed repeat calculations. Simulated client timing tests passed with an earlier result check. Keep installed and representative hardware acceptance open. #129 remains blocked.

## December 16, 2026 · Skipping unused vision patches

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. The [shared CPU library and Offline tests](SHARED_AI_WITH_OFFLINE.md) matched all reference values within tolerance. Search time was similar across eight trials without added load. Both loaded pairs used less total CPU time, with mixed active utilization. Keep installed and representative hardware acceptance open. #129 remains blocked.

## December 16, 2026 · Distinct photo inference

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. [CPU and ranking tests](SHARED_AI_WITH_OFFLINE.md) passed on eight distinct synthetic photos. The first search took 36.6% less time with 15.3% more total CPU time on a plugged-in Windows PC. Installed responsiveness and representative resource limits remain open. #129 remains blocked.

## December 16, 2026 · ZIP scan cancellation and sustained search

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. [Early Stop and 129 searches](SHARED_AI_WITH_OFFLINE.md) passed locally. The model released after the normal five-minute idle interval. Verify installed responsiveness and representative resource limits before acceptance. #129 remains blocked.

## December 16, 2026 · First search CPU use

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. [The new tests](SHARED_AI_WITH_OFFLINE.md) verified savings for files with identical oriented pixels and for large ZIP directory reads. Eight distinct photos still needed eight model runs. Representative archive and installed resource acceptance remain open. #129 remains blocked.

## December 16, 2026 · Native search memory use

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. The [worker comparison](SHARED_AI_WITH_OFFLINE.md) verified the automatic and single-thread settings against the same eight synthetic photos. The automatic run held 449 MiB between searches, down from 924 MiB. Check representative archives and installed resource limits before acceptance. #127 still needs unsupported Windows hardware and #129 remains blocked.

## December 16, 2026 · Search restart timing

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. [Active cancellation](SHARED_AI_WITH_OFFLINE.md) reduced the loaded default restart to a median 1.54 s before the next photo calculation. Installed responsiveness, representative archives and resource limits remain open. #127 still needs a Windows machine without DirectML support and #129 remains blocked.

## December 15, 2026 · Cancellation under load

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. [Stop, retry and archive changes](SHARED_AI_WITH_OFFLINE.md) passed with and without competing CPU work. A running graph still delays retries. Verify installed responsiveness and representative workloads. #127 requires unsupported DirectML hardware and #129 remains blocked.

## December 14, 2026 · Optimized CPU verification

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. The [CPU comparison](SHARED_AI_WITH_OFFLINE.md) verified all three thread counts against the synthetic reference. Check concurrent loads and cancellation before adjusting defaults. Installed acceptance remains open and #129 remains blocked.

## December 14, 2026 · Uncached searches

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. [Four archive passes](SHARED_AI_WITH_OFFLINE.md) verified 20 fresh image calculations and model release on closure. Measure optimized builds and installed resource use. #129 remains blocked.

## December 14, 2026 · Sustained searches

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. [129 searches and normal idle release](SHARED_AI_WITH_OFFLINE.md) passed on the synthetic archive. Verify sustained uncached inference and installed resource limits. #129 remains blocked.

## December 14, 2026 · Full photo comparison

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. The [eight-photo ZIP test](SHARED_AI_WITH_OFFLINE.md) verified decoded pixels, CPU vectors, cache reuse and memory after accelerated idle release. Confirm sustained use, representative workloads and installed behavior. #127 still needs unsupported hardware and #129 remains blocked.

## December 14, 2026 · Windows presentation timing and idle model release

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. The optional Offline worker can release and reload its model with the archive still connected. See [session lifetime](SHARED_AI_WITH_OFFLINE.md). Sustained resource measurements and installed behavior are outstanding.
- [#147](https://github.com/MieleMadness/Open-Photo/issues/147) remains in progress. A [Windows WebView2 probe](PROJECT_EXECUTION_PIPELINE.md) reproduced recurring losses with CPU inference idle. The editor now anticipates a single recovery window when the measured intervals agree. Confirm effectiveness and physical presentation separately. #127 still needs the outstanding hardware configuration.

## December 13, 2026 · Project preview and desktop worker progress

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. The optional Offline worker advances through up to eight verified photos independently of UI polling. See [desktop integration](SHARED_AI_WITH_OFFLINE.md). Installed acceptance and sustained resource checks remain.
- [#147](https://github.com/MieleMadness/Open-Photo/issues/147) remains in progress. Project preview ticks no longer rebuild timeline clips or the media bin. A [frame trace](PROJECT_EXECUTION_PIPELINE.md) identified an already decoded frame skipped at presentation. Keep recurring losses open. #127 still requires hardware verification.

## December 13, 2026 · Playback and repeat desktop searches

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) stays in progress. The optional Offline desktop worker now reuses up to eight [verified image embeddings](SHARED_AI_WITH_OFFLINE.md) in the active archive. Confirm sustained resource use and installed behavior.
- [#147](https://github.com/MieleMadness/Open-Photo/issues/147) stays in progress. Background face, OCR and video indexing yield at additional checkpoints. [Generated playback trials](PROJECT_EXECUTION_PIPELINE.md) still record drops. Keep metadata preload. #127 still needs a separate hardware check.

## December 13, 2026 · Desktop photo search and 4K playback

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. Offline now has an [opt-in desktop launcher](SHARED_AI_WITH_OFFLINE.md) using the verified source registry. Test installed operation and resource use before considering a default change.
- [#147](https://github.com/MieleMadness/Open-Photo/issues/147) remains in progress. The player now requests decoder priority when the current 4K buffer runs low. [Long playback checks](PROJECT_EXECUTION_PIPELINE.md) still show frame losses. #127 remains blocked on another hardware configuration.

## December 13, 2026 · Resuming saved edits

- [#147](https://github.com/MieleMadness/Open-Photo/issues/147) remains in progress. See the [5,000-project test and paired 4K playback trials](PROJECT_EXECUTION_PIPELINE.md). The editor preserved revision 2 and the audio edit. Frame losses remain.
- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. [Shared AI measurements](SHARED_AI_WITH_OFFLINE.md) cover generated images. Desktop integration, representative archives and installed resource limits remain open. #127 still needs fallback hardware.

## December 13, 2026 · Opening from the viewer

- [#147](https://github.com/MieleMadness/Open-Photo/issues/147) remains in progress. Direct opens wait for the Project menu before listing saved edits. Native source matching still checks for unmigrated drafts on open. See [the comparison](PROJECT_EXECUTION_PIPELINE.md) for timing variability and remaining frame losses.
- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. The [CPU playback trial](SHARED_AI_WITH_OFFLINE.md) exercised the Open Photo priority gate. The Offline desktop worker, representative archives and installed resource acceptance remain open. #127 stays blocked on hardware.

## December 13, 2026 · Archive switches and playback priority

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. The opt-in Offline worker passed the original 300-second [source switch test](SHARED_AI_WITH_OFFLINE.md) after retaining one verified model. Desktop ownership, representative archives and installed resource acceptance remain open.
- [#147](https://github.com/MieleMadness/Open-Photo/issues/147) remains in progress. The [editor measurements](PROJECT_EXECUTION_PIPELINE.md) separate native verification from first display. Keep installed long recording, seek, hardware decoder and sustained AI tests open.
- #127 is still blocked on the unsupported-device check. No index migration, publication or release approval.

## December 13, 2026 · Cached playback and long clips

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) in progress. [Background indexing and reports](SHARED_AI_WITH_OFFLINE.md) have separate lifecycles. Desktop worker integration, representative archives and installed resource limits remain open.
- [#147](https://github.com/MieleMadness/Open-Photo/issues/147) in progress. [Cached video starts, continuous 4K and late seeks](PROJECT_EXECUTION_PIPELINE.md) use generated clips. Verify long camera originals on installed Windows.
- #127 still needs unsupported hardware. Release gates are unchanged.

## December 13, 2026 · Editor startup during inference

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) remains in progress. [Source verification and concurrent inference](SHARED_AI_WITH_OFFLINE.md) cover synthetic data. Desktop integration, representative archives and resource acceptance remain open.
- [#147](https://github.com/MieleMadness/Open-Photo/issues/147) remains in progress. [Editor checks](PROJECT_EXECUTION_PIPELINE.md) cover direct open, posters and timeline work. Verify longer sessions, real camera recordings and playback on installed Windows.
- #127 still needs unsupported Windows hardware. Release gates are unchanged.

## December 13, 2026 · Decoded images and video under load

- [#128](https://github.com/MieleMadness/Open-Photo/issues/128) in progress. [Verified three additional archive images](SHARED_AI_WITH_OFFLINE.md) and reduced 24 MP memory use. Keep desktop integration and installed resource checks open.
- [#147](https://github.com/MieleMadness/Open-Photo/issues/147) in progress. [Checked cold starts and background thumbnail scheduling](PROJECT_EXECUTION_PIPELINE.md). Repeat with real long recordings and the installed bridge. Intermittent drops remain.
- #127 still needs unsupported Windows hardware. All release gates remain in force.

## December 13, 2026 · Cold-start follow-up

- #128 remains in progress. Open Photo and Offline passed [concurrent 24 MP CPU comparisons](SHARED_AI_WITH_OFFLINE.md). Keep desktop worker ownership, varied real archives and installed resource acceptance open.
- #147 remains in progress. The [fresh-process playback trials](PROJECT_EXECUTION_PIPELINE.md) cover the viewer, editor and cached thumbnails. Verify longer sessions and high-motion camera originals on installed Windows.
- #127 remains blocked on unsupported hardware. Release gates are unchanged.

## December 13, 2026 · Playback startup under heavier CPU load

- #128 remains in progress. [Search handoff and priority tests](SHARED_AI_WITH_OFFLINE.md) cover a 24 MP image and early query in each of two independent worker processes. Desktop adoption and installed resource budgets remain open.
- #147 remains in progress. [Startup trials](PROJECT_EXECUTION_PIPELINE.md) cover the viewer and editor with 50,000 entries. Check cold starts, frame drops and prolonged playback on real camera material during installed acceptance.
- #127 remains blocked on unsupported hardware. No change to milestones 1–9 or release gates.

## December 13, 2026 · Long media and concurrent work

- #128 remains in progress. [Worker verification](SHARED_AI_WITH_OFFLINE.md) covers interactive queue priority and repeated 24 MP CPU comparisons during 4K playback. Desktop integration and installed memory and latency acceptance remain open.
- #147 remains in progress. [Local editor measurements](PROJECT_EXECUTION_PIPELINE.md) cover one full synthetic hour converted, short playback samples and selection across 50,000 items. Recheck cold startup drops, sustained camera footage and native thumbnails in installed Windows acceptance.
- #127 still needs unsupported hardware. Milestones 1–9 remain complete. No release gates changed.

## December 13, 2026 · Performance follow-up

Nine of twenty core items are complete. [Milestone 11](https://github.com/MieleMadness/Open-Photo/issues/128) has [24 MP parity and workspace switching measurements](SHARED_AI_WITH_OFFLINE.md). The desktop workload review is still open. [Editor UX](https://github.com/MieleMadness/Open-Photo/issues/147) has [large photo and video checks](PROJECT_EXECUTION_PIPELINE.md). The unsupported Windows hardware test, installed testing, CI and release approval remain separate.

## December 13, 2026 · 9 of 20 complete

- [10 · Windows fallback](https://github.com/MieleMadness/Open-Photo/issues/127) still awaits a Windows PC without the required adapter support.
- [11 · Shared native engine](https://github.com/MieleMadness/Open-Photo/issues/128) now has an [opt-in worker and resource sample](SHARED_AI_WITH_OFFLINE.md). Product integration and representative resource limits remain open. Existing indexes stay unchanged.
- [Editor workflow review](https://github.com/MieleMadness/Open-Photo/issues/147) has a local [photo, video and metadata checkpoint](PROJECT_EXECUTION_PIPELINE.md). Broader journey review, installed verification and release gates stay open.

This is the forward execution order requested by the owner. The starting point is local 0.56.157 (`c22852f`); older roadmap entries remain historical evidence. Each number is a deliverable or acceptance batch, not a patch count or equal estimate of effort. A number is complete only when its documented scope is verified. New discoveries are recorded under the relevant number; changes to the sequence must be explicit.

**9 of 20 complete. Item 10 needs access to unsupported Windows hardware. Item 11 is active by owner request.** Latest verified app checkpoint is **0.56.166**.

Use the [project execution pipeline](PROJECT_EXECUTION_PIPELINE.md) for the prioritized bug queue, dependencies, acceptance steps, and agent handoffs. This checklist tracks the numbered milestones. The GitHub Project [Open Photo Roadmap](https://github.com/users/MieleMadness/projects/2) is the authoritative development tracker, with [#158](https://github.com/MieleMadness/Open-Photo/issues/158) as its master index. Items 9–20 are issues #126–#137, and those issues hold the requirements and acceptance criteria. Keep the issue checklists, board status and this file in agreement at each checkpoint. SuperStack is retired, and references to it below are kept as historical recovery evidence.

## Progress at a glance

| ✅ Verified | 🟡 Blocked | In progress | ⬜ Pending |
| --- | --- | --- | --- |
| **1–9** · AI ownership, indexing, CPU policy, Gemma retrieval, People and OCR | **10** · Windows GPU and CPU fallback | **11** · Offline adapter | **12–20** · Migration, cleanup, video, vault and Windows release acceptance |

## Numbered checklist

1. **Complete — audit AI session ownership and replacement.** Map retained background, manual-batch and foreground models; identify the next bounded resource fix. Findings: [resource checkpoint](AI_WORKER_REPLACEMENT_0_56_158.md).
2. **Complete — release old background models before replacement.** Destruction-order and cancellation/retry regressions passed within 896 native tests; Clippy and formatting passed. See the [local evidence](AI_WORKER_REPLACEMENT_0_56_158.md).
3. **Complete — bound retained AI sessions.** Automatic photo/video indexing and manual semantic/OCR/People batches share one retained-group slot; foreground work keeps independent inference admission. At most one retained plus one foreground group in audited paths. Passed 901 native and 38 frontend tests, TypeScript, Clippy and formatting. This is a count/lifetime bound; byte-level/installed resource acceptance remains open. See [scope and evidence](AI_RETAINED_RESIDENCY_0_56_159.md).
4. **Complete — settle active AI CPU policy.** OCR/People request one intra-op thread, one inter-op thread and sequential execution. Verified the linked runtime, 902 native tests, generated bundled CPU inference, partial-run resource observations, Clippy and formatting. This is an ORT-managed policy, not a whole-process CPU cap; representative/installed resource acceptance remains pending. See [scope and evidence](AI_COMPUTE_POLICY_0_56_160.md).
5. **Complete — complete manual-batch cancellation.** Semantic, OCR and People batch commands accept a single-use cancellation ID, preserve committed rows and report how many images did not start. Verified 907 native tests, Clippy and formatting. [Command contract and evidence](AI_BATCH_CANCELLATION_0_56_161.md)
6. **Complete — refresh batch exclusions and workspace policy.** Manual batches recheck workspace, opt-in, root and exclusions after startup and image admission. Passed 107 focused AI tests, 2 settings tests, Clippy and formatting. [Scope and verification](AI_BATCH_POLICY_0_56_162.md)
7. **Complete — review remaining AI publication paths.** Intermediate video staging uses the generation gate. Direct and manual cache commits and People grouping verify the saved workspace policy revision before committing. The bundled video resume test, 916 native tests, 100 focused frontend tests, TypeScript and Clippy passed. [Video staging verification](VIDEO_AI_STAGE_FENCE_0_56_163.md) · [Workspace publication verification](AI_WORKSPACE_PUBLICATION_0_56_164.md)
8. **Complete — validate Gemma retrieval quality.** Compared both dimensions on 32 licensed photos and 16 frozen queries. Hit@1 was 16/16 and mean Recall@3 was 0.9063 for both. Two first results changed among relevant photos. [Comparison and storage tradeoff](GEMMA_RETRIEVAL_512_768.md)
9. **Verified — People and OCR quality.** [Final review](PROJECT_EXECUTION_PIPELINE.md#milestone-9-final-review) completed December 12, 2026. Independent groups reached 83/83 distinct locations after explicit rescan with 29 reviewed links retained. A separate [paired group check](WINDOWS_PROVIDER_CHECKS.md#group-photos-across-providers) verified 126 labeled locations including the earlier 43-person photo. All 36 named faces found only by rescan survived a [routine refresh](WINDOWS_PROVIDER_CHECKS.md#refresh-after-a-rescan) in both directions. Sign recognition improved from 19/32 to 22/32 terms and dense controls stayed at 34/34. Two fresh signs yielded 8/8 labeled terms. See [recognition limits](AI_QUALITY_0_56_166.md), [group and latency evidence](AI_FACE_RESOLUTION_PROBE.md) and the [integrated test results](PROJECT_EXECUTION_PIPELINE.md#december-12-2026--milestone-9-local-verification). Installed acceptance remains in the release gates.
10. **Blocked — validate Windows GPU behavior.** [Paired traces](WINDOWS_PROVIDER_CHECKS.md) verified DirectML compute for all four People/OCR models and explicit CPU behavior on one RTX 3060. Forced replacements preserved 11 portrait and 126 group assignments in both directions. Automatic retries initialization once on CPU after a cancellation check. A [missing-adapter run](WINDOWS_PROVIDER_CHECKS.md#unavailable-adapter-exercise) exercised real registration failures and all four CPU retries on the RTX machine. A private [offline kit](WINDOWS_PROVIDER_CHECKS.md#offline-windows-kit) is ready. Six [Gemma profiles](WINDOWS_PROVIDER_CHECKS.md#gemma-search) verified CPU-only execution in both modes. Verify fallback on a Windows machine without supported DirectML hardware.
11. **In progress — adopt the shared native engine in Offline.** [Pinned opt-in adapter](SHARED_AI_WITH_OFFLINE.md) passed the generated ZIP, RGB, image and query comparisons on Offline 0.36.3. Review worker integration and resource limits before default use. Item 10 remains open. No indexes migrated or packages published.
12. **Pending — verify Offline migration and isolation.** Keep encrypted storage, old vector spaces, rollback and independent app acceptance intact.
13. **Pending — complete safe-cleanup impact inventory.** Resolve remaining project/recovery ownership, aliases, work lifetimes and cross-process limitations; fail closed on incomplete evidence.
14. **Pending — implement and verify recycle/restore, or explicitly defer it from V1.** Require native authorization receipts, durable recovery and exact-item no-overwrite restore before activation.
15. **Pending — finish the agreed video preview/export scope.** Resolve remaining composition/audio/title, source verification and recovery gates against current implementation; verify real-footage parity near V1.
16. **Pending — complete private-vault acceptance or explicitly exclude activation from V1.** Execute the disposable installed-Windows security/lifecycle/recovery matrix; automated tests alone do not unlock release access.
17. **Pending — verify the integrated Windows package.** At an authorized publication checkpoint, obtain exact-head CI and full bundled installer checks. Preserve intentionally unmerged drafts and reconcile the actual integration baseline first.
18. **Pending — perform installed large-library acceptance.** Test 10,000+ real photos/videos, responsiveness, memory, supported formats, map/GPS, relinking and source/XMP preservation. Hands-on work remains deferred until near V1.
19. **Pending — verify signed installation and updates.** Test a genuine signed two-version Preview upgrade, preservation and failure recovery; confirm configured signing rather than infer it from workflow code.
20. **Pending — close V1 scope and release gates.** Resolve blockers, record explicit nonblocking exclusions, verify the final integrated commit and approve release only with required evidence.

## Working rules

OP-01 through OP-03 and OP-05 passed combined local verification at `107082b8c`. OP-04 now supports a user-initiated higher-resolution rescan for a verified zero-face photo. [Explicit rescan checks](AI_FACE_RESOLUTION_PROBE.md#december-11-2026--additional-detail-on-explicit-rescans) matched 42 distinct face locations on four development fixtures. [Group rescans](AI_FACE_RESOLUTION_PROBE.md#december-11-2026--append-missing-faces-to-an-indexed-group) recovered the missing face in a 43-person photo while preserving 42 reviewed links. The final review above covers independent photos and signs. [Branch and board reconciliation](PROJECT_EXECUTION_PIPELINE.md#december-5-2026--reconciliation-after-the-local-branch-handoff)

December 11 integration passed local Windows verification. The next day's holdouts completed the remaining local acceptance checks. [Integrated checkpoint](PROJECT_EXECUTION_PIPELINE.md#december-11-2026--integrated-milestone-9-windows-verification)

December 5 local follow-up to item 9. The [execution pipeline](PROJECT_EXECUTION_PIPELINE.md#december-5-2026--local-reporting-checkpoint) records the reporting fixes and the historical SuperStack reconciliation, since replaced by the [GitHub Projects migration](PROJECT_EXECUTION_PIPELINE.md#december-7-2026--roadmap-moved-to-github-projects). [Weak-box recovery](AI_FACE_RESOLUTION_PROBE.md#december-5-2026--weak-box-recovery-wired-into-indexing) is wired and verified in the local candidate. [Wider OCR inputs](AI_QUALITY_0_56_166.md#december-5-2026--bounded-recognizer-widths) recovered the missing terms on both new dense-text controls. The [tile comparison](AI_QUALITY_0_56_166.md#december-5-2026--distant-sign-tile-comparison) leaves distant-lettering recovery open, alongside photographed-sign fusion and empty People results.

Family Tree runs as a parallel F-series track. [F1](https://github.com/MieleMadness/Open-Photo/issues/138) has test-gated storage, workspace checks, migration across line endings and two-process snapshot recovery tests. Native storage-path ownership and command delivery remain prerequisites for activation. [Native storage checkpoint](FAMILY_TREE_NATIVE_FOUNDATION.md)

Continue local coding and focused verification. Update the progress table and numbered entries at each checkpoint, report the active number and completed count, then advance to the next unblocked number. A deferred/manual acceptance item remains pending; it is not silently marked complete. Where a prerequisite prevents progress, record it and continue independent authorized work. No routine push, PR, installer publication or merging is implied by this checklist. Original media, XMP, previous indexes and existing worktrees remain protected.

Near-V1 installed/hardware tests are deliberately later in the sequence. The release requirements in [pre-1.0 acceptance](PRE_1_0_ACCEPTANCE.md), [AI roadmap](LOCAL_AI_ROADMAP.md), [cleanup roadmap](RECYCLE_BIN_ROADMAP.md), [video roadmap](VIDEO_ROADMAP.md) and [vault acceptance](PHASE_K_WINDOWS_ACCEPTANCE.md) remain authoritative for their detailed gates.
