# Indexing dashboard (Milestone 11B, #160)

**Status: written on `claude/159-160-combined`, December 24, 2026.** Philip approved this proposal, including Cancel. All interface and Rust tests pass, and the panel was checked in a browser with generated data. It was not tried in the running app.

What was written:

- Steps 1 to 5 of the [implementation order](#implementation-order). The panel is in `src/AiProgressPanel.tsx`, its wording in `src/aiProgress.ts`.
- `set_ai_index_paused`, `cancel_ai_index_remaining` and `queue_skipped_ai_index` in `ai_index.rs`. Pause is saved for each workspace in `ai-work.sqlite`.
- The report returns one `state`, and the active service with its device after any CPU fallback.
- The integration branch checks for changes every eight seconds while idle. It reuses an unchanged report for up to two minutes while idle or twelve seconds while running. A worker start changes the revision. A manual refresh always requests a full report.

What differs from the proposal below:

- Counts say "files", because the library also holds videos.
- The device has its own line. There is no Details section, because step 6 (CPU, GPU and memory readings) is not written.
- An unavailable folder changes the main message only when no other work is left. Its note stays in the folder list.
- If Cancel fails partway, the workspace stays paused instead of resuming.
- Skipped files stay skipped when the search model changes. **Index skipped files** queues them again.

The rest of this document is the original proposal of December 23.

The proposal extends the existing **Settings → AI indexing** panel (`src/AiDashboard.tsx`, fed by `src/useAiIndex.ts`). It keeps the folder list, exclusions and failure browser. It adds a progress summary, a time estimate and direct Pause, Resume and Cancel controls.

## What exists today

| Piece | Today |
| --- | --- |
| Counts | Indexed, pending, failed, partial, excluded and unsupported files, in total and per folder |
| Updates | One report every 1.5 s while running and every 8 s otherwise. Unchanged reports are skipped cheaply for up to 12 s |
| Stop and start | Only through the Local AI switch, plus **Retry failed / resume** |
| Playback | `media_active` explains why indexing is waiting |
| Failures | Searchable list with 100 rows per page and retry per file |
| Processing choice | Automatic or CPU, under AI diagnostics in `LocalAiSettings.tsx` |

One count needs care. A photo counts as **indexed** only when image search, text recognition and People have all finished. The worker finishes image search for every photo first. In a large library, the indexed count can therefore stay at 0 for hours while search already works for thousands of photos. The new panel must show progress per service as well as per file.

## Fields

"Planned" means the 11B or 11A backend work adds it. "Missing" means no backend source exists.

| Field | Source | Backend | Cost |
| --- | --- | --- | --- |
| Total media | Sum of `counts` except `partial`, which overlaps the others | Available | None beyond the report |
| Indexed | `counts.indexed` | Available | None |
| Remaining | `counts.pending`. Includes partly indexed files | Available | None |
| Progress per service | `progress[]`: `service`, `pending`, `indexed`, `failed` | Planned, 11B | One grouped count per full report |
| Speed | `progress[].milliseconds_per_item`, `null` until measured | Planned, 11B | Kept in memory by the worker |
| Time left | `eta_seconds`, `null` until known | Planned, 11B | Calculated with the report |
| Failed | `counts.failed`, `failure_total` | Available | None |
| Skipped | `counts.excluded` and `counts.unsupported`, listed separately. Cancelled work needs a new status | Partly available | None for the existing two |
| Active mode | Saved processing choice, plus `gpu_recognition` and `gpu_recognition_fallback` from `ai_runtime_status` | Planned, 11A | Read when the panel opens and when a run starts, stops or changes service |
| Run state | `running`, `media_active`, `error`, folder `note` | Partly. A paused run and an idle one look the same | One extra field |
| CPU use | Windows process times for Open Photo | Missing, optional | One small sample every 2 s |
| GPU use | Windows "GPU Engine" counters for this process | Missing, optional | Higher, because many counter instances must be read |
| GPU memory | Windows "GPU Process Memory", dedicated usage for this process | Missing, optional | Same query as GPU use |

`gpu_recognition` says that the build supports the GPU. It does not say that the GPU is in use now. To show "Using GPU" truthfully, the report should also carry the device of the active session.

### CPU, GPU and memory readings

These are optional details, not needed for a first version.

- Read them through the Windows performance counter API inside the app. Do not start PowerShell or a vendor tool.
- Sample every 2 seconds, only while the details section is open, the window is visible and indexing runs. Closing the section stops sampling.
- Count Open Photo's own process only. Show whole-PC use only if it is labelled as such.
- Report CPU as a share of the whole PC, so 100% means every core.
- GPU counters can be missing, and they reset when the driver restarts. Show "Not available", never 0%.
- Do not log readings or save them with the library.

## Pause, Resume and Cancel

Both Pause and Cancel keep every completed result. Neither touches original files, names or saved indexes. The photo being processed when they are pressed is discarded and does not count as failed.

| | Pause | Cancel remaining |
| --- | --- | --- |
| Purpose | Stop for now | Give up on this batch |
| Remaining photos | Stay queued | Marked skipped |
| Photos added by a later Sync | Wait until Resume | Index normally |
| After restarting the app | Still paused | Still skipped |
| How to continue | **Resume** | **Index skipped photos** |
| Confirmation | No | Yes, with the number of photos |

Points for the backend:

- `pause_ai_index` already stops scheduling, but only in memory. The hook calls `configure_ai_index` again after a Sync, workspace change or restart, and that starts indexing. A user's Pause must be saved per workspace and respected there.
- Pausing should not turn Local AI off, because that also turns off search.
- Cancel needs a `skipped` job status. `reconcile` must leave it alone for unchanged files and return it to pending when a file changes. `recycle_impact_ai_work.rs` rejects unknown statuses, so it must learn the new one at the same time.
- Both commands should return at once. The panel shows "Stopping…" until the worker reports that it stopped.

If the distinction is not worth a new status, ship Pause and Resume only. A Cancel button that behaves like Pause would be confusing.

## States and copy

| State | When | Message | Main action |
| --- | --- | --- | --- |
| Off | Local AI is off | Local AI is off. Saved results are kept. | Turn on Local AI |
| Idle | Work is pending but no run has started | {n} files are waiting to be indexed. | Start indexing |
| Starting | Models are loading | Getting ready… | Pause |
| Running | A run is active | Indexing your library on this computer. You can keep browsing and searching. | Pause |
| Stopping | Pause or Cancel was pressed | Stopping… | None |
| Paused | The user paused | Paused. {n} files left. Finished photos are kept. | Resume |
| Waiting for playback | `media_active` | Waiting while you watch or export. Indexing continues by itself. | Pause |
| Folder unavailable | A folder has a `note` | {folder} is not connected. Reconnect it, then choose Try again. | Try again |
| Finished | Nothing pending or failed | Your library is up to date. Use Sync to find new or changed files. | None |
| Finished with failures | Nothing pending, some failed | Finished. {n} files could not be indexed. | View failures |
| Error | `error` is set | Indexing stopped. {reason} | Try again |
| Using CPU after a GPU problem | `gpu_recognition_fallback` is set | The GPU is not available right now, so indexing continues on the CPU. It will take longer. | None |

The GPU notice appears beside the current state and does not replace it. The technical reason goes under **Details**, because driver messages mean little to most people. An unavailable folder is also a notice while other folders are still being indexed.

Service names in the UI: **Photo search**, **Text in photos**, **People** and **Video search**.

## Time left

The estimate depends on photo sizes, the device and other work on the PC, so it should sound approximate.

- `eta_seconds` is `null`: show "Estimating time left…" while running and nothing in other states.
- Under 2 minutes: "Less than 2 minutes left".
- Under 1 hour: round to 5 minutes, such as "About 25 minutes left".
- 1 hour or more: round to half an hour, such as "About 3.5 hours left".
- Several days: "More than a day left".
- Change the visible estimate at most every 30 seconds, so that it does not jump.
- After moving to another service or from GPU to CPU, return to "Estimating time left…" until the new speed is measured.
- Hide the estimate while paused, waiting for playback or blocked. Never count down on a timer.
- If a pending service has no measured speed yet, say "Photo search: about 25 minutes left" instead of a total that leaves work out.
- Time spent paused or waiting for playback must not count towards the speed.

Speed is shown in photos per minute below 60 and photos per second above that. Video uses frames internally, so it shows files left and no speed.

## Layout

Normal width, while running. The values are illustrative:

```text
AI indexing
Indexing your library on this computer. You can keep browsing and searching.

Photo search                                  6,420 of 10,000
[##########################..............]  About 25 minutes left

[ Pause ]  [ Cancel remaining... ]

 Total files     Indexed     Remaining     Failed     Skipped
 10,240          0           9,985         15         240

 Photo search      6,420 done    3,565 left    15 failed    135 per minute
 Text in photos    0 done       10,000 left     0 failed    Not started
 People            0 done       10,000 left     0 failed    Not started

> Details      Using: Automatic, GPU

Folders
C:\Photos\2025                0 indexed, 4,000 left      [Don't index]
C:\Photos\2026                0 indexed, 5,985 left      [Don't index]

[ View failures (15) ]  [ Try failed files again ]
```

Details, open:

```text
v Details
  Processing        Automatic, using GPU
  Open Photo CPU    8% of this PC
  Open Photo GPU    71%
  GPU memory        0.9 GB
```

At 375 px everything is in one column. Buttons fill the row and the table becomes a list:

```text
AI indexing
Indexing your library on this
computer. You can keep browsing
and searching.

Photo search
6,420 of 10,000
[################.........]
About 25 minutes left

[          Pause          ]
[    Cancel remaining...  ]

Total files           10,240
Indexed                    0
Remaining              9,985
Failed                    15
Skipped                  240

Photo search
6,420 done, 3,565 left
15 failed, 135 per minute

> Details
```

When Indexed is 0 but photo search has results, add: "A file counts as indexed when all its steps finish. You can already search 6,420 photos."

The main bar shows the active service. A single bar over all services would mislead, because their speeds differ.

## Accessibility

- Use a native `progress` element, labelled with the service and with the counts in text beside it.
- Announce state changes through one polite live region. Do not announce every count, speed or estimate. Today's `role="status"` on the counts line announces each change and should move to the state message.
- Use an alert only for errors that need action.
- State must be readable without color. Keep the words "Paused", "Failed" and "Using CPU".
- Keep focus on the same button when Pause becomes Resume. After Cancel is confirmed, move focus to the state message.
- The confirmation dialog names the result and starts on the safe choice: "Skip the remaining 3,565 photos? The 6,420 finished photos are kept." with **Keep indexing** and **Skip remaining**.
- Do not animate the bar when reduced motion is requested.
- Use fixed-width digits so changing numbers do not shift the layout.
- Check 375 px, 200% zoom, keyboard use and both themes.

## Performance rules

- Keep one poller, the existing `useAiIndex` hook. The panel must not add its own report polling.
- Reuse the unchanged-report shortcut. Speed and time left only need updating when a file finishes.
- A full report grows with the library. Measure it at 100,000 files, and lengthen the running interval if it takes a noticeable part of 1.5 s.
- Rendering the panel must never load media rows into React.

## Decisions for Codex

1. **Ownership and timing.** `App.tsx`, `useAiIndex.ts` and `AiDashboard.tsx` are shared UI. `claude/147-library-filter-context` also edits `App.tsx`. Recommended: merge #147 first, then make this change with no more than a few lines in `App.tsx`.
2. **Placement.** Recommended: keep the full panel in Settings. A small library indicator that opens it can follow later.
3. **Pause across restarts.** Recommended: a user's Pause stays in effect until Resume.
4. **Cancel.** Recommended: ship Pause and Resume first. Add Cancel with its `skipped` status only after agreeing the meaning above. Philip asked for a cancel control, so leaving it out needs his agreement.
5. **State field.** Recommended: the backend returns one explicit state instead of the UI guessing from several flags.
6. **Active device.** Recommended: add the device in use to the report once 11A is merged.
7. **Resource readings.** Recommended: a later, optional step, after confirming that sampling has no measurable effect on indexing.

## Implementation order

Each step can be reviewed and released separately.

1. **Backend state.** Merge the `progress` and `eta_seconds` fields. Add the explicit state and a saved Pause. Test pause, Sync, workspace switch and restart. Test that no estimate appears before a speed is measured.
2. **Types and hook.** Add the fields to `IndexReport` as optional values, plus `pause` and `resume` in `useAiIndex`. Extend `useAiIndex.test.tsx`: a paused workspace stays paused after a new snapshot, a late response for another workspace is ignored, and polling stays at the current rate.
3. **Progress panel.** Add the summary, service list, time left and Pause or Resume to `AiDashboard.tsx`. Extend `AiDashboard.test.tsx` with every state in the table, an unknown estimate, a service without speed, partly indexed files and announcements. Check 375 px and both themes in a browser.
4. **GPU status.** Show the active device and the CPU notice after 11A is merged. Update `processingSummary` in `LocalAiSettings.tsx`, which currently says that search always uses the CPU. Test a build without GPU support, active GPU use and fallback.
5. **Cancel remaining.** Add the status, the recycle check and the confirmation dialog. Test that finished results survive, a changed file becomes pending again and other workspaces are unaffected.
6. **Optional details.** Add resource sampling. Test that it stops when the section closes and that missing counters show "Not available". Measure indexing speed with the section open and closed.

Installed acceptance on a real library stays with #135. Use generated media and disposable databases for all steps here.
