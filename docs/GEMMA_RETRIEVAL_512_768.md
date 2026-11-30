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

## Representative acceptance

Item 8 remains open. Use explicitly authorized photo copies and freeze the query and relevance judgments before scoring. Include natural scenes, similar-looking distractors, near duplicates and queries with multiple relevant images. Use the same pinned inference and preprocessing paths across both dimensions, then report paired per-query ranking changes alongside aggregate Recall, Hit, MRR and nDCG. Record the corpus and model fingerprints, the raw vector storage tradeoff and any category-specific regressions.
