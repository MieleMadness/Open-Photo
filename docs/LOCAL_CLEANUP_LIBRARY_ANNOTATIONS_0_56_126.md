# Local saved library annotation inventory — 0.56.126

Branch `feature/cleanup-library-annotations-0.56.126` stacks on `1d3d3826559a9450a90c83fff0706ec4b64cad5d`. Existing worktrees and the dependent local stack are preserved.

## Library-wide metadata references

Cleanup impact inventory now reads `openphoto.ratings` and `openphoto.duplicateReview` from the saved settings snapshot, together with their retained `user_data_history` rows. Ratings are path-keyed values from 0 through 5; zero remains a cleared-rating record rather than being silently discarded. Preferred-copy keys use the application's existing `path|path|…` comparison signature and a chosen member path.

A selected lexical path can receive a saved rating, cleared rating, preferred-copy choice or comparison-membership candidate. Current and earlier choices have separate kinds; earlier entries retain their actual recovery-row IDs. All have NULL workspace ownership/name and revision because these settings are library-wide. No current workspace or historical folder is fabricated. A preferred path gets a choice candidate; other selected members get comparison membership, not preferred status. Unselected members are neither selected nor accessed.

Reference identifiers are SHA-256 digests of the saved annotation key/signature, not hashes of media contents. Stored keys remain distinct even when their normalized paths coincide. Matching uses the existing bounded absolute-path normalization (ASCII case, separators and verbatim prefixes), not physical alias resolution. Current file availability is independent of these saved metadata candidates, so changed/unavailable/unverified originals may still display them.

## Saved state and freshness

Both keys now participate in current-renderer cleanup setting versions/subscriptions and the existing exact-key failure check. Review waits for already queued writes without retrying or re-saving values. Failed writes block before native reservation. A changed annotation save intent cancels/discards a pending report or hides a completed one; an explicit fresh check is required. Appearance-only settings remain unrelated.

The native two-pass fingerprint includes raw current values and the matching retained history records, including entries unrelated to this selection. Missing keys, empty objects, changed choices and record removals remain distinguishable. Scans use the existing read-only saved-store transaction and never initialize/migrate stores, prune history, repair metadata, or read an annotation path as a file. Current UI rating/choice persistence still uses its existing effects; this does not claim to observe arbitrary unregistered field state or other windows/processes before their writes reach saved/native state.

## Parsing and bounds

Bare dictionaries and supported version-1 envelopes are accepted. Bounded unique-map decoding rejects duplicate raw JSON keys; envelope fields are checked rather than silently reduced to defaults. Ratings must be finite integers in range. A comparison needs at least two distinct normalized absolute paths and a preferred path among them. Ambiguous duplicate members, invalid paths, unsupported shapes/versions and malformed historical data refuse the report without changing saved values.

Current annotation payloads and each history row are capped at 2 MiB before strings are returned to Rust. Decoded maps are capped at 50,000 keys; rating paths, comparison members and chosen values also share the existing 50,000-path counter with collections/current and earlier settings. Historical rows share the 1000-record budget; candidates share the 256-reference cap; encoded metadata shares the 8 MiB scan budget. Large retained annotation histories can require deeper review rather than yielding partial success. Checks remain cooperative between paths/candidate delivery; bounded parsing, SQLite sizing and physical I/O are not general latency guarantees.

The setting reader's new bounded helper preserves existing workspace/collection loading behavior and applies the smaller row limit only to these annotation payloads. Existing source/companion/content budgets and authorization checks are unchanged.

## Presentation and remaining gates

The existing candidate list shows saved and earlier ratings, preferred-copy choices and comparisons, with a library-wide metadata/ownership caveat. It omits an unavailable-workspace label for these global records. The frontend rejects invented owners, revisions, media-snapshot claims, invalid metadata-key digests and missing/unsafe historical IDs. No new action, animation, dependency or deletion control is added.

Ratings and “Mark to keep” record user metadata; they never establish that another file is disposable. Earlier comparison membership does not prove unchanged duplicates, historical content identity or current pairing. Physical/unselected aliases, remaining metadata/state owners, original historical locations, companion ownership and complete recovery coverage remain unresolved. Cleanup remains read-only and incomplete; recycling, undo and destructive execution stay disabled.

## Verification

The full native suite passed 712 cases (9 ignored), including 89 focused cleanup-impact checks and 10 new annotation fixtures. Coverage includes all rating values, selected preferred/member distinctions, global earlier records, supported envelopes, distinct normalized keys, malformed/duplicate/future metadata, unrelated-value/removal freshness, row/shared record/candidate/path bounds and cancellation without mutation.

The full frontend suite passed 691 tests across 86 files, including 29 new cases; 185 focused cases passed. Frontend fixtures cover global ownership/status/history contracts, pending/failed writes, late report rejection and completed-review invalidation. A simulated-failure test setup was corrected to clear all relevant settings before verification. TypeScript, production build, warnings-denied Clippy, combined `private-vault,phase-j-preview` compilation and Rust formatting passed. The build retains the existing large-chunk advisory.

Mocked light/dark/narrow browser checks passed without horizontal overflow, including all six annotation kinds and their global-ownership caveat. Per-path alias/reference counts remain separate and selection is not expanded. This is not installed or physical-input acceptance. All 68 recorded original mixed-worktree hashes match; no old large C: output directory was recreated.

All native filesystem fixtures elsewhere in the suite are disposable. Generated build/cache/native-temp/browser-profile output uses `D:/ChatGPT Files/Open Photo Generated Files/2026-11-09`, reusing the existing cache root. Prior unavailable F: output is untouched; original media/XMP and existing worktrees are preserved. Installed/physical-input acceptance remains deferred near V1.

No push, PR, new remote CI, merge or release is part of this checkpoint. Last read-only remote inspection at 0.56.104 found intentionally unmerged drafts [#122](https://github.com/MieleMadness/Open-Photo/pull/122) (7b9fa55; successful full #1437), [#123](https://github.com/MieleMadness/Open-Photo/pull/123) (c4b1860; successful full #1439) and [#124](https://github.com/MieleMadness/Open-Photo/pull/124) (ede53f1; successful fast #1440, installer skipped). Those older heads do not validate this stack. Existing design guidance/styles are retained. The master-system PDF remains unavailable in current workspace/attachments and has not been consulted.

Next: remaining persisted metadata owners and alias/recovery coverage, plus a defensible ownership policy before any destructive operation. Retain strict integration, installer and release acceptance gates.
