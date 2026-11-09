# Local transition-content inventory — 0.56.102

## Branch and purpose

`feature/cleanup-transition-inventory-0.56.102` starts at `f72e9240df33cb54e1df1897e2514d773c1b2ef3`, in the existing `cleanup-review-source` checkout. Earlier local branches, other worktrees and the original mixed implementation remain preserved. This continues the local stage-2 read-only inventory stack; no publication or baseline merge is implied.

Transition proposals retain immutable source JSON and content fingerprints, but not independent historical folder bindings. This increment therefore reports **content candidates**, without silently assigning current project/workspace bindings to old snapshots. It does not complete historical path/physical-identity coverage or permit source deletion.

## Native admission and matching

The existing native review first admits each saved library row and verifies source content under the current 20-item/256 MiB budget. Only `current` results with matching native root/path ownership supply a parsed `source-v1` byte-count/SHA-256 identity. Changed, unavailable, unverified, stale-selection and unsupported-fingerprint results supply no content identity; renderer-provided version text alone cannot manufacture a match.

The transition scanner matches those identities against validated base-document media/audio asset byte counts and SHA-256. It does not open a candidate source path, use current bindings, relink a source or grant access. Equal-content copies can all be candidates. A file whose bytes changed since an old snapshot may have path usage that content matching cannot find, so no match never means unused. Noncurrent originals and unresolved historical paths remain explicit limitations.

Every matching immutable base is a separate retained source-snapshot candidate. Revisions are labeled current only when the stored head points to that exact validated revision. Other revisions use a neutral saved-revision label, including revisions with no head; missing current status is disclosed rather than invented. These labels describe stored pointers, not the live editor, active rendering or current authorization.

## Integrity, snapshots and bounds

Read-only inspection reuses the existing native transition schema, record and timing validators. It never calls storage initialization in production. A test-only fixture entry point creates the authoritative schema solely in disposable test stores.

Base JSON SHA-256 must match its immutable key, parsed document/project identity must agree, each revision must refer to a verified base and supported record version, and its edges must pass the existing timing rules. Current heads pointing to missing revisions, missing referenced bases, corrupt/unsupported data, partial schemas and exceeded budgets fail the whole review without partial success. Unreferenced retained bases remain inspectable candidates; revisions with no current head are preserved and explicitly unresolved.

All base/head/revision rows, including nonmatching rows, enter the existing length-delimited scanned-record fingerprint. The second fresh inventory pass must agree with the first. Transition rows share the existing per-pass 1000-record, 8 MiB accepted payload and 256-candidate limits with workspace, collection, legacy and history scans; heads count as records. Per-row extraction remains bounded, and native project/transition document limits remain in force. SQLite internal reads are not an exact disk-I/O/time bound. Parsed bases and their selected-item match masks are cached only for the bounded pass to avoid repeatedly parsing the same base for each revision.

Cancellation checkpoints cover schema admission, stored rows, asset comparisons and final delivery. Single-worker ownership and source-read budgets are unchanged. An OS/SQLite call already in progress must return before cooperative cancellation can be observed.

## Frontend contract

Transition references carry the immutable **source-document** hash as `source_snapshot`, distinct from the original media-content hash used for matching. It identifies the retained JSON snapshot and is not an access token or file identity. Existing reference kinds serialize a null snapshot field. The frontend rejects invalid/missing snapshot hashes, invalid revision claims and transition matches associated with noncurrent originals. It retains exact selected-item checks and `complete: false`.

The dialog labels source snapshots, current transition drafts and saved revisions, with “verified content match; original folder unrecorded.” It does not expose internal hashes as a user decision or invent dates/locations. Candidate and zero-count warnings remain explicit.

## Verification and handoff

Native fixtures cover content matches across renamed/equal-content copies, current/saved/orphan pointer status, wrong/noncurrent fingerprints, tampered bases, missing referenced records, partial schemas, invalid records/edges, scanned-head changes, shared count/size budgets, cancellation and unchanged stores. A native source-review regression proves a forged renderer fingerprint or noncurrent result cannot produce a verified content identity. Existing media/XMP/index preservation tests remain required.

Frontend regressions cover the three transition labels, unresolved folders, snapshot hash/revision validation and rejection of content claims for changed/unavailable/unverified originals. Synthetic light/dark/narrow rendered fixtures use mocked commands and dispatched click/Escape events, including expanded references and close/cancel/reopen. They do not establish installed, physical-input, screen-reader, hardware or real-drive acceptance.

Observed local results: **464 frontend tests passed across 79 files**, including **52 focused review/App cases**. **559 native tests passed, with 9 opt-in/child modes ignored**. The new coverage includes **10 transition-inventory cases** and the native source-admission regression; that admission case was rechecked after a test-only Clippy simplification. TypeScript, production build, warnings-denied Clippy, Rust formatting and combined `private-vault,phase-j-preview` compilation passed. Synthetic light/dark 1220×780 and dark 800×580 expanded-reference, zero-count and close/cancel/reopen checks passed without horizontal overflow. All 68 pre-existing mixed-worktree files retained their hashes.

Observed final totals, commit and evidence are recorded outside the checkout in `../audit-output/cleanup-transition-handoff.json` relative to its root. Logs are `../audit-output/cleanup-transition-*`; screenshots/results are `../design-verification/cleanup-transition-*`. Version/workflow naming is synchronized to 0.56.102; the existing production-build chunk advisory remains.

## Remaining gates

Inventory stays incomplete. Resolve historical source locations and changed earlier content, unsaved editor/organizational state, physical/link/short-name/non-ASCII-case aliases, complete Live-image pairing and companion/sidecar ownership before considering execution receipts. Do not treat matched copied bytes or an immutable project hash as physical file identity or permission to recycle.

No recycle/restore endpoint, migration, source write, push, PR mutation, remote CI, baseline merge, installer or live application testing is included. Earlier candidate CI remains historical evidence and does not validate this local head. Existing default release gates and deferred pre-V1 security, installed/hands-on/drive and signed-upgrade acceptance are unchanged. The master-PDF availability gap remains recorded in the earlier checkpoint.
