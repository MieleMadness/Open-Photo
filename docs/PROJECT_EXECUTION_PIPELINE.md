# Open Photo project execution pipeline

## December 14, 2026 · Native WebView2 timing

The editor uses its existing time updates and the browser's cumulative frame-loss counter. During uninterrupted, visible 4K playback with readyState 4 and no low-buffer signal, three distinct loss bursts can predict one subsequent event. The last two intervals must each be 15–120 seconds and agree within 1.5 seconds. The first check within 1.25 seconds before the prediction may request the existing 1.5-second priority window. Its five-second cooldown is shared with reactive recovery. Expired predictions are discarded. No new timer, frame callback, playback-rate change or persistent history is involved. The scheduler can delay the next AI operation. It cannot interrupt a running graph or force WebView2 to display a frame.

An isolated, automatically closing Wry 0.57.1 host used the app's local rendering libraries, the production editor and WebView2 159.0.4402.55. The test used a temporary profile, 50,000 simulated library items, a simulated desktop bridge, a loopback range server and a generated six-minute 3840 × 2160 H.264/AAC clip at 30 fps. Sound was muted. This exercises the Windows webview without the installed application or its native file protocol. The reported compositor interval was about 16.667 ms. The Windows refresh counter advanced only on queries in this environment, so its counts cannot verify physical display delivery. The table uses browser playback quality.

| Windows trial | First display | Lost frames | Waiting events after play |
| --- | ---: | ---: | ---: |
| Prior editor, idle, 150 s | 349 ms | 6 / 4,494 | 0 |
| Prior editor, per-frame observation, idle, 150 s | 259 ms | 8 / 4,504 | 0 |
| Updated editor, CPU work, 270 s | 325 ms | 4 / 8,102 | 0 |

Three losses in the first trial occurred by 0.18 s. The next three occurred at 15.59, 78.30 and 142.04 s with at least 15 s buffered. The callback trial had a 33.4 ms median expected display interval and 33.5 ms at the 99th percentile. It showed occasional much larger gaps. Callback gaps alone are not a frame-loss count. Production retains lightweight time updates.

The mixed run forwarded priority events to Open Photo while the optional Offline worker ran separately for 131.26 s. The two Open Photo processes ran sequentially. All ten generated 24 MP image/query pairs met the 1e-5 tolerance. Browser losses were observed around 66.92, 168.37 and 231.85 s. The spacing did not qualify for an early request, so the lower loss rate cannot be attributed to this change. Replaying the three steady idle losses at sample intervals of 500, 550, 650 and 750 ms armed exactly one window covering the next predicted deadline. The scheduling rule still needs a live comparison with a repeating pattern.

The initial 69 focused editor and playback tests passed. The cadence suite also passed with the additional Windows replay case. Tests cover one-shot scheduling, missed windows, uneven spacing, seek, readiness and speed changes. TypeScript and the production build passed. Vite still warns about the main JavaScript chunk size. Keep recurring loss and installed presentation acceptance open.

## December 13, 2026 · Recurring frame loss and project preview updates

The project playhead now updates the time display, position markers, navigation and time-sensitive editing controls without rerendering the workspace, media bin and clip rows. Timeline construction reuses the cut durations and asset lookup tables. A regression test advances the playhead through multiple positions, checks the displayed time and verifies the ruler layout is not recomputed. The 97 focused tests, TypeScript check and production build passed. Vite warned about the size of the main JavaScript bundle.

Tests used the production frontend in headless Edge with D3D11 decoding, a simulated desktop bridge, 50,000 simulated library entries and a generated six-minute H.264/AAC source at 3840 × 2160 and 30 fps. The desktop preview response points to that generated video. The joined project contains 30 consecutive 12-second clips. It exercises the project interface without measuring native preview generation. The CPU tests use real models and generated photos. Only Open Photo receives priority signals from the bridge. Jobs can finish before playback ends.

| Playback | First display | Frames lost | Stalls | Seek to 5:30 |
| --- | ---: | ---: | ---: | ---: |
| Source, idle, 180 s | 192 ms | 3 / 5,400 | 0 | 30 ms |
| Source, two workers, media tracing, 180 s | 156 ms | 1 / 5,402 | 0 | 34 ms |
| Source, two workers, no media tracing, 300 s | 219 ms | 7 / 8,993 | 0 | 75 ms |
| Updated 30-clip preview, two workers, 180 s | 277 ms | 4 / 5,397 | 0 | 72 ms |

On the joined run, the playhead trailed video by 158–228 ms across six samples. There were no main-thread long tasks during playback. Losses appeared near 68, 102 and 163 seconds. The final one occurred after both workers exited, with 23 seconds buffered. Seeking resumed at 330.033 s and the next twelve seconds added no losses.

Source comparisons preceded the project-only change. The five-minute and joined trials sampled existing time updates after first display. Frame counts exclude the seek and twelve-second resume check. Different workloads and tracing overhead prevent treating these as a controlled before-and-after speedup.

In the idle run the counter rose at 91.3 and 154.9 seconds with more than 22 seconds buffered. In the five-minute run three single losses were observed at 138.69, 202.49 and 265.43 seconds with more than 23 seconds buffered. The first four losses occurred separately during startup and around 38 seconds. The isolated media trace shows the 167.866667 s frame finishing decode about 250 ms before the loss marker. The compositor selected 167.833333 s then 167.900000 s about 33 ms apart. This example shows a presentation skip after successful decode. It does not establish why the browser made that choice or explain every loss.

Keep frame loss open. The next comparison should measure the installed Windows player on the same display and monitor its presentation times. Avoid changing speed, removing audio, lowering source quality or pausing AI to hide losses.

## December 13, 2026 · Background AI scheduling and 4K frame timing

Background face and OCR workers now observe playback priority during model setup and item processing. Video indexing checks before probing and sampling. Only the Windows background FFmpeg sampler requests below-normal priority. Cancellation before spawn, timeouts and output limits remain in place. An active model call may finish before yielding. The change leaves preview, export and foreground search priorities alone.

The focused native suite passed 120 tests with five ignored. After adding the Windows process priority test, the focused video rerun passed 20 with two ignored, including a child helper invoked explicitly by the parent test. Clippy passed with warnings denied.

The production editor ran in headless Edge with a simulated desktop bridge, 50,000 generated library entries, a cached poster and a six-minute 3840 × 2160 H.264 source at 30 fps. Edge reported D3D11 hardware decoding. The bridge forwarded playback priority to the real Open Photo CPU test worker. Each job compared five generated 24 MP image and text pairs to the saved reference. Counts below exclude the seek to 5:30 and twelve seconds of resumed playback. These timings exclude native source validation.

| Trial | First display | Continuous frames lost | Stalls | Seek |
| --- | ---: | ---: | ---: | ---: |
| CPU comparison with audio, 150 s | 271 ms | 6 / 4,499 | 0 | 33 ms |
| Same video without audio, 150 s | 580 ms | 8 / 4,502 | 1 | 49 ms |
| Timed CPU stages, 180 s | 636 ms | 6 / 5,401 | 0 | 68 ms |
| Timed CPU stages and Offline desktop dispatcher, 180 s | 232 ms | 5 / 5,402 | 0 | 92 ms |

In the combined trial the Offline dispatcher finished after 113.18 s and the Open Photo CPU worker after 129.48 s. Both started about four seconds before playback. The drops occurred at 46.63 s (one), 110.30 s (two) and 170.60 s (two), the last after both workers exited. Seeking triggered one expected wait. Playback then resumed without additional losses for twelve seconds. All five CPU pairs met the 1e-5 tolerance.

With stage timing enabled, the first callback already showed four losses during model verification. Later losses occurred at 71.23 s and 134.53 s, both with readyState 4. The worker exited before the second of these. Dropping the audio track did not eliminate loss. Timing alone does not establish a cause. In eight separate short starts with CPU work, metadata preload had a median first display of 210.5 ms versus 242.5 ms for eager buffering. No stalls or losses across 1,119 frames. Keep metadata preload.

