# Initial People and English OCR quality probe

The opt-in native probe ran the pinned YuNet, SFace and English PP-OCR models on CPU through the app's image decoder, detector and embedding or recognition paths. It verified fixture hashes before and after, saved aggregate face scores and OCR observations, and used fixture copies with attribution in the local workspace. It completed on app version 0.56.164.

| Check | Observed |
| --- | --- |
| Portraits with exactly one detected face | 6 of 6 |
| Same-person pairs above the current 0.42 cutoff | 3 of 3, minimum cosine 0.719 |
| Different-person pairs above the cutoff | 0 of 12, maximum cosine 0.293 |
| OCR images with recognized regions | 4 of 4 |
| OCR images with all expected standalone tokens | 0 of 4 |

The People cases use two different public-domain photographs each of Abraham Lincoln, Ulysses S. Grant and Frederick Douglass. Pairwise scores leave a margin on these portraits. A broader set with varied lighting, profiles, aging and lookalikes is still needed before tuning the grouping cutoff. Pairwise scores cover the similarity decision. Greedy grouping also depends on the running centroid and existing identity links.

The OCR cases include a licensed street photo and generated screen, receipt and low-contrast text. None of the 22 expected tokens appeared standalone. Nineteen appeared as substrings after compacting whitespace and punctuation, which shows how much text remained recognizable despite missing boundaries. The controlled lines often lost spaces, including `Sync complete` → `Synccomplete` and `MARKET RECEIPT` → `MARKETRECEIPT`. The street photo also had a transcription error. Review region handling and the recognizer's spacing behavior on a broader set of signs and document photos before changing the OCR model or cache contract.

The follow-up corrected the tram's reference labels and compared both builds against the same expanded manifest. Those matched results supersede the initial OCR counts above. [Updated quality evidence](AI_QUALITY_0_56_165.md)

Workspace evidence is in `audit-output/ai-people-ocr-real-v1/fixtures.json` and `audit-output/ai-people-ocr-quality-v1.json`. The fixture manifest records original file pages, rights, copy adjustments and checksums.

The probe is an explicitly ignored test at `ai_quality_tests::authorized_people_and_ocr_quality_probe`. Set `OPENPHOTO_AI_BUNDLE_DIRECTORY` to a prepared bundle, `OPENPHOTO_QUALITY_FIXTURES` to the fixture directory and `OPENPHOTO_QUALITY_REPORT` to a new JSON file outside that directory. The explicit native probe, Rust formatting and all-targets Clippy with warnings denied passed.
