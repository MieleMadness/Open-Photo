# Fresh workspace policy for manual AI batches in local 0.56.162

Semantic, OCR and People batches pin the workspace ID validated when the command starts. After startup admission, the worker checks the saved opt-in, the active workspace, root membership and current exclusions before loading models. After each image admission it checks the same scope and applies the latest exclusions to both the requested and canonical source paths before inference or cache access.

A workspace switch, opt-out, removed root or unreadable policy stops the remaining batch and reports why. A newly excluded path is reported as a failed image, and unaffected images can still proceed. Counts include errors and successes from earlier images. An exclusion removed during a valid batch takes effect for later images.

Preference and exclusion updates serialize with these short policy reads in the app process. The worker reuses its read connections and holds no policy lock or database transaction during admission waits, source path resolution or inference. Each policy check authorizes the image at that boundary. Publication during or after a later policy change remains part of checklist item 7.

## Local verification

**107 focused AI tests** and **2 settings tests** passed. Eleven optional AI tests were skipped by the focused run. Three new regressions cover opt-out and workspace changes, newly added or removed exclusions between images, and exclusions on either side of a path alias. All-targets Clippy with warnings denied, Rust formatting and `git diff --check` passed. All 68 original mixed-worktree file hashes matched the preservation manifest.

Logs are in the workspace's `audit-output/ai-batch-policy-native-0.56.162.log`, `ai-batch-policy-settings-0.56.162.log` and `ai-batch-policy-clippy-0.56.162.log`. Verification was local.