Playback remains open. Compare the periodic losses with a matched idle run on the installed Windows player and capture decoder timing around initial display. Keep synthetic checks separate from installed acceptance.

## December 13, 2026 · Long playback under two AI workloads

The player samples existing time updates at most twice per second during steady playback. For a visible, playing 4K source with less than a second of buffered video at the selected speed, request the existing 1.5-second playback priority window. Later buffered ranges beyond a gap do not count. Ignore the natural end of a clip and reset observations around seeking, pauses and source changes. The same five-second recovery limit covers both low buffers and dropped frames. A graph already running may complete before yielding.

All trials used a generated six-minute 3840 × 2160 H.264 clip at 30 fps, a cached poster, 50,000 simulated items and the production frontend in headless Edge. The frontend used a simulated desktop bridge. Timings exclude native source validation. Continuous playback counts exclude the subsequent seek and twelve-second resume check.

| Offline native comparison running separately | First frame | Continuous frames lost | Stalls | Seek to 5:30 | Worker test |
| --- | ---: | ---: | ---: | ---: | ---: |
| Initial desktop integration | 323 ms | 3 / 5,399 | 0 | 152 ms | 184.42 s |
| Buffer guard and lower worker priority | 287 ms | 2 / 5,400 | 0 | 96 ms | 183.59 s |

These are single three-minute trials with variable machine load. Both recorded only one time update with less than one second buffered. The initial run reported losses near 104.27 and 168.03 seconds. The repeat reported losses near 87.87 and 151.10 seconds. There was no direct communication between apps. The small difference cannot establish a speedup.

The five-minute Open Photo trial overlapped two consecutive CPU test processes for about 276 seconds. First frame was 215 ms. Continuous playback lost 11 of 9,001 frames without stalling. Six losses appeared together near 30.63 s. Individual losses appeared near 41.23, 105.20, 167.80, 231.43 and 294.77 s. The last occurred after the CPU processes exited. A seek to 5:30 took 41 ms and playback resumed. Only startup showed a long main-thread task (74 ms). Buffer samples fell below one second once. The low-buffer guard cannot explain or prevent all of these losses.

The player, media and sequence editor suites passed 62 checks. TypeScript and the production build passed with the existing bundle-size warning. Frame loss remains open. Capture installed presentation and media decoding timings before drawing conclusions about the recurring interval.

## December 13, 2026 · Source lookup and playback control

A direct edit still checks for pending legacy drafts. SQLite now filters completed migrations by workspace, type and legacy ID before fetching documents or resolving their folders. The Project menu separately loads the saved-project list. A SQLite expression index identifies possible single-source projects by workspace and source hash across v1, v2 and v3. Candidates retain descending update and row order. The native reader still verifies the source, parses each matching project and its bindings, and checks the saved size and hash. Unrelated malformed JSON stays in place.

Run the ignored saved_project_lookup_profile on generated in-memory data. With the matching draft last in the previous scan order, scanning 5,000 projects took 2.323 s in Windows debug. Initial index creation took 31.23 ms. The mean of 100 indexed lookups was 0.504 ms. These numbers exclude reading video bytes, opening a disk database and displaying frames.

Run reopen_large_video_workspace_profile with OPENPHOTO_TEST_VIDEO_DIR pointing to the generated motion.mp4 folder. With a separate CPU model process starting, the three warm opens took 1.016, 1.167 and 1.039 s through source verification and ready status. Initialization and migration checks accounted for 6.9–8.5 ms each. The test used 5,000 in-memory drafts with 5,000 completed migration records. Each open restored the same edit, including 75% gain and revision 2, and left the project count unchanged.

Two three-minute trials used the same production frontend in headless Edge with 50,000 generated items, a cached poster and a six-minute 3840 × 2160 H.264 clip at 30 fps. These browser timings use a simulated desktop bridge and exclude native project verification. The CPU trial forwarded playback requests to the Open Photo model process. The idle control started after that process exited.

| Trial | First frame | Lost frames during continuous playback | Stalls | Seek to 5:30 |
| --- | ---: | ---: | ---: | ---: |
| CPU model running at startup | 225 ms | 6 / 5,400 | 0 | 34 ms |
| No model process | 269 ms | 3 / 5,395 | 0 | 94 ms |

The first trial recorded pairs of losses near 23.07, 86.27 and 149.53 seconds. The final pair occurred during bundle verification after inference finished. The idle trial lost one near 21.30 s and two near 145.17 s. Only startup showed a long main-thread task in either trace. These two trials cannot isolate the cause or establish a startup speed change. A plain HTML video element in the same headless browser lost 3/5,387 frames with no stalls at 24.03, 87.63 and 151.20 seconds. The roughly 63-second spacing also occurred outside the editor without a model process. A two-job Rust build ran during this check, so it cannot isolate the cost of the editor or AI. Check presentation timestamps and decoder activity in the installed player before changing scheduling further.

The native video project, sequence and workspace suite passed 153 tests. A focused follow-up passed 13 overlapping workspace tests including the additional migration regression. Both opt-in profiles passed. Locked Clippy passed with warnings denied.

## December 13, 2026 · Direct edit startup under CPU load

The player leaves transport state to native controls when no separate scrubber is displayed. Keyboard seeks read the current duration. Actual volume changes still synchronize across players. Opening a project skips the saved-project scan until the menu opens. An empty chooser still lists projects immediately. Library rows are memoized by the visible range, current data, selection and playback state. Empty map results require no photo scan.

The comparison used production frontend builds in headless Edge, a simulated desktop bridge, real playback priority signals, a 50,000-item fixture, a six-minute generated 3840 × 2160 H.264 file at 30 fps and native 24 MP CPU inference. All starts used the same cached poster and verified source metadata in the fixture. The comparison baseline was Open Photo 07603be59.

Before the library changes, a separate comparison showed how much timings can vary. Median first frame was 296.5 ms for the intermediate build and 257 ms previously. The intermediate build lost 3 of 5,398 frames over three minutes with no stalls and a 137 ms seek to 5:30. The losses occurred at 8.83, 71.90 and 135.27 seconds. No long browser tasks coincided with those three losses.

Four cached starts per build, interleaved with the previous build first, measured 408, 767, 809 and 479 ms previously (median 623 ms) and 417, 558, 363 and 876 ms after the change (median 487.5 ms). The updated frontend dropped zero of 530 frames versus one of 526 before. Each old start queried saved projects and wrote settings on mute. Each updated start issued neither request, then listed saved projects on opening Project. The browser still reported an initial main-thread task of 85–136 ms on the updated build, compared with 92–133 ms before. These small samples include variable CPU load and exclude native project verification.

The final three-minute run lost 5 of 5,391 frames without a playback stall. First display took 917 ms. The first loss was at 0.57 seconds, with two more by 22.20 seconds. The last two occurred at 90.17 and 153.13 seconds. The browser reported a 107 ms task at open and no long tasks at the later losses. A seek to 5:30 returned a frame in 104 ms with one expected wait. No more frames were lost during the next 12 seconds (5 of 5,757 total). Timeline jobs resumed on pause and index totals refreshed on exit. Investigate the intermittent first display delay and recurring losses with installed decoder diagnostics. The timing pattern alone does not identify their cause.

Focused verification covered 30 player tests, seven media playback tests, 45 sequence editor tests and 50 library, search and map tests. TypeScript and the production build passed. The existing bundle-size warning remains. Installed camera footage, hardware decoding, native worker integration in Offline and sustained resource limits remain open.

## December 13, 2026 · Full verification and 4K playback

On Windows, source versions and video project fingerprints now stream SHA-256 through the system provider for inputs of at least 256 KiB. If initialization is unavailable, use the same portable algorithm as before. An update or finish failure rejects the read. Tests compared the digest across the threshold and uneven chunks. The size limits, cancellation points, existing identity checks and full content reads remain in place.

For the same generated 140,486,899-byte probe, the Windows debug cached poster check took 107 and 104 ms with an read-only handle that prevented writes, down from a previous mean of 4.61 s. The writer-compatible fallback took 217 and 202 ms. The 1,042,809,336-byte six-minute 4K30 project took 889 and 969 ms to open and resolve with a pin. The first trial using a full recheck took 2.86 s. These times exclude the frontend and are specific to the debug build and machine.

