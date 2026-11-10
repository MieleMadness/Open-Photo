# Local image-search cache inventory — 0.56.128

Branch `feature/cleanup-image-cache-inventory-0.56.128` stacks on `1e2237e73b4cfee9c145e0ab7df413e3529720e6`. Existing worktrees and the dependent local stack remain preserved.

## Existing cache observation

The cleanup command opens optional `ai-embeddings.sqlite` using the existing read-only adapter for each metadata pass. It never calls the AI cache initializer, creates/migrates a database, loads a model, runs inference or opens a recorded media path. An unavailable store and each missing table remain separately fingerprinted/disclosed. Unsupported present schemas and malformed rows refuse the review without partial success or repair.

The scan inventories `semantic_embeddings`, `ai_source_versions` and `ai_staged_versions`. Each valid selected-path match yields a separate library-wide saved-cache candidate. Source-version ledgers are independent records shared by image/video cache publication and staging; they do not establish a corresponding embedding, usable result, active worker, workspace owner or match with the currently observed original. Saved source versions and model policies remain bounded opaque metadata. The scanner does not compare them with current source identities or resolve aliases.

All validated rows, including unrelated paths, affect the fingerprint. This covers table/store availability, record additions/removals, saved paths, model metadata, timestamps, dimensions, vector bytes and source-version values. Candidate IDs digest the table/root/path key, not media or embedding content. Vectors, model keys and source-version values stay out of candidate responses and logs. The existing native source observations remain held and receive their final recheck.

## Bounds, presentation and limits

Rows are capped at 16 KiB in SQL before returning their fields to Rust. Current image embeddings use 512 dimensions and a 2048-byte BLOB; unsupported layouts refuse review rather than being interpreted or repaired. Model keys are bounded to 1024 bytes and source-version labels to 256 bytes. Natural-key duplicates, invalid paths/types/timestamps and paths outside their saved root fail. Raw vector bytes and encoded metadata share the existing 8 MiB fingerprint budget, 1000-record limit and 256-candidate ceiling across all stores. A large cache can therefore require deeper review even for one selected file.

Cancellation remains cooperative between rows, fingerprint records and candidate comparisons; it cannot interrupt an OS/SQLite call or guarantee drive latency. Per-store read transactions and two endpoint snapshots do not form a cross-store execution lock. Changes reverted between observations, later mutations, background inference and other processes remain outside a future-safety claim.

The existing candidate list shows cache rows with a library-wide cache/result/ownership caveat and no fabricated workspace label. The frontend requires a bounded key digest and null workspace, revision, history and source-snapshot fields. Lexical candidates may accompany changed/unavailable/unverified originals. Existing design guidance and list styles are retained; no animation, action or execution control is added.

Video frame results and frame staging (even though stored in the same database), OCR, face/person stores, remaining metadata owners, historical locations, unselected physical aliases, companion ownership and a defensible execution policy remain outstanding. Recycling, undo, destructive cleanup and automatic restart recovery remain disabled. Installer and installed/physical-input acceptance remain deferred near V1 without relaxing release gates.

## Verification and publication

The full native suite passed 733 cases (9 ignored), including 108 focused cleanup-impact cases. Ten new native checks cover cache/ledger metadata, privacy, all saved field and payload changes, missing/legacy/unsupported stores, invalid types/paths/duplicates/oversized rows, shared budgets, cancellation and a file-backed read-only adapter. That adapter proves a missing database is not created, legacy tables are not migrated, cache bytes stay unchanged after observation, SQL writes are refused and a fresh connection detects changed embedding bytes.

All 176 frontend cleanup-review cases passed, including 13 new cases for the three cache row labels, all four source statuses, absent workspace ownership and invalid evidence fields. TypeScript, warnings-denied Clippy across all targets, combined `private-vault,phase-j-preview` compilation, cargo formatting and explicit formatting of the included observation test file passed. The production frontend build passed; the existing large-chunk advisory remains. No broad frontend rerun was needed for the focused validator/list change. Mocked light/dark/narrow layout checks passed without horizontal overflow; the saved-cache row screenshot was inspected. This uses dispatched fixture input and is not installed or physical-input acceptance. All 68 recorded original mixed-worktree hashes match. No old large C: output directory was recreated. Native filesystem fixtures are disposable synthetic data; user media/XMP are not test inputs. Generated native/build/cache/temp output uses `D:/ChatGPT Files/Open Photo Generated Files/2026-11-09`; the existing cache root is reused. Prior unavailable F: output is untouched.

No push, PR, new remote CI, merge or release is part of this checkpoint. Last read-only remote inspection remains 0.56.104: intentionally unmerged drafts [#122](https://github.com/MieleMadness/Open-Photo/pull/122) (`7b9fa55`; full CI #1437 succeeded), [#123](https://github.com/MieleMadness/Open-Photo/pull/123) (`c4b1860`; full #1439 succeeded) and [#124](https://github.com/MieleMadness/Open-Photo/pull/124) (`ede53f1`; fast #1440 succeeded, installer skipped). Those older heads do not validate this local stack. The master-system PDF remains unavailable in current workspace/attachments and has not been consulted.

Next: video-frame/staging and remaining cached-result stores, then physical alias/recovery coverage and ownership policy before any destructive implementation.
