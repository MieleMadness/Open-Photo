# OCR word boundaries and ambiguous People grouping

## OCR decoder

The pinned English model emitted a `[1, 40, 97]` CTC output for a 320-pixel input. Its embedded dictionary already includes one space. The upstream decoder adds a second space and a leading blank. Open Photo mapped the embedded space but discarded class 96, which emitted most of the inter-word spacing in our fixtures. Both classes now decode as spaces, and the recognizer rejects dimensions that disagree with the pinned class table. [RapidOCR's decoder for the pinned distribution](https://raw.githubusercontent.com/RapidAI/RapidOCR/80b427d69bfc5b91a12913394875910296c6f315/python/rapidocr/ch_ppocr_rec/utils.py)

The updated decoder key is shared by OCR indexing, the work queue and both search paths. Reconciliation queues old OCR jobs again, and search uses the new key as those jobs finish. Existing cache rows remain until replaced through ordinary indexing.

## People grouping

A face with no prior link can join a group only when a single available group clears the similarity cutoff and that group is unnamed. A competing named group counts toward ambiguity. Faces with a prior link keep that identity. A transaction test verifies separate new groups when two unnamed groups compete or when a named group competes with an unnamed group. It also verifies that the reviewed name and link survive.

## Matched fixture results

The expanded local manifest contains 11 public-domain portraits and five English OCR cases. After reviewing the source photo, the tram's ground truth was corrected to `M.MONIZ`, `28E` and `PORTUGAL`. Both versions ran on this same corrected manifest, with every fixture hash verified before and after inference.

| Check | 0.56.164 | 0.56.165 |
| --- | ---: | ---: |
| Expected OCR tokens found standalone | 2/26 | 20/26 |
| Portraits with exactly one detected face | 10/11 | 10/11 |
| Same-person pairs above cosine cutoff | 4/4 | 4/4 |
| Different-person pairs above cosine cutoff | 0/41 | 0/41 |

Two controlled images reached full expected-token coverage. `Sync complete` and `MARKET RECEIPT` now retain their spaces. One controlled word still reads `statys`, and expected words are missing from both photographed signs. A separate recognizer probe read `I AM AN AMERICAN` from a tight crop of the Oakland sign at the current input width, while wider crops missed the opening letter. The later box-level report clarified that the 2008 Katherine Johnson photo contained one correct detection and one false positive. [Updated quality evidence](AI_QUALITY_0_56_166.md)

Fixture attribution and hashes are in `audit-output/ai-people-ocr-real-v3/fixtures.json`. Matched reports are `ai-people-ocr-quality-v3-0.56.164.json` and `ai-people-ocr-quality-v3-0.56.165.json`. The crop probe is in `ocr-oakland-crop-diagnostic-0.56.165.json`.

The 113 focused AI tests, nine search-provider tests, explicit bundled quality probes, all-targets Clippy with warnings denied and Rust formatting passed locally. Item 9 remains open for full-photo detection and photographed-text quality.
