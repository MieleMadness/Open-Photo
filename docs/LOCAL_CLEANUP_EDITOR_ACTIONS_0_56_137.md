# Editor action work observation — local 0.56.137

Branch `feature/cleanup-editor-actions-0.56.137` stacks on `cb7fdd17b7ad1e47626a56e787f404a666e04613`. Existing worktrees and the dependent local stack are preserved.

## Audit finding and implemented scope

Workspace project and transition requests already participate in the shared renderer work observer, but the sequence/crossfade action runners themselves did not. A project-copy chooser, a direct copy write or the sequence's previous-save read could therefore remain pending after the preceding observed request had finished. Component busy state alone is not visible to cleanup and ends with the view.

The sequence editor's admitted `run` actions and the crossfade editor's admitted `task` actions now register with `trackProjectWork` before invoking their asynchronous body. Observation spans project/proposal flushes, chooser replies and awaited command/callback responses, including after unmount. Existing rapid-action guards still reject duplicate actions before registration. Existing workspace-generation/current checks, busy/error messages, explicit retry and emergency unsaved-copy behavior remain in place. An obsolete sequence chooser cannot issue a copy after its workspace/view is replaced.

`writeTransitionCopy` also observes the direct `write_transition_proposal_copy` IPC lifetime independently of any component runner. Success and rejection still propagate to its caller. Nested or concurrent action/request tokens are independent: one response cannot release another request's pending work. Idle renders and synchronous panel/search controls do not enter these asynchronous runners.

Pending action work prevents a new cleanup reservation and invalidates a completed report through the existing work epoch. A successful, cancelled or failed copy does not revive an old report; an explicit fresh check is required. No native command names/arguments, project documents, history ownership, source verification or output/no-overwrite rules change.

Both native portable-copy commands await their `spawn_blocking` writer result before returning. The frontend observation therefore covers their issued foreground write through the command response. It does not manufacture a cancellation receipt or claim that a background job has stopped.

## Limits and next work

This observes admitted foreground callback/IPC lifetimes in the current renderer. It does not serialize windows/processes, cancel actions at unmount, change existing crossfade chooser scope behavior, or inspect arbitrary project copies already saved elsewhere. Existing native source admission and no-overwrite publication remain authoritative.

Preview/export start and status callbacks can return while native workers continue. Those background worker lifetimes, terminal/cancellation semantics and later native changes still require separate audit; wrapping a callback does not observe worker exit. Remaining persisted project/recovery fields, waveform source/range ownership, physical aliases, companions and execution policy stay incomplete. Endpoint checks do not detect every reverted/later change.

Recycling, undo, destructive cleanup and automatic restart recovery remain disabled. Installer and installed/physical acceptance remain deferred near V1 without weakening release gates. Next: audit native preview/export worker lifetimes and receipt continuity, then remaining persisted project/recovery metadata and ownership/alias coverage before destructive implementation.

## Verification and publication

Local verification passed: **840 frontend tests / 89 files**, including **93 focused tests** and **17 new cases**; TypeScript and production build passed, retaining the existing large-chunk advisory. The **three targeted native portable-copy/roundtrip tests** passed, covering existing destinations, original preservation and refusal to import access grants. Rust formatting passed. All **68 original mixed-worktree preservation hashes** match (development files, not a user-media hash inventory), versions are aligned and old C: output directories remain absent.

The first native verification process ended with Windows status `0xC00000FD` before recording a result. The isolated retry completed successfully with one build job and `--config 'profile.test.package.open-photo.debug=0'`; no repository build profiles, system paging settings or dependency caches were changed. Native functional source is unchanged in this increment: full native tests, Clippy and combined-feature compilation were not repeated; their last applicable lint/feature evidence remains the parent 0.56.136 checkpoint, not a newly run check.

Renderer tests use DOM fixtures and mocked IPC/dialogs, including actual shared work-observer/cleanup integration. No browser, installed or physical-input acceptance is added. Native copy tests use disposable synthetic originals/destinations; user media/XMP are not inputs. Generated build/cache/temp output reuses `D:/ChatGPT Files/Open Photo Generated Files/2026-11-09`; frontend build is `frontend-build-0.56.137`. Prior unavailable F: output is untouched. Existing design behavior is retained; no styling or animation changes are introduced.

Evidence is retained outside the checkout under `audit-output/cleanup-editor-actions-{frontend-targeted,frontend-full,typescript,build,native-portable,native-interrupted,format}.log` and `audit-output/cleanup-editor-actions-preservation.json`. The handoff records the exact local commit and next priorities.

No push, PR, new remote CI, merge or release is part of this checkpoint. Last remote inspection remains 0.56.104: intentionally unmerged drafts [#122](https://github.com/MieleMadness/Open-Photo/pull/122) (`7b9fa55`; full CI #1437 succeeded), [#123](https://github.com/MieleMadness/Open-Photo/pull/123) (`c4b1860`; full #1439 succeeded) and [#124](https://github.com/MieleMadness/Open-Photo/pull/124) (`ede53f1`; fast #1440 succeeded, installer skipped). Those historical heads do not validate this local stack. The master-system PDF remains unavailable in current workspace/attachments and has not been consulted.
