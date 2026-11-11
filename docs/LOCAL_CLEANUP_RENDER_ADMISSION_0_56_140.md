# Native render admission observation — local 0.56.140

Branch `feature/cleanup-render-admission-0.56.140` stacks on `2893b35b5eb6d7f381b7b09cf302af11754eab75`; existing worktrees are preserved.

## Audit finding and behavior

Render workers and final preview-cache disposal were observed, but workspace/root/database reads, validation and engine lookup could occur before worker registration. Transition export additionally performs admission reads in a blocking task awaited by an async command.

Audited preview/export entry points now acquire process-local admission tokens before their existing validation, gates, workspace/root reads and snapshot/database preparation. The preview worker token also begins before engine/cache-path lookup. Nested admission and worker tokens intentionally overlap: a worker is registered before the enclosing admission token is released, including the workspace, sequence and transition routes. These counts describe pending activities, not a public job count.

Transition-export admission moves its token into the blocking read. On success, the token returns with the request/title and remains held through dispatch to the export worker. A dropped async caller therefore cannot release a read that is still running; an unconsumed result retains its token until dropped. Error/unwind paths release admission after local read resources are dropped. Rejected requests also change the private work epoch even when no worker is queued.

Native cleanup's existing idle/epoch checks now cover these admitted phases as well as queued/running render work and preview disposal. No frontend command arguments, source validation, workspace ownership, source pinning, cancellation semantics or no-overwrite publication rules change. No counters or new authorization receipts are exposed.

## Limits and next work

This covers the audited preview/export function bodies after entry, not Tauri argument deserialization, all native commands, other media/metadata workers or other processes. Admission observation does not lock later work or reactively invalidate every completed report across windows. Remaining persisted recovery fields, cache ownership, waveform source/range mapping, physical aliases, companions and execution policy remain incomplete.

Recycling, undo, destructive library cleanup and automatic restart recovery stay disabled. Installed/physical acceptance remains deferred near V1 without weakening release gates. Next: remaining native media/metadata work lifetimes and persisted recovery fields, then ownership/physical alias coverage before destructive implementation.

## Verification and publication

Local checks passed: **835 full native tests, 9 ignored**, including five new admission cases; **12 focused accounting tests**; **255 focused frontend tests** across cleanup review, saved-state and export panel; TypeScript, production build, all-target Clippy with warnings denied, combined `private-vault,phase-j-preview` compilation and Rust formatting. The build retains its existing chunk-size advisory. Full frontend was not repeated because frontend source is unchanged; earlier full-suite results remain historical.

All **68 original mixed-worktree preservation hashes** match; these cover preserved development files, not a user-media hash inventory. Versions are aligned at 0.56.140; old C: target/temp/dist outputs remain absent. Native commands used one build job and the existing per-command test-package debug-information override. Repository build profiles, system paging settings and dependency caches were not changed. Runtime tests use the actual blocking-task API with synthetic payloads and channel barriers; no user media/XMP are inputs. Generated build/cache/temp output reuses `D:/ChatGPT Files/Open Photo Generated Files/2026-11-09`, frontend build `frontend-build-0.56.140`. No browser/live/installed acceptance is added; frontend source and design are unchanged.

Evidence is retained outside the checkout in `audit-output/cleanup-render-admission-{native-targeted,native-full,clippy,features,format,frontend,typescript,build}.log`, the preservation JSON and the exact-commit handoff.

No push, PR, remote CI, merge or release is part of this checkpoint. Remote queue evidence remains historical from 0.56.104: [#122](https://github.com/MieleMadness/Open-Photo/pull/122) full #1437 succeeded; [#123](https://github.com/MieleMadness/Open-Photo/pull/123) full #1439 succeeded; [#124](https://github.com/MieleMadness/Open-Photo/pull/124) fast #1440 succeeded, installer skipped. Those draft heads were not refreshed here and do not validate the local stack. The master-system PDF remains unavailable and has not been consulted.
