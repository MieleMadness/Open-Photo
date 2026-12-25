# Family Tree native storage checkpoint

December 5, 2026. Branch `feature/family-tree-native-foundation` starts from the 0.56.166 handoff at `baa952c089147b011c489213bbe79355d10a1ec6`. The documented native patch, F1–F8 reference files and UI images were absent from the supplied attachments, searched local download and development folders, and connected Drive results. The implementation here is independently authored from the [Family Tree product roadmap](https://docs.google.com/document/d/1VYE-pQoulMvb89KPK-XAskW6IZyxeJrk-Y3VrNNfFZE/edit) and the existing Rust/SQLite patterns. The cited patch checksum, 304 prototype checks, and 23 prior browser checks could not be reproduced.

- A dedicated SQLite schema stores workspace ownership, datasets, and people. Random IDs are independent of files and AI face groups. A composite person key is scoped to its dataset.
- Setup accepts an empty database and rejects unrecognized or future versions. A transactional migration adds the archive state and checks integrity and foreign keys before committing. Fixture migration preserves existing IDs and records across a cold reopen.
- Authorization resolves the active workspace from native saved settings and checks that the workspace still exists. The database is bound to that workspace. The existing process policy generation and a final workspace read fence publication while settings writes are serialized in the same process.
- The test-only module keeps storage off normal application entry points. Production storage-path ownership, backup and restore, cross-process authorization, and command delivery fencing remain F1 gates. F2 relationship history and F3 UI are queued behind them.
- The ordinary schema has no structured medical data or health existence indicators. F8 keeps its own review and installed-Windows acceptance gates before activation. A production encryption or portable recovery format remains undecided.

The focused Windows run passed four native tests. It covers cold reopen with preserved genealogy identities, rollback when integrity validation finds an orphan, refusal of foreign and future databases, and a pending write discarded across a workspace switch. Rust formatting and all-target Clippy with warnings denied passed. These are synthetic native checks against the complete Open-Photo crate.

## December 5, 2026 — independent settings connections

The active workspace and the SQLite settings data version are observed through one native connection. At publication, the code reserves the settings writer slot, rechecks the active workspace and version, and holds the reservation through the genealogy commit. A separate settings connection that changes away from the workspace and then back still invalidates the old operation. Unrelated external settings commits also conservatively require a fresh attempt. A busy settings writer prevents a pending genealogy write from being published.

The six native tests include a two-connection fixture for the round-trip workspace switch and a competing writer, plus refusal of future schemas and writes with foreign keys disabled. Formatting and all-target Clippy with warnings denied passed. Production path ownership, recovery and backup, command delivery, and installed multi-instance acceptance remain open. The module is still test-gated.

## December 5, 2026 — verified snapshots and restore to a new file

The test-gated snapshot path admits the current saved workspace and verifies the SQLite application ID, schema version, exact genealogy schema, owner, integrity, and foreign keys. It writes a consistent SQLite copy into an owned staging file, syncs and closes it, then reopens it read-only for verification. Publication uses the existing no-overwrite output writer inside the native workspace fence. Restore accepts a snapshot belonging to that saved workspace and publishes to a fresh path. [SQLite snapshot behavior](https://sqlite.org/lang_vacuum.html)

The snapshot uses plaintext SQLite for ordinary genealogy records. F8 medical records require a separate authenticated encrypted format. Production path ownership, portable workspace remapping, command delivery, and installed crash recovery remain separate gates.

Nine native Family Tree tests and two shared output safety tests passed. The snapshot tests cover Unicode filenames, stable restored IDs, preservation of existing destinations, malformed files, wrong workspaces, extra schema objects, and committed WAL rows with a competing uncommitted write. Formatting and all-target Clippy with warnings denied passed.

## December 5, 2026 — schema verification across storage entry points

On `feature/family-tree-snapshot` at base `080193340`, migration and record writes now use the same exact schema check as snapshots. The SQLite application ID and version identify the expected schema. The check compares the stored DDL and rejects unknown views, triggers, tables, and indexes. Migration disables SQLite trusted schema and checks version 1 before changing it. The new regression covers refusal of an older store with an unexpected view and refusal of writes to a current store after an unexpected trigger was added. All ten focused native Family Tree tests passed on Windows.

Formatting, all-target Clippy with warnings denied, and `git diff --check` passed. The broader native run in the sandbox had 880 passed, 49 failed, and 21 ignored. All 49 Windows filesystem cases passed in a targeted rerun with normal process permissions and disposable fixtures. The preview disk-cache identity case stayed filtered to avoid using the shared application cache. This is native synthetic verification. Production path ownership, command delivery fencing, and installed crash recovery remain open.

## December 12, 2026 — migration and competing restores

[Issue #138](https://github.com/MieleMadness/Open-Photo/issues/138) remains in progress. The active branch is `feature/family-tree-snapshot`. It contains the foundation at `a4a93ee9f`, the settings check at `f78c3d96a`, snapshots at `080193340` and schema verification at `57fa27fe3`. All four descend from `baa952c08`. No historical patch was reapplied. The separate milestone 9 checkout remains independent.

Three additional tests failed on the previous code while all ten earlier tests passed. SQLite retains line endings in stored table definitions. The comparison now normalizes CRLF to LF and still requires the expected definitions, owner, keys and schema version. Tests migrate version 1 stores from both formats, write a person and revalidate the schema.

A portable restore requires a standalone SQLite snapshot. Refuse a write-ahead log database as restore input, filenames reserved for SQLite recovery and paths beside an existing `-wal`, `-shm` or `-journal` file. Preserve those files. Live databases can still be backed up through their existing connection, including committed WAL rows. The staged database is verified before publication. The destination is checked again while the settings writer reservation is held, and the final file operation refuses replacement.

A second native test process published a newer snapshot, created a journal at a different pending destination and changed workspaces away and back. The older requests stopped. The newer snapshot kept its bytes and person ID, the journal remained in place and a fresh restore succeeded. These checks cover cooperating app processes. They cannot reserve arbitrary filesystem paths against unrelated writers.

All 16 focused native tests passed on Windows, including the helper used by the two-process test. Rust formatting and all-target Clippy with warnings denied passed. The module remains test-only. Ordinary genealogy snapshots are plaintext. No medical fields, AI identifiers, source media or personal library data were used. Production storage ownership, command delivery, installed multi-instance and crash recovery checks, and any portable remapping or encryption decision remain open.

## December 23, 2026 — live storage ownership and request fencing

Branch `claude/138-family-tree-storage` merges `feature/family-tree-snapshot` at `2bb505d68` into the shared baseline at `d4ddebc`. The new `store.rs` owns the live databases. The module is still compiled for tests only.

- **Location.** Each saved workspace has one database under `%LOCALAPPDATA%\Open-Photo\family-tree-v1`. The filename is the SHA-256 of the workspace ID, so an ID can never select another path. Linked folders and linked database files are refused.
- **Creation.** Looking for a tree creates nothing. Starting one builds the complete database first and publishes it without overwrite, so an interrupted start cannot leave a partial tree. If two app windows start a tree together, both use the one that was published.
- **Requests.** Every operation names the workspace it was issued for. A request queued before a workspace switch is refused instead of writing to the newly active tree. Reads are checked again before their answer is returned, and each answer carries its workspace ID so a view can drop a late reply. Reads cannot modify the database.
- **Recovery.** SQLite rolls back an interrupted write when the tree is next opened. If recovery files remain without their database, the app stops and keeps them. Newer, unreadable and unrelated files are also kept.
- **Restore.** A verified snapshot can fill a workspace that has no tree. It never replaces an existing tree.

The tests use disposable folders and separate processes. One process is aborted after its uncommitted changes reach the database file, and the next open restores the earlier records. Two other processes create the same tree and add ten records each without losing any. Removing the workspace check, the reply check or the orphaned-file check makes the matching test fail.

Before activation:

- Add Tauri commands that pass the workspace ID from the view, and drop replies for another workspace in the frontend.
- Add `family-tree-v1` to the uninstaller's explicit data removal. The current hook lists known databases by name.
- Decide what happens to a tree when its workspace is deleted. The file is currently kept.
- Test two installed app windows and an interrupted write in the packaged app.

## December 23, 2026 — command delivery and late replies

The same branch adds the step between a view and `store.rs`: six native commands in `commands.rs` and a typed client in `src/familyTree/client.ts`. **The commands are not registered.** Nothing in the app calls the client, and the native module is still compiled for tests only.

- **Commands.** They check for a tree, start one, add a dataset or a person, save a snapshot and restore one. The view supplies the workspace ID. The work runs on a blocking worker, which opens the saved settings when it starts so that a queued request is checked against the workspace selected at that time. Every answer and every failure repeats the requested workspace ID.
- **Errors.** Each failure has a stable code and a fixed sentence. Separate codes cover a changed workspace, no tree yet, a newer database, an unreadable database, leftover recovery files and a busy database. Error text from SQLite, Windows and shared helpers is discarded because it can contain a full local path. Snapshot replies do not repeat the chosen path.
- **Late replies.** A view opens one client session for the workspace it is showing. Closing the session or selecting another workspace ends it permanently, so switching away and back cannot revive an older reply. The client drops late answers and late errors alike. An older status cannot replace a newer answer, while each write still reports to its own caller.
- **Saved selection.** The client waits for the workspace selection to be saved before it sends a request, and does not send one that went stale during that wait.

Any settings change saved during a request, not only a workspace switch, still refuses that request with the changed-workspace code. Nothing is written and the person can try again. A dropped reply does not undo a write that finished before the switch.

Before activation:

- Register the commands in `lib.rs` and compile the module outside tests.
- Add `family-tree-v1` to the uninstaller's explicit data removal.
- Decide what happens to a tree when its workspace is deleted. The file is currently kept.
- Test two installed app windows and an interrupted write in the packaged app.

No command lists datasets or people yet. Reading records for display belongs with profiles in F2.

On December 24 all 34 focused native tests passed on Windows, seven of them new. Warnings-denied all-target Clippy, the format check on these files and TypeScript also passed. The 14 new client tests passed. Removing any one of seven client checks, including the away-and-back, ordering and workspace label checks, makes at least one test fail. The full native suite was not rerun.

## December 25, 2026 — profiles, relationships and evidence (F2)

Branch `claude/139-family-profiles` starts from `codex/roadmap-integration-1224` at `1877b05`. It moves the schema to version 3 and adds `profiles.rs`, `date.rs` and `profiles.sql`, commands and typed records for the client. **The module is still compiled for tests only and no command is registered.**

- **Records.** A person has a preferred name, a biography, other names and facts such as birth, residence or occupation. Names, facts and relationships each carry a certainty and can cite sources. Archive replaces deletion, and archived records can be restored.
- **Dates.** A date is a year, a year and month, or a full day. It can be exact, about, before, after or between two dates. An impossible day, or an end that is certainly before its start, is refused. Dates follow the Gregorian calendar, so a Julian leap day such as 29 February 1700 belongs in the detail text.
- **Relationships.** Parents are biological, adoptive, guardian or step. Marriages and partnerships are separate records for each period, with the way they ended. Biological and adoptive links may not form a loop. Guardian and step links are not lines of descent, because a grown child can become a parent's guardian.
- **Datasets.** Every reference includes the dataset, and the database itself refuses a link into another family.
- **Edits.** Each edit names the revision it was made from. An older view gets the new `record_changed` code and nothing is saved.
- **Merging duplicates.** A merge is one row and moves nothing, as with People. Both people's names, biographies, facts, links and sources appear in one profile, each still marked with its original person. Undo removes the row and keeps later corrections. A merge is refused between relatives or if it would create a loop. If the kept person was merged later, that merge must be undone first.

Decisions for review:

- Two merged people can each have a link to the same parent. Both stay, because each has its own evidence. The tree view needs to draw them as one line.
- A person can have more than two biological parents recorded, because sources can disagree.
- A snapshot saved by a version 2 test build is refused by restore. Live version 2 databases migrate. No released app has created either.
- **For F4:** there are no links to photos or AI people yet, so there is nothing to block during a merge. When links are added, save the original person ID and never move a link during a merge.

## December 25, 2026 — tree view and profile page (F3)

`src/familyTree/` now holds a page that starts a tree, adds families and people, edits every record from F2, and draws the tree. **Nothing in the app opens it yet.** It becomes reachable when the native commands are registered and a sidebar entry is added.

- **Graph.** `family_tree_graph` returns current people and links only. Merged people appear once and repeated links are combined. Where sources disagree, the card shows the best supported birth and death date.
- **Layout.** Ancestors stand above the chosen person and descendants below, with partners beside them. Every branch has its own columns, so cards cannot overlap. Someone reached by two lines is expanded once and marked at the other place. The drawing stops at 600 cards and marks people who have more relatives.
- **View.** One to eight generations, a biological-only filter, zoom, fit and return to the chosen person. Drag or scroll to move. The arrow keys follow relatives through one Tab stop. Colors use the existing light, dark and accent tokens.
- **Page.** A refused save keeps the form and what was typed. Removed records, archived people and merges can be restored from the page. Cards show initials, because portraits need the photo links of F4.
- **Shared form.** `TaskForm` in `Ui.tsx` gained optional multi-line fields, hints and length limits. Existing forms are unchanged.

Before activation, in addition to the F1 list: add the sidebar entry behind an optional setting, and check it with a screen reader and in the installed app after a restart.

## December 25, 2026 — how two people are related (first part of F7)

`src/familyTree/kinship.ts` works out the relationship from the recorded links, and the profile page shows it in sentences.

- **Covered:** direct lines, siblings, aunts and uncles, cousins with removals, partners, and relatives through one partner. Every separate line is listed when families meet more than once.
- **Descent only.** Biological and adoptive links count, and adoption is named. Guardians and step-parents do not count as descent.
- **Missing parents.** With one shared parent and another parent not recorded, the answer is "sibling or half-sibling".
- **Limits.** The search stops at 20,000 lines, 60 generations or 12 answers, and says that there may be more.

Not covered yet: the certainty of each link, geography and printable charts.

## December 25, 2026 — linked photos and videos (first part of F4)

Schema version 4 adds `photo_links`. `photos.rs` makes and reads the links, and `FamilyPhotos.tsx` shows them in a profile.

- **What a link keeps.** The exact person it was made for, the workspace folder, the path inside it and the content version. Nothing is copied, and originals are only read. A person can have many files, and a file can belong to many people.
- **Only by choice.** A link is made when someone picks a file. Nothing is suggested, and faces are not used. No relationship is ever inferred from a photo.
- **What can be linked.** Supported media inside a folder of this workspace. Private vault storage, excluded folders and other places are refused.
- **When a file no longer matches.** The link says whether the file changed, is missing, is in an excluded folder, or belongs to a folder that left the workspace. It stays as it was. Only choosing or confirming the file again accepts new content.
- **Limits of the check.** The list compares size and exact time, so it stays quick. The full content check happens when a preview is made, which passes the confirmed version.
- **Merges.** Links do not move. The kept profile shows them with the name they were made for, and undoing the merge returns them.
- **Snapshots** carry the links. On another computer they show as unresolved until the same folder is in the workspace.

The later parts of F4 are described below.

## December 25, 2026 — family in numbers (second part of F7)

`src/familyTree/statistics.ts` counts people, couples, generations, children per parent and ages at death from the tree graph. Merged people count once. Ages use exact or "about" dates only, and the page says how many people were left out. Nothing here describes health or causes of death.

## December 25, 2026 — events and timelines (F5)

Schema version 5 adds events with participants, sources and photos. `events.rs` reads one event or a timeline, and `FamilyTimeline.tsx` shows both.

- **Events.** A story, celebration, journey, milestone or other moment, with a title, partial dates, a place, text and a certainty. Births, homes, migration and marriages stay facts and partnerships, so nothing is recorded twice.
- **People.** An event always has at least one participant. Everyone must belong to the same family. A merge moves nothing, and the timeline names each shown person once.
- **Timeline.** Events, facts and partnerships together, earliest first, for one person or the whole family. Entries without a date come last. A date such as "before 1890" is placed at that year.
- **Photos.** An event has its own links, with the same checks as links to a person. A photo of an event is not counted as a photo of its participants.
- **Privacy.** There are no medical event types. The form warns that the text is stored and copied into snapshots without encryption.

Not covered yet: suggesting a date or place from photo details, and a privacy review before an export, which belongs with F6.

## December 25, 2026 — GEDCOM import and export (F6)

`gedcom.rs` reads and writes the text format, `gedcom_import.rs` turns a file into a reviewed plan, and `gedcom_export.rs` writes one family. `FamilyFiles.tsx` shows both. The schema is unchanged. The format is GEDCOM 5.5.1, in UTF-8 or UTF-16.

- **Import.** The preview saves nothing. It counts what would be added and names each kind of detail that would be left out. The import is one transaction that adds a new family, and it is refused when the file changed after the preview. Importing the same file twice makes two separate families.
- **Nothing is guessed.** A date that cannot be kept exactly, such as another calendar or a phrase, keeps its words in the detail text. A parent link of an unsupported kind is left out. A link that does not say how people are related is saved as biological with its certainty not stated, and the preview counts these.
- **Refused files.** Unreadable text, a file that was cut short, more than 64 MB, and a family where someone is their own ancestor.
- **Export.** A new file is written, and an existing one is never replaced. Merged people are written once. Certainty, periods of care and shared events use tags that start with `_`, which other programs may ignore. Step-parents are written as an association, because the format has no word for them.
- **Unfinished exports.** Another program cannot replace the temporary file while it is written. Cancelling, failing and publishing act only on the file the app created. After a crash, a later export to the same folder can remove the leftover on a local NTFS drive, under the rules in `export_records.rs`. The record in the app data folder holds the generated temporary name, file identities and times, and no family details, chosen filename or folder path. On other drives, a cancelled export leaves an empty temporary file, and one that fails while it is published can leave the full text there.
- **Living people.** By default, anyone without a recorded death or burial is written as "Living person" without details. Events that include them, and sources that support nothing else, are left out. Free text about other people is kept as written.
- **Health details and identity numbers** are left out of imports by tag and by the name of an event. Text inside notes is not searched. Exports have no fields for them.
- **Limits.** This app does not record sex, so the husband and wife places are filled in no particular order. Photos are not exported.

Not covered yet: files made by real programs, portable media, GEDCOM 7, and the installed app.

## December 25, 2026 — printable chart, places and uncertain links (third part of F7)

- **Printing.** The tree view has a print button. `PrintChart.tsx` draws the shown tree in black on white and opens the Windows print window, which can also save a PDF. A tree that stays readable fits on one sheet. A larger one continues over several sheets, each with its row and column. Sheets without anyone are skipped. The sheets overlap, so every card is whole on at least one of them. The chart shows the same people as the view, up to the same limit.
- **Places.** `events.rs` lists where facts and events took place, with the number of records, the people and the first and last dates. Only spacing and capitals are ignored, so different spellings stay apart. Partnerships have no place.
- **Certainty.** The tree graph now carries the certainty of the best supported record of each parent link. A relationship answer names every link on the way that is uncertain or disputed.

Not covered yet: a map, because places have no recorded coordinates and nothing is looked up online, and printing from the installed app.

## December 25, 2026 — portraits (second part of F4)

Schema version 6 adds `portraits`. A portrait is one of the photos already linked to a person, chosen by hand. The photo is not copied, and faces are not used.

- **Merges.** The choice stays with the person it was made for, so undoing a merge returns it. The kept person's own choice comes first, including the choice of no portrait. Without one, a portrait from a merged person is shown.
- **Removed links and changed files.** Removing the link hides the portrait, and restoring it brings the portrait back. A changed, missing or excluded file shows initials instead.
- **Tree.** `family_tree_portraits` returns only the people in the drawing. Initials also stay while a preview loads or when it cannot be made.
- **Registration.** `family_tree_portraits` joins the unregistered commands.

Not covered yet: cropping to a face, portraits on the printed chart, and use in the installed app.

## December 25, 2026 — following a moved folder (third part of F4)

A profile or event offers "Find its folder" for a linked file that is missing or whose folder left the workspace. `family_tree_relink_photos` then points links to the chosen folder.

- **Reach.** Equal folder names above the old and new place also count as moved. Choosing the new `Trips/2019` therefore finds the rest of `Trips` too. Links of all people and events in this family tree follow, including removed links.
- **Same content only.** A file must have the size and SHA-256 of the linked one. Its date may differ. A file with other content, a file not found, and a place that is already linked leave the link as it was, and the page says how many.
- **Limits.** The new folder must be inside the workspace and not excluded. Links that still work, and changed files, are left alone. Files are only read, and all links are saved in one step.
- **Registration.** `family_tree_relink_photos` joins the unregistered commands.

## December 25, 2026 — suggestions from People (fourth part of F4)

A person's photos can offer "Suggestions from People". Someone chooses which named person in People this is, then links or skips each photo.

- **Nothing by itself.** People is read only when the section is opened. No one is chosen in advance. Named people who are in the most linked photos come first, with the number shown. Each photo needs its own Link, which makes the same checks as any other link.
- **Separate identities.** Who it was in People is not saved, and nothing in People is renamed, merged or tied to the family tree. A face never adds a relationship. A skipped photo can be offered again next time, but a removed link is not.
- **No new native code.** It uses the existing `ai_people_groups`, which keeps excluded folders and hidden people out. As on the People page, reading groups can save new unnamed groups there.
- **For Codex:** give `FamilyTreePage` the workspace's folders as `recognitionRoots` only while face recognition is on. Without it the section is not shown.

## December 25, 2026 — family members in File Details (fifth part of F4)

`FamilyInPhoto.tsx` is one row for the File Details list. `family_tree_photo_people` gives the family members linked to the open file.

- **Only confirmed files.** A changed or excluded file names nobody, and neither does a removed link or an archived person. Merged people appear once, as the person shown.
- **Separate from People.** The row is called Family Tree. With several families, each name also shows its family.
- **Quiet.** Without a family tree or a link there is no row, and looking does not create a tree.
- **For Codex:** register `family_tree_photo_people`, then add `<FamilyInPhoto root path workspace/>` after `PhotoLabels` in the File Details list. Adding it first would show "Could not be read".

## December 25, 2026 — saving and restoring backups (second part of F6)

`FamilyBackup.tsx` adds "Save a backup" to the page, and "Restore a backup" where a workspace has no family tree yet.

- **Earlier versions.** A backup was refused unless it had exactly the current schema version, so an app update would have made earlier backups useless. Restore now checks the backup against its own version and updates only the staged copy. The chosen file is only read. A backup from a newer version asks for an update of the app.
- **Unchanged.** Restore never replaces a tree. The backup is a plain SQLite file, and the page says that it is not encrypted.
- **Every new schema version** needs its step in the test `a_backup_from_any_earlier_version_can_be_restored`.

- **From elsewhere.** A backup of another workspace, for example from a computer that was lost, restores nothing at first. The page explains what will happen and asks. After that, this workspace becomes the owner of the restored copy only. The next section describes what the confirmation covers.
- **Photos after a move.** Links keep their old folder and show as not found until someone uses "Find its folder".

## December 25, 2026 — what a confirmation covers, and protected staging (#143)

Codex's review found two gaps. The second confirmation sent only a path and a yes, so a backup replaced in between would have been restored without a review. Snapshots were also staged and opened by path several times, so another program could swap the file.

- **One read.** `snapshot.rs` reads the chosen backup once, while no program can write to it. Those bytes are checked, reviewed, updated in memory and saved. The file is not opened again. A backup that another program has open for writing is refused as busy.
- **Confirmation.** For a backup from elsewhere, `family_tree_restore` answers with a fingerprint instead of an error. It is a SHA-256 of the workspace ID and every byte of the backup. The page sends it back as `reviewed`. Any other content, or another workspace, gets `record_changed` and nothing is restored. The `other_workspace` code and the `elsewhere` argument are gone.
- **Staging.** SQLite no longer opens the staging file. The copy is built and compacted in memory. `sealed.rs` then creates one file with a handle that shares nothing, writes it, reads it back and renames it through that same handle. Another program cannot replace, change, link or read it before it is published, and an existing name is still an error.
- **Cancelling and crashes.** Windows is told to delete the staging file when the handle closes, until the moment it is published. A cancelled, refused or crashed copy therefore leaves no family details beside the destination. No file is ever found or removed by its name, so there is no cleanup of other files.
- **Taking the deletion back.** Before the rename, Windows must confirm that the file will no longer be deleted. If it does not, the copy is reported as failed and removed, because Windows would delete it just after a success message. A drive that never accepted the deletion has nothing to take back, so saving works there. On such a drive a failed or cancelled copy leaves an empty temporary file, and a crash can leave one with family details.
- **New trees** use the same path. The `family-tree-v1` folder is held while a tree is added, so it cannot be swapped for a link.
- **Limits.** A backup can hold up to 1 GB, because the copy is made in memory and needs several times its size there. A power loss while a copy is staged can leave the temporary file. After publication the backup is an ordinary file that other programs can change. The check for recovery files beside the destination and the rename are two steps.
- `rusqlite` has its `serialize` feature on. No dependency was added.

## December 25, 2026 — independent gate check of F1 to F3 (#138, #139, #140)

A separate check of command delivery, workspace switches, migration, settings and the view found four problems. All are fixed. **The module is still compiled for tests only and no command is registered.**

- **Requests refused each other.** Every command opens the saved settings, and opening them wrote the version number again. SQLite counts that as a change, so a request was refused with `workspace_changed` whenever another command opened the settings during it. The page itself asks for the graph and the sources together. `user_data::open` now writes the number only when it differs. The test fixtures open the settings the same way as the app, which is what hid this before.
- **Late answers about files.** Linked photos and portraits were checked on disk after the last workspace check. That check now comes last.
- **Excluded folders.** They were read before the request was admitted, so a folder excluded in between could still be linked or shown. They are now read after admission, and an exclusion made meanwhile in the same app process refuses the request.
- **Page.** `FamilyTreePage` starts afresh for another workspace by itself. It no longer depends on a `key` from its caller.

New tests also cover an update of an older tree that cannot be finished, two app processes updating the same older tree, and that no request changes the saved settings. `contract.test.ts` compares every client call with the arguments of the native commands, and the registration list with all commands.

Still true, and relevant before activation:

- A setting that is really saved during a request, such as the volume or a rating, still refuses that request. The page then shows a message with Reload, and the File Details row says "Could not be read".
- A folder excluded in a second app process during a request was not noticed. This is fixed, see the next section.

## December 25, 2026 — folders excluded by another app process (#138, #141)

Excluded folders are saved with the AI queue, not with the settings. A request that had already read them did not notice when a second app process excluded a folder, so it could still show or link a file from there.

- **Reads.** Linked photos, portraits and the File Details row compare the excluded folders once more as the last step, after the files were looked at. If they differ, the answer is withheld.
- **Saves.** Linking a file and following a moved folder make the same comparison and keep other processes from changing the excluded folders until the save is committed. An exclusion therefore comes either before the save, which is then refused, or after it.
- **What the person sees.** `workspace_changed`, as for a workspace switch, or `busy` when an exclusion is being saved for longer than five seconds. Nothing is saved and nothing is repeated automatically.
- **What does not refuse a request.** Indexing progress in the same database, and exclusions of another workspace. Only the list of this workspace is compared.
- **Newer settings.** `user_data::open` set the version number back to 1 when a newer version had saved the settings. It now refuses unknown versions before it writes anything, and the app shows its existing recovery screen. This applies to the whole app, not only to Family Tree. Versions of Open-Photo before this change still set the number back.

An exclusion saved after the last comparison of a read belongs to the next request. An answer that already left the native side is not taken back.

## December 25, 2026 — excluded folders that return or lead elsewhere (#141)

The list of excluded folders can stay the same while its meaning changes. A folder on a drive that was away when the request started was ignored for that whole request. If the drive returned meanwhile, a file in it could be shown or linked. The same applied to a folder link that got another target.

- **By name.** A file or folder whose own path is inside an excluded folder is excluded, even if that folder could not be found when the request started.
- **By location.** The request remembers where each excluded folder really is, or that it was not found. It compares this once more after its last look at a file. If any of them returned, left or leads elsewhere, the answer is `workspace_changed` and nothing is saved.
- This covers linked photos, portraits, the File Details row, linking a file and following a moved folder.
- An excluded folder that stays away does not refuse a request.

Limits:

- While an excluded folder is away, the app cannot know that another path leads to the same files. Such a file is only recognized once the excluded folder can be found.
- File locations cannot be locked. A change after the comparison belongs to the next request, also for a save. The next request then shows the link as excluded.
- Any excluded folder that returns or leaves during a request refuses it, even if it has nothing to do with the file.
- A drive that does not answer is now asked twice for each request. For a save, the second time is while the family tree is locked for other saves, but not the settings or the AI queue.

## December 25, 2026 — workspace folders that lead elsewhere (#141)

A link stores the workspace folder and the path in it. If that folder is a folder link or a drive letter, the same stored path can lead to another file as soon as it gets another target. Before this change, a target that changed after a file was looked at, but before the answer or the save, went unnoticed. The path was then shown as available, or saved as a confirmed file, while it led to another file. That file could be in an excluded folder.

- The request remembers where each workspace folder was when it first used it, or that it was not found, and uses only that location.
- After its last look at a file, it compares these locations again, together with those of the excluded folders. If any of them differs, the answer is `workspace_changed` and nothing is saved.
- This covers linked photos, portraits, the File Details row, linking a file and following a moved folder.
- Linked photos and portraits only look up the folders of their own links. Another workspace folder that is away does not delay or refuse them. The other three requests need every workspace folder.

Limits:

- A folder that led elsewhere before its first use counts as it is then. The app cannot know which file the person saw earlier.
- File locations cannot be locked. A change after the comparison belongs to the next request, also for a save. The next request then shows the link as changed, missing or excluded.
- A folder that gets another target and then its first one back between the first use and the comparison is not noticed. Files outside the first location are never accepted meanwhile.
- Replacing the files or folders at the same real location is not a changed target. The saved content version covers that for the next request.
- The preview that opens a path after an answer is a separate request. The next section describes its own checks.

## December 25, 2026 — previews make every check again (#141)

Linked photos, portraits and Suggestions from People used the Library's thumbnails. Those commands know neither the workspace nor its excluded folders. After an answer named a file, its preview could therefore come from a folder that was excluded meanwhile, or that the same path now led to. A link was protected against other content by its saved version, but not against an exact copy in an excluded folder. Suggestions sent no version at all: the preview could show another file than the recognised one, and Link saved whatever the path led to at that moment.

- **Own command.** `family_tree_preview` admits the workspace, reads its folders and excluded folders, finds the file, and makes the image from the real location. Then it finds the file again and makes the same last comparison as the other requests. Any difference withholds the image.
- **Content.** A link's preview is made only for the confirmed version. Without a version the answer says which content was shown.
- **Suggestions.** Link stays off until the photo is visible, and sends the version that was shown. `family_tree_link_photo` refuses any other content with `record_changed`, and the preview is loaded again. A photo without a preview can still be linked with "Link photos".
- **Nothing kept in the page.** `FamilyThumbnail` does not use the Library's cache in memory. Each showing asks again, three files at a time. A request that was refused because a setting was saved meanwhile is made once more, with every check.
- **Portraits** disappear when their answer is withheld. Before, the earlier ones stayed.
- **The Library is unchanged.** Excluded folders are an AI setting there, and its thumbnails still show them.
- **For Codex:** register `family_tree_preview` with the other commands. It needs the managed `PosterJobs`, which the app already has.

Limits:

- An image that is already visible stays until the page asks again. Excluding a folder does not remove it from an open page.
- An image is checked until just before it is handed to the page. A change after that belongs to the next request.
- The previews on disk are shared with the Library. They are found by real location and content, and this page only reads one after its checks.
- Suggestions do not compare the file with the content in which the face was recognised. The person judges the photo that is shown.
- "Confirm again" for a changed file still accepts the content of that moment, because nothing is shown for it.
- Every preview reads the file completely at least twice, or once for most videos. Large files on a slow drive take longer than in the Library, which keeps some images in memory.

## December 25, 2026 — Link waits until the image is really visible (#141)

The page used to report a version as shown when it received the image, before the browser had loaded it. Link in Suggestions was therefore on for an image that then turned out to be broken.

- `FamilyThumbnail` reports a version only after the `load` event and a successful `decode()` of that image. An error in either shows "Preview unavailable" and leaves Link off.
- It reports `null` when it is removed or asked for another file, version or session. Events of an earlier image are ignored.
- Suggestions counts what was seen only for the same session and the same turn.
- Kept previews are checked too: for images the file is read completely before and after the look into the cache, and for videos before it while the file is held against changes, or twice if it cannot be held. HEIC files are never kept.

Limit: the browser confirms that the image can be drawn, not that a person has looked at it. A damaged file in the preview cache on disk shows as unavailable until it is replaced.
