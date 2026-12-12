// Read-only check for the v4 and independent group runs of paired_provider_probe.
// A CPU-only trace alone cannot establish why DirectML was unavailable.
import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";
import {basename, join} from "node:path";

const [path, mode, groupsDir] = process.argv.slice(2);
assert.ok(path?.endsWith(".json") && ["directml", "fallback", "absent"].includes(mode),
  "Usage: node scripts/check-provider-traces.mjs report.json directml|fallback|absent [group-fixture-directory]");
const report = JSON.parse(readFileSync(path, "utf8"));
const digest = bytes => createHash("sha256").update(bytes).digest("hex");
const groupHash = "aecf770c42412d96946427dee902b9e5c494c0d38400f0f4a095bf972ee8d571";
const additionalHash = "d8c049c9daa8d2840de0132df555f4c3a5683a759d165d922f599e13989a3fa7";
const mixedHash = "4844bf194b56af5acd7a7104b0ddfa9deca7d1441556fa50f2f1c7ea88784dda";
if (groupsDir) assert.ok([groupHash, additionalHash].includes(report.fixtureSha256), "Unknown group manifest");
else assert.equal(report.fixtureSha256, mixedHash);
const models = ["faces", "face_embedder"];
if (!groupsDir) models.push("ocr", "ocr_recognizer");
// Missing-adapter exercises never qualify as a default hardware run.
// Only historical DirectML reports can omit the session history.
const exercise = mode === "absent";
const keys = models.flatMap(model => [model + "-cpu", model + "-auto"]).sort();
assert.deepEqual(Object.keys(report.traces).sort(), keys);
if (mode !== "directml" || "sessionStarts" in report || "adapterSelection" in report) {
  assert.equal(report.adapterSelection, exercise ? "unavailable-test-only" : "default", "adapter selection");
  assert.deepEqual(Object.keys(report.sessionStarts).sort(), keys);
}
assert.deepEqual(report.faceKeys, [
  "yunet-2026may:oriented-v2:weak-recovery-v1:ebafce4e3c118d6554634be5c27ab333b4c047a9a8c3faf1d7cf93101c22f0f0",
  "sface-2021dec:oriented-v2:0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79",
]);
assert.deepEqual(report.ocrKeys, groupsDir ? null : [
  "ppocrv3-en-det-mobile:oriented-v2:ea07c15d38ac40cd69da3c493444ec75b44ff23840553ff8ba102c1219ed39c2",
  "ppocrv4-en-rec-mobile:oriented-v2:ctc-v3:crop-v2:width-v1:e8770c967605983d1570cdf5352041dfb68fa0c21664f49f47b155abd3e0e318",
]);
assert.ok(typeof report.runtime === "string" && report.runtime.trim(), "Missing runtime");
assert.ok(typeof report.appVersion === "string" && report.appVersion.trim(), "Missing app version");

// Freeze the v4 baseline per image. Totals alone can hide a missed portrait
// offset by a false detection, or missing OCR regions offset by new splits.
const portraits = [
  "lincoln-1863", "lincoln-1865", "grant-1864", "grant-1870", "douglass-1850s", "douglass-1879",
  "johnson-1966", "johnson-2008", "jemison-portrait", "jemison-training", "ride-portrait",
];
const negatives = [
  "negative-golden-15682", "negative-golden-1520007", "negative-golden-58650348", "negative-golden-69553748",
  "negative-mallard-3020713", "negative-mallard-42046913", "negative-mallard-42047217", "negative-mallard-75076297",
  "negative-sunflower-24660824", "negative-sunflower-49500944", "negative-sunflower-49501119", "negative-sunflower-54888329",
];
const expected = {
  face: new Map([...portraits.map(id => [id, 1]), ...negatives.map(id => [id, 0])]),
  ocr: new Map([
    ["street-tram", 3], ["status-screen", 3], ["receipt-skew", 3],
    ["low-contrast", 2], ["oakland-placard", 11], ["dense-lines", 4],
  ]),
};

const labels = new Map();
if (groupsDir) {
  const bytes = readFileSync(join(groupsDir, "fixtures.json"));
  assert.equal(digest(bytes), report.fixtureSha256);
  for (const item of JSON.parse(bytes)) {
    assert.equal(digest(readFileSync(join(groupsDir, item.file))), item.sha256, item.id);
    const points = item.points ?? [];
    assert.equal(points.length, item.expected_faces, item.id);
    labels.set(item.id, points);
  }
  expected.face = new Map([...labels].map(([id, points]) => [id, points.length]));
}