The production frontend comparison used headless Edge, a simulated desktop bridge, 50,000 synthetic items, a generated H.264 clip and real CPU model processing. Eager buffering increased median first display from 262 to 391 ms in the first three pairs. Keep metadata preload. A trial mounting the project before paint also produced a slower median (391 vs 280 ms) and six losses on one start. Revert that change. The recent-project menu now uses a low-priority React update. New poster work waits during 4K playback, project playhead updates use React transitions and cached images remain visible. A single 4K loss can trigger recovery with at most one loss-triggered request per five seconds.

In the first run with eager buffering, the bridge logged priority events without forwarding them. The editor lost 11 of 5,403 frames. With metadata preload and events routed to the native gate, the intermediate build lost 3 of 5,393 frames in three minutes. First display took 641 ms. Seeking to 5:30 returned a frame in 106 ms with one expected wait and no further losses over 12 seconds (3 of 5,760 total). Both runs had zero stalls during ordinary playback. That intermediate run overlapped part of Offline's worker test. Load and scheduling varied, so these trials do not isolate the cause of the difference.

In the first run with eager buffering, the bridge logged priority events without forwarding them. The editor lost 11 of 5,403 frames. With metadata preload and events routed to the native gate, the intermediate build lost 3 of 5,393 frames in three minutes. First display took 641 ms. Seeking to 5:30 returned a frame in 106 ms with one expected wait and no further losses over 12 seconds (3 of 5,760 total). Both runs had zero stalls during ordinary playback. That intermediate run overlapped part of Offline's worker test. Load and scheduling varied, so these trials do not isolate the cause of the difference.

Three alternating cached starts used each frontend with the same native priority handling. The final frontend took 264, 263 and 192 ms to the first frame (median 263 ms). The previous frontend took 219, 207 and 312 ms (median 219 ms). Both had zero drops across 417 short-run frames each. The browser comparison excludes native project verification and does not establish faster end-to-end startup.

The final production frontend, tested with the same 50,000-entry fixture and native playback signals during Open Photo CPU processing, displayed the first frame in 708 ms in the long trial. It lost 8 of 5,402 frames in three minutes without stalling. Six losses occurred within the first 0.3 seconds of media. A seek to 5:30 returned a frame in 99 ms, with one expected wait and no further drops in 12 seconds (8 of 5,768 overall). The player made no extra poster or passive index report requests. Frame sampling resumed on pause and index totals refreshed on exit. Startup under load and zero-drop playback remain open.

Focused runs passed in overlapping groups of 74 and 75 native tests plus the two timing probes, 95 frontend tests, 79 follow-up editor tests and 44 after the final startup change. TypeScript, production build and Clippy passed. The existing bundle-size warning remains. Keep installed playback with representative recordings open.

## December 13, 2026 · Cached video starts and a late seek

A validated library image can serve as the editor's temporary poster. An in-memory index links the verified source version and byte count to an exact folder, path and SHA-256 digest. Only Windows extended path prefixes are normalized. The existing thumbnail cache owns the image and controls eviction. No cached preview grants source access. The editor still resolves the project and separately authorizes playback. Grid requests stay deferred through the handoff from the viewer.

For the ignored Windows cached_poster_profile test, point OPENPHOTO_TEST_VIDEO_DIR to a scratch folder containing a generated probe.mp4. The test makes a temporary copy and seeds a private preview cache. It then supplies an unavailable decoder directory, requiring each request to hit disk cache. A write-capable handle on the disposable copy forces the fallback without changing its contents. A 140,486,899-byte clip took 9.92 and 8.02 seconds with the full recheck versus 4.55 and 4.68 seconds with read-only handle reuse. All four returned identical posters. These are debug verification timings. The normal path still reads and hashes the source once, checks its signature and compares both live file handles. Unavailable identity or incompatible sharing retains the full digest recheck.

### Fresh-process editor comparison

A six-minute generated H.264/AAC clip contained 10,800 continuously encoded 3840 × 2160 frames at 30 fps. Each trial used a fresh headless Edge process on one busy Windows PC with a production frontend, 50,000 synthetic entries, a PNG poster from the clip and real FFmpeg extraction for requested editor images. The simulated desktop bridge supplied matching version and project data. Times from Edit to first expected display exclude native project verification. No system cache was flushed.

| Trial | Previous 172abd9db | With poster reuse | Previous drops | With reuse |
| --- | ---: | ---: | ---: | ---: |
| Cached 1 | 740 ms | 581 ms | 4 / 142 | 0 / 133 |
| Cached 2 | 608 ms | 408 ms | 2 / 130 | 0 / 136 |
| Cached 3 | 417 ms | 719 ms | 2 / 137 | 0 / 127 |
| Uncached | 257 ms | 658 ms | 0 / 140 | 0 / 127 |

The three cached starts needed zero additional poster requests instead of one per start. Median first frame shifted from 608 to 581 ms. The uncached sample and the third cached comparison were slower. Small samples and changing machine load limit the timing comparison.

Before deferring passive reports, the updated editor played for three minutes with six drops in 5,395 frames and no stalls. Seeking to 330 s took 199 ms to the next frame and playback resumed through 342 s. The seek itself triggered one waiting event. Timeline requests resumed on pause.

### Follow-up with passive reports deferred

On the next run with the same clip the browser issued no automatic AI reports between Edit and returning to the library. The library immediately requested a report on return and timeline extraction resumed on pause. The Open Photo CPU probe was active throughout both long runs. System load varied, and the [worker slowed considerably](SHARED_AI_WITH_OFFLINE.md).

| Measurement | Before deferring reports | After |
| --- | ---: | ---: |
| First expected frame | 400 ms | 1,174 ms |
| Three-minute playback, dropped / total | 6 / 5,395 | 8 / 5,366 |
| Stalls during regular playback | 0 | 0 |
| Seek to 5:30, first frame | 199 ms | 590 ms |
| Dropped / total including 12 s after seek | 6 / 5,760 | 10 / 5,731 |

Each deliberate seek had one waiting event, counted separately from playback stalls. The browser recorded 131 reports from app launch through the first run and three through the second run, all three before entering Edit. These measurements show fewer requests. The second trial was slower and dropped more frames. Repeat under controlled load and on installed Windows with long camera originals.

## December 13, 2026 · Direct video editing under load

Opening a single video now requests saved projects once. The media bin and timeline share in-flight poster and frame requests for an exact root, path and identity. A 1.5 s playback priority window defers new editor image work. During playback one poster may load at a time, and new timeline samples wait until pause, end, error or detach. Cached results remain available. A running decode may finish. The shell keeps an unchanged editor mounted through index progress updates.

Each cold editor trial used a new headless Edge process, a production frontend, a simulated desktop bridge and 50,000 generated library entries. A generated three-minute 3840 × 2160 H.264 video with AAC repeated a 12-second motion pattern at 30 fps. Timings run from Edit to the first frame callback's expected display time. Browser playback started muted at metadata readiness. Real FFmpeg processes used the project decoder settings and the generated source for requested posters and timeline frames. The bridge simulates project opening and reports. It excludes native verification time, which is [measured separately](SHARED_AI_WITH_OFFLINE.md). Both CPU inference tests ran in separate processes.

An intermediate build limited simultaneous image requests to two but still extracted frames while playing. Both it and the previous build lost two frames across four starts each. The intermediate median was also slower, 449.5 ms versus 200.5 ms. That led to deferring timeline extraction through playback.

With both native workers and concurrent full video verification, the previous frontend (4fbeac649) started two project list calls, two posters and up to eight timeline frame extractions. The updated editor made one list call and one poster request, and started no timeline extraction until paused. Peak simultaneous FFmpeg jobs during playback fell from four to one. All measured pauses resumed extraction.

In the first comparison, two previous starts took 535 and 401 ms with two drops in 325 frames. The updated starts took 517 and 328 ms with no drops in 329 frames. The updated 70-second sample lost one of 2,097 frames near 12.055 s. Packet inspection showed a timestamp discontinuity near that join, so a follow-up used a continuous 84-second 4K encode with 2,520 frames.

