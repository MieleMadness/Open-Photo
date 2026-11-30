# Retained AI model-group bound — local 0.56.159

## Checklist item 3 of 20 complete

Previously every manual indexing batch could load and retain a model pair while yielding inference admission between images. The automatic coordinator also retained its worker, and foreground search could load another. Serial inference did not limit these waiting owners.

The app now has one retained-group slot shared by the automatic coordinator and all three semantic/OCR/People manual batches. A group contains the current service's complete model set: Gemma text/vision or an OCR/People detector/secondary pair. Video uses the automatic coordinator's same slot. A waiting owner acquires residency before inference admission or model construction. Foreground work uses the existing inference gate and never acquires the retained slot.

For the audited production paths this allows **at most one retained group plus one foreground group** (each currently at most two ONNX sessions). It prevents multiple waiting manual batches and the automatic worker from each retaining a separate group. Foreground searches can still run at the existing unit boundaries, without forcing model reload for every background image. Old/new background service replacement still releases the previous worker first.

## Ownership and waiting

- Manual batches declare the residency guard before their startup permit, model sessions and database. Their blocking worker keeps ownership even if its async caller is dropped. Models and database drop before residency is released, including error/unwind paths.
- The automatic coordinator declares residency before the retained worker. Generation changes release the worker first, then residency, before reconciliation and any new load. Waiting acquisition checks the generation every 25 ms and again after acquisition; obsolete work does not start model loading. Pause/exit/error drops the worker before its lease.
- Residency acquisition does not reserve inference priority or hold a database transaction. There is no path where foreground inference waits on a retained-owner lease, avoiding the reviewed wait cycle.
- Retained owners reuse their models through a pass/batch. Another manual batch can wait until that pass/batch finishes or is paused. Retained admission uses polling and does not promise FIFO fairness or a maximum wait. Foreground FIFO/priority behavior remains unchanged.

The unchanged batch API has no queued-cancellation signal yet; manual residency waits therefore use the existing noncancelable batch lifetime. Checklist item 5 covers adding that capability. Exclusion freshness and final direct/manual publication remain items 6–7.

## Limits

This is a model-group count/lifetime bound, **not a byte-level RAM limit**. ORT/provider allocators and the retained environment may keep process resources after session destruction. Model sizes differ. Decoding/tensor allocations, provider threads, waiting blocking tasks and separate app processes are outside this count. SDK standalone consumers and synthetic model acceptance helpers do not implicitly participate in Open Photo's app gate; Offline integration remains pending.

No model math, model/decoder key, cache schema, source authorization, identity grouping, provider policy, thread count or frontend IPC shape changes. No original-media/XMP writer is added. No performance, real-library quality or installed resource acceptance is claimed. Cached tools/models suffice; no download or remote publication is part of this checkpoint.

## Local verification

Five new gate regressions cover one retained owner while another waits and foreground proceeds; obsolete-generation cancellation; cancellation after acquisition; partial-load failure/unwind destruction order; and a detached blocking batch retaining ownership until its models drop. Existing inference priority, SQLite publication, detached direct work and service replacement tests remain required.

The focused gate suite passed **20 tests**, with one optional model-backed check ignored. The full native suite passed **901 tests**, 19 optional tests ignored, zero failures, in 82.06 seconds. All **38 focused frontend tests** and TypeScript `--noEmit` passed. All 68 original mixed-worktree preservation hashes match; app/workflow versions are aligned and the incremental cache contains zero files. All-targets Clippy passed with warnings denied; Rust formatting and `git diff --check` passed.

Workspace evidence: `audit-output/ai-retained-gate-0.56.159.log`, `ai-retained-native-0.56.159.log`, `ai-retained-clippy-0.56.159.log`, `ai-retained-frontend-0.56.159.log` and `ai-retained-typescript-0.56.159.log`. No inference/builder changes require repeating the preceding model/vector acceptance. Near-V1 installed/resource and quality gates remain open.

## Next: checklist item 4 design review

Source review confirms Gemma explicitly requests one intra-op CPU thread; OCR/People use the shared non-spinning pool helper but leave compute-thread counts to ORT defaults. The installed pinned ORT rc.15 builder documents sequential graph execution as its default and inter-op counts as relevant to parallel execution. Its intra-op API also warns that OpenMP builds can use a separate threading mechanism. An API setting alone must therefore not be described as a whole-process CPU cap.

Before the next implementation, determine the bundled runtime's relevant build/provider behavior, choose an explicit ORT-managed compute policy, and validate bundled OCR/People inference under that policy. Keep provider-owned workers, decoding/hash work, representative throughput and measured installed CPU acceptance distinct. No compute-thread policy or process-wide environment override changes in 0.56.159.
