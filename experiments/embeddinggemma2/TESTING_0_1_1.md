# Extended local testing — evaluator 0.1.1

## Verified behavior

On November 11, 2026 the existing pinned model/runtime completed two more CPU inference passes on the exact generated smoke corpus: three documents and three queries per pass. No new download or personal-media access was involved. The regression runner checks the corpus contents against the generated fixture contract before loading the model.

- All 26 unit/CLI/adapter tests passed. New cases cover missing model-space identities, invalid corpus rejection before runtime loading, existing-output preservation, malformed output tensors, oversized PNGs before decoding and invalid text bounds.
- Fixed a comparison validation gap: reports without a nonempty string model-space identity are now rejected on either side.
- Two passes through one loaded 768-dimensional encoder produced identical vectors (maximum coordinate difference 0).
- Truncate-then-renormalize projections at 256, 512 and 768 dimensions had unit norms and perfect top-1 smoke scores on both passes. Maximum coordinate difference from the initial real 512-dimensional index was `5.551115123125783e-17`, below the regression tolerance `1e-5`.
- PNG, XMP and corpus hashes remained unchanged; the complete model bundle was reverified after inference. Existing results were preserved; the new output was created exclusively.

Six-input encoding passes took 17,045.4 ms and 17,266.5 ms, excluding initial model loading. Sampled RSS was 890,068,992 and 1,177,681,920 bytes respectively. These are process samples after inputs, not true peak memory. The second pass did not improve throughput. Memory growth needs longer soak testing and release/disposal observations before budgets or leak conclusions.

## Evidence and limits

Local logs: workspace `audit-output/gemma-evaluator-tests-v2.log` and `audit-output/gemma-repeatability-v2.log`. Machine-readable real-inference evidence: `D:\ChatGPT Files\Open Photo Generated Files\2026-11-09\gemma-evaluation\results-v1\repeatability-v2.json`. Run instructions are in [RUNNING.md](RUNNING.md).

This is synthetic pipeline regression, not representative retrieval accuracy or an OpenCLIP comparison. Smaller vectors were projected from actual native output; separate production backend/dimension settings were not exercised. Native egress, DirectML/Rust compatibility, sustained memory behavior, license/notice review and real-corpus evaluation remain pending. The normal app, frontend/Rust code, original media and existing indexes are unchanged. No app suite, remote CI, push, PR or merge is claimed.

Next: a longer bounded memory/disposal soak using these same synthetic fixtures, followed by a read-only OpenCLIP bridge for matched model comparisons.
