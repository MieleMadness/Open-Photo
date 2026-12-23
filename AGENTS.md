# Open-Photo Development Instructions

These instructions apply to all work in this repository.

1. Review the relevant existing code and architecture before making changes.
2. Implement complete solutions rather than temporary workarounds.
3. Maintain compatibility with existing photo, AI, and video functionality.
4. Run all relevant tests, linting, and build checks before committing.
5. Fix identified test and compilation failures before pushing.
6. Increment the patch version for each release update and keep workflow naming aligned with the version.
7. Update README.md and CHANGELOG.md when functionality changes.
8. After pushing, check GitHub Actions and inspect any failed jobs.
9. If a workflow fails, identify its root cause, implement a fix, and verify again.
10. Report what changed, what tests passed, what remains incomplete, and the GitHub Actions status. Never claim success without verification.

## Parallel development and verification

11. Start independent work from the latest verified integration commit recorded in #158 and the local handoff. Check the exact SHA before branching. Use separate worktrees and agree on file ownership. Keep changes local until publication is authorized. Limit independent draft PRs to roughly three.
12. Prefer nonoverlapping file ownership. Stack a PR on another only when it requires that parent's unmerged API or schema; document the dependency. Recreate/test a clean integration branch on the **latest** development baseline before merging related changes.
13. Distinguish local tests, fast GitHub CI (frontend + native), full installer validation (`full-windows-ci`), and installed-Windows hands-on QA. Never describe fast-only green as proof of installer or UI acceptance.
14. Track failures by PR, exact head SHA and first failing step. A red CI run blocks merging **that PR**, not starting a separate independent task. Fix CI failures on the owning branch at the next engineering checkpoint; canceled/superseded runs are not failures. No unverified feature may be shipped.
15. Release and integration gates remain strict: run all relevant local checks before pushing, obtain exact-head green CI before merging, and full Windows packaging/acceptance before releasing the integrated commit. Never modify source media, bypass source verification, or drop no-overwrite export guarantees to make a test pass.
16. When handing off work, report a compact queue of PR links, status, dependencies, blocking test failures, and next actions. See `docs/PARALLEL_AI_DEVELOPMENT.md` for the detailed process. GitHub CI runs asynchronously, but a chat session does not automatically resume coding after it ends.

## Roadmap and project tracking

17. Where each kind of record lives:
    - **Development tracker:** the GitHub Project [Open Photo Roadmap](https://github.com/users/MieleMadness/projects/2) is authoritative for status and priority. Issue [#158](https://github.com/MieleMadness/Open-Photo/issues/158) is the master index. Each numbered milestone, Ancestry batch and backlog item has its own issue and card.
    - **Requirements and acceptance criteria:** the individual GitHub issues.
    - **Durable project knowledge and business documentation:** Google Drive and the AI Brain.
    - **Engineering evidence:** the [numbered checklist](docs/ROADMAP_EXECUTION_CHECKLIST.md), the [execution pipeline](docs/PROJECT_EXECUTION_PIPELINE.md) and the other `docs/` reports. They keep checkpoint results, test evidence and detailed gate references.

    SuperStack is inaccessible and retired; project execution must not depend on it. Do not create or update SuperStack cards. Keep existing SuperStack pipeline and card references in older documents as historical recovery evidence; do not delete them.
18. Before starting work, read #158 and the issue being worked on. Then confirm the card's status against the current local checkout and branch. Keep the issue, its card and the repository docs in agreement. If they disagree, fix the record; do not pick one silently.
19. Board columns mean:
    - **Backlog:** accepted but not scheduled, such as independent UX work and deferred video or creator tools.
    - **Ready:** prerequisites met.
    - **In Progress:** active local work.
    - **Testing / Review:** verification or owner review pending.
    - **Blocked:** an unfinished prerequisite.
    - **On Hold:** deliberately held, such as near-V1 installed and release acceptance (items 17–20) and security-gated F8.
    - **Done:** verified only. Prototype or candidate work is never Done.

    Card order within a column is priority. Keep the numbered sequence 09→20 ahead of Ancestry F1→F8, then UX, then creator tools.
20. At each verified checkpoint:
    - Update the issue checklist, or add a comment, with the exact commit, tests, decisions, dependencies and blockers.
    - Move the card to match. When an item's prerequisite completes, move its dependents from Blocked to Ready.
    - Do not close an unfinished issue, and do not move a card to Done on prototype results alone.
    - Board updates do not authorize a push, PR, CI run or release.
21. Board automation is limited on purpose:
    - New items go to Backlog.
    - Closing an item moves it to Done.
    - Reopening an item, linking a PR or merging a PR changes nothing.
    - Auto-close is disabled.
    - Auto-add takes issues from this repository only.

    A merged PR does not show that a feature passed final acceptance. Move cards by hand from verified evidence. Do not add a separate Priority field; card order is priority.

## Local builds and agent coordination

- The December 23 source checkpoint is Open-Photo 0.56.166 at `96f5b28` on `codex/content-editing-1213`, paired with Offline `a48606b` for #128. Confirm newer handoffs before branching. A published snapshot can have a different commit ID. Compare tree IDs when reconciling it.
- Codex integrates and packages. Claude uses a dedicated worktree, commits only assigned paths and returns the commit, test evidence and remaining risks. Coordinate any changes to version files, shared entry points, lockfiles and benchmark timing. Use disposable test data. Routine development requires no server or backup access.
- For the managed Windows workspace, follow [the build procedure](docs/PARALLEL_AI_DEVELOPMENT.md#shared-windows-builds). Use one shared Cargo target, disable incremental compilation and serialize native work. Stop at 20 GiB. Keep the newest successful installer and one rollback. Preserve evidence, original media and databases.
