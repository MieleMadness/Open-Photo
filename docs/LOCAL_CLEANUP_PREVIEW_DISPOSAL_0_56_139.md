# Preview cache-disposal observation — local 0.56.139

Branch `feature/cleanup-preview-disposal-0.56.139` stacks on `40227513782083c9414d4f69a99091d091afc4cf`; existing worktrees are preserved.

## Finding and behavior

A completed preview job can outlive its registry entry through a status request's retained `Arc`. Its final destructor performs best-effort deletion of the generated preview directory. Worker accounting alone does not cover that later operation.

Each preview job now retains a clone of the same process-local render-work observer. Final-reference disposal acquires a separate token before attempting directory removal and releases it after the removal callback returns or unwinds. This applies regardless of whether cancellation, replacement, a retained status reference or shutdown releases the final job. Nested disposal cannot release a separate queued/running worker token. Jobs without directories do not change the work epoch.

If accounting is unavailable, disposal preserves the generated directory instead of attempting unobserved deletion. Existing poisoned-directory behavior also preserves it. Successful, failed and interrupted attempts change the epoch; best-effort completion does not prove the directory was removed. No automatic second attempt is added. Source media, XMP, disposal path selection, cache ownership and the ordinary preview cancellation/publication policy are unchanged.

Native cleanup's existing idle/epoch checks therefore reject overlapping disposal or disposal completed between endpoints. No counter, job ID or new receipt is returned to the renderer. Frontend command arguments and code are unchanged.

## Limits and next work

This observes existing generated-cache disposal, not a read-only preview-cache inventory, ownership validation, repair, recovery or deletion authorization. It introduces no new removal target. Later operations, other processes, preview admission before registration, remaining workers/stores, persisted recovery fields, waveform ownership, physical aliases and companions remain unresolved. Endpoint checks do not lock later execution or reactively invalidate every completed report across windows.

Recycling, undo, destructive library cleanup and automatic restart recovery stay disabled. Installed/physical acceptance remains deferred near V1 without weakening release gates. Next: earlier native admission and remaining worker/state lifetimes, then ownership/physical alias coverage before destructive implementation.

## Verification and publication

Local verification passed: **8 preview lifecycle/disposal tests** (seven new cases) and **7 render-accounting tests**, with no ignored cases in either run; **255 focused frontend tests** across cleanup review, saved-state and export panel; TypeScript, production build, all-target Clippy with warnings denied, combined `private-vault,phase-j-preview` compilation and Rust formatting. The build retains its existing chunk-size advisory. Full native/frontend suites were not repeated for this focused increment; the parent's 823-pass/9-ignored full native result remains historical.

All **68 original mixed-worktree preservation hashes** match; these cover preserved development files, not a user-media hash inventory. Versions are aligned at 0.56.139; old C: target/temp/dist outputs remain absent. Native commands used one build job and the existing per-command test-package debug-information override. Repository profiles, system paging settings and dependency caches were not changed. Synthetic fixture originals and XMP sentinels remain unchanged. User media/XMP are not test inputs. Builds/cache/temp reuse `D:/ChatGPT Files/Open Photo Generated Files/2026-11-09`, with `frontend-build-0.56.139`. No browser/live/installed acceptance is performed; existing UI design behavior is retained.

Evidence is retained outside the checkout under `audit-output/cleanup-preview-disposal-{native,native-accounting,clippy,features,format,frontend,typescript,build}.log`, the preservation JSON and the exact-commit handoff. The final native log includes the unavailable-accounting case; earlier preliminary results were superseded.

No push, PR, remote CI, merge or release is part of this checkpoint. Remote queue evidence is historical from 0.56.104: [#122](https://github.com/MieleMadness/Open-Photo/pull/122) full #1437 succeeded; [#123](https://github.com/MieleMadness/Open-Photo/pull/123) full #1439 succeeded; [#124](https://github.com/MieleMadness/Open-Photo/pull/124) fast #1440 succeeded, installer skipped. Those draft heads were not refreshed here and do not validate this local stack. The master-system PDF remains unavailable and has not been consulted.
