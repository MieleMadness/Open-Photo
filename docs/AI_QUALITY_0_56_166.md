# Wider OCR crops for thin text lines

The full-photo OCR probe showed that the detector's crop clipped the top and bottom of very wide text. The recognizer read the entire Oakland storefront phrase from a hand-checked crop, while smaller automatic crops lost letters. A local padding sweep showed that tightening automatic crops made several cases worse.

Open Photo now adds bounded vertical space when an ordinary crop would have to compress its width to fit the recognizer tensor. Nearby text in the same column limits the added margin at the midpoint between the detected regions. The change uses the existing fixed recognizer input and makes one recognition call per region. The revised OCR result key schedules earlier crops for reindexing.

| OCR fixture | 0.56.165 | 0.56.166 |
| --- | ---: | ---: |
| Matched five-fixture sample, expected standalone tokens | 20/26 | 25/26 |
| Oakland storefront phrase | 0/4 | 4/4 |
| Closely spaced document control | 5/13 | 10/13 |

The full Oakland phrase now reads `I AM AN AMERICAN`, and `Library status` is recognized correctly. The tram still fuses `PORTUGAL` with neighboring lettering. The dense control still has three word errors. The matched sample and the dense control used the same image hashes and labels for both builds. The native probe verified source hashes before and after inference.

## People detector diagnosis

The earlier report described the two-box Katherine Johnson result as a missed face. The native report now includes boxes and scores. It detected Johnson and also flagged the doll beside her. The detector flagged a duck and a sunflower among 12 licensed images without visible human faces. A separate local ONNX input-size probe was consistent with the native 320-pixel result and removed these boxes at 640 pixels while yielding one box on each of the 11 portraits. That probe uses a different resize implementation. It gives a candidate to test natively with harder positives, existing identity links and supported Windows providers before changing the detector.

## Verification

114 focused AI tests, nine search-provider tests, both native bundled fixture probes, all-targets Clippy with warnings denied, Rust formatting and `git diff --check` passed. All 68 original mixed-worktree hashes matched.

Workspace evidence includes `ai-people-ocr-quality-v3-0.56.166.json`, `ai-people-ocr-quality-v4-0.56.166.json`, `ai-people-ocr-quality-v4-comparable-0.56.165.json` and `ai-quality-crop-scale-probe-v2.json` under `audit-output`. The expanded fixture manifests retain hashes and attribution. Item 9 remains open for detector false positives and photographed-text errors.
## December 5, 2026 — independent OCR acceptance

An independent Windows CPU run used four unaltered public-domain sign photographs and two synthetic close-spaced text sheets. Labels were fixed before inference. The pinned production recognizer matched 19 of 32 listed sign terms and 2 of 34 dense-text terms. Counts use the existing exact-token scorer and measure recall of the labeled terms.

| Fixture | Matched terms | Observation |
| --- | ---: | --- |
| Washington billboard | 7 / 8 | Fused WAR into the preceding abbreviation. |
| Ohio roadside sign | 3 / 10 | The scorer counted the printed hyphenated name as two labels. Other words were fused or misspelled. |
| Lincoln seed store | 9 / 10 | Fused ORANGES with adjacent lettering. |
| Campton street | 0 / 4 | Returned no text for the distant, dark storefront lettering. |
| Dense memo | 1 / 19 | Returned fragments and fused words. |
| Dense schedule | 1 / 15 | Returned fragments and fused words. |

