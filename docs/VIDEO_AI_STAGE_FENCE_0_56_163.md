# Generation-gated video AI staging in local 0.56.163

Roadmap item 7 includes three publication paths. This checkpoint covers intermediate video staging.

Video indexing prepares its staging changes in SQLite transactions. Replacing staging for a changed source, cleaning incompatible frames, and inserting each new frame all use the same generation gate as final publication. A stale or busy generation rolls back the prepared write. The worker can resume compatible frames across an interrupted pass.

Frame insertion and final publication also check the staged source version within their transaction. A different source version cannot receive a frame from the old work, and final publication keeps its original content verification. Readers see the representative frames only after the full video publication commits.

## Local verification

**14 focused video-semantic tests** passed, including three new regressions for obsolete staging replacement, busy frame publication and changed staging ownership. The separately run bundled Gemma and FFmpeg test resumed a generated video across generations, published three frame vectors and preserved the source fingerprint. All-targets Clippy with warnings denied, Rust formatting and `git diff --check` passed.

Local evidence is in the workspace's `audit-output/video-ai-stage-native-0.56.163.log`, `video-ai-stage-bundle-0.56.163.log` and `video-ai-stage-clippy-0.56.163.log`.
