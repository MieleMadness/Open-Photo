# Local saved AI work inventory — 0.56.127

Branch `feature/cleanup-ai-work-inventory-0.56.127` stacks on `c5bec7cf11b3cac0302249fccc0b50b2af89fc8a`. Existing worktrees and the dependent local stack remain preserved.

## Existing-store metadata inspection

The native cleanup command opens the optional `ai-work.sqlite` through the existing read-only adapter and scans it in both metadata passes. It never calls `ai_index::db`, initializes/migrates an AI store, reconciles queued work, configures a model or runs inference. An unavailable store remains an explicit unchecked format. Missing tables are fingerprinted/disclosed; partial or unsupported present schemas refuse the review. Source handles remain retained and receive the existing final recheck.

The bounded scan inventories `jobs` and `exclusions`. Jobs retain their saved workspace, root/path, modified time/length, service, model policy, state, error/attempt metadata and optional source-version field. Error text is fingerprinted locally but never included in candidate responses. Source versions are bounded opaque metadata, not compared with current originals. Legacy jobs without that column are inspected without migration or invented content bindings. Separate embeddings, recognized text, face/person assignments and result stores remain unchecked.

Supported image-search, text-recognition, people and video-search jobs yield lexical path candidates regardless of their saved queued/running/indexed/failed/blocked state. Recorded state does not establish current activity or usable results. Folder exclusions yield lexical coverage candidates, with exact component-boundary checks. Saved owners and current display names are kept when available; removed workspaces are not assigned a replacement owner. No recorded path or model policy is opened as a source/model file.

Every validated row, including unrelated jobs/exclusions, affects the two-pass fingerprint. Optional column presence, store availability, changed diagnostics/state/version/policy and record removals remain distinguishable. Job IDs in responses are digests of the saved owner/root/path/service key, not media hashes. Exclusion IDs retain the saved folder path for display. These are policy/reference observations, never file-access grants.

## Bounds and failure behavior

AI metadata rows are capped at 16 KiB before their strings are returned to Rust. Owners, model-policy strings, diagnostics and source versions have smaller field limits. Rows share the existing 1000-record, 8 MiB encoded-metadata and 256-reference budgets with all other inventoried formats. Large AI queues can therefore require deeper review even for a small selection. Duplicate natural keys, invalid paths/lengths/times, unknown services/states, malformed types and oversized records fail without partial success or repair.

Checks remain cooperative between rows/candidates and cannot impose physical-drive/SQLite latency guarantees. The two databases' read transactions are not a cross-store execution lock. A changed background queue between passes invalidates the review; changes after the observation and background/native actors remain outside a future-safety claim. Cleanup stays read-only and incomplete.

## Current-renderer work observation

The AI hook now tracks the complete configuration intent: immediate pause request and already queued preference saves, then configuration and its refresh when the scope remains active. Both initial prerequisites are awaited even if one fails, so an outstanding sibling request stays observed after unmount. A failed pause or preference save prevents configuration. Scope changes suppress stale follow-up calls; the already issued native request retains its original arguments and stays tracked until it exits.

Explicit exclusion and retry actions are similarly tracked through their native request and active-scope refresh. Their late completions cannot refresh a replacement scope. Ordinary report polling remains untracked as mutation work, so an unchanged poll does not continually invalidate cleanup. This does not serialize or stop background inference, account for every native worker lifetime, or resolve other windows/processes.

`openphoto.ai.optin` and `openphoto.ai.device` join the cleanup setting stability/failure keys and native saved-metadata fingerprint. Pending writes are awaited without retry; failures block before reservation. These preferences describe saved intent, not actual running state or authorization. Native values are bounded; the enable preference uses its existing boolean-string format and the device remains an opaque bounded label.

## Presentation and remaining gates

The existing candidate list distinguishes saved AI work from saved AI folder exclusions. It shows saved owners/folders and explicit queue/policy caveats. The frontend rejects invented revisions/history/media-snapshot claims, malformed work-key digests and unsafe exclusion paths. Changed/unavailable/unverified originals may still show lexical metadata candidates. No new AI action, inference UI, dependency, animation or cleanup execution control is added.

Complete cached-result/state-owner inventory, physical/unselected aliases, historical locations, pairing/sidecar ownership and a defensible execution policy remain unresolved. Recycling, undo, destructive cleanup and automatic restart recovery remain disabled. Installer, installed/physical-input and drive acceptance gates remain deferred near V1 without being relaxed.

## Verification

The full native suite passed 723 cases (9 ignored), including 99 focused cleanup-impact checks and a separate read-only adapter check. Eleven new native cases cover all supported service/state combinations, folder policy boundaries, every saved field's freshness, missing/legacy/partial stores, duplicates/oversized metadata, shared bounds, diagnostic privacy, preferences and cancellation. A file-backed adapter fixture proves missing stores are not created, a legacy schema is not migrated, first-pass store bytes stay unchanged and a second connection detects a later job-state change.

The full frontend suite passed 722 tests across 86 files, including 31 new cases; 208 focused cases passed. Fixtures cover metadata/status/ownership contracts, invalid evidence, AI preference writes, pending configuration/exclusion/retry after unmount, failed prerequisites with outstanding siblings, and passive polling staying outside mutation tracking. TypeScript, production build, warnings-denied Clippy, combined `private-vault,phase-j-preview` compilation and formatting (including the included observation test file) passed. The build retains the existing large-chunk advisory.

Mocked light/dark/narrow layouts passed without horizontal overflow and exercised both new candidate kinds. The fixture waits for tracked startup work to settle and uses its established dispatched-click method; a raw pointer attempt did not deliver the review action, so this does not establish installed mouse/keyboard acceptance. Installed/physical acceptance remains deferred. All 68 recorded original mixed-worktree hashes match; no old large C: output directory was recreated.

All native filesystem tests use disposable synthetic fixtures. Generated build/cache/native-temp/browser-profile output uses `D:/ChatGPT Files/Open Photo Generated Files/2026-11-09`, reusing the existing cache root. Prior unavailable F: output is untouched; original media/XMP and existing worktrees are preserved.

No push, PR, new remote CI, merge or release is part of this checkpoint. Last read-only remote inspection at 0.56.104 found intentionally unmerged drafts [#122](https://github.com/MieleMadness/Open-Photo/pull/122) (7b9fa55; successful full #1437), [#123](https://github.com/MieleMadness/Open-Photo/pull/123) (c4b1860; successful full #1439) and [#124](https://github.com/MieleMadness/Open-Photo/pull/124) (ede53f1; successful fast #1440, installer skipped). Those older heads do not validate this stack. Existing design guidance/styles are retained. The master-system PDF remains unavailable in current workspace/attachments and has not been consulted.

Next: remaining cached-result/metadata owners and alias/recovery coverage, then ownership policy and integration/release acceptance gates before any destructive implementation.
