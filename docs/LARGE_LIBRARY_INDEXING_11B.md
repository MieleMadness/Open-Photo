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

"Exact photo first" searches with the stored vector of 20 photos spread over the whole library. Search opens a new connection each time, as the app does, and includes the checks for deleted, changed and excluded photos. It does not include turning the typed text into a vector. [Typed searches](#typed-searches) measures the whole search.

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

## Typed searches

Every search used to read, verify and load the text model again. A search now uses a faster form of the same model and keeps it for two minutes after the last search. It still uses one CPU thread, and the values were identical for five test texts of 10 to 57 tokens.

Generated library of 10,000 photos with text, two faces each and 100 videos. The times run from the moment the app receives the search and include all lookups. The search field waits up to 400 ms before that, or not at all after Enter.

| 10,000 photos | Samples | Median | 95%, range over the runs | Longest |
| --- | ---: | ---: | ---: | ---: |
| Model loaded | 800 in four runs | 221–235 ms | 361–406 ms | 1,792 ms, once. The next longest run peak was 395 ms |
| First search, 1.5 s after typing starts | 40 in two runs | 219–223 ms | 358–368 ms | 376 ms |
| First search, 1.0 s after typing starts | 80 in four runs | 225–456 ms | **394–623 ms** | 677 ms |
| First search, pasted text | 80 in four runs | 826–1,039 ms | **975–1,230 ms** | 1,261 ms |
| Nothing loaded and no head start | 80 in four runs | 1.17–1.38 s | **1.30–1.57 s** | 1.57 s |

These times are from before the change in [First search with no model loaded](#first-search-with-no-model-loaded).

An earlier build of the same change measured 488 ms at the 95th percentile in a slower run, so the margin is small. One in five of these searches is a sentence of 57 tokens, which sets the 95th percentile.

- **Other sizes, model loaded:** 239 ms at 1,000 photos and **1.32 s at 100,000**, where the lookups take 1.0 s.
- **While photos are recognized:** see [below](#searches-while-photos-are-recognized).
- **Memory:** 156 MiB of private memory at most in the search test. The indexing test peaked at 1,510 MiB, and at 1,516 MiB before the change.

### First search with no model loaded

The app used to check 542 MB of model files, build the graph, parse the tokenizer, read the text and People indexes and encode the query one after another. Now:

- Two short-lived helper threads check the image weights and the tokenizer file. The tokenizer is parsed as soon as its own checksum has passed. Every file is still checked in full before the runtime starts or a graph loads.
- The text and People indexes are read beside the query model, in every search.
- After loading, the model runs one short text to bring its weights into memory. That now stops when a search already waits.

Same generated library of 10,000 photos. "Now" is seven runs of 20 searches for each row, 200 with the model loaded. Other work on the PC was not controlled, so the ranges matter more than any single number.

| | Before, median / 95%, two runs | Now, median | Now, 95% | Runs under 500 ms at 95% |
| --- | ---: | ---: | ---: | ---: |
| Nothing loaded and no head start | 1.15–1.16 s / 1.30 s | 635–842 ms | **732–1,224 ms** | 0 of 7 |
| Pasted text | 797–839 ms / 940–1,037 ms | 262–589 ms | **363–787 ms** | 4 of 7 |
| 1.0 s after typing starts | 217–219 ms / 355–361 ms | 154–229 ms | 237–323 ms | 7 of 7 |
| 1.5 s after typing starts | 217–226 ms / 352–381 ms | 161–233 ms | 245–345 ms | 7 of 7 |
| Model loaded | 218–225 ms / 357–365 ms | 155–246 ms | 239–380 ms | 7 of 7 |

- **Pasted text:** 363 to 398 ms in four runs, and 598, 727 and 787 ms in the other three. Processor use was recorded for two of those three, and other programs were using much of the processor then. The model just finishes loading within the 400 ms before the search is sent, so little slack is left.
- **Nothing loaded:** misses the target even on a quiet PC. Checking the text weights takes 0.23 s and cannot be split, the graph takes 0.11 s, and the first query takes 0.2 s or more.
- **During CPU recognition:** 724–954 ms at the median and 863–1,095 ms at the 95th percentile with nothing loaded, in two runs of 10. Before it was 1.21–1.26 s and 1.36–1.41 s.
- **Memory:** private memory peaked at 158 to 164 MiB, and at 158 to 159 MiB before. During CPU recognition it peaked at 949 to 956 MiB, and at 946 to 947 MiB before.
- **Processor:** a load uses up to four threads for about 0.4 s. A search with the model loaded uses two while it reads the indexes. The model still encodes on one thread. With fewer than four processors the load stays on one thread.
- **Cancel:** 100 ms after a search was sent it returned within 23 ms, up from 2 ms. The tokenizer cannot be stopped in its last step, so the longest wait at any point of a load was 266 ms. The old load needed up to 377 ms.
- **Results:** the values were identical to those of the old load for five test texts.
- **Checks:** a load refused every one of the ten files after one changed byte at its start or end, and did not start the runtime.

### Weights and photo index ready sooner

Two steps after the model load still waited for memory. Both now use time in which a thread was free. The measurements above are from before this change.

- **Query weights:** the first query took about 140 ms longer than the same query repeated, because each 4 KiB page of the mapped weights interrupts the encoder on first use. When the image weights are checked and that helper has ended, another helper reads one byte of each page in order. The load still has at most four threads. The load maps the weights itself, from the file handle that was held and verified. The encoder and the helper share ownership of that read-only memory, so it stays mapped and unchanged until both are done, and nothing is copied. If the file could not be held or no helper has ended, the query reads the pages itself, as before.
- **Photo index:** after the query, opening the index and ranking 10,000 photos and 5,000 video frames took 49 ms. With the index open and its pages in memory, ranking takes 12 ms. The thread that reads the text and People indexes now prepares this one too while the query model is busy. It stops when the query is ready, and lets recognition save results between batches of 4,000 rows. Ranking still reads its own current snapshot.

Generated library of 10,000 photos. Before and now ran in turn, four runs each, with 20 searches for each row, 200 with the model loaded and 10 during recognition.

| Until results | Before, medians | Now, medians | Before, 95% | Now, 95% |
| --- | ---: | ---: | ---: | ---: |
| Nothing loaded | 633–644 ms | 552–608 ms | 743–755 ms | **659–710 ms**, one run 1,002 ms |
| Pasted text | 262–276 ms | 204–207 ms, one run 472 ms | 371–378 ms | **308–317 ms**, one run 584 ms |
| Model loaded | 155–156 ms | 155–162 ms, one run 240 ms | 234–240 ms | 215–232 ms, one run 320 ms |
| Nothing loaded, during CPU recognition | 674–741 ms | 595–646 ms | 807–835 ms | **728–798 ms** |
| Model loaded, during CPU recognition | 146–150 ms | 144 ms, one run 177 ms | 250–258 ms | 228–232 ms, one run 329 ms |

- **Slow runs:** the 472, 584, 240 and 320 ms are from one run, which overlapped interface tests of another session. The 177 and 329 ms are from another such run. The 1,002 ms run began while the processor was at 96%. What caused that is not known.
- **Engine only, with four busy threads beside it:** 1,199–1,241 ms before and 1,115–1,121 ms now at the median, two runs of 25 loads each. The load itself takes about twice as long then, and did not get faster.
- **Target:** 500 ms at the 95th percentile is still missed with nothing loaded.
- **Memory:** private memory is unchanged, at most 161 MiB in the search test and 951 MiB during recognition. The working set grew by 23 to 33 MiB, which are pages of the mapped files.
- **Cancel:** within 28 ms, and 26 ms before, for searches cancelled 100 ms after they were sent.
- **Results:** the values and the order were the same as before recognition started, in all 200 searches during recognition.
- **Memory owned by the load:** the measurements above are from a version that read the runtime's own mapping. The table below compares it with the current one and with no helper.
- **Tried and left out:** parsing the tokenizer file on two threads. It took 346 ms instead of 344 ms, and 921 ms instead of 776 ms beside four busy threads. About 220 ms of this is one call into the tokenizer library, which needs the whole file and runs on one thread.

Nothing loaded, versions run in turn in two series. "No helper" was only in the first. The engine rows have three runs of 25 loads in each series, the search rows two or three runs of 20 searches.

| | Runtime's mapping | Owned mapping, current | No helper |
| --- | ---: | ---: | ---: |
| First query after the load, median | 152–170 ms | 158–165 ms | 209–214 ms |
| Load and first query, median | 523–572 ms | 534–545 ms | 581–590 ms |
| First query, four busy threads, median | 281–315 ms | 285–294 ms | 347–408 ms |
| Load and first query, four busy threads, median | 1,007–1,090 ms | 1,022–1,067 ms | 1,085–1,170 ms |
| Until results, 10,000 photos, median | 532–555 ms | 544 ms, both runs | 591–637 ms |
| Until results, 10,000 photos, 95% | 639–749 ms | 638–660 ms | 705–992 ms |

The helper saves about 50 ms of the first query. Owning the memory made no measurable difference.

### Compact tokenizer, reading ahead and reused query memory

The measurements above are from before this change. Three costs of a first search were left, and none needed less checking:

- **Tokenizer tables:** the library's model keeps separate strings for 262,144 tokens and both sides of 514,906 merges. The engine now keeps the same tables in a few flat allocations. The library still does normalization, added tokens and templates. A test against the pinned file compares every token, merge and rank with the library, and the encodings of every token and 60,000 random texts.
- **Checking the text weights:** the file was read and hashed in turn. Now one thread reads up to three parts ahead while the caller hashes them. The whole file must still match its pinned SHA-256 before a graph loads. The load still has at most four threads.
- **Query memory:** without an arena, Windows supplied about 550 MB of new, cleared pages for the decoded matrices of each query with a new length. Now an arena reuses a small part of that within the query and is emptied after it.

Generated library of 10,000 photos. The two versions ran in turn, three runs each with 20 searches for each row and 200 with the model loaded. The rows during recognition and with busy threads are one run each.

| | Before, median | Now, median | Before, 95% | Now, 95% |
| --- | ---: | ---: | ---: | ---: |
| Nothing loaded | 537–543 ms | 369–384 ms | 644–688 ms | **486–493 ms** |
| Pasted text | 200–204 ms | 153–155 ms | 295–306 ms | 213–217 ms |
| Model loaded | 153–154 ms | 152–154 ms | 210–213 ms | 214–217 ms |
| Nothing loaded, during CPU recognition, 10 searches | 603 ms | 397 ms | 724 ms | **519 ms** |
| Engine only, load and first query, four busy threads, 25 loads | 1,018 ms | 689 ms | 1,147 ms | **837 ms** |

- **Target:** met with nothing loaded on a quiet PC, by 7 to 14 ms. Still missed during recognition and beside other busy programs.
- **Memory:** private memory fell from 160–162 to 113–117 MiB in the search test, and from 948 to 869 MiB during recognition. The working set fell by about 50 MiB.
- **Processor time** for the whole search test fell from about 159 to 142 s.
- **Cost:** emptying the arena makes a repeated query of the same length about 3 to 12 ms slower in the engine. With the model loaded, 95% of searches took 2 to 5 ms longer.
- **Results:** query values were identical bit for bit in the five test texts, and in all searches during recognition.

### Searches while photos are recognized

These times are from before the change above.

A search used to wait until the current photo was finished. It now runs beside that photo. The photo is neither stopped nor repeated, so frequent searches cannot hold one photo up forever. The next photo starts after the search.

Generated library of 10,000 photos, with the real photo search model working through 12-megapixel photos in the same database.

| Time from the search until its results | Before, median / 95% | Now, median / 95%, two runs each |
| --- | ---: | ---: |
| CPU recognition, search model loaded | 13.1 s / 14.4 s (20 searches) | 221–222 ms / 373–379 ms (80) |
| CPU recognition, nothing loaded | 14.7 s / 15.1 s (5) | 1.21–1.26 s / **1.36–1.41 s** (20) |
| GPU recognition, search model loaded | 422 ms / 683 ms (40) | 206–214 ms / 348–359 ms (80) |
| GPU recognition, nothing loaded | 1.26 s / 1.73 s (10) | 1.13–1.15 s / **1.28–1.30 s** (20) |

- **All photo models, 400 photos on the GPU:** 82 ms median, 110 ms at the 95th percentile and 1.04 s for the longest, in 34 searches of the photo lookup only. Before it was 440 ms, 930 ms and 3.0 s in 32 searches. Indexing speed was 4,150 photos per hour, and 4,179 before. Searches made no photo start again.
- **Longest:** one search of the 160 with the model loaded took 743 ms, 660 ms of it in the lookups. The cause was not established. The longest in the other three runs took 374 ms.
- **Nothing loaded:** the remaining time was the full check and load of the model.
- **Cancel:** at most 2 ms, down from 28 ms. Pause took 136–334 ms, and 164–331 ms before.
- **Memory:** private memory peaked at 947 MiB with CPU recognition, up from 918 MiB, and at 1,562 MiB with GPU recognition, up from 1,518 MiB. There is still at most one background and one foreground model group.
- **CPU:** a search and a photo can now use one thread each at the same time. The median photo took up to 2% longer while searches ran.
- **Results:** every search returned the same results as without recognition. The saved vector of the compared photo equaled the one made without searches.

A result is prepared and checked against its source file first. Only the short commit waits for a search that is reading saved results. The file's size and time are checked again after that wait.

How the kept model stays safe:

- The whole bundle is verified before each load, as before. The app then keeps every file open without write sharing, so Windows refuses changes, deletion and renaming. The next search also checks the folder for extra files.
- If the files cannot be protected, the model is not kept and every search verifies it again.
- Any other foreground recognition releases it first. At most one background and one foreground model group are loaded, as before.
- A cancelled search returns nothing. A cancelled load keeps nothing.

## Requirements

| Target | Result |
| --- | --- |
| Indexed search under 500 ms at the 95th percentile | The photo lookup alone meets it at every size, 258 ms at 100,000 photos. A typed search meets it at 10,000 photos on a quiet PC, also with nothing loaded. It misses it in some cases listed under [Typed searches](#typed-searches) |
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
| `typed_search_end_to_end_latency_and_kept_model_safety` | `OPENPHOTO_AI_BUNDLE_DIRECTORY`, `OPENPHOTO_TYPED_DIR`, `OPENPHOTO_TYPED_COUNT` (1,000 to 100,000) |
| `profile_first_queries`, in `crates/miele-photo-ai-native` with `--test query_latency --features diagnostics` | `OPENPHOTO_GEMMA_BUNDLE`, optional `OPENPHOTO_QUERY_LOAD` (0 to 6 busy threads) |
| `overlapped_load_rejects_every_changed_file_and_stops_when_cancelled`, in `crates/miele-photo-ai-native` with `--test admission` | `OPENPHOTO_GEMMA_BUNDLE`. Writes one copy of the bundle, 542 MB, and deletes it |
| `typed_search_while_photos_are_recognized` | As above, with `OPENPHOTO_TYPED_DEVICE` (`cpu` or `auto`) and `OPENPHOTO_TYPED_SEARCHES` (4 to 200) |
| `folder_at_the_media_limit_syncs_and_reopens` | `OPENPHOTO_SCALE_DIR` |
| `text_people_and_video_search_at_one_hundred_thousand` | None |
| `indexing_passes_encode_only_new_photos_across_restarts` | `OPENPHOTO_GEMMA_BUNDLE`, `OPENPHOTO_PASS_DIR`, `OPENPHOTO_PASS_COUNT` (5 to 500), `OPENPHOTO_PASS_DEVICE` (`cpu` or `auto`) |

Evidence on RYZEN5: `%LOCALAPPDATA%\OpenPhoto\audit-native\m11b-index-1223`, and `m11b-index-1224` for the combined branch. The [dashboard document](INDEXING_DASHBOARD_PROPOSAL.md) covers the user interface.
