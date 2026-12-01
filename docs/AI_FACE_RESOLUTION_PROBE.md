# Native People face resolution probe

Roadmap item 9 compared detector sizes in the native Windows CPU pipeline at app version 0.56.166. The 28 fixtures contain 11 portraits, 12 photos without people, and five group photographs or derived group fixtures. Group labels count foreground faces. The 320-pixel detection records exactly matched the previous 0.56.166 report on all 23 shared fixtures. [Previous quality run](AI_QUALITY_0_56_166.md)

| Measure | Existing 320 px | 320 px with confirmation | Direct 640 px |
| --- | ---: | ---: | ---: |
| Labeled foreground faces detected | 34/35 | 34/35 | 35/35 |
| Extra boxes | 3 | 0 | 0 |
| Fixtures with the expected count | 24/28 | 27/28 | 28/28 |
| Same face key for matched boxes | 34/34 | 34/34 | 0/34 |

Confirmation accepts a 320-pixel box scoring at least 0.80. For lower scores, it requires a 640-pixel box with intersection over union of at least 0.30. The rule would run the second pass on four fixtures. It dismissed the doll, mallard, and sunflower boxes and kept the six distant crew faces originally detected. The seventh distant crew face appeared only in the direct 640-pixel output.

Confirmation retains each accepted box and its landmarks, leaving the corresponding SFace crop and key intact. The direct 640-pixel pass can change both the box and landmarks. The probe compared keys from the best-overlapping box at each size and found a different key in all 34 matched cases. This measures exact key stability. Reviewed identity retention after a detector change would need separate end-to-end verification.

The group fixtures use three NASA originals and two derivatives. The derivatives darken the Apollo 11 crew portrait and inset a half-scale STS-47 image into a canvas to exercise dim and distant faces. [Apollo 11 crew](https://commons.wikimedia.org/wiki/File:Apollo_11_Crew.jpg) · [Apollo 11 anniversary](https://commons.wikimedia.org/wiki/File:Apollo_11_crew_members.jpg) · [STS-47 crew](https://commons.wikimedia.org/wiki/File:STS-47_crew.jpg)

## Verification and open work

The ignored native test `ai_quality_tests::face_resolution_confirmation_probe` uses the licensed manifest and pinned YuNet/SFace models. The local evidence is in `audit-output/ai-people-confirmation-v5/fixtures.json` and `audit-output/ai-people-native-confirmation-v5.json`. The probe verifies fixture hashes before and after inference. The manifest SHA-256 is `d5af57f91ae52d29f044cc1cac5cfbd458170c1e72865edb9c2cef7391d2b9d`.

The CPU probe, 13 focused People tests, formatting, and all-target Clippy with warnings denied passed. The prepared-model cancellation acceptance test retains its separate opt-in. Production continues to use 320-pixel detection. Item 9 remains open for broader independent false-positive and distant-face coverage and a recovery approach that preserves reviewed links. GPU and installed performance coverage remain in the later acceptance items.
