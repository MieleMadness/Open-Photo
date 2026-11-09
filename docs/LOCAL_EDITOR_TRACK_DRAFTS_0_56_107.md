# Local audio/title draft coverage — 0.56.107

## Dependency and purpose

Branch `feature/editor-track-drafts-0.56.107` stacks on `d215bcf53bbbb3425c4a745c9225b4f08cbe7f7c` in cleanup-review-source. Existing branches/worktrees remain preserved. This expands the registered editor-state guard and fixes silent numeric-input loss in audio/title controls. No native functional code or persisted schema changes are included.

## Numeric edit behavior

Audio start, source offset, duration, gain, fade in/out and title start/end now use the existing NumberField draft lifecycle. Typing creates a local draft, without a model save. Blur or Enter commits only a finite, valid value; blank values never convert to zero. Invalid drafts retain their text, aria-invalid state and associated error message. Native/project validation remains in force after the field checks.

Audio bounds respect project/source duration and combined fade length. Gain accepts integers 0–200 with one-point spinner increments, preserving valid values such as 83 percent. Timing accepts native-valid fractional seconds without centisecond quantization; title timing keeps strictly positive ranges rather than introducing an arbitrary minimum duration. Shared fields accept a separate accessible name so visible Start/End/Duration labels and existing audio/title control names stay stable.

A valid edit creates the existing session/history save, not a new persistence path. Other unfinished numeric fields retain their independent drafts through an unrelated model update. Actual external value changes (including undo) continue to replace the corresponding draft through the shared field lifecycle.

## Title text and cleanup observation

Title text now registers draft intent immediately on change, including blank/invalid text and an active IME composition. The existing Enter/blur commit and Escape cancellation remain. IME Enter selects a candidate without committing; ordinary Enter can then commit. Exact restoration, successful commit, Escape, actual external text/identity replacement or unmount clears only that input's token. Unrelated title/position rerenders do not replace unfinished text. External synchronization occurs during the actual value change rather than a delayed mount effect.

Cleanup uses the existing monotonic draft epochs and pending blocker. Starting and cancelling a title edit during a native review still makes its late reply stale. Cleanup does not commit, flush, retry or discard fields, and resolving a blocker never automatically refreshes. Project queue/save failures remain observed independently after a valid field commit.

## Limits and preservation

Observation is current-renderer and component-scoped. Unmounting still follows existing field lifecycle and does not promise draft persistence across navigation. No app-close/save policy is changed. Other organizational inputs, unregistered callers, other windows/processes and preview/export serialization remain outside complete coverage. Historical locations/earlier content, physical aliases outside the selection and proven companion/XMP ownership remain unresolved. Impact inventory stays incomplete; shell-only recycling/journaling/no-overwrite undo remain gated. Originals, XMP and index records are unchanged. Installed/physical-input/hardware acceptance remains a deferred pre-V1 gate.

## Local verification and storage

541 frontend tests across 82 files passed, including 21 new track/title draft regressions. An initial focused run passed 86 cases; the final full suite also includes the added external-title synchronization case. TypeScript and production build passed; Vite retains its existing large-chunk advisory. The 66 targeted native cleanup tests and Rust formatting passed using the relocated F: target/temp folders. Native functional code is unchanged; full native tests, Clippy and combined feature compilation were not rerun (the 0.56.106 checkpoint passed 574 full native tests with 9 ignored plus those checks). New cases exercise all six blank audio fields, invalid range/precision/fade-budget values, fractional timing, independent draft ownership, strict title ordering, title text blocking/cancellation, unrelated rerenders, external text replacement and late cleanup rejection.

Generated Rust target and native temporary files use the relocated F: folders configured in audit-tools/native-env.ps1; browser caches and the new frontend build also write to F:. Source checkouts and audit evidence stay in the workspace. The old large C: build directory is not recreated.

Synthetic light/dark/800×580 cleanup fixtures passed without horizontal overflow. Actual audio/title controls mounted by the fixture retained blank drafts, invalidated completed reports and preserved independent blockers; unmount enabled an explicit sixth review without committing draft changes. Browser input used a native value setter plus dispatched input/change and click/Escape events, not installed or physical-input acceptance. No Sync, XMP write, recycle or delete command was issued. All 68 original mixed-worktree hashes remain unchanged; versions and whitespace checks passed. The old C: native target/temp and frontend dist folders were not recreated.

## Remote and next priorities

No push, PR, remote CI, merge or release is part of this increment. The latest remote inspection at 0.56.104 found intentionally unmerged drafts #122 (7b9fa55, successful #1437), #123 (c4b1860, successful #1439) and consolidated #124 (ede53f1, successful fast #1440), based on 6f91e5e. These heads do not validate the newer local stack; release and integration gates remain closed. Requested design guidance was consulted and existing controls/styles are reused. The master-system PDF remains unavailable in current workspace/chat attachments and has not been consulted.

Next: remaining organizational/state owners, bounded alias-to-reference mapping beyond selected entries, historical source locations/earlier content and proven companion/XMP ownership. Keep native destructive authorization separate from advisory reports.