// Match both modes to independently labeled centers, including the panorama.
// A geometric pair must preserve the same label even when score order changes.
function checkGroup(id, result) {
  const points = labels.get(id);
  const locate = ({indexed, rescanMicros, boxes}) => {
    const baseline = new Map([["class-1978", 0], ["ascan-1996", 42]]);
    assert.equal(indexed, baseline.get(id) ?? points.length, id);
    assert.ok(Number.isSafeInteger(rescanMicros) && rescanMicros > 0, id);
    return labeledCenters(boxes);
  };
  const labeledCenters = boxes => {
    assert.ok(Array.isArray(boxes), id + " missing boxes");
    assert.equal(boxes.length, points.length, id);
    const order = boxes.map(box => {
      assert.ok(box.length === 4 && box.every(Number.isFinite), id);
      const [x, y, w, h] = box;
      const hits = points.filter(([cx, cy]) => cx >= x && cx <= x + w && cy >= y && cy <= y + h);
      assert.equal(hits.length, 1, id + " ambiguous or missing center");
      return hits[0];
    });
    assert.equal(new Set(order).size, points.length, id + " repeated center");
    return order;
  };
  const cpu = locate(result.cpuRescan);
  const auto = locate(result.autoRescan);
  // Refresh boxes are in the order of the original synthetic names.
  assert.deepEqual(labeledCenters(result.cpuToAutoRefresh), cpu, id + " CPU to Auto refresh");
  assert.deepEqual(labeledCenters(result.autoToCpuRefresh), auto, id + " Auto to CPU refresh");
  for (const field of ["cpuIndex", "autoIndex"]) {
    const indices = result.matched.map(pair => pair[field]);
    assert.ok(indices.every(i => Number.isSafeInteger(i) && i >= 0 && i < points.length), id);
    assert.equal(new Set(indices).size, points.length, id + " reused face");
  }
  for (const pair of result.matched) {
    assert.equal(cpu[pair.cpuIndex], auto[pair.autoIndex], id + " different labeled faces");
    const a = result.cpuRescan.boxes[pair.cpuIndex];
    const b = result.autoRescan.boxes[pair.autoIndex];
    assert.ok(a.every((x, i) => Math.abs(x - b[i]) <= 0.01), id + " changed face box");
    if (pair.maxVectorDelta > 0.0002) {
      assert.deepEqual(a, b, id + " outlier requires identical boxes");
      assert.ok(pair.maxLandmarkDelta <= 0.001, id + " outlier requires precise landmarks");
    }
  }
}

const {observations} = report;
assert.equal(observations.length, groupsDir ? labels.size : 29);
assert.equal(new Set(observations.map(row => row.id)).size, observations.length);
for (const kind of groupsDir ? ["face"] : ["face", "ocr"]) {
  const rows = observations.filter(row => row.kind === kind);
  assert.equal(rows.length, expected[kind].size);
  assert.ok(rows.some(row => row.result.cancelChecked === true), kind);
  let count = 0;
  for (const {id, result} of rows) {
    assert.ok(expected[kind].has(id), "Unexpected fixture: " + id);
    assert.equal(result.cpuCount, expected[kind].get(id), id);
    assert.equal(result.cpuCount, result.autoCount, id);
    assert.ok([result.cpuMicros, result.autoMicros].every(t => Number.isSafeInteger(t) && t > 0), id);
    count += result.cpuCount;
    if (kind === "ocr") {
      assert.equal(result.sameText, true, id);
      continue;
    }
    assert.ok(Array.isArray(result.matched), id);
    assert.equal(result.matched.length, result.cpuCount, id);
    if (groupsDir) checkGroup(id, result);
    for (const pair of result.matched) {
      assert.ok([pair.maxVectorDelta, pair.maxLandmarkDelta, pair.iou, pair.cosine].every(Number.isFinite), id);
      // The original mixed corpus keeps its measured component bound. Group
      // outliers must also pass the exact-box check and the total drift bound.
      if (groupsDir || "distanceSquared" in pair) {
        assert.ok(Number.isFinite(pair.distanceSquared)
          && pair.distanceSquared >= pair.maxVectorDelta ** 2 && pair.distanceSquared <= 2e-6,
          id + " vector drift");
      }
      assert.ok(pair.maxVectorDelta >= 0 && pair.maxVectorDelta <= (groupsDir ? 0.0004 : 0.0002)
        && pair.maxLandmarkDelta >= 0 && pair.maxLandmarkDelta <= 0.01
        && pair.iou >= 0.99 && pair.iou <= 1.000001
        && pair.cosine >= 0.99999 && pair.cosine <= 1.000001, id);
      if (mode === "absent") assert.equal(pair.sameVectorBytes, true, id);
      assert.equal(pair.reviewedPreserved, true, id);
      assert.equal(pair.reversePreserved, true, id);
    }
  }
  const total = [...expected[kind].values()].reduce((sum, n) => sum + n, 0);
  assert.equal(count, total, kind);
  console.log(`${kind}: ${count} matched across ${rows.length} photos`);
}

const hashes = new Set();
for (const model of models) {
  for (const device of ["cpu", "auto"]) {
    const key = `${model}-${device}`;
    const {file, sha256, kernels} = report.traces[key];
    assert.ok(file === basename(file) && file.startsWith(key + "_") && file.endsWith(".json"), key);
    assert.equal(file.includes("_absent_"), exercise, key + " test-only trace");
    if (report.sessionStarts) {
      const attempts = report.sessionStarts[key];
      const retry = device === "auto" && attempts.length === 2;
      assert.equal(file.includes("_cpu_retry_"), retry, key + " retry trace");
      if (retry) {
        assert.notEqual(mode, "directml", key);
        const reason = attempts[0].result;
        assert.ok(["directml-registration-failed", "model-failed"].includes(reason), key + " startup cause");
        if (exercise) assert.equal(reason, "directml-registration-failed", key);
        assert.deepEqual(attempts, [{mode: "auto", result: reason}, {mode: "cpu", result: "ready"}], key);
      } else {
        assert.ok(!exercise || device === "cpu", key + " missing retry");
        assert.deepEqual(attempts, [{mode: device, result: "ready"}], key);
      }
    }
    const bytes = readFileSync(join(path.slice(0, -5) + ".traces", file));
    assert.equal(digest(bytes), sha256, key);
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
    if (exercise && device === "auto") {
      assert.deepEqual(counts, report.traces[model + "-cpu"].kernels, key + " CPU workload");
    }
    console.log(key, counts);
  }
}