On the continuous source with normal priority indexing, the two previous starts took 822 and 905 ms with no drops in 303 frames. The updated starts took 447 and 700 ms with one drop in 320 frames. The 70-second run lost two of 2,087 frames near 24.87 s, well after the single poster. The join cannot explain all losses. These are small samples on one PC.

### Continuous 4K with background indexing below normal

The same continuous clip and test order ran again with the updated native worker. Both frontends experienced the same background scheduling change. The Windows priority test checked nesting and restoration.

| Frontend and sample | Edit to first frame | Drops / total | Post-start stalls |
| --- | ---: | ---: | ---: |
| Previous, cached library tile | 407 ms | 0 / 168 | 0 |
| Updated, cached library tile | 472 ms | 0 / 161 | 0 |
| Updated, uncached tile | 353 ms | 0 / 162 | 0 |
| Previous, uncached tile | 539 ms | 1 / 161 | 0 |
| Updated, 70 seconds | 287 ms | 0 / 2,099 | 0 |

The three updated samples reported zero drops in 2,422 frames. Timeline sampling resumed after each pause. The short cached case was slower. The two short starts averaged 473 ms before and 412.5 ms after. These observations include fresh browser processes and a warm OS cache. They do not establish universal zero-drop playback or isolate the scheduling change from normal run-to-run variation. Keep installed testing on long camera videos open.

## December 13, 2026 · High-motion 4K and a busy library

Playback holds new grid requests while the viewer covers the library. In-flight jobs may finish and visible filmstrip requests can promote a shared job. Hover videos release their decoders on dismissal. On existing time updates, the viewer, editor and continuous preview sample dropped-frame counters at most twice per second. Two new drops in one sampling interval can defer the next background AI unit by 1.5 seconds, at most once every five seconds for this signal. Foreground search and running inference remain eligible.

On one PC, each trial started a fresh headless Edge process with a production frontend, simulated desktop calls and 50,000 generated entries. It streamed generated 3840 × 2160 H.264 at 30 fps plus AAC by byte range. A 12-second moving pattern repeats for three minutes. Both [native CPU workloads](SHARED_AI_WITH_OFFLINE.md) ran in separate processes. The bridge simulated AI reports and could not control those processes. No disk cache was flushed. Time starts at the tile or Edit click and ends at the first frame callback's expected display time.

| Trial | Previous 990baf39b | Updated | Previous drops / frames | Updated drops / frames |
| --- | ---: | ---: | ---: | ---: |
| Cached viewer, 70 seconds | 499 ms | 495 ms | 0 / 2,094 | 0 / 2,094 |
| Viewer, four seconds | 733 ms | 574 ms | 0 / 111 | 0 / 114 |
| Cached viewer, four seconds | 572 ms | 558 ms | 0 / 113 | 4 / 117 |
| Edit, four seconds | 201 ms | 629 ms | 0 / 122 | 0 / 112 |

No post-start stalls were observed. The cached viewer lost frames in two bursts. Editor startup was slower in this sample. A separate exploratory baseline with just one active worker also lost frames. Repeat with installed playback and realistic camera footage before drawing conclusions about startup or zero-drop playback.

A second comparison alternated builds and delayed grid responses by 260 ms while both AI tests ran. Two cached and two uncached starts per build produced viewer medians of 535.5 and 521.5 ms respectively. Previous first frames were 495, 563, 560 and 511 ms. Updated results were 501, 548, 508 and 535 ms. No drops or stalls across 887 frames. Grid requests after source authorization fell from 34 per trial to zero in every updated run. All four resumed after the viewer closed. The small timing difference is inconclusive.

## December 13, 2026 · Fresh-process 4K playback during two AI workloads

Each start used a separate headless Edge process on one Windows PC. Frontend builds used a simulated desktop bridge, 50,000 generated entries and the same hour of generated 3840 × 2160 H.264 at 24 fps with AAC. Loopback byte ranges streamed the original. The synthetic frame pattern repeats every four seconds. Both native CPU tests ran separately throughout the matched browser comparison. See [worker measurements](SHARED_AI_WITH_OFFLINE.md). Desktop integration, long camera recordings and installed acceptance remain open.

### Matched production frontend comparison

Run the old and new production bundles in alternating order, using the same library and clip. Measure time from clicking the tile to the first requestVideoFrameCallback expected display time. For the editor, click Edit after selecting the tile and start timing from Edit. Start muted playback at metadata readiness, read getVideoPlaybackQuality after five seconds and count waiting events after play starts. Cold refers to a fresh browser process. No OS disk cache was flushed. The cached case uses a versioned library thumbnail. Native controls stayed enabled.

| Trial | Previous 35184b00e | Updated | Previous dropped / total | Updated dropped / total |
| --- | ---: | ---: | ---: | ---: |
| Viewer, previous first | 857 ms | 654 ms | 5 / 113 | 0 / 117 |
| Viewer with thumbnail, updated first | 512 ms | 567 ms | 4 / 115 | 0 / 115 |
| Viewer, updated first | 846 ms | 742 ms | 7 / 111 | 0 / 118 |
| Editor after selection, previous first | 312 ms | 235 ms | 2 / 120 | 0 / 120 |

Viewer median went from 846 ms to 654 ms across three starts per build. The cached case was 55 ms slower. The previous build dropped 18 of 459 frames, the update zero of 470. No post-start waiting events occurred. The sample is small and timings vary.

### Additional checks

- A separate production run with both native engines recorded 0 drops in 1,301 frames across five fresh processes. The longest sample was 35 seconds and accounted for 837 frames.
- Seven development frontend starts under two separate Offline CPU processes recorded 0 drops in 815 frames. Do not pool these timings with production results.
- Waiting for a decoded frame and synthetic video warm-up both left startup drops. A focused style experiment pointed to rounded video clipping. Keep moving surfaces rectangular, dim the library without backdrop blur and skip the viewer entrance animation for video. Photo motion and poster styling stay unchanged.
- Local checks passed 139 frontend and 51 native tests, warnings-denied Clippy and the production frontend build with a chunk size warning. Model comparisons ran explicitly outside the normal test selection. Check for regressions after changing video clipping, overlay effects or playback controls.

## December 13, 2026 · First frame under two CPU workloads

The viewer and editor open the original without requesting an additional player poster. The viewer can show a matching versioned thumbnail until the original frame loads. A 180 ms pointer dwell filters incidental hover decodes. Source validation runs off the window thread. Original and continuous project playback request a short [AI scheduling pause](SHARED_AI_WITH_OFFLINE.md) on startup, seeking and buffering. Search keeps the previous view visible during a pending request and disables Select matching until results are ready.

Each trial used one new headless Edge process, the development frontend with a simulated desktop bridge, 50,000 generated entries, and the original 4K hour served through loopback byte ranges. Two isolated native workers processed 24 MP photo and query pairs. For each of six page loads, alternate selecting the video and opening Edit. Request play after metadata and sample five seconds. First frame measures the click on the tile or Edit to expected display time reported by requestVideoFrameCallback. The initial viewer start includes cold browser costs. Each editor start follows a viewer selection.

| Trial | Viewer first frames (ms) | Editor first frames (ms) | Median (ms) | Dropped / total frames |
| --- | --- | --- | --- | --- |
| Baseline at abe73e92e | 739, 360, 409 | 430, 390, 351 | 399.5 | 8 / 720 |
| Initial changes | 857, 292, 256 | 321, 252, 290 | 291 | 8 / 721 |
| Final local trial | 885, 285, 275 | 341, 290, 278 | 287.5 | 9 / 723 |

No waiting events were observed after play started. The final first viewer start was slower and dropped eight frames. The first editor start dropped one. All four later samples dropped zero. Two additional starts with versioned entries confirmed reuse of the viewer thumbnail and recorded no drops. Keep cold starts open. These short observations do not isolate native scheduling, guarantee a cold-start improvement or cover installed high-bitrate playback.

