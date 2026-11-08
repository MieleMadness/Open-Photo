# Local full-selection waveform cache — 0.56.96

Status: implemented locally on consolidated parent `ede53f1`; automated evidence is recorded below. No GitHub push, installed/live testing or release activation is part of this increment.

## Behavior and boundaries

The existing audio inspector measures the entire selected standalone imported audio source window (40 ms to the existing 7,200-second project limit), including selections beyond the former 120-second boundary. A 64-column envelope represents measured source amplitudes before gain/fades/mixing. The existing accessible range control seeks on the global project clock. Loading/error/retry do not block editing, and stale measurements are removed as soon as identity changes.

Native-generated jobs are allocated before measurement and can be canceled while queued or decoding. The UI cancels late start replies and discards late data; native IDs cannot be reused after cancel or completion. There are at most 32 pending/active jobs, one measurement worker and one waveform decoder; abandoned unclaimed reservations expire on the next allocation after 30 seconds. Workspace-setting changes and window closure cancel all waveform jobs.

FFmpeg uses a single decoder thread, the existing pinned bundled tool/process containment, a 120-second wall-time limit and pipe output. It emits mono signed-16-bit PCM at 8 kHz; an 8 KiB reader aggregates into 64 peaks. No full PCM allocation, decrypted export or scratch media file is introduced. Sample overflow, odd/truncated PCM and materially premature EOF are rejected. Minor codec/resampler tails (at most 250 ms, and at most 10% of a short selection) stay aligned with the requested time window.

Each request reopens native settings/projects, verifies workspace ownership, exact revision and complete project/binding bytes, resolves current registered canonical roots and excludes private vault media. Windows immutable handles verify the full saved source SHA-256 and size and remain held through delivery. Path identity, workspace/project/root admission and cancellation are checked during decoding (250 ms) and before delivery, including cache hits. This is not a persisted project/schema change.

## Cache ownership and failure behavior

`LocalAppData/Open-Photo/audio-waveforms-v1` holds disposable JSON records containing only version, opaque key, peaks and checksum. Keys bind source SHA-256 and canonical location, size, stream, selection, algorithm parameters and pinned engine version/archive digest. Different content/relinked locations use different records. Every cache hit still verifies the current original and authorization; cache identity is never a source/access grant.

Parent/cache directory handles refuse reparse points. A process lease serializes ownership; another instance can measure without caching. Records are bounded to 4 KiB and 64 peaks in 0–100. Closed-file verification and atomic no-overwrite publication precede adoption. Damaged ordinary records are rebuilt; linked/unknown files are not followed as valid records. Up to 128 published records are retained with oldest-written eviction. If listing/deletion/sharing prevents reserving capacity, writing is skipped; the cache cannot keep growing by ignoring denied deletions. A crash can leave a small unpublished staging file, outside the published-record budget; power-loss/orphan cleanup acceptance is deferred, not claimed.

A missing/read-only/busy cache falls back to fresh measurement; invalid or revoked sources do not. Explicit ordinary-data cleanup removes this cache while update/default uninstall retain it, following the existing cache policy. The installer fixture is prepared and syntax-checked locally, not executed.

## UI review

| Before | After | Why |
| --- | --- | --- |
| First 120 seconds displayed/seekable | Entire selected track within the project budget | Keep measured content and project-time navigation consistent |
| Stale native work only ignored by React | Native job cancellation plus identity-bound display | Release decoder work and avoid stale peaks on a new track |
| Passive error only | Existing fallback with a standard Retry waveform button | Recover from transient failures without changing the edit |
| Half-row waveform clipped peak bars | Full-row, shrinkable peaks | Align all displayed samples with the full-range seek control |
| Repeated decoding | Verified source/range/engine cache | Reuse measurements without weakening source admission |

## Verification and remaining gates

Focused native tests cover odd/chunked PCM reads, the former two-minute boundary, real two-second WAV decoding, original preservation, job replay/queue cancellation, cache hits/repair/cancellation/budget/lease/sharing, stale documents/revisions, folder revocation and changed sources. Frontend tests cover full-range seeking, invalid native data, stale replies, delayed-start cleanup and retry. Use short synthetic media; these are not long-form or hardware acceptance.

Local verification completed:

- Native suite: 506 passed, 9 ignored; Clippy passed with warnings denied.
- Frontend suite: 416 passed across 78 files; final waveform-focused checks: 14 passed after the layout adjustment.
- TypeScript, production build and combined `private-vault,phase-j-preview` native feature compilation passed. The build retains the existing large-chunk advisory.
- Automated browser fixtures passed in light/dark and narrow layouts: all 64 peaks visible, full-range seeking, retry, cancellation and source-window preservation; no page errors or horizontal overflow.
- Rust formatting, whitespace and installer fixture syntax checked locally.

Hands-on playback, physical listening/drive errors, installer/cache lifecycle and scale acceptance remain on the pre-V1 checklist. The current code is not remotely validated and release gates stay unchanged.
