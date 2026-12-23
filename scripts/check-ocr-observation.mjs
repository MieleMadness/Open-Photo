import assert from "node:assert/strict";

// Mirror ai_ocr::quality_report. Internal punctuation stays in a word.
// A stale missing list must never conceal a regression in the actual text.
export function checkOcrObservation(row) {
  const {id, expected, recognized, regions, missing} = row;
  assert.ok(Array.isArray(expected) && Array.isArray(recognized) && Array.isArray(regions), id);
  assert.ok(recognized.every(line => typeof line === "string"), id);
  assert.deepEqual(recognized, regions.map(region => region.text), id + " region text mismatch");
  const tokens = new Set(recognized.flatMap(line => line.split(/\p{White_Space}+/u))
    .map(word => word.replace(/^[^a-zA-Z0-9]+|[^a-zA-Z0-9]+$/g, "")
      .replace(/[a-z]/g, letter => letter.toUpperCase())));
  assert.deepEqual(missing, expected.filter(term => !tokens.has(term)), id + " incorrect missing terms");
}
