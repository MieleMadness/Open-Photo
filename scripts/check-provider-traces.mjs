// Read-only check for the pinned v4 quality corpus and paired_provider_probe.
// A CPU-only trace alone cannot establish why DirectML was unavailable.
import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";
import {basename, join} from "node:path";

const [path, mode] = process.argv.slice(2);
assert.ok(path?.endsWith(".json") && ["directml", "fallback"].includes(mode),
  "Usage: node scripts/check-provider-traces.mjs report.json directml|fallback");
const report = JSON.parse(readFileSync(path, "utf8"));
assert.equal(report.fixtureSha256, "4844bf194b56af5acd7a7104b0ddfa9deca7d1441556fa50f2f1c7ea88784dda");
const models = ["faces", "face_embedder", "ocr", "ocr_recognizer"];
assert.deepEqual([...report.faceKeys, ...report.ocrKeys].map(key => key.split(":").at(-1)), [
  "ebafce4e3c118d6554634be5c27ab333b4c047a9a8c3faf1d7cf93101c22f0f0",
  "0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79",
  "ea07c15d38ac40cd69da3c493444ec75b44ff23840553ff8ba102c1219ed39c2",
  "e8770c967605983d1570cdf5352041dfb68fa0c21664f49f47b155abd3e0e318",
]);
const hashes = new Set();
for (const model of models) {
  for (const device of ["cpu", "auto"]) {
    const key = `${model}-${device}`;
    const {file, sha256, kernels} = report.traces[key];
    assert.ok(file === basename(file) && file.startsWith(key + "_") && file.endsWith(".json"), key);
    const bytes = readFileSync(join(path.slice(0, -5) + ".traces", file));
    assert.equal(createHash("sha256").update(bytes).digest("hex"), sha256, key);
    assert.ok(!hashes.has(sha256), `Repeated trace for ${key}`);
    hashes.add(sha256);
    const counts = {};
    let dmlCompute = 0;
    for (const event of JSON.parse(bytes)) {
      if (event.cat !== "Node" || event.ph !== "X" || !event.name?.endsWith("_kernel_time")) continue;
      const {provider, op_name: op} = event.args;
      assert.ok(["CPUExecutionProvider", "DmlExecutionProvider"].includes(provider), key);
      counts[provider] = (counts[provider] ?? 0) + 1;
      if (provider === "DmlExecutionProvider" && /Conv|MatMul|Gemm|DmlFusedNode/.test(op)) dmlCompute++;
    }
    assert.deepEqual(counts, kernels, key);
    if (device === "auto" && mode === "directml") {
      assert.ok(dmlCompute > 0, `No DirectML compute kernels for ${key}`);
    } else {
      assert.ok(counts.CPUExecutionProvider > 0 && !counts.DmlExecutionProvider, key);
    }
    console.log(key, counts);
  }
}

const {observations} = report;
assert.equal(observations.length, 29);
assert.equal(new Set(observations.map(row => row.id)).size, 29);
for (const kind of ["face", "ocr"]) {
  const rows = observations.filter(row => row.kind === kind);
  assert.equal(rows.length, kind === "face" ? 23 : 6);
  assert.ok(rows.some(row => row.result.cancelChecked === true), kind);
  let count = 0;
  for (const {id, result} of rows) {
    assert.equal(result.cpuCount, result.autoCount, id);
    assert.ok([result.cpuMicros, result.autoMicros].every(t => Number.isSafeInteger(t) && t > 0), id);
    assert.ok(Number.isInteger(result.cpuCount) && result.cpuCount >= 0, id);
    count += result.cpuCount;
    if (kind === "ocr") {
      assert.equal(result.sameText, true, id);
      continue;
    }
    assert.equal(result.matched.length, result.cpuCount, id);
    for (const pair of result.matched) {
      assert.ok(Number.isFinite(pair.maxVectorDelta) && pair.maxVectorDelta <= 0.0002
        && pair.iou >= 0.99 && Number.isFinite(pair.maxLandmarkDelta)
        && pair.maxLandmarkDelta <= 0.01 && pair.cosine >= 0.99999, id);
      assert.equal(pair.reviewedPreserved, true, id);
      assert.equal(pair.reversePreserved, true, id);
    }
  }
  assert.equal(count, kind === "face" ? 11 : 26, kind);
  console.log(`${kind}: ${count} matched across ${rows.length} photos`);
}
