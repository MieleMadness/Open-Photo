// Compare CPU reports from ocr_recognition_quality_probe against the same frozen labels.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";

function readReport(path) {
  const report = JSON.parse(readFileSync(path, "utf8"));
  assert.equal(report.ocrProvider, "cpu");
  assert.match(report.fixtureSha256, /^[a-f0-9]{64}$/);
  const rows = new Map();
  for (const row of report.ocr.observations) {
    assert.ok(row.id && !rows.has(row.id), "Missing or duplicate fixture ID");
    assert.ok(Array.isArray(row.expected) && Array.isArray(row.missing) && Array.isArray(row.recognized));
    assert.ok(row.missing.every(term => row.expected.includes(term)));
    rows.set(row.id, row);
  }
  assert.ok(rows.size, "Empty OCR report");
  return {hash: report.fixtureSha256, rows};
}

// These words are observations for manual review. Only the native scorer determines recall.
function words(row) {
  return new Set(row.recognized.join(" ").toUpperCase().match(/[A-Z0-9]+/g) ?? []);
}

const [beforePath, afterPath] = process.argv.slice(2);
assert.ok(beforePath && afterPath, "Usage: node scripts/compare-ocr.mjs baseline.json candidate.json");
const before = readReport(beforePath);
const after = readReport(afterPath);
assert.equal(before.hash, after.hash, "Fixture manifest changed");
assert.deepEqual(new Set(before.rows.keys()), new Set(after.rows.keys()), "Different OCR fixtures");

for (const [id, prior] of before.rows) {
  const next = after.rows.get(id);
  assert.deepEqual(prior.expected, next.expected, `Changed labels for ${id}`);
  const lost = next.missing.filter(term => !prior.missing.includes(term));
  const gained = prior.missing.filter(term => !next.missing.includes(term));
  const unexpected = !next.expected.length && next.recognized.some(line => line.trim());
  if (lost.length || unexpected) process.exitCode = 1;
  const nextWords = words(next);
  const review = [...words(prior)].filter(word => !nextWords.has(word) && !lost.includes(word));
  console.log(JSON.stringify({
    id, expected: next.expected.length,
    before: prior.expected.length - prior.missing.length,
    after: next.expected.length - next.missing.length,
    lost, gained, removedWordsForReview: review,
    unexpectedText: unexpected ? next.recognized : [],
  }));
}
