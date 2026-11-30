# Open Photo numbered development checklist

This is the forward execution order requested by the owner. The starting point is local 0.56.157 (`c22852f`); older roadmap entries remain historical evidence. Each number is a deliverable or acceptance batch, not a patch count or equal estimate of effort. A number is complete only when its documented scope is verified. New discoveries are recorded under the relevant number; changes to the sequence must be explicit.

Current: **5 of 20 in progress (manual-batch command/cancellation ownership review; implementation pending)**. **4 of 20 complete.** Latest verified local checkpoint: 0.56.160. Completion is a count of checklist deliverables, not a percentage estimate of project effort.

## Progress at a glance

| ✅ Verified | 🟡 In progress | ⬜ Pending |
| --- | --- | --- |
| **1–4** · AI session audit, worker replacement, retained model limits and CPU compute policy | **5** · Manual-batch cancellation | **6–20** · Policy freshness, publication safety, AI quality, Offline, cleanup, video, vault and Windows release acceptance |

## Numbered checklist

1. **Complete — audit AI session ownership and replacement.** Map retained background, manual-batch and foreground models; identify the next bounded resource fix. Findings: [resource checkpoint](AI_WORKER_REPLACEMENT_0_56_158.md).
2. **Complete — release old background models before replacement.** Destruction-order and cancellation/retry regressions passed within 896 native tests; Clippy and formatting passed. See the [local evidence](AI_WORKER_REPLACEMENT_0_56_158.md).
3. **Complete — bound retained AI sessions.** Automatic photo/video indexing and manual semantic/OCR/People batches share one retained-group slot; foreground work keeps independent inference admission. At most one retained plus one foreground group in audited paths. Passed 901 native and 38 frontend tests, TypeScript, Clippy and formatting. This is a count/lifetime bound; byte-level/installed resource acceptance remains open. See [scope and evidence](AI_RETAINED_RESIDENCY_0_56_159.md).
4. **Complete — settle active AI CPU policy.** OCR/People request one intra-op thread, one inter-op thread and sequential execution. Verified the linked runtime, 902 native tests, generated bundled CPU inference, partial-run resource observations, Clippy and formatting. This is an ORT-managed policy, not a whole-process CPU cap; representative/installed resource acceptance remains pending. See [scope and evidence](AI_COMPUTE_POLICY_0_56_160.md).
5. **In progress — complete manual-batch cancellation.** Native command/request ownership review started; no production frontend batch callers found. Next: add explicit request cancellation to queued/new units safely while preserving committed results and worker ownership. Active native calls remain non-preemptive unless separately supported and verified.
6. **Pending — refresh batch exclusions and workspace policy.** Prevent later images from starting under obsolete workspace, opt-in or folder rules; do not hold database transactions while waiting.
7. **Pending — review remaining AI publication paths.** Address direct/manual writes, People grouping and intermediate video staging with appropriate ownership/generation checks; preserve reviewed identities.
8. **Pending — validate Gemma retrieval quality.** Compare representative authorized 512/768 retrieval cases and document tradeoffs. Synthetic vector parity alone does not close this item.
9. **Pending — validate People and OCR quality.** Review representative face/grouping thresholds and English text cases; keep ambiguous identities separate.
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

Continue local coding and focused verification. Update the progress table and numbered entries at each checkpoint, report the active number and completed count, then advance to the next unblocked number. A deferred/manual acceptance item remains pending; it is not silently marked complete. Where a prerequisite prevents progress, record it and continue independent authorized work. No routine push, PR, installer publication or merging is implied by this checklist. Original media, XMP, previous indexes and existing worktrees remain protected.

Near-V1 installed/hardware tests are deliberately later in the sequence. The release requirements in [pre-1.0 acceptance](PRE_1_0_ACCEPTANCE.md), [AI roadmap](LOCAL_AI_ROADMAP.md), [cleanup roadmap](RECYCLE_BIN_ROADMAP.md), [video roadmap](VIDEO_ROADMAP.md) and [vault acceptance](PHASE_K_WINDOWS_ACCEPTANCE.md) remain authoritative for their detailed gates.