The independent holdout leaves OCR quality open. Keep the dense cases for region and crop diagnosis. The fixture manifest in `audit-output/ai-ocr-independent-20261205` hashes to `fcf4e12c56d31520497b87710d885d56283885a4e6ffc973169634ac27dda2da`. The report is `audit-output/ai-ocr-independent-20261205.json`. [Washington billboard](https://www.loc.gov/pictures/item/2017827038/) · [Ohio roadside sign](https://www.loc.gov/pictures/item/2017861715/) · [Lincoln seed store](https://www.loc.gov/pictures/item/2017877923/) · [Campton street](https://www.loc.gov/pictures/item/2017877554/)

## December 5, 2026 — bounded recognizer widths

All eight dense-control lines already had individual detection boxes. Their crops were too wide for a 320-pixel recognition tensor at the 48-pixel input height. The pinned model accepts a variable width, so the local candidate chooses the smallest fitting width from 320, 480, 640 and 960 pixels. It still makes one recognition call per crop. Lines above the cap still use bounded horizontal compression.

| Existing labeled fixture set | 320-pixel input | Bounded widths |
| --- | ---: | ---: |
| Independent dense memo and schedule | 2 / 34 | 34 / 34 |
| Independent photographed signs | 19 / 32 | 19 / 32 |
| Earlier five-fixture sample | 25 / 26 | 25 / 26 |
| Earlier dense-text control | 10 / 13 | 11 / 13 |

The retained source hashes and labels are identical. OCR cache identity includes the new width policy, so older OCR records become eligible for reindexing. Small, distant lettering and fused sign words remain acceptance gaps.

The local native build passed 13 focused OCR tests, 19 AI index and search-provider tests, formatting and all-target Clippy with warnings denied. Both CPU corpora and the independent Windows Automatic-mode run passed. Automatic mode matched the six independent CPU fixture scores. These runs did not attribute the execution provider. The reports are in `audit-output/ocr-width-v1-*.json`.

## December 5, 2026 — distant-sign tile comparison

The opt-in Windows CPU probe used the same four labeled sign photos and six earlier swan and tulip controls, with source hashes checked before and after inference. It compared full-image recognition to two overlapping grids. Assigning regions to a tile by their center limits duplicate candidates in the overlap.

| Policy | Sign terms | Campton terms | No-text median |
| --- | ---: | ---: | ---: |
| Full image | 19 / 32 | 0 / 4 | 0.41 s |
| Four tiles | 18 / 32 | 0 / 4 | 1.16 s |
| Nine tiles | 19 / 32 | 1 / 4 | 2.38 s |

None of the controls returned text. The nine-tile Campton result matched OFFICE with neighboring recognition errors and still missed POST, CAMPTON, and ALE. The tile timings start after image decode. An automatic empty-result retry would add them to the full-image pass. The measured recovery and cost leave tiling in the opt-in probe and the production index uses its existing full-image path.

The fixture manifest is in `audit-output/ai-ocr-tile-controls-20261205` and hashes to `83e691382ea5e1436c4438fd55ed280b6028777925821acf5a1c8b349ea94a35`. The report is `audit-output/ai-ocr-tile-controls-20261205.json`. Run with `cargo test --locked --manifest-path src-tauri/Cargo.toml --lib ocr_tile_quality_probe -- --ignored --nocapture` and the existing quality fixture and model environment variables.

The opt-in probe and 13 focused native OCR tests passed. Formatting and all-target Clippy with warnings denied passed.

## December 11, 2026 — sign crop trials on Windows CPU

The new `ocr_recognition_quality_probe` uses the production recognition path on OCR rows of mixed or OCR-only manifests. It checks every source hash and the manifest before and after inference. Set `OPENPHOTO_AI_BUNDLE_DIRECTORY`, `OPENPHOTO_QUALITY_FIXTURES` and a fresh `OPENPHOTO_QUALITY_REPORT` outside the fixture directory. Run `cargo test --locked --manifest-path src-tauri/Cargo.toml --lib ocr_recognition_quality_probe -- --ignored --nocapture` once for each manifest.

The trials kept the existing wide-line rule. For other lines, each trial added vertical padding proportional to the detected height, with the existing midpoint constraint on added space. The bounded variant also capped horizontal padding at 45% of line height with a two-pixel minimum.

| Crop | Sign terms | Dense terms | Negative photos with text |
| --- | ---: | ---: | ---: |
| Production | 19/32 | 34/34 | 0/6 |
| 40% vertical | 19/32 | 34/34 | 0/6 |
| 40% vertical and bounded horizontal | 18/32 | 32/34 | 0/6 |
| 65% vertical | 20/32 | 34/34 | 0/6 |

The two manifests above share the same four sign photos. Count those signs once. Both the production and 65% runs also matched 25/26 on the older five-photo sample and 11/13 on its dense control. The 65% run separated ORANGES from adjacent text, but joined “Prices Low” into “PricesLow” on the same photo. The frozen labels omit those two words. Campton still returned no text. Keep production cropping and cache keys unchanged pending a broader comparison.

Local reports are in `audit-output/m9-crop-{base,medium,bounded,large}1211-{independent,controls}.json` and `m9-crop-{base,large}1211-v4.json`. Compare two reports for the same manifest with `node scripts/compare-ocr.mjs baseline.json candidate.json`. The command rejects mismatched manifests or labels and exits nonzero for lost reference terms or text on empty-label controls. Review `removedWordsForReview` manually. This list uses alphanumeric tokens and includes recognition noise. It does not change the native score.

## December 12, 2026 — OCR word spacing

In the previous decoder, a CTC blank won each step in the gap between GARAGE and BATH. The two space classes still carried evidence across that gap. The new decoder combines their scores over consecutive blanks as one minus the product of the per-step complements. It requires at least three blanks, at least two steps scoring 0.10 or above, and a combined score of 0.35 or above. It only inserts a space between different ASCII letters. A directly emitted space, punctuation, a number or a repeated letter precludes this insertion at that boundary. The score contributes to the region confidence. No extra model call, label lookup or crop change is involved.

| Frozen CPU check | Before | After |
| --- | ---: | ---: |
| Four photographed signs | 19/32 | 22/32 |
| Dense letter and schedule | 34/34 | 34/34 |
| Older five-photo sample | 25/26 | 25/26 |
| Older dense control | 11/13 | 11/13 |
| Negative photos returning text | 0/6 | 0/6 |

Across the 18 distinct OCR fixtures and 93 output regions, only three lines changed. Ohio gained GARAGE and BATH. The seed store gained ORANGES without losing “Prices Low”. The second word in “ORANGES GRAPEERU” remains incorrect. On the Oakland storefront, a second “WANTO CO” now matches the visible lettering. Campton still returned no text. These results measure development data used to choose the rule. Check fresh photos for false word splits before closing milestone 9.

Use the December 11 probe commands above and compare `m9-crop-base1211-{independent,v4,controls}.json` with `m9-wordgap1212-{independent,v4,controls}.json` in local `audit-output`. The new baseline run `m9-spaces-probe1212-independent.json` reproduced the previous observations exactly. Compare complete lines as well as the native score. The manifests and originals were hash-checked before and after each run. The detector and recognizer models are unchanged. Their SHA-256 prefixes are `ea07c15d38ac` and `e8770c967605`. Manifest SHA-256 prefixes are `fcf4e12c56d3` (independent), `4844bf194b56` (v4) and `83e691382ea5` (controls). The controls repeat the four sign photos.

## December 12, 2026 — independent sign checks

The [east entrance](https://commons.wikimedia.org/wiki/File:East_Entrance_sign_%2829130276728%29.jpg) and [north entrance](https://commons.wikimedia.org/wiki/File:North_Entrance_park_sign_and_double_rainbow_%2848266789916%29.jpg) photographs are National Park Service works marked public domain. The probe used PNG copies of the 960-pixel previews and checked their hashes. Four distinct terms were recorded before inference on each image. YELLOWSTONE, NATIONAL, PARK and SERVICE matched on both. The east photo also returned a stray M. Count 8/8 as recall on two views of similar wording. Keep this result separate from the 22/32 development benchmark. The tram's PORTUGAL fusion and Campton's distant lettering remain limitations. [Reproduction steps](AI_FACE_RESOLUTION_PROBE.md#december-12-2026--independent-windows-cpu-verification)