Local verification passed 60 focused native checks, five Offline tests, warnings-denied Clippy in each repository, and overlapping frontend runs of 118, 99 and 25 tests. The final production frontend build passed with a chunk size warning. Existing draft CI, installed verification and release approval remain separate.

## December 13, 2026 · One-hour 4K video with background AI

The native test generated_hour_uhd_playback takes OPENPHOTO_GENERATED_HOUR pointing to a synthetic 3840 × 2160, 24 fps H.264 MP4 with AAC. Run it explicitly with --ignored --nocapture. For this trial the bundled encoder repeated a four-second test pattern 900 times with two-second keyframes and added an hour of 48 kHz audio. The 925,264,259-byte input retained its SHA-256. The six original thumbnails took 1.46 s. A separate full compatibility conversion took 399.25 s and produced 768 × 432 video, 262,360,152 bytes, 86,400 frames and 3,600 s of audio. The original and copy decoded at 0, 1,800 and 3,599 s. The adaptive rate leaves space for audio and container overhead. The existing 512 MiB limit, two-hour ceiling and validation still apply. High-complexity scenes can miss the target.

The separate concurrency trial opened the original through a loopback byte-range server in headless Edge. The development frontend used a simulated desktop bridge, generated thumbnails and 50,000 synthetic entries. A real CPU worker in another process repeatedly processed the same generated 24 MP archive image and queries. Both browser runs finished during that worker test. The editor run included a keyboard brightness change. Each row covers three five-second samples starting at 0, 1,800 and 3,594 seconds.

| Surface | Select all | Jump to last | Dropped frames by sample | Waiting events during playback |
| --- | --- | --- | --- | --- |
| Viewer | 233 ms | 56 ms | 5, 0, 0 | 0 |
| Editor | 242 ms | 49 ms | 2, 0, 0 | 0 |

Each run mounted 40 initial tiles and 16 at the end. Seek events after the start completed within 10–14 ms. Times include test automation overhead for selection and navigation. Frame counts come from the browser playback quality API. Retain startup drops for follow-up. These short samples do not establish sustained installed playback, high-bitrate camera performance or native thumbnail throughput.

Focused verification included 76 native checks, separate hour and 50,000-item probes, warnings-denied Clippy, 141 frontend tests across 11 suites and a follow-up 21-test player suite including startup seek coverage. The production frontend build passed with the existing chunk size warning. Keep installed acceptance, representative workloads and exact-head CI open.

## December 13, 2026 · Large media editor verification

