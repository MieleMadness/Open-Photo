// Check the December 12 CPU holdouts. Fixtures and raw reports stay outside Git.
import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";
import {join} from "node:path";

const [root] = process.argv.slice(2);
assert.ok(root, "Usage: node scripts/check-quality-holdouts.mjs <audit-output>");
const groups = "aecf770c42412d96946427dee902b9e5c494c0d38400f0f4a095bf972ee8d571";
const parks = "0311d7a27f52a12030a11543c3eb0ce0a17b81a0910a93351f5f98f110807e43";
const sha = bytes => createHash("sha256").update(bytes).digest("hex");

function fixtures(directory, expectedHash) {
  const bytes = readFileSync(join(root, directory, "fixtures.json"));
  assert.equal(sha(bytes), expectedHash, directory);
  const rows = JSON.parse(bytes);
  for (const row of rows) {
    assert.equal(sha(readFileSync(join(root, directory, row.file))), row.sha256, row.id);
  }
  return rows;
}

function report(name, expectedHash, labels, kind) {
  const data = JSON.parse(readFileSync(join(root, name), "utf8"));
  assert.equal(data.fixtureSha256, expectedHash, name);
  assert.equal(kind === "face" ? data.provider : data.ocrProvider, "cpu", name);
  const observations = (kind === "face" ? data.result : data.ocr).observations;
  const expected = labels.filter(item => item.kind === kind);
  assert.deepEqual(observations.map(item => item.id), expected.map(item => item.id), name);
  return observations.map((row, i) => [row, expected[i]]);
}

function checkFaces([row, label]) {
  const {id, productionFaces, groupRescan} = row;
  assert.equal(row.expectedFaces, label.points.length, id);
  const retained = row.keptPrimaryIndices.map(index => row.primary[index]);
  const boxes = [...retained, ...row.recovered];
  assert.equal(boxes.length, productionFaces, id);
  if (id === "class-1998") {
    assert.equal(row.reviewedReindex, 29, id);
    assert.equal(retained.length, 29, id);
  }
  if (productionFaces) {
    if (groupRescan.added.length) assert.equal(groupRescan.reviewedPreserved, productionFaces, id);
    boxes.push(...groupRescan.added);
  } else {
    assert.equal(row.emptyRescanFaces, row.emptyRescanDetections.length, id);
    boxes.push(...row.emptyRescanDetections);
  }
  assert.equal(boxes.length, label.points.length, id);
  const used = new Set();
  for (const [x, y] of label.points) {
    const hits = boxes.filter(box => x >= box.x && x <= box.x + box.width
      && y >= box.y && y <= box.y + box.height);
    assert.equal(hits.length, 1, `${id}: expected one box at ${x},${y}`);
    assert.ok(!used.has(hits[0]), `${id}: one box matched multiple labels`);
    used.add(hits[0]);
  }
  const times = [row.productionMicros, productionFaces ? groupRescan.micros : row.emptyRescanMicros];
  assert.ok(times.every(t => Number.isSafeInteger(t) && t > 0), `${id}: missing processing time`);
  console.log(`${id}: ${productionFaces} indexed, ${boxes.length} after rescan, ms ${times.map(t => Math.round(t / 1000)).join(" / ")}`);
}

const groupLabels = fixtures("ai-people-groups-1212", groups);
const parkLabels = fixtures("ai-ocr-parks-1212", parks);
report("m9-people-check1212.json", groups, groupLabels, "face").forEach(checkFaces);
report("m9-parkfaces1212.json", parks, parkLabels, "face").forEach(checkFaces);
for (const [row, label] of report("m9-parksigns1212.json", parks, parkLabels, "ocr")) {
  assert.deepEqual(row.expected, label.expected, row.id);
  assert.deepEqual(row.missing, [], row.id);
  const words = row.recognized.join(" ").toUpperCase().split(/\s+/);
  for (const term of label.expected) assert.ok(words.includes(term), `${row.id}: missing ${term}`);
  console.log(`${row.id}: ${label.expected.length} labeled terms matched`);
}
