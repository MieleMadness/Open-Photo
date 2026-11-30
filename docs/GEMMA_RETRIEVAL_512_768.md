# Gemma retrieval at 512 and 768 dimensions

## Generated ranking check

Roadmap item 8 now has a controlled ranking check on the archived generated corpus. The saved 512-dimensional index and the new 768-dimensional index used the pinned q8 text/vision model and local Node CPU evaluator. Both reports scored the same eight generated images, twelve queries and fixed relevance judgments. Scoring kept the two vector spaces separate.

| Metric | 512 dimensions | 768 dimensions |
| --- | ---: | ---: |
| Hit@1 | 12/12 | 12/12 |
| Mean Recall@1 | 0.9583 | 0.9583 |
| Mean Recall@3 | 1.0000 | 1.0000 |
| Mean nDCG@3 | 1.0000 | 1.0000 |

All twelve first-ranked items matched. Two third-place results changed among irrelevant images, leaving the relevance metrics unchanged. At four bytes per component, a raw stored vector occupies 2,048 bytes at 512 dimensions and 3,072 bytes at 768 dimensions. The 50% difference applies to vector values alone.

The local results are under `gemma-evaluation/results-v1`, including `gemma-image-comparison-512-768-k1-roadmap8-v1.json` and `gemma-image-comparison-512-768-k3-roadmap8-v1.json`. All 17 generated PNG, XMP and corpus files matched their pre-run hashes.

## Licensed photo comparison

The local comparison used 32 photography fixtures across eight subjects and 16 search queries with frozen relevance judgments. The corpus includes daylight and nighttime bridges, streetcars, waterfront scenes, flowers, and water birds, with similar views and distractors across subjects. Every source carries a per-file Creative Commons license and author attribution. The copies were resized to at most 720 pixels on the longest side and transcoded to PNG. [Wikimedia Commons reuse guidance](https://commons.wikimedia.org/wiki/Commons:Reusing_content_outside_Wikimedia/en)

The pinned Node CPU evaluator encoded each photo and query at 768 dimensions once. The 512-dimensional branch used the first 512 components of those same vectors and renormalized them, so both branches used the same model, decoding and preprocessing. A control using 20 previously and independently encoded generated vectors reproduced the 512-dimensional baseline to a maximum component delta of about `1.11e-16`. All 37 evaluator tests passed.

| Metric | 512 dimensions | 768 dimensions |
| --- | ---: | ---: |
| Hit@1 | 16/16 | 16/16 |
| Mean Recall@1 | 0.4688 | 0.4688 |
| Mean Recall@3 | 0.9063 | 0.9063 |
| Mean Recall@5 | 1.0000 | 1.0000 |
| Mean reciprocal rank at 1, 3 and 5 | 1.0000 | 1.0000 |
| Mean nDCG at 1, 3 and 5 | 1.0000 | 1.0000 |

The top result switched between relevant photos for two queries, Golden Gate Bridge and mallards. Six top-three lists and eight top-five lists changed order or membership. No query changed its Recall or nDCG at the measured cutoffs. The sample already reached the relevance ceiling for nDCG and by rank five, so broader and harder judged collections could reveal a difference. The shipped 512-dimensional projection uses 2,048 raw vector bytes per result. Moving to 768 would add 1,024 bytes per result with no measured relevance gain in this comparison.

All 32 analysis copies, the frozen judgments and the attribution manifest matched their pre-run SHA-256 hashes. Scored corpus fingerprint is `7f54196aab95c068a2f367d5e5b1643a420063426d298bbdce06ead73f373e40`. Evidence is local under `audit-output/gemma-real-v1` and `audit-output/gemma-real-results-v1`, including per-query rankings and paired metrics in `comparison.json`. This closes the scoped dimension comparison. Installed Windows and large-library acceptance remain later roadmap gates.
