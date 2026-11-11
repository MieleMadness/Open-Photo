# Local waveform work observation — 0.56.134

Branch `feature/cleanup-waveform-work-0.56.134` stacks on `b993dee6e2a39645892aeb477e565008d7085c6b`. Existing worktrees and the dependent local stack remain preserved. This checkpoint closes a foreground request-lifetime gap found during the remaining cache-owner audit; it does not inventory waveform cache files.

## Reservation, measurement and cancellation observation

`AudioWaveform` now registers work with the existing renderer observer before requesting a native job ID. Observation covers the reservation reply, any issued `workspace_audio_waveform` response and cancellation requests, including after component unmount or source replacement. Playhead-only updates remain outside mutation work and do not start another measurement or work epoch.

Effect-local cancellation is deduplicated. If cleanup occurs before reservation delivery, a valid late ID is cancelled and its acknowledgement is awaited without issuing obsolete measurement. Malformed IDs never become measurement or cancellation arguments. If measurement is already issued, acknowledgement of cancellation does not end its observation: the original measurement response must also exit. A failed cancellation similarly cannot release an outstanding measurement. If measurement exits before the cancellation response, cancellation remains observed until its own response exits.

Failures still show the existing nonblocking audio-editing fallback promptly while cancellation is pending. Explicit retry owns a new job/effect, and an older effect can cancel only its own ID. Existing request arguments, measured-peak validation, global-timeline seek behavior and stale result/error suppression remain in force. StrictMode's obsolete reservation remains observed separately from the replacement request.

The native cancellation command sets the cancellation flag and removes its registry entry. It does not release a running worker's semaphore permit. `workspace_audio_waveform` awaits its blocking worker; the new regression test proves that cancellation and removal of the old lease cannot admit replacement measurement until the held permit is released. Existing native source admission, retained media pinning, project/root/source rechecks, bounded decoding and cache authorization remain unchanged.

Pending waveform work now blocks new cleanup checks and invalidates completed reports through the existing renderer work epoch. Finishing or cancelling it does not revive an old report; explicit checking is required. No new waveform styling, animation, action or execution control is introduced; existing design guidance is retained.

## Cache audit and remaining limits

The existing `audio-waveforms-v1` cache stores versioned peak records with opaque keys and integrity digests. Key generation includes engine policy, source hash plus source path, byte count, stream and selected time range. Records do not retain reversible source/range ownership metadata. They cannot establish complete media ownership from filenames alone.

The ordinary cache API is unsuitable for a read-only cleanup inventory: `default_location`/`open` may create directories or a lease, `read` may remove corrupt records, and reservation/pruning can remove excess cache entries. None of those APIs has been added to cleanup review. A future inventory needs a bounded, noncreating, nonrepairing observer with explicit path/handle/lease continuity, unsupported-entry behavior and an ownership policy. Existing cache-file inventory therefore remains unchecked.

This change observes current-renderer IPC lifetimes, not an all-process execution lock or a general native-worker completion receipt. Native/background actors, other windows/processes, cooperative OS-call latency, later/reverted changes, remaining project/cache/recovery owners, physical aliases, companions and execution policy remain unresolved. Recycling, undo, destructive cleanup and automatic restart recovery stay disabled. Installer and installed/physical-input acceptance remain deferred near V1 without weakening release gates.

## Verification and publication

Local verification passed:

- Frontend: **819 tests / 88 files**; focused waveform/cleanup run **81 tests** (29 waveform, 52 cleanup-state), including 20 new cases.
- Rust: **10 targeted waveform/decoder/cache/admission tests**, including the new worker-permit regression. The full native suite was not rerun at this checkpoint; the previous 0.56.133 result remains historical.
- TypeScript, production build, Clippy across all targets with warnings denied, combined `private-vault,phase-j-preview` compilation and Rust formatting checks passed. The production build retains its existing large-chunk advisory.
- All **68 original mixed-worktree preservation hashes** match. These cover preserved development files, not a hash inventory of user media. Old C: native-target/temp/frontend-dist directories remain absent. No new browser, installed or physical-input acceptance was performed; renderer verification uses DOM tests with mocked IPC.

The first native attempt failed with Windows error 1455 (paging file too small) while mapping a cached Tauri dependency. A single-job retry passed all 10 targeted tests; subsequent native checks also used one build job. No paging settings were changed and no dependency caches were deleted. Native waveform/decoder/cache tests use disposable synthetic data; user media/XMP are not test inputs. Build/cache/temp output stays under `D:/ChatGPT Files/Open Photo Generated Files/2026-11-09`, reusing the chosen cache root; the frontend build is `frontend-build-0.56.134`. Prior unavailable F: output is untouched.

Evidence is retained outside the checkout under `audit-output/cleanup-waveform-work-{native-first-attempt,native-targeted,frontend-full,frontend-targeted,typescript,build,clippy,features,format}.log` and `audit-output/cleanup-waveform-work-preservation.json`. The local handoff records the exact commit and generated-output paths.

No push, PR, new remote CI, merge or release is part of this checkpoint. Last read-only remote inspection remains 0.56.104: intentionally unmerged drafts [#122](https://github.com/MieleMadness/Open-Photo/pull/122) (`7b9fa55`; full CI #1437 succeeded), [#123](https://github.com/MieleMadness/Open-Photo/pull/123) (`c4b1860`; full #1439 succeeded) and [#124](https://github.com/MieleMadness/Open-Photo/pull/124) (`ede53f1`; fast #1440 succeeded, installer skipped). Those historical heads do not validate this local stack. The master-system PDF remains unavailable in current workspace/attachments and has not been consulted.

Next: dedicated read-only waveform-cache observation and remaining project/recovery owners, then physical alias coverage and ownership policy before destructive implementation.
