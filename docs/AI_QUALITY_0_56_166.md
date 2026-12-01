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
