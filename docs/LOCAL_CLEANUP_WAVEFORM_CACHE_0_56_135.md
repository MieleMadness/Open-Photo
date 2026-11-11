# Read-only waveform cache observation — local 0.56.135

Branch `feature/cleanup-waveform-cache-0.56.135` stacks on `1eb3a0fec18b81da35607db9e6ff06b9e158fc56`. Existing worktrees and the dependent local stack are preserved. This checkpoint adds namespace/record observation for the existing `audio-waveforms-v1` cache; source/range ownership remains unresolved.

## Observation and integration

Cleanup opens existing cache entries through a dedicated observer. It never calls `Cache::default_location`, `Cache::open`, `Cache::read`, reservation or pruning. It creates no directories, leases or records, performs no repair/migration and removes nothing. A missing cache leaf is an observed absence only when every parent is available and ordinary; a missing/inaccessible parent fails review.

On Windows, the observer retains attributes-only handles for at most 64 directory components, rejecting reparse points and retaining their 128-bit file identities and volume IDs. Unavailable/zero identities, delete-pending entries and unsupported link counts fail review. Directory handles share read/write but deny deletion; they are not an all-process directory-content lock. An existing, empty, ordinary, singly linked lease is opened read-only with read sharing. This conflicts with the cache writer's exclusive read/write lease. Record handles similarly deny writes/deletion while retained. No missing lease is created; a busy, linked or unavailable lease fails the advisory review and leaves editing's existing cache-failure fallback intact.

Enumeration is bounded to the lease plus **128 records**, with no more than **4096 bytes per record** (512 KiB of peak-record payload in each pass). Names must be `lease` or a supported 64-hex-key `.json` name. Unknown entries, retained staging files, directories masquerading as records, hard links, oversized/malformed records, unknown fields, unsupported versions, key mismatches, invalid peak counts/ranges and digest mismatches fail review without touching them. Overflow is not pruned. Each endpoint retains at most 193 handles; the final fresh comparison briefly holds two endpoints together.

The private fingerprint includes exact record bytes, entry names, presence and retained physical identities. It is never returned to the renderer or persisted as an execution receipt. Enumeration is repeated within each observation; the final fresh observation is compared while initial handles remain alive, and retained handles/paths/link counts are rechecked. Cancellation is checked between bounded operations; a slow OS call itself is cooperative rather than preemptible.

The observer is acquired before the two saved-reference passes. Before publishing a report, cleanup requires fresh cache agreement plus the existing selected-source, root and parent rechecks. A failed cache/source/cancellation check cannot append a successful cache-observation note. The response adds only a generic limit: existing opaque peak records were observed, or the cache leaf was absent at both endpoints. Keys, peaks, digests, cache paths and physical IDs are not added to the report. No selected-media reference is invented, and `impact.complete` stays false. Non-Windows observation explicitly requires separate review.

## Limits and next work

Opaque keys bind engine policy, source hash plus source path, byte count, stream and time range; records do not retain reversible source/range metadata. Observing this namespace does not establish current/historical media ownership, complete cache inventory across versions/locations, biometric/content meaning or whether an original is unused. Ownership policy is still needed before any removal decision.

Endpoint comparisons cannot detect every reverted or later namespace change. The existing cache-writer lease covers cooperating waveform cache users while held, not other media/state actors or all processes. Handles are released when review finishes; a completed report is advisory and cannot authorize later execution. Remaining project/recovery owners, physical aliases, companions and execution policy stay outstanding. Recycling, undo, destructive cleanup and automatic restart recovery remain disabled. Installer and installed/physical acceptance remain deferred near V1 without weakening release gates.

Next: audit remaining project/recovery state owners and work lifetimes, define waveform source/range ownership policy, then complete physical alias coverage before destructive implementation.

## Verification and publication

Local verification passed:

- **26 focused native waveform tests** and **225 cleanup-related native tests**, with two integration cases shared between those filters. The increment adds 14 cache-observer cases and two cleanup-integration cases. Both final runs passed after switching to 128-bit identities.
- **273 focused frontend tests** across three files: cleanup review 192, saved-state guard 52 and waveform 29. Three new cases cover present/absent cache limits and retry after a busy-cache failure without publishing a partial report.
- TypeScript, production build, all-target Clippy with warnings denied, combined `private-vault,phase-j-preview` compilation and Rust formatting passed. Clippy's initial redundant-bound warning was corrected; the final check is green. The production build retains the existing large-chunk advisory.
- All **68 original mixed-worktree preservation hashes** match; these cover preserved development files, not a user-media hash inventory. Old C: native-target/temp/frontend-dist directories remain absent. Versions are aligned at 0.56.135.

Full frontend/native suites were not repeated for this focused cache-adapter increment. Renderer coverage uses DOM tests with mocked IPC; no new browser, installed or physical-input acceptance was performed. Native commands used one build job to limit memory use. Native fixtures are disposable synthetic cache/source data; user media/XMP are not test inputs. Generated build/cache/temp output reuses `D:/ChatGPT Files/Open Photo Generated Files/2026-11-09`, with frontend build `frontend-build-0.56.135`. Prior unavailable F: output is untouched. Existing design behavior is retained; this checkpoint adds no styling, animation or execution control.

Evidence is retained outside the checkout in `audit-output/cleanup-waveform-cache-{native-targeted,native-cleanup,frontend-targeted,typescript,build,clippy,features,format}.log`, the retained `clippy-first-attempt.log`, and `audit-output/cleanup-waveform-cache-preservation.json`. The local handoff records the exact commit, limits and generated-output paths.

No push, PR, new remote CI, merge or release is part of this checkpoint. Last remote inspection remains 0.56.104: intentionally unmerged drafts [#122](https://github.com/MieleMadness/Open-Photo/pull/122) (`7b9fa55`; full CI #1437 succeeded), [#123](https://github.com/MieleMadness/Open-Photo/pull/123) (`c4b1860`; full #1439 succeeded) and [#124](https://github.com/MieleMadness/Open-Photo/pull/124) (`ede53f1`; fast #1440 succeeded, installer skipped). Those historical heads do not validate this local stack. The master-system PDF remains unavailable in current workspace/attachments and has not been consulted.
