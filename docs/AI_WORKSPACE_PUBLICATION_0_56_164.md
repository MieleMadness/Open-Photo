# Workspace checks at AI publication in local 0.56.164

This checkpoint covers direct and manual photo-cache writes and People grouping in roadmap item 7. The intermediate video staging safeguard was verified separately. [Video staging verification](VIDEO_AI_STAGE_FENCE_0_56_163.md)

Direct Semantic indexing records an in-memory policy revision before waiting for inference admission and validates the saved workspace and source after admission. Direct and manual image units capture a policy revision when the active workspace, opt-in, root and source paths are checked. They prepare their existing source-verified cache transactions, then commit only while that revision is current. A busy or changed policy rejects the write and the prepared transaction rolls back. Workspace, opt-in and folder exclusion updates serialize with the final commit in the app process.

The People view waits for the workspace and AI settings to persist, then supplies its workspace ID. The native grouping command verifies that ID and its requested roots against the saved active workspace. It reads eligible cache rows and stages identity links within one SQLite transaction. The policy revision is checked at commit. The existing reviewed names, identity links, clustering threshold and explicit rename flow are preserved.

The workspace revision covers in-process policy changes. SQLite and the existing source identity checks continue to protect their respective transactions and source references. Batch cancellation keeps its established boundary between admitted image units.

## Local verification

The final native suite passed **916 tests**, with 19 optional tests ignored. It covered queue admission, policy rollback on busy or changed revisions, shared-root workspace checks and grouping with an existing reviewed identity. All-targets Clippy with warnings denied and Rust formatting passed.

The focused People, Library lifecycle and cleanup frontend run passed **100 tests**. The 55 cleanup tests passed again after updating the workspace-ID fixture, and TypeScript `--noEmit` passed on the final source. All 68 original mixed-worktree file hashes matched the preservation manifest. Verification was local.