[Editor UX #147](https://github.com/MieleMadness/Open-Photo/issues/147) depends on local `b13fe0d33`. Measurements use generated files on one Windows PC and unoptimized native debug tests. These observations are neither release timings nor a playback frame rate.

| Path | Observation |
| --- | --- |
| Brightness +17, contrast +24 on a 6000 × 4000 RGB frame | 6.26 s for the previous two operations and 0.25 s in place in the same run. Identical bytes. |
| Full native preview of a generated 24 MP PNG, including decoding and PNG encoding | 19.96 s before the resize change, 2.44 s in the first updated run, 2.25 s on final verification. Timings vary with concurrent work. |
| Full PNG export | 3.17 s on final verification. The saved 6000 × 4000 image retained its timestamp. Reusing either filename failed and the source hash stayed unchanged. |
| Two-second 3840 × 2160 H.264 source at 24 fps | Source path validation took 7 ms. The separate six-frame filmstrip took 1.97 s. Project playback now skips that work. The compatibility proxy without a filmstrip took 0.69 s. |

During pointer drags, brightness, contrast and hue can use an approximate display filter. The saved result always uses native processing. Other adjustments settle on release. Large 8-bit RGB and RGBA previews downsample with Lanczos3, using at most four workers and a float scanline per worker. The new path matched the 1400 × 933 reference from the exported photo byte for byte. Smaller images, other pixel formats and oversized edges keep the library resizer. A source over the 64 MiB cache limit can still need decoding on each settled render.

The production UI build and 80 focused frontend tests passed. The 718 kB main bundle warning remains. Headless Edge with a simulated desktop bridge verified a held drag generated zero preview requests while held and one on release. Native checks covered 16 photo tests including two explicit performance probes, 15 decode and playback checks and the separate 4K probe. Verify long, high-bitrate sources, 16-bit photos, HDR behavior, sustained memory use, audio sync and installed latency before acceptance.

Run the generated probes individually from the local Windows development environment with the pinned video tools available.

```powershell
cargo test --offline --locked --manifest-path src-tauri/Cargo.toml --lib large_photo_tone_profile -- --ignored --test-threads=1 --nocapture
cargo test --offline --locked --manifest-path src-tauri/Cargo.toml --lib large_photo_copy_roundtrip -- --ignored --test-threads=1 --nocapture
cargo test --offline --locked --manifest-path src-tauri/Cargo.toml --lib editor_uhd_preview_without_hidden_frames -- --ignored --test-threads=1 --nocapture
```

## December 13, 2026 · Local editor review

[Editor UX #147](https://github.com/MieleMadness/Open-Photo/issues/147) is in progress on `codex/content-editing-1213`. It depends on the local draft protections in `integration/milestone-9-p0` at `119474f49`. No global navigation change. The original workflow placed photo adjustments below the preview, grouped titles under canvas settings and applied crop presets before accounting for clip orientation. The updated controls keep the image visible at desktop sizes, separate timed text from output settings and match the native filter order.

130 tests passed across 12 relevant suites. The production frontend build passed with a 717 kB main chunk warning. Review lazy loading and measure startup before V1. Headless Edge with synthetic data and mocked desktop commands exercised 1220 × 780, 800 × 580 and 620 × 780 photo layouts, drag undo, fullscreen, invalid resize, discard protection, a 1260 × 820 video inspector and caption entry. This verifies interface behavior only. Check actual saves, rendered output, Live Photos, large-source responsiveness, keyboard access and DPI scaling in installed acceptance. Keep broader workflow review open. No release, remote run or version increment.

Review baseline `8227f7bd2a600dcb32870cd98c5c521afcdfecbc` on `feature/people-face-confirmation-probe`, app version 0.56.166, December 1, 2026. The [numbered roadmap](ROADMAP_EXECUTION_CHECKLIST.md) owns milestone order and completion. This pipeline records findings, dependencies, and handoff instructions.

**Roadmap tracking.** The GitHub Project [Open Photo Roadmap](https://github.com/users/MieleMadness/projects/2) is the authoritative development tracker. Issue [#158](https://github.com/MieleMadness/Open-Photo/issues/158) is its master index. The board tracks status and priority in the numbered order. Individual GitHub issues hold requirements and acceptance criteria. Google Drive and the AI Brain hold durable project knowledge and business documentation. This document and the numbered checklist keep engineering evidence and checkpoint history. SuperStack is inaccessible and was retired on December 7, 2026. The SuperStack pipeline and card numbers below are kept as historical recovery evidence.

| ✅ Verified | 🟡 Blocked | In progress | ⬜ Pending |
| --- | --- | --- | --- |
| Roadmap 1–9 | Roadmap 10 · needs a Windows machine without supported DirectML hardware | Roadmap 11 · Offline native adapter | Roadmap 12–20 · migration, integration and release work |

## Review queue

| ID | Priority | State | Work |
| --- | --- | --- | --- |
| [OP-01](#op-01--people-status-counts-an-old-source) | P2 | Verified locally | Bind People status totals to the current source version. |
| [OP-02](#op-02--ai-failure-list-includes-an-old-source) | P2 | Verified locally | Apply the same source-version rule to AI failure rows and their total. |
| [OP-03](#op-03--indexed-text-matching-normalizes-differently) | P2 | Verified in the December 5 combined checkpoint | Native People and OCR use the frontend normalization contract. |
| [OP-04](#op-04--distant-face-recovery-and-reviewed-links) | Item 9 | Weak-box recovery, empty-result retries and [append-only group rescans](AI_FACE_RESOLUTION_PROBE.md#december-11-2026--append-missing-faces-to-an-indexed-group) implemented locally | Independent groups passed. Verify installed interaction near V1. |
| [OP-05](#op-05--measure-repeated-search-scope-work) | Improvement | Profiled and optimized on the local search branch | Cancellation, normalization reuse, and prepared insert verified on a 10,000-row synthetic index. |

Start with OP-01 and OP-02 in one focused checkpoint. Both concern freshness of displayed index state and use the same fixture pattern, with separate regression assertions. OP-03 can proceed independently if it stays in the search code. OP-04 shares `ai_faces.rs` with OP-01, so sequence edits to that file or reconcile the overlap before integration. OP-05 can gather measurements independently.

### OP-01 — People status counts an old source

**Evidence.** `ai_face_index_status` joins `face_index_state` to visible media by root, path and modified time. It omits the source-version join used by `stage_people_groups`. With identical root, path and modified time, and a ledger version different from the visible source version, the current status SQL returned one indexed photo and three cached faces. People grouping already excludes that stale source.

**Implementation.** In [People indexing](../src-tauri/src/ai_faces.rs), apply the source ledger match used by grouping before aggregating totals. Preserve roots, folder exclusions, model-pair checks and zero-face success. This is a read-path change and needs no cache rewrite.

**Acceptance.** An in-memory status fixture with equal timestamps and different versions contributes zero. Missing ledger rows are unverified. Restoring the exact ledger match includes the photo. A matched, zero-face result counts as one indexed photo and zero faces. An excluded or out-of-root row stays absent. Run the `ai_faces::` native tests.

### OP-02 — AI failure list includes an old source

**Evidence.** `ai_index_report` uses source version for its aggregate counters. The failure-list predicate uses root, path, modified time and byte length. With equal path, time and size but a different version, the exact current SQL returned one obsolete failure. The failure rows, pagination total, and current-file counters can disagree while old jobs remain present.

**Implementation.** In [AI indexing reports](../src-tauri/src/ai_index.rs), share one current-source predicate across the failure rows and total. Follow the existing queue rule for unknown source versions. Leave retry authorization, exclusions, ordering, and pagination intact.

**Acceptance.** With one current failure and one same-metadata stale failure, return only the current row and a total of one. Cover an old row with an empty source version, query filtering, and consistent totals on an empty later page. Run `ai_index::tests::` and any focused report tests added.

### OP-03 — Indexed text matching normalizes differently

**Evidence.** The [frontend parser](../src/unifiedSearch.ts) applies NFKC, lowercase, and whitespace normalization. The [native providers](../src-tauri/src/search_providers.rs) lowercase OCR text and People names without compatibility normalization. The actual parser converts `person:"Ｊａｎｅ Ｄｏｅ"` to `jane doe` and `ＣＡＦＥ` to `cafe`. Lowercasing the stored fullwidth forms leaves them fullwidth, so the provider can drop a match before frontend ranking.

**Implementation.** Use one native normalization helper for query and indexed comparison text according to the frontend contract. Preserve the original display name and OCR spelling. Check snippet positioning in [native search](../src-tauri/src/search.rs), since normalization can change character counts. Keep the existing scan and result bounds.

**Acceptance.** Match both ASCII and fullwidth queries against fullwidth stored values for People and OCR. Add a composed/decomposed character example and repeated whitespace. Assert original spelling in returned evidence, bounded snippets, and unchanged ASCII filtering. Run `search_providers::`, `search::tests::`, and the focused unified-search frontend tests.

### OP-04 — Distant-face recovery and reviewed links

On 40 fixtures, the experimental weak-box trigger recovered three faces, removed four extra boxes and kept all eight seeded reviewed IDs during reindexing. Two reduced-scale group photos returned zero at 320 pixels. A simulated empty-result retry increases second-pass scheduling from 6 to 24 fixtures, including 16 negative controls. A direct detector resolution change can change identity keys. [Native probe and timings](AI_FACE_RESOLUTION_PROBE.md)

Expand the holdout to independently labeled real distant groups and difficult negatives. Record missed faces, extra boxes, pass frequency and elapsed time. Compare a bounded automatic retry with an explicit rescan if their costs differ materially. Preserve coordinates and landmarks for retained detections, prove reviewed links survive real reindexing, and define how an affected saved People cache becomes eligible for reindexing if the production policy changes. Validate the shared detector and the cache entry points. Track Windows-provider coverage under item 10.

Keep the existing OCR benchmark as a separate check. The current English benchmark reaches 25/26. Classify the remaining fixture and record dense-text and photographed-sign behavior on an independent holdout before closing item 9. [OCR evidence and fixtures](AI_QUALITY_0_56_166.md)

### OP-05 — Measure repeated search scope work

Each eligible unified query can prepare exclusions on separate OCR, People, and semantic database connections. With excluded subfolders, `prepare_scope` scans paths under affected roots to apply Windows/Unicode matching. The existing 50,000-row provider caps do not bound those scope scans. [Search provider implementation](../src-tauri/src/search_providers.rs)

On a generated 10,000-item index, measure time in scope preparation separately from provider scan and inference, with no exclusions and with several nested exclusions. Record cancellation response and query latency before choosing an optimization. If measured costs warrant a shared or indexed scope, keep filtering ahead of provider caps, preserve Windows/Unicode boundary tests, and bind any reusable state to current roots, exclusions, and library revision. Treat latency as unmeasured until the profile exists.

## Roadmap through the release gates

| Roadmap | Next deliverable | Acceptance and handoff |
| --- | --- | --- |
| **9 · People and OCR** | Complete independent quality holdouts and resolve the People/OCR findings that affect acceptance. | Record model keys, fixture hashes and quality deltas. Separate detector output, grouping, and publication evidence. |
| **10 · Windows GPU** | Validate CPU and Auto on the same pinned People/OCR fixtures and check fallback on a machine where DirectML is unavailable. [Runtime policy](../src-tauri/src/ai_runtime.rs) | [Paired Windows traces](WINDOWS_PROVIDER_CHECKS.md) verified explicit CPU and DirectML kernels on the RTX 3060. Repeat on an unsupported machine to verify fallback. Six [Gemma profiles](WINDOWS_PROVIDER_CHECKS.md#gemma-search) verified CPU execution in both modes. Keep Gemma on CPU pending separate GPU approval. |
| **11–12 · Offline** | Locate the current Offline checkout and reconcile it with the inspected revision. Adopt the shared native engine through a pinned adapter, then verify migration and rollback. [Sharing contract](SHARED_AI_WITH_OFFLINE.md) | Test the preserved 768-dimensional encrypted indexes alongside an independent native space. Keep archive admission, owner/family isolation, keys and rollback in Offline. Verify against each app's exact revision. |
| **13–14 · Cleanup** | Complete the read-only ownership inventory, then implement native recycle/restore or record an owner-approved V1 deferral. [Cleanup roadmap](RECYCLE_BIN_ROADMAP.md) | Cover unselected aliases, history/recovery, companions, and worker/process boundaries. Preserve fail-closed review. Execution requires exact item receipts, durable partial-failure recovery, and no-overwrite restore on disposable fixtures. |
| **15 · Video and XMP** | Reconcile active proposal preview/export routing and finish agreed composition, title, audio, and recovery coverage. Track XMP installed acceptance separately. [Video production integration](PHASE_J_PRODUCTION_INTEGRATION.md) · [XMP Windows runbook](XMP_WINDOWS_INSTALLED_ACCEPTANCE.md) | Compare preview and export on the same saved snapshot. Exercise cancellation and source continuity with synthetic media, then run installed real-footage/listening and XMP checks. Keep Phase J release activation gated. |
| **16 · Vault** | Run the disposable installed Windows acceptance matrix or record an explicit exclusion from V1 activation. [Vault matrix](PHASE_K_WINDOWS_ACCEPTANCE.md) | Keep the acceptance build isolated. Record feature flags, source/installer hashes, lifecycle and recovery outcomes. |
| **17–19 · Windows acceptance** | Reconcile the integration head, verify full Windows packaging, run installed large-library and signed upgrade tests. [Windows workflow](../.github/workflows/windows.yml) · [Release acceptance](PRE_1_0_ACCEPTANCE.md) | Capture exact-head CI at an authorized publication checkpoint, then installer SHA, environment, 10,000+ item evidence, GPS/media format cases, and a genuine two-version signed Preview upgrade. |
| **20 · V1** | Reconcile outstanding gates and owner-approved exclusions against the final integrated SHA. | Record evidence for each release blocker and obtain owner approval before release. |

## Checkpoint and handoff

### December 5, 2026 — local reporting checkpoint

The source checkout and version match the handoff at `baa952c089147b011c489213bbe79355d10a1ec6`, 0.56.166. The preservation ref is referenced by the board and absent from this clone's local refs. OP-01 and OP-02 were implemented from the documented SQL rules on `fix/people-ai-source-freshness`. The earlier sparse candidate patch was unavailable locally and from the connected roadmap. Its reported assertions remain historical evidence.

People native tests passed 14 with one opt-in ignored, and AI index tests passed 9. The sandboxed full library run finished with 872 passed, 50 failed, and 21 ignored. A narrowly scoped rerun with normal Windows process access and disposable fixtures passed all 49 failed filesystem cases. The remaining preview-cache check uses the shared app cache and was left unverified outside the sandbox. Keep installed Windows and release acceptance pending.

*Historical — SuperStack retired; see the December 7 migration entry below.* SuperStack pipeline 565 lists item 9 In Progress and items 10–16 as pending cards, with 11–12 and 13–14 grouped. Installed Windows and release acceptance are tracked on a combined held card for items 17–20. The older standalone waveform candidate card is still To Do. The repository already documents full selected-track waveforms at 0.56.96. Family Tree and the encrypted health gate remain on their existing separate cards. The numbered checklist retains priority and completion authority.

Rust formatting and all-target Clippy with warnings denied passed. The local branch retains the 0.56.166 app and workflow version for review. A release version will be assigned at integration.

### December 5, 2026 — reconciliation after the local branch handoff

`feature/ocr-distant-sign-recovery` contains OP-01/02 at `f9dafa989`, weak-box recovery at `d671c9267`, wider OCR input at `7332a5249`, and the tile evaluation at `9c455e9bf`. `fix/cancel-search-scope` holds OP-03 and OP-05 independently, from Unicode matching and the synthetic profile at `f4594b79b` through scope cancellation at `104984ce5` and the scope performance change at `63d3c5bb9`. The performance change reduced preparation from 50.93 to 14.61 ms in the paired Windows debug profile with three exclusions.

On `9c455e9bf`, formatting and all-target Clippy passed, along with 16 People, 10 AI index, and 13 OCR tests. The opt-in native CPU People and OCR holdouts and OCR tile probe passed with hash-checked fixtures. The production detector found 37 of 68 labeled faces and the reindex check preserved all 18 reviewed Group 13 links. Independent OCR remained at 19/32 sign terms and 34/34 dense-text terms. Empty first passes and photographed signs remain open.

*Historical — SuperStack retired; see the December 7 migration entry below.* SuperStack card 31683 includes the weak-box and wider OCR work and records the tile evaluation. It remains In Progress, in agreement with the numbered checklist. Card 31444 tracks integrated waveform verification under item 15 in Review, since full selected-track cached waveforms are already in the local baseline. Card 31443 groups the held acceptance work for items 17–20. Family Tree Batch A is In Progress and its architecture review remains in Review. The F-series and its encryption review remain separate from the numbered count.

### December 5, 2026 — combined local verification

The local integration checkout combines the People/OCR source at 9c455e9bf with the native search source at 63d3c5bb9. The two search source files applied cleanly. Native Windows checks passed 22 search, 16 People, 10 AI index, and 13 OCR tests. The separate bundled-model cancellation tests and the 10,000-row search profile passed. The combined profile measured 15.96 ms for scope preparation with three exclusions and 0.84 ms to cancel at poll 100. Rust formatting and all-target Clippy passed. The search branch also passed 31 frontend tests and TypeScript/Vite build verification.

Item 9 remains open for People empty-pass recovery and photographed-sign OCR. The next quality decision is how to offer an explicit high-resolution retry given the cost of an automatic retry on negative photos. GPU attribution and fallback remain item 10 work. The combined checkout is local 0.56.166. GitHub CI and installed acceptance remain publication and release gates.

### December 5, 2026 — selected-photo face rescan

The local People branch adds an explicit higher-resolution retry for synced photos with a verified zero-face result. The native CPU holdouts recovered six faces across two real photos that formerly returned zero and returned zero detections on all ten eligible negative controls. [Native results and publication checks](AI_FACE_RESOLUTION_PROBE.md#december-5-2026--explicit-higher-resolution-photo-rescan)

### December 7, 2026 — roadmap moved to GitHub Projects

The [Open Photo Roadmap](https://github.com/users/MieleMadness/projects/2) project replaces SuperStack, with #158 as the master index. It uses the same Status columns as the TinypageOS Roadmap project: Backlog, Ready, In Progress, Testing, Review, Blocked, Done and On Hold. All 35 open issues are on the board. No issues were closed and no application code changed.

Card placement was checked against the local worktrees. `feature/ocr-distant-sign-recovery` at `a80f41f59` keeps item 9 active, and `feature/family-tree-snapshot` at `57fa27fe3` keeps Ancestry Batch A active. Both branches are local only.

| Former SuperStack tracking | GitHub issue | Board status |
| --- | --- | --- |
| Card 31683 · item 9 People and OCR | #126 | In Progress |
| Pending cards for items 10–16 | #127–#133 | Blocked, in sequence order |
| Card 31444 · integrated waveform verification under item 15 | #132, with #90 and #20 to reconcile there | Blocked |
| Card 31443 · held acceptance for items 17–20 | #134–#137 | On Hold |
| Family Tree Batch A | #138 | In Progress |
| Later F-series batches | #139–#144 | Blocked, in batch order |
| Encrypted health gate | #145 | On Hold |
| UX backlog | #146–#148 | Backlog |
| Deferred video and creator tools | #149–#157 | Backlog |

### December 11, 2026 — integrated Milestone 9 Windows verification

The local P0 branch combines `107082b8c` and `a80f41f59` on the preserved December 1 development baseline `baa952c08`. The current published development branch at `6f91e5e96` is an ancestor. Both implementations merged without code conflicts. The documentation incorporates the GitHub Project migration from the local roadmap branch. The app stays at 0.56.166 for local verification.

The Windows suite passed 929 native tests with 23 opt-in tests skipped in the default run. Formatting, warnings-denied all-target Clippy, 845 frontend tests and the TypeScript/Vite build passed. The preview identity and parallel cache tests use per-test disposable directories. Unit tests have no implicit disk preview cache.

Pinned CPU holdouts reproduced 34/34 dense-text terms and 19/32 photographed-sign terms. People matched 37 of 68 labeled faces before explicit rescans on the NASA holdout. Higher-resolution rescans recovered six additional faces across the two empty group photos. The ten eligible negative controls stayed empty and 24 reviewed identities were preserved across the two fixture sets. Separate bundled People and OCR cancellation tests passed. In the 10,000-row synthetic search profile, median scope preparation with three exclusions was 19.90 ms and cancellation at poll 100 was 1.15 ms.

[Milestone 9](https://github.com/MieleMadness/Open-Photo/issues/126) remains in progress for photographed-sign accuracy, broader difficult-photo coverage and installed acceptance. [DirectML attribution and fallback](https://github.com/MieleMadness/Open-Photo/issues/127) follow Milestone 9. [Family Tree](https://github.com/MieleMadness/Open-Photo/issues/138) stays on its independent branch.

### December 12, 2026 — photographed signs and OCR indexing

On `integration/milestone-9-p0` starting from `ea571417a`, the CPU decoder recovered three additional labeled sign words. The [quality report](AI_QUALITY_0_56_166.md#december-12-2026--ocr-word-spacing) covers the three frozen manifests, full line comparison and remaining errors. The recognizer key now uses `ctc-v3`. Reconciliation schedules previous OCR jobs for refresh while leaving other services alone.

The 29 focused OCR tests and 20 index/search tests passed (overlapping selections). The opt-in cancellation check, three CPU quality runs, formatting and warnings-denied all-target Clippy passed. Keep [#126](https://github.com/MieleMadness/Open-Photo/issues/126) open for independent sign and group-photo checks. The next OCR check needs fresh labeled signs including tightly spaced words and single long words. Remote CI, packaging and installed tests remain deferred.

### December 12, 2026 — milestone 9 local verification

The Windows branch `integration/milestone-9-p0` passed 934 native tests with 24 ignored and 849 frontend tests across 90 files. The opt-in People probes and sign probe ran separately. Formatting, all-target Clippy with warnings denied, TypeScript and the Vite production build passed. Vite reported large chunks. The production logic is unchanged from `dbe1ed9a7`. The probe now times the full image processing call for both indexing and explicit rescans.

[Independent group verification](AI_FACE_RESOLUTION_PROBE.md#december-12-2026--independent-windows-cpu-verification) and [park signs](AI_QUALITY_0_56_166.md#december-12-2026--independent-sign-checks) complete the local checks for #126 at `1641089f1`. Review remains open. Item #127 depends on #126 and needs actual provider traces. This machine reports an NVIDIA GeForce RTX 3060, driver 32.0.16.1088, DirectML.dll 1.15.4 and Rust ort 2.0.0-rc.15. Hardware presence alone says nothing about which nodes ran on the adapter. Keep unsupported-device fallback, installed tests, exact-head CI and packaging open.

### December 12, 2026 — Windows provider evidence during milestone 9 review

[Provider verification](WINDOWS_PROVIDER_CHECKS.md) reproduced a reviewed-name regression when reindexing unchanged sources across CPU and Automatic. The fix preserved all 11 reviewed names in both directions and passed the independent group check. The session loader now retries a failed Automatic initialization once on CPU after checking for cancellation. The paired RTX run reproduced the earlier kernel counts and passed the stricter per-photo comparison. The [paired group follow-up](WINDOWS_PROVIDER_CHECKS.md#group-photos-across-providers) preserved all 126 seeded assignments in both directions. The Windows verification script records adapter and driver information alongside the mixed-corpus traces. The final review below resolved the dependency on #126.

The [routine refresh test](WINDOWS_PROVIDER_CHECKS.md#refresh-after-a-rescan) reproduced a lost name on an unchanged photo. After the fix, replacing complete reviewed sets with ordinary detector output kept 126 of 126 names at the labeled positions in each direction. The detector still finds 90 locations before the explicit rescans. The other 36 come from saved reviewed records.

## Milestone 9 final review

December 12, 2026. The owner approved closing [#126](https://github.com/MieleMadness/Open-Photo/issues/126) after verification. GitHub confirmed **Done** and [#127](https://github.com/MieleMadness/Open-Photo/issues/127) **Ready**. The app commit `ffb59e4b1d1c797d350183002fceae6d2132cf50` on `integration/milestone-9-p0` contains both integration parents. The final follow-up changes only offline scoring and documentation.

| Acceptance check | Result |
| --- | --- |
| Reporting, Unicode and scope | 14 focused tests passed with six threads, including the two cache tests below. Separate 10,000-row scope profile with three exclusions measured medians of 14.85 ms for preparation and 0.91 ms for cancellation at poll 100. Both bundled cancellation checks passed. |
| People | Fresh CPU runs matched 48 of 83 locations before rescan and 83 after. No extra boxes, 29 reviewed links retained and two negative controls empty. Index and rescan times in seconds were 1.35 and 1.34 (2000), 2.41 and 1.39 (1998), 0.73 and 2.47 (1978). See the overlapping 126-location retention check above. |
| OCR | Photographed signs improved from 19/32 to 22/32. Dense text remained 34/34. Older samples stayed at 25/26 and 11/13. All six negative controls remained empty. Two additional park signs matched 8/8 with one stray M. Distant lettering and fused words remain [known limitations](AI_QUALITY_0_56_166.md#december-12-2026--independent-sign-checks). |
| Preview cache | Both the preserved-timestamp identity test and the parallel writer isolation test passed with disposable cache directories. |
| Integration | 945 native tests passed with 26 ignored. Six quality probes, two cancellation checks and one scope profile ran separately. Formatting and warnings-denied all-target Clippy passed. All 850 frontend tests across 90 files passed. TypeScript and Vite passed with the existing large-chunk warning. |

The six fresh reports are under `audit-output/m9-review-ffb59e4b1`. Use the [holdout instructions](AI_FACE_RESOLUTION_PROBE.md#december-12-2026--independent-windows-cpu-verification) with the report folder as the optional second argument to `node scripts/check-quality-holdouts.mjs`. Run `node scripts/compare-ocr.mjs <baseline> <candidate>` for each of independent, controls and v4 using the corresponding December 11 baseline and fresh JSON. All three lists of observations matched the December 12 word-gap results exactly. Native runs checked source hashes before and after. Both scripts now verify the word score against region text. Run `node --test scripts/check-ocr-observation.test.mjs` for the scoring checks.

Unsupported-device fallback belongs to item 10. No remote CI, packaging, installed testing or release was performed. Those gates remain in force.

## Milestone 10 Windows fallback verification

December 12, 2026. [#127](https://github.com/MieleMadness/Open-Photo/issues/127) is blocked on access to an independently confirmed unsupported Windows device. The local RTX 3060 passed ordinary DirectML, explicit CPU and a [test-only unavailable adapter exercise](WINDOWS_PROVIDER_CHECKS.md#unavailable-adapter-exercise). DirectML rejected the missing adapter for all four models. Each started once on CPU and matched its explicit CPU kernel count. The owner has no second PC available. Keep the hardware check open and retain the [offline kit instructions](WINDOWS_PROVIDER_CHECKS.md#offline-windows-kit). Gemma stays on CPU. No remote CI, installer or release.

## Milestone 11 started while milestone 10 waits for hardware

December 12, 2026. By owner request, [#128](https://github.com/MieleMadness/Open-Photo/issues/128) is active while #127 stays open. The [Offline adapter evidence](SHARED_AI_WITH_OFFLINE.md) covers the exact local revisions, generated inputs, cancellation, private package preparation and remaining resource and integration work. The standard Offline app still uses its existing backends. Keep encrypted migration and rollback under #129.

## Checkpoint procedure

1. Read the workspace preferences, [repository instructions](../AGENTS.md), and the numbered item before editing. Record the worktree, branch, baseline SHA, relevant files, and dependencies. Use a focused local branch or continue the owning branch. Reconcile competing work from separate worktrees before modifying shared files.
2. Reproduce with synthetic or licensed copies, keep originals and foreign sidecars read-only, and isolate test databases and destinations. Verify previous cached data, publication failure, or rollback where the code changes those paths.
3. Run focused checks for the changed surface. Record command, result, fixture and model hashes where applicable, and deferred acceptance. Update the queue and the numbered roadmap at each verified checkpoint.
4. Hand off using the fields below. Routine work stays local. At an authorized publication checkpoint, first verify the current remote baseline, reconcile deliberately unmerged branches, and record exact-head fast CI, full Windows packaging, and installed testing separately. [Publication workflow](PARALLEL_AI_DEVELOPMENT.md)

| Handoff field | What to record |
| --- | --- |
| Work | Queue ID, roadmap number, result, and remaining risk |
| Code | Worktree and branch, base and checkpoint SHA, touched files, any dependency |
| Evidence | Reproduction, checks run and outcomes, artifact paths, baseline comparisons |
| Gates | Local verification, remote fast CI, full Windows, installed acceptance, or explicit deferral |
| Next agent | First concrete action, required inputs, and the acceptance condition |

Review scope included People and AI failure reporting, unified search, provider policy, shared native packages, cleanup, video, and release entry points. The two SQL findings were reproduced with current query text in disposable SQLite. The Unicode finding was checked against the actual TypeScript parser and the native comparison source. The existing 9 search-provider, 8 AI-index, and 13 frontend unified-search tests passed. This checkpoint changes project documentation. The local remote-tracking ref was `6f91e5e` and an ancestor of the reviewed head. Current GitHub branch and Actions status were not queried during the local review.
