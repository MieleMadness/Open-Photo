# Large-library indexing and search (Milestone 11B)

December 24, 2026 · [Issue #160](https://github.com/MieleMadness/Open-Photo/issues/160) · Branch `claude/159-160-combined`

With 100,000 indexed photos, a photo search now takes 236 ms instead of 19 s and covers the whole library. Before, it found only 9 of 20 test photos at that size. Unchanged photos are never recognized again after a restart.

## Integration check, December 24

One release-mode run on `codex/roadmap-integration-1224` used generated media and disposable databases. The CPU model encoded two photos before closing and three when indexing resumed. It encoded none on an unchanged restart and two after one edit and one addition.

| Check | Local result |
| --- | --- |
| Pause while queuing 60,000 photos | 98 ms, down from 1.26 s before batching |
| Indexed vector search, 100,000 photos | 219 ms median, 222 ms at the 95th percentile, 20 of 20 exact matches first |
| Three video frames, full reads per frame | 2, 0, 2, down from 4, 4, 5. An unchanged video still took three reads |
| Reopen, resume and fail with a simulated worker | 206 handles at 20, 120 and 220 cycles. Private memory rose from 27.8 to 28.8 MiB |

Search used recently written data and excluded query encoding. The final video digest can still delay Pause on large files. These checks do not measure a cold boot, a real library or the installed application.

## Results

Generated vectors and paths in disposable databases, one run for each size, on one PC (Ryzen 5 5600G, databases on drive C:). No photo was recognized in these runs, so they measure the queue, storage and search only.

| Before → after | 1,000 photos | 10,000 | 50,000 | 100,000 |
| --- | ---: | ---: | ---: | ---: |
| Search, median of 20 | 35 ms → 7.5 ms | 1.1 s → 29 ms | 9.8 s → 119 ms | 19 s → 236 ms |
| Search, 95th percentile | 41 ms → 9.1 ms | 1.2 s → 31 ms | 10 s → 136 ms | 24 s → 258 ms |
| First search | 33 ms → 9.8 ms | 1.0 s → 30 ms | 9.8 s → 121 ms | 17 s → 236 ms |
| Exact photo first | 20/20 → 20/20 | 20/20 → 20/20 | 20/20 → 20/20 | 9/20 → 20/20 |
| Pick and finish one photo, median | 4.6 ms → 3.4 ms | 50 ms → 3.9 ms | 241 ms → 3.4 ms | 504 ms → 3.9 ms |
| Build the queue the first time | 55 ms → 19 ms | 675 ms → 251 ms | 5.1 s → 1.8 s | 13 s → 2.6 s |
| Reopen with nothing changed | 54 ms → 8.6 ms | 552 ms → 51 ms | 5.9 s → 264 ms | 21 s → 648 ms |
| Update after 100 edits | 50 ms → 11 ms | 569 ms → 54 ms | 11 s → 184 ms | 28 s → 586 ms |
| Count progress | 5.2 ms → 3.0 ms | 125 ms → 32 ms | 1.3 s → 167 ms | 3.1 s → 527 ms |
| Queue file | 1.3 MiB → 1.5 MiB | 13 MiB → 15 MiB | 67 MiB → 78 MiB | 133 MiB → 157 MiB |
| Vector file | 4.4 MiB → 4.4 MiB | 43 MiB → 44 MiB | 216 MiB → 220 MiB | 433 MiB → 441 MiB |

The database files had just been written, so Windows still had them in memory. A first search after starting the PC will be slower and was not measured. Peak memory was not measured either.

"Exact photo first" searches with the stored vector of 20 photos spread over the whole library. Search opens a new connection each time, as the app does, and includes the checks for deleted, changed and excluded photos. It does not include turning the typed text into a vector, which takes about 60 ms on CPU.

### Large folders and the other searches

Measured December 24 on the combined branch, with generated rows. Photo search at 100,000 photos repeated at 270 ms median and 289 ms at the 95th percentile, with 20 of 20 exact photos first.

| One folder with 250,000 files | Before | After |
| --- | ---: | ---: |
| First Sync, database part | 13.6 s | 5.8 s |
| Sync with nothing changed, database part | 14.6 s | 3.2 s |
| Sync with one new file, database part | 18.1 s | 1.9 s |
| Reopen the saved library | 0.8–3.2 s | 1.7–2.4 s |

"Before" is the same branch before Sync wrote only the changed rows. One run each. The time to list the files on disk comes on top and was not measured. The app sends the interface about 72 MB for such a folder. How the interface handles that many files was not tested.

| Search over 100,000 rows, five runs, in memory | Median | Worst |
| --- | ---: | ---: |
| Rare word in photos | 112 ms | 115 ms |
| Common word, 4,096 matches | 393 ms | 399 ms |
| Named person | 82 ms | 87 ms |
| Video content, 2,000 videos of 50 frames | 257 ms | 262 ms |

These rows were in memory instead of on disk, so real searches will be slower. A workspace search can use several of them.

## What changed

| Problem | Change |
| --- | --- |
| Photo search read at most 50,000 rows, in path order, and sorted their vectors on disk. Photos after that could not be found | Score every vector first, then confirm the best matches until 200 current ones are found |
| Picking each photo sorted the whole remaining queue | A partial index holds pending work in its final order |
| Opening the app or pressing Sync wrote or looked up every row | Read the queue once and write only the differences |
| Progress grouped every path in SQLite, after every finished photo | Group in memory. While work continues, spend at most about a tenth of the time on counting |
| A moved, copied or touched photo was recognized again | Reuse the stored vector when the file's SHA-256 and the model are the same |
| Text, People and video search stopped after 50,000 rows | Read every row in storage order, then check only the matches against the library |
| Sync wrote every file again, also when nothing changed | Compare with the saved rows first and write only the differences |
| Progress showed files only, and no time left | The report adds totals and measured speed for each service, and `eta_seconds` |
| Pause could wait for the whole queue to be written | Check for Pause between transactions of at most 20,000 job inserts or removals. Rescan before removing jobs if another writer committed after the scan |
| Video indexing read the whole source repeatedly for each frame | Check size and modification time between frames. Keep partial results hidden and verify the full digest before publication |
| Idle dashboards counted the whole library every eight seconds | Check the report revision first and reuse unchanged counts for up to two minutes |

The two new indexes are created when the app next opens its databases. They hold no new information and older versions ignore them. No vector or queue row is rewritten.

`eta_seconds` covers services measured in this app run. `eta_complete` is false while another service still has unmeasured work. The estimate leaves out model loading and time spent waiting for playback.

## Nothing is recognized twice

The real CPU model indexed eight generated photos in a disposable database. Everything was closed and reopened between steps.

| Step | Photos checked | Recognized |
| --- | ---: | ---: |
| Index half, then close | 4 | 4 |
| Reopen and continue | 8 | 4 |
| Restart with nothing changed | 8 | 0 |
| Move one, copy one, give one a new timestamp, delete one | 8 | 0 |
| Edit one and add one | 9 | 2 |
| Change the model | 2 | 2 |

Recognition took about 13 s for each photo. Checking all eight unchanged photos took 24 ms.

Automated tests cover the rest: interrupted jobs resume, workspaces keep separate queues, excluded folders keep their results, and a changed model or edited file returns to the queue even when its size and time are unchanged.

## Requirements

| Target | Result |
| --- | --- |
| Indexed search under 500 ms at the 95th percentile | Met at every size, 258 ms at 100,000 photos. Add about 60 ms for a typed query |
| No repeated recognition of unchanged photos | Met in the test above |
| Stop a search or recognition in under 500 ms | Search stops in less than 1 ms. Recognition is covered by [11A](https://github.com/MieleMadness/Open-Photo/issues/159) |
| 10,000 photos on the GPU in under 3 hours | Not run end to end. The queue adds about 3.9 ms per item |

## Limits

- One library folder can hold 250,000 photos and videos, and 2,000,000 files and folders in total. The earlier limits were 40,000 entries for a scan and 100,000 files for a saved library. An incomplete scan is still not used to update the library.
- Text, People and video search now read every row instead of the first 50,000. Text and People return at most 4,096 matches and video search 200 videos, and they say when there are more.
- Reuse covers photo search only. Text and People run again for a moved or copied photo.
- File checks still read every photo in full. That is how edits are detected, and it is not in the table.
- Search time grows with the library, because it compares every vector.
- Disk throughput and a real library were not measured. Encrypted storage stays with #129 and installed acceptance with #135.

## Reproduce

Load the shared build environment. From `src-tauri`, with `TAURI_CONFIG` set to `{"bundle":{"resources":null}}`:

    cargo test --release --offline --locked --lib --no-run

Set the variables and run the built `open_photo_lib` test program with `--ignored --nocapture --test-threads=1` and the test name. The tests with a folder variable need a folder that does not exist yet, and delete it afterwards.

| Test | Variables |
| --- | --- |
| `library_scale_storage_and_search` | `OPENPHOTO_SCALE_DIR`, `OPENPHOTO_SCALE_COUNT` (1,000 to 100,000). Each database stops at 1 GiB |
| `folder_at_the_media_limit_syncs_and_reopens` | `OPENPHOTO_SCALE_DIR` |
| `text_people_and_video_search_at_one_hundred_thousand` | None |
| `indexing_passes_encode_only_new_photos_across_restarts` | `OPENPHOTO_GEMMA_BUNDLE`, `OPENPHOTO_PASS_DIR`, `OPENPHOTO_PASS_COUNT` (5 to 500), `OPENPHOTO_PASS_DEVICE` (`cpu` or `auto`) |

Evidence on RYZEN5: `%LOCALAPPDATA%\OpenPhoto\audit-native\m11b-index-1223`, and `m11b-index-1224` for the combined branch. The [dashboard document](INDEXING_DASHBOARD_PROPOSAL.md) covers the user interface.
