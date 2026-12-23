# Native People face resolution probe

Roadmap item 9 compared detector sizes in the native Windows CPU pipeline at app version 0.56.166. The 28 fixtures contain 11 portraits, 12 photos without people, and five group photographs or derived group fixtures. Group labels count foreground faces. The 320-pixel detection records exactly matched the previous 0.56.166 report on all 23 shared fixtures. [Previous quality run](AI_QUALITY_0_56_166.md)

| Measure | Existing 320 px | 320 px with confirmation | Direct 640 px |
| --- | ---: | ---: | ---: |
| Labeled foreground faces detected | 34/35 | 34/35 | 35/35 |
| Extra boxes | 3 | 0 | 0 |
| Fixtures with the expected count | 24/28 | 27/28 | 28/28 |
| Same face key for matched boxes | 34/34 | 34/34 | 0/34 |

Confirmation accepts a 320-pixel box scoring at least 0.80. For lower scores, it requires a 640-pixel box with intersection over union of at least 0.30. The rule would run the second pass on four fixtures. It dismissed the doll, mallard, and sunflower boxes and kept the six distant crew faces originally detected. The seventh distant crew face appeared only in the direct 640-pixel output.

Confirmation retains each accepted box and its landmarks, leaving the corresponding SFace crop and key intact. The direct 640-pixel pass can change both the box and landmarks. The probe compared keys from the best-overlapping box at each size and found a different key in all 34 matched cases. This measures exact key stability. Reviewed identity retention after a detector change would need separate end-to-end verification.

