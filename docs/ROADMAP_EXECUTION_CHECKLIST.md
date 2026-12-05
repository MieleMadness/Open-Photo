# Open Photo numbered development checklist

This is the forward execution order requested by the owner. The starting point is local 0.56.157 (`c22852f`); older roadmap entries remain historical evidence. Each number is a deliverable or acceptance batch, not a patch count or equal estimate of effort. A number is complete only when its documented scope is verified. New discoveries are recorded under the relevant number; changes to the sequence must be explicit.

**8 of 20 complete. Item 9 is in quality evaluation.** Latest verified app checkpoint is **0.56.166**.

Use the [project execution pipeline](PROJECT_EXECUTION_PIPELINE.md) for the prioritized bug queue, dependencies, acceptance steps, and agent handoffs. This checklist tracks the numbered milestones.

## Progress at a glance

| ✅ Verified | 🟡 In progress | ⬜ Pending |
| --- | --- | --- |
| **1–8** · AI session ownership, CPU policy, batch safeguards, publication and Gemma retrieval | **9** · People grouping and English OCR quality | **10–20** · GPU, Offline, cleanup, video, vault and Windows release acceptance |

## Numbered checklist

1. **Complete — audit AI session ownership and replacement.** Map retained background, manual-batch and foreground models; identify the next bounded resource fix. Findings: [resource checkpoint](AI_WORKER_REPLACEMENT_0_56_158.md).
2. **Complete — release old background models before replacement.** Destruction-order and cancellation/retry regressions passed within 896 native tests; Clippy and formatting passed. See the [local evidence](AI_WORKER_REPLACEMENT_0_56_158.md).
3. **Complete — bound retained AI sessions.** Automatic photo/video indexing and manual semantic/OCR/People batches share one retained-group slot; foreground work keeps independent inference admission. At most one retained plus one foreground group in audited paths. Passed 901 native and 38 frontend tests, TypeScript, Clippy and formatting. This is a count/lifetime bound; byte-level/installed resource acceptance remains open. See [scope and evidence](AI_RETAINED_RESIDENCY_0_56_159.md).
4. **Complete — settle active AI CPU policy.** OCR/People request one intra-op thread, one inter-op thread and sequential execution. Verified the linked runtime, 902 native tests, generated bundled CPU inference, partial-run resource observations, Clippy and formatting. This is an ORT-managed policy, not a whole-process CPU cap; representative/installed resource acceptance remains pending. See [scope and evidence](AI_COMPUTE_POLICY_0_56_160.md).
5. **Complete — complete manual-batch cancellation.** Semantic, OCR and People batch commands accept a single-use cancellation ID, preserve committed rows and report how many images did not start. Verified 907 native tests, Clippy and formatting. [Command contract and evidence](AI_BATCH_CANCELLATION_0_56_161.md)
6. **Complete — refresh batch exclusions and workspace policy.** Manual batches recheck workspace, opt-in, root and exclusions after startup and image admission. Passed 107 focused AI tests, 2 settings tests, Clippy and formatting. [Scope and verification](AI_BATCH_POLICY_0_56_162.md)
7. **Complete — review remaining AI publication paths.** Intermediate video staging uses the generation gate. Direct and manual cache commits and People grouping verify the saved workspace policy revision before committing. The bundled video resume test, 916 native tests, 100 focused frontend tests, TypeScript and Clippy passed. [Video staging verification](VIDEO_AI_STAGE_FENCE_0_56_163.md) · [Workspace publication verification](AI_WORKSPACE_PUBLICATION_0_56_164.md)
8. **Complete — validate Gemma retrieval quality.** Compared both dimensions on 32 licensed photos and 16 frozen queries. Hit@1 was 16/16 and mean Recall@3 was 0.9063 for both. Two first results changed among relevant photos. [Comparison and storage tradeoff](GEMMA_RETRIEVAL_512_768.md)
9. **In progress — validate People and OCR quality.** The space and crop fixes raised standalone OCR matches from 2/26 to 25/26. Unlinked faces get a separate group when candidates compete. A native CPU recovery probe removed four extra boxes and recovered three faces across 40 fixtures. All eight reviewed links checked during reindexing stayed attached. Recovery after an empty first pass and coverage on real distant photos remain open. The pipeline also tracks stale People totals, stale failure rows, and Unicode search differences. [OCR and grouping evidence](AI_QUALITY_0_56_166.md) · [Native detector and reindex evidence](AI_FACE_RESOLUTION_PROBE.md) · [Follow-up queue](PROJECT_EXECUTION_PIPELINE.md#review-queue)
10. **Pending — validate Windows GPU behavior.** Check supported providers, CPU fallback and numerical/quality tolerances; retain Gemma CPU-only status until its GPU path is implemented and accepted or explicitly excluded from V1.
11. **Pending — adopt the shared native engine in Offline.** Use a pinned adapter and shared implementation while preserving each app's source/privacy boundaries; do not publish packages incidentally.
12. **Pending — verify Offline migration and isolation.** Keep encrypted storage, old vector spaces, rollback and independent app acceptance intact.
13. **Pending — complete safe-cleanup impact inventory.** Resolve remaining project/recovery ownership, aliases, work lifetimes and cross-process limitations; fail closed on incomplete evidence.
14. **Pending — implement and verify recycle/restore, or explicitly defer it from V1.** Require native authorization receipts, durable recovery and exact-item no-overwrite restore before activation.
15. **Pending — finish the agreed video preview/export scope.** Resolve remaining composition/audio/title, source verification and recovery gates against current implementation; verify real-footage parity near V1.
16. **Pending — complete private-vault acceptance or explicitly exclude activation from V1.** Execute the disposable installed-Windows security/lifecycle/recovery matrix; automated tests alone do not unlock release access.
17. **Pending — verify the integrated Windows package.** At an authorized publication checkpoint, obtain exact-head CI and full bundled installer checks. Preserve intentionally unmerged drafts and reconcile the actual integration baseline first.
18. **Pending — perform installed large-library acceptance.** Test 10,000+ real photos/videos, responsiveness, memory, supported formats, map/GPS, relinking and source/XMP preservation. Hands-on work remains deferred until near V1.
19. **Pending — verify signed installation and updates.** Test a genuine signed two-version Preview upgrade, preservation and failure recovery; confirm configured signing rather than infer it from workflow code.
20. **Pending — close V1 scope and release gates.** Resolve blockers, record explicit nonblocking exclusions, verify the final integrated commit and approve release only with required evidence.

## Working rules

OP-01 through OP-03 and OP-05 passed combined local verification at `107082b8c`. OP-04 now supports a user-initiated higher-resolution rescan for a verified zero-face photo. Item 9 remains open for broader difficult-photo coverage and photographed-sign OCR. [Branch and board reconciliation](PROJECT_EXECUTION_PIPELINE.md#december-5-2026--reconciliation-after-the-local-branch-handoff)

December 5 local follow-up to item 9. The [execution pipeline](PROJECT_EXECUTION_PIPELINE.md#december-5-2026--local-reporting-checkpoint) records the reporting fixes and SuperStack reconciliation. [Weak-box recovery](AI_FACE_RESOLUTION_PROBE.md#december-5-2026--weak-box-recovery-wired-into-indexing) is wired and verified in the local candidate. [Wider OCR inputs](AI_QUALITY_0_56_166.md#december-5-2026--bounded-recognizer-widths) recovered the missing terms on both new dense-text controls. The [tile comparison](AI_QUALITY_0_56_166.md#december-5-2026--distant-sign-tile-comparison) leaves distant-lettering recovery open, alongside photographed-sign fusion and empty People results.

Continue local coding and focused verification. Update the progress table and numbered entries at each checkpoint, report the active number and completed count, then advance to the next unblocked number. A deferred/manual acceptance item remains pending; it is not silently marked complete. Where a prerequisite prevents progress, record it and continue independent authorized work. No routine push, PR, installer publication or merging is implied by this checklist. Original media, XMP, previous indexes and existing worktrees remain protected.

Near-V1 installed/hardware tests are deliberately later in the sequence. The release requirements in [pre-1.0 acceptance](PRE_1_0_ACCEPTANCE.md), [AI roadmap](LOCAL_AI_ROADMAP.md), [cleanup roadmap](RECYCLE_BIN_ROADMAP.md), [video roadmap](VIDEO_ROADMAP.md) and [vault acceptance](PHASE_K_WINDOWS_ACCEPTANCE.md) remain authoritative for their detailed gates.
