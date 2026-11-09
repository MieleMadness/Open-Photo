# Local roadmap checkpoint — 0.56.98

## Baseline and publication policy

Inspection on November 8, 2026 confirmed the remote development baseline `feature/desktop-v0.1.0` at `6f91e5e965f7510399300a07183b6c03f16adce1`. The local branch of that name is much older (`af856ef`); it must not be mistaken for the current integration starting point.

The actual consolidated review candidate is `integration/desktop-0.56.95` at `ede53f1f997158cefef8a267d6ab55aee0c098cf`. Local waveform `1e64be8` and read-only cleanup foundation `8788690` build on it. This focused branch, `feature/cleanup-review-ui-0.56.98`, starts at `8788690` because it requires that native review endpoint. It is intentionally stacked on these local dependencies rather than importing an obsolete baseline. Existing worktrees, including the mixed uncommitted `integration-source`, are preserved.

Continue coding and validating locally. No ordinary increment requires a push or draft PR. At an authorized integration/release checkpoint, rebuild on the latest verified development baseline and obtain exact-head CI; older candidate CI does not validate this local head. Do not merge overlapping drafts independently.

## Implemented batch

- Selected-original cleanup review with explicit read initiation, exact selection counts, distinct matching/changed/unavailable/unverified statuses, related XMP/Live-image candidates and honest incomplete-inventory copy.
- Refresh/retry, separate Sync guidance, workspace/folder/selection/snapshot ownership and late-response rejection. Validate read-only response shape and exact item identity/count before display. No native review starts merely by opening the dialog.
- Native missing-fingerprint handling now reports unverified and consumes no source-read budget. Content changes remain changed. No source or XMP writer, deletion, shell operation, project schema or vault behavior is altered.

The established Operate surface and Emil Kowalski guidance informed focus, immediate keyboard interactions, compact layout and inherited theme tokens. The referenced `Open_Photo_Master_System_Prompt_Full.pdf` was not present in this chat's attachments or the searched workspace/Downloads locations; this checkpoint cannot claim consultation of that document. Existing PRODUCT.md, DESIGN.md, roadmaps and source-safety instructions supplied the available requirements.

## Remote queue observed before editing

| Candidate | Exact head | Observed CI | Disposition |
| --- | --- | --- | --- |
| [Draft #122](https://github.com/MieleMadness/Open-Photo/pull/122) | `7b9fa5586becc9dbc27040e9a77ae3909936c6a8` | [Full Windows #1437 passed](https://github.com/MieleMadness/Open-Photo/actions/runs/42381845339) | Preserve focused library/Phase J provenance; included in #124 |
| [Draft #123](https://github.com/MieleMadness/Open-Photo/pull/123) | `c4b1860ed0aec2b1a5ebbd4a34e0c15d015fab87` | [Full Windows #1439 passed](https://github.com/MieleMadness/Open-Photo/actions/runs/42489579653); opening #1438 was cancelled/superseded | Preserve focused vault provenance; included in #124 |
| [Draft #124](https://github.com/MieleMadness/Open-Photo/pull/124) | `ede53f1f997158cefef8a267d6ab55aee0c098cf` | [Fast CI #1440 passed](https://github.com/MieleMadness/Open-Photo/actions/runs/42518757963): frontend and Rust, including real-model staging/resume; full Windows packaging explicitly skipped | Consolidated review candidate, intentionally unmerged |
| Local 0.56.96–0.56.98 | Descendants of `ede53f1` | No remote CI requested | Validate locally; publish only at an authorized checkpoint |

No merge, PR mutation, push or remote workflow rerun is part of this batch. Separate candidates' installer evidence does not prove combined packaging, hands-on acceptance or release readiness.

## Validation and limits

Local evidence files live outside the source checkout under `../audit-output/cleanup-review-*`; rendered fixture evidence lives under `../design-verification/cleanup-review-*`. These files contain synthetic paths/media only. The final local handoff records observed test totals and the resulting commit.

Frontend verification covers cross-folder root/fingerprint payloads, selection limits, stale and malformed replies, errors/refresh/retry, all result states, close/reopen and focus restoration. Native cases cover original/index/XMP preservation, missing/changed fingerprints, bounded reads, saved-workspace admission and related-file inventory. TypeScript, production build, Rust formatting, warnings-denied Clippy and combined acceptance-feature compilation are required before the local commit.

Observed results: **432 frontend tests passed across 79 files**; **11 focused native cleanup tests passed**; the full native rerun passed **517 tests with 9 explicitly ignored opt-in/child modes**. TypeScript, production build, warnings-denied Clippy, Rust formatting and combined `private-vault,phase-j-preview` compilation passed. Synthetic browser fixtures passed light/dark at 1220×780 and dark at 800×580 with no horizontal overflow; the smaller dialog scrolls within its viewport. Focus restoration, dispatched Escape and one read-only review request were checked. Review emitted no Sync, XMP-write, recycle or delete commands.

Headless Edge did not deliver emulated pointer/keyboard input reliably to the newly focused control. The rendered fixture therefore used programmatically dispatched click/Escape events. This is automated component/layout evidence, not trusted physical-input, screen-reader or installed WebView acceptance. The capture helper and result JSON remain outside the source checkout; no product workaround was added for the test runner.

The first broad native attempt under restricted process access failed Windows handle-publication, hard-link and junction tests. Preserve that diagnostic log and rerun with normal local process access rather than weakening safety assertions. This is distinct from the focused cleanup tests, which passed in the restricted environment.

Hands-on/live application, real footage/listening, screen-reader/hardware/drive, installed lifecycle and signed-upgrade acceptance remain deferred until closer to V1. Default vault/rendering release gates remain closed. The existing production-build large-chunk advisory remains.

## Next priorities

1. Complete read-only impact inventory across saved projects/recovery, all workspaces/overlapping roots, physical aliases and proven companion/sidecar ownership; show affected references and fail closed on incomplete inventories.
2. Add native cancellation and concurrency bounds for review jobs before deeper/large-file reads. UI invalidation currently discards replies but does not stop native reads.
3. Design native review receipts, serialization, a durable journal and exact-item no-overwrite restore before exposing Windows recycle/undo. Never use the advisory report as execution permission.
4. At the pre-V1 checkpoint, perform the deferred installed/hands-on/security/drive checks and combined packaging validation. Preview signing/update acceptance and remaining Phase J export/real-media gates stay tracked separately.