The group fixtures use three NASA originals and two derivatives. The derivatives darken the Apollo 11 crew portrait and inset a half-scale STS-47 image into a canvas to exercise dim and distant faces. [Apollo 11 crew](https://commons.wikimedia.org/wiki/File:Apollo_11_Crew.jpg) · [Apollo 11 anniversary](https://commons.wikimedia.org/wiki/File:Apollo_11_crew_members.jpg) · [STS-47 crew](https://commons.wikimedia.org/wiki/File:STS-47_crew.jpg)

## Verification and open work

The ignored native test `ai_quality_tests::face_resolution_confirmation_probe` uses the licensed manifest and pinned YuNet/SFace models. The local evidence is in `audit-output/ai-people-confirmation-v5/fixtures.json` and `audit-output/ai-people-native-confirmation-v5.json`. The probe verifies fixture hashes before and after inference. The manifest SHA-256 is `d5af57f91ae52d29f044cc1cac5cbfbd458170c1e72865edb9c2cef7391d2b9d`.

The CPU probe, 13 focused People tests, formatting, and all-target Clippy with warnings denied passed. The prepared-model cancellation acceptance test retains its separate opt-in.

## Distant-face recovery on a second corpus

The recovery probe retained the original confirmation rule and appended 640-pixel detections scoring at least 0.80 with no overlap of 0.30 or more against any original 320-pixel box. It did this only when a weak 320-pixel box had already triggered the second pass. Retained faces kept their original order and landmarks.

The holdout used two different NASA crew photos, each shown at full, half, and 30% scale on a fixed canvas, plus four swan and two tulip controls from the licensed Gemma corpus. The two reduced scales model a distant group, and the variants reuse the same 11 people. Box overlays confirmed the extra box in the half-scale STS-107 photo was a duplicate and the two added boxes in the half-scale STS-135 photo covered real faces. [STS-107 crew](https://commons.wikimedia.org/wiki/File:Crew_of_STS-107,_official_photo_(cropped).jpg) · [STS-135 crew](https://commons.wikimedia.org/wiki/File:STS-135_Official_Crew_Photo.jpg) · [Gemma corpus](GEMMA_RETRIEVAL_512_768.md)

| Detection rule | Original corpus faces | Holdout faces | Extra boxes across 40 fixtures |
| --- | ---: | ---: | ---: |
| Existing 320 px | 34/35 | 20/33 | 4 |
| Confirm weak boxes and append recovery candidates | 35/35 | 22/33 | 0 |
| Also run recovery when the 320 px result is empty (simulated) | 35/35 | 31/33 | 0 |
| Direct 640 px | 35/35 | 33/33 | 0 |

The probe ran both resolutions on each fixture for comparison. The weak-box policy would schedule a second pass on 6 of 40 fixtures. The two 30%-scale photos returned zero 320-pixel detections, so neither would trigger the pass. Also running it on empty results would raise the total to 24 of 40, including 16 negative controls with no new boxes. It would recover nine of the 11 faces missed in those photos. Two STS-135 boxes remained below the 0.80 recovery threshold. The median detector call including resizing and box decoding was 159 ms at 320 pixels and 273 ms at 640 pixels in these local debug CPU runs.

For the two images with scheduled additions, the probe used the normal publication and grouping functions with an in-memory database. It independently embedded the retained faces before and after reindexing and seeded them with reviewed assignments. All eight faces retained their original reviewed IDs, names, and face indices when three faces were appended. Production detection still uses 320 pixels. Item 9 remains open for real distant-photo coverage and a decision on when to retry empty results given the added cost on photos without people. GPU and installed performance remain later acceptance items.

Both native CPU corpus runs, 13 focused People tests, formatting, and all-target Clippy with warnings denied passed. Local evidence is in `audit-output/ai-people-native-recovery-v5.json`, `audit-output/ai-people-native-recovery-holdout-v1.json`, and the box overlay `audit-output/ai-people-native-recovery-holdout-v1.png`. The holdout manifest SHA-256 is `2e40757e6d35bd1c08dd822a1061d03cd7523fe4dc8f12e6e4477db287214bbf`.

## December 5, 2026 — independent group photo holdout

Four additional unscaled group photos used the pinned Windows CPU probe. The archive labels came from the published rosters. The two training photographs were labeled by counting visible faces before inference. The hillside label excludes a fourth person's occluded face. Local fixtures include source links, original and converted checksums, and reviewed box overlays. [NASA Group 13](https://www.nasa.gov/history/35-years-ago-nasa-selects-its-13th-group-of-astronauts/) · [NASA Group 19](https://www.nasa.gov/history/20-years-ago-nasa-selects-its-19th-group-of-astronauts/) · [NASA field training](https://www.nasa.gov/centers-and-facilities/johnson/summer-training-catching-up-with-nasas-astronaut-candidates/)

| Photo | Labeled | 320 px | Weak-box recovery | Add empty-result recovery, simulated | Direct 640 px |
| --- | ---: | ---: | ---: | ---: | ---: |
| Group 13 | 23 | 18 | 23 | 23 | 23 |
| Group 19 | 14 | 14 | 14 | 14 | 14 |
| Field team | 28 | 0 | 0 | 5 | 21 |
| Rocky hillside | 3 | 0 | 0 | 1 | 3 |
| Total | 68 | 32 | 37 | 43 | 61 |

The 320-pixel Group 13 output also contained one duplicate. Weak-box confirmation removed it, recovered five faces, and preserved all 18 reviewed face links during the native reindex fixture. Two genuine field photos returned empty first passes. The 0.80 threshold accepted six recovery boxes on those photos. Their direct 640-pixel runs found 24 faces and took 789 ms and 275 ms in the debug CPU probe. The established detector remains active while empty-result recovery tradeoffs and separate negative controls are reviewed.

The new manifest SHA-256 is `b8438083be587f82274439bb3d9fe0a3b0573abfb1fcc7c57219b3b157424cec`. Evidence is in `audit-output/ai-people-nasa-holdout-20261205.json` and the adjacent `ai-people-nasa-holdout-20261205` directory. The existing holdout also passed when rerun. The OCR rerun retained the previous failure on fused PORTUGAL lettering and the three missed dense-control terms. No new OCR images were used in that rerun.

## December 5, 2026 — weak-box recovery wired into indexing

The local candidate runs one 640-pixel pass when a 320-pixel result contains a box below 0.80 confidence. It keeps strong boxes and confirms weak boxes at the 0.30 overlap threshold. It appends distinct recovery candidates scoring at least 0.80 and retains the existing 100-box cap. Retained faces use their original geometry and landmarks. The detector policy changes the queue and cache keys so current sources can be reindexed. The SFace key continues to identify reviewed embeddings.

The background generation fence checks cancellation before the extra pass and before embedding or publication. Manual batches continue to honor cancellation at image admission. An admitted manual image can finish its detector passes.

The actual production detector matched the probe policy across all 44 CPU fixtures. Seven scheduled second passes recovered eight faces and removed five extra boxes. The reviewed reindex probes retained all 26 tested identity links. Windows Automatic mode completed the four-photo NASA corpus with the same 37 detections and 18 retained reviewed links. The Automatic run did not identify the provider used by each operation. The results do not establish DirectML performance or forced-fallback behavior.

Focused checks passed 16 People tests, the separately run bundled-model cancellation test, 10 AI index tests, four real-model corpus runs, formatting, and all-target Clippy with warnings denied. Reports are in `audit-output/weak-recovery-*.json`. Empty first passes remain a single-pass result while the cost and acceptance of a separate retry are evaluated.

## December 5, 2026 — explicit higher-resolution photo rescan

The photo viewer offers **Rescan for faces** under **Local AI** for supported, synced photos. Native admission requires the saved active workspace, the selected source version, and a current zero-face People result. An eligible request runs YuNet once at 640 pixels and keeps boxes scoring at least 0.80. The normal background policy and cache key remain the same. Before replacing a result, an immediate SQLite transaction checks the source ledger and confirms that the previous result still has zero faces. A competing nonempty result or a changed source prevents publication. The operation uses the existing manual AI workspace publication fence and read-only source path.

On the pinned CPU fixtures, the rescan recovered 5 of 28 labeled faces in the field-team photo and 1 of 3 in the hillside photo, where the ordinary run found zero. No faces appeared in the ten negative controls in the confirmation corpus that were eligible for an empty-result rescan. The Group 13 reindex check retained all 18 reviewed links and the confirmation corpus retained six more. The crop, detector and embedder keys and fixture checksums appear in `audit-output/face-rescan-ai-people-*.json`.

The 17 focused native People cases, 22 admission cases, bundled-model cancellation check, and both corpus probes passed, along with formatting and warnings-denied all-target Clippy. The fixture results cover the higher-resolution detection path and a separate SQLite publication regression. The 33 frontend tests include the photo viewer route, the selected folder and source version, the response status and a closed viewer with a request still waiting for saved settings. The TypeScript/Vite build passed with its existing chunk-size advisory. Installed viewer and broader quality acceptance remain pending.

## December 11, 2026 — corrected rescan coverage

The previous probe used the raw first-pass count to decide whether to exercise a rescan. That skipped the mallard (3020713) and sunflower (54888329) controls because confirmation removed their weak detections. The viewer uses the published count. The corrected probe now exercises every zero-result photo and checks the rescan against all high-resolution detections meeting the rescan threshold.

On Windows CPU, the three existing manifests covered 44 fixtures. All 12 confirmation negatives and six recovery holdout negatives remained empty on rescan. The reviewed reindex checks retained 6, 2 and 18 links in the confirmation, recovery and NASA sets respectively. The four positive fixtures with zero production detections gave the following results.

| Photo | Labeled faces | Rescan detections | Rescan time |
| --- | ---: | ---: | ---: |
| Field team | 28 | 5 | 1,088 ms |
| Rocky hillside | 3 | 1 | 392 ms |
| STS-107 at 30% | 7 | 7 | 458 ms |
| STS-135 at 30% | 4 | 2 | 393 ms |

Each `emptyRescanMicros` sample covers one local image processing call with loaded models, including decode, detection and embedding. Viewer admission and database publication are outside the timing. These are counts from existing fixtures. They do not establish individual face matches or independent acceptance on new photographs.

Run `face_resolution_confirmation_probe` with the same environment variables as the OCR probe and a new report path for each manifest. Local reports are in `audit-output/m9-retry1211-ai-people-{confirmation-v5,recovery-holdout-v1,nasa-holdout-20261205}.json`. Production detection and publication policies are unchanged.

## December 11, 2026 — additional detail on explicit rescans

After a current zero-face result, the viewer's **Rescan for faces** runs the existing 640-pixel pass. If it finds a candidate below 0.80, it runs YuNet once more at 1,600 pixels. It retains strong 640-pixel boxes and their landmarks, then appends new boxes scoring at least 0.80 with overlap below 0.30 against every retained box. The combined cap stays at 100. Empty or entirely strong 640-pixel results skip the extra pass. The larger input tensor uses about 29.3 MiB before runtime buffers. This change applies only to explicit retries. Background indexing, source verification, cancellation policy, publication checks and model keys stay unchanged. Previously published nonempty results are ineligible.

In exploratory CPU trials, a single 960, 1,280 or 1,600 pixel pass at the same threshold returned 36, 39 or 42 boxes respectively across the four labeled group fixtures. The selected policy produced these results through the production image processing function.

| Group fixture | Labeled | Previous rescan | Updated rescan | Previous CPU time | Updated CPU time |
| --- | ---: | ---: | ---: | ---: | ---: |
| Field team | 28 | 5 | 28 | 1,088 ms | 3,243 ms |
| Rocky hillside | 3 | 1 | 3 | 392 ms | 1,489 ms |
| STS-107 at 30% | 7 | 7 | 7 | 458 ms | 472 ms |
| STS-135 at 30% | 4 | 2 | 4 | 393 ms | 1,598 ms |

These times cover one debug CPU call per photo with loaded models and include embedding the added faces. Only STS-107 skipped the detail pass among these four. All 18 original negative controls stayed empty without a detail pass. The three original manifests retained 26 seeded reviewed links in their separate reindex checks. Windows Automatic mode also produced 28 and 3 detections for the two NASA retries. The provider actually executing each operation was not measured.

Run `node scripts/check-face-rescans.mjs <confirmation-report> <nasa-report> <recovery-report>` with fresh `face_resolution_confirmation_probe` reports. This verifies distinct boxes at all 42 manually checked locations and rejects extra boxes or a missing negative rescan. These locations were recorded during development on the same four photos used to choose the resolution. The result measures regression coverage on this sample. Local reports use `audit-output/m9-detail1211-ai-people-*.json`, `m9-detail-auto1211-nasa.json` and the exploratory `m9-sizes1211-*.json`.

### Independent check after policy selection

The additional manifest in `audit-output/ai-people-extra-1211` has SHA-256 `d8c049c9daa8d2840de0132df555f4c3a5683a759d165d922f599e13989a3fa7`. Its original JPEG is [NASA S96-12956, 1996 astronaut candidate class](https://commons.wikimedia.org/wiki/File:Group_photo_of_the_1996_ASCAN_class.jpg) (NASA, public domain in the US). We recorded 43 foreground face locations before inference. The nine additional negative PNGs are four kayak scenes, four Tower Bridge scenes and tulip-59787292 from the [licensed retrieval set](GEMMA_RETRIEVAL_512_768.md). The manifest retains attribution, license links and source hashes. The fixture loader now permits original JPG bytes for People alongside PNG fixtures.

In `audit-output/m9-extra1211.json`, background indexing matched 42 distinct labeled locations with no extra boxes and preserved 21 seeded links. The remaining face scored approximately 0.79 at 640 pixels. A nonempty photo cannot use this rescan. All nine additional controls stayed empty on both paths. This new group tests ordinary detection and illustrates the remaining partial-group gap. Independent positive coverage of the new zero-result path and installed resource use remain open.

## December 11, 2026 — append missing faces to an indexed group

The viewer now opts into an additional-face search for an already indexed photo. Requests without `findAdditional` keep the original zero-result eligibility. The automatic indexer, model keys, 100-face limit and explicit zero-result detection path stay unchanged.

For a nonempty result, the detector tests 960 pixels and excludes candidates scoring below 0.80 or overlapping a saved box by at least 0.30 IoU. Only if candidates remain does it run at 640 pixels. Each addition needs a separate overlapping confirmation away from saved boxes. In the resolution trial the missing group face scored 0.89, 0.90 and 0.91 at 960, 1,280 and 1,600 pixels respectively. The smallest size recovered the same location and cost less. A second pass at 640 pixels confirmed the location despite scoring below 0.80 on its own.

Publication uses an immediate SQLite transaction and checks the source ledger, timestamp, model keys, face count and stored detections against the captured photo. It inserts new rows after the last index and verifies the source again before commit. Existing embeddings, indices and reviewed assignments stay in place. A changed result blocks the write. A repeat scan with no additions leaves the rows unchanged. The viewer reports only new faces.

### Windows checks

- The 1996 class photo moved from 42 to 43 distinct labeled locations. The append probe seeded reviewed links for all 42 existing faces, checked that each original vector and link survived and rejected a second write using the obsolete snapshot. One local debug CPU image processing call took 4.88 seconds. Automatic mode took 4.65 seconds with the same result. These measurements exclude initial model loading and publication. Automatic mode does not identify the execution provider.
- The other 22 nonempty fixtures received no additions. All 27 negative controls stayed empty. The four previously empty group photos still matched 42 distinct locations. The 1996 photo informed the choice of resolution and now serves as a regression case. Additional independent group coverage and installed acceptance remain open.
- For the extended regression check, pass the four fresh CPU reports to `node scripts/check-face-rescans.mjs`. The extra manifest is the one described in the preceding section. The original three-report check remains available. Local reports are `audit-output/m9-group-append-*.json`, `m9-group-auto-extra.json` and exploratory `m9-partial-trial-*.json`. No source images or model files are included in the commit.

## December 12, 2026 — independent Windows CPU verification

The detector policy and model weights were fixed at `dbe1ed9a7` before these photos were selected. Centers were labeled before inference. These NASA photos are marked public domain in the US on their source pages. Two large photos use 2,048-pixel-wide bicubic PNG test copies with the original centers scaled to fit. The 1998 original exceeded the app's 50-megapixel limit. The 1978 panorama uses original JPEG bytes. The limit and all originals are unchanged.

| NASA group | Labels | Indexed | After explicit rescan | Index ms | Rescan ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| [2000](https://commons.wikimedia.org/wiki/File:NASA_Astronaut_Group_18.jpg) | 17 | 17 | 17 | 1,651 | 1,714 |
| [1998](https://commons.wikimedia.org/wiki/File:Astronaut_class_of_1998.jpg) | 31 | 31 | 31 | 2,949 | 1,567 |
| [1978](https://commons.wikimedia.org/wiki/File:NASA_Astronaut_Group_8.jpg) | 35 | 0 | 35 | 743 | 2,515 |

Each location matched one distinct box after the explicit scan. No extra boxes appeared. In the 1998 case, confirmation recovered two faces and preserved the 29 seeded reviewed links. Neither complete group gained duplicates. The panorama needed an explicit retry and its detail pass. Both Yellowstone controls stayed empty in both paths. These are single debug CPU calls with loaded models, including decode, detection and embedding, excluding publication. A retry costs additional time even on negatives. Keep it explicit. A zero result can still miss an entire distant group.

Run `face_resolution_confirmation_probe` with the CPU device for `ai-people-groups-1212` and `ai-ocr-parks-1212`, producing `m9-people-check1212.json` and `m9-parkfaces1212.json`. Use `ocr_recognition_quality_probe` on the park manifest for `m9-parksigns1212.json`. Use the environment variables in [OCR evidence](AI_QUALITY_0_56_166.md). Keep all inputs and reports under a common local audit directory. Run `node scripts/check-quality-holdouts.mjs <audit-directory>` to check hashes, locations, reviewed links, time fields and sign labels. The checker rejected six altered reports covering duplicates, lost links, missing time, missing fixture, false positives and missing words. Keep reports and images outside Git.

See [refresh after a rescan](WINDOWS_PROVIDER_CHECKS.md#refresh-after-a-rescan) for the separate check that 35 named faces in the panorama and one in the 1996 group survive replacement by ordinary detector output. Initial detection and explicit rescan thresholds are unchanged.
