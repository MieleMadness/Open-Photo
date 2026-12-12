// Recheck a generated Gemma run without loading any models or opening a library.
import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";
import {join} from "node:path";

const directory = process.argv[2];
assert.ok(directory, "Usage: node scripts/check-gemma-providers.mjs trace-directory");
const digest = bytes => createHash("sha256").update(bytes).digest("hex");
const summary = JSON.parse(readFileSync(join(directory, "summary.json"), "utf8"));
assert.equal(summary.kind, "gemma-provider-profiles");
assert.equal(summary.syntheticOnly, true);
assert.equal(summary.key, "embeddinggemma2-daa72c51243991dfcaf9f9137d2c573d8f7790c0-q8-affine64-v1-512:oriented-v2");
assert.ok(Number.isFinite(summary.maxDelta) && summary.maxDelta >= 0 && summary.maxDelta < 1e-5);
assert.ok(summary.appVersion?.trim() && summary.runtime?.trim());
const manifest = readFileSync(new URL("../crates/miele-photo-ai-native/models/gemma-models.json", import.meta.url), "utf8");
// The compiled manifest includes the checkout's line endings.
const lf = manifest.replaceAll("\r\n", "\n");
assert.ok([digest(lf), digest(lf.replaceAll("\n", "\r\n"))].includes(summary.manifestSha256));
assert.equal(summary.runs.length, 4);

const seen = new Set();
for (const device of ["cpu", "auto"]) {
  for (const scope of ["image", "query"]) {
    const run = summary.runs.find(row => row.device === device && row.scope === scope);
    const label = device + "-" + scope;
    assert.ok(run, label);
    const graphs = ["model_quantized.onnx"];
    if (scope === "image") graphs.push("vision_encoder_quantized.onnx");
    assert.equal(run.traces.length, graphs.length, label);
    for (const graph of graphs) {
      const trace = run.traces.find(row => row.file.startsWith(graph + "_"));
      assert.ok(trace && /^[a-zA-Z0-9_.-]+\.json$/.test(trace.file), label + " " + graph);
      const bytes = readFileSync(join(directory, label, trace.file));
      assert.equal(digest(bytes), trace.sha256, trace.file);
      assert.ok(!seen.has(trace.sha256), "Repeated trace " + trace.file);
      seen.add(trace.sha256);
      let count = 0, compute = 0;
      for (const event of JSON.parse(bytes)) {
        if (event.cat !== "Node" || event.ph !== "X" || !event.name?.endsWith("_kernel_time")) continue;
        assert.equal(event.args.provider, "CPUExecutionProvider", trace.file);
        count++;
        if (/MatMul|Gemm|Conv/.test(event.args.op_name)) compute++;
      }
      assert.ok(compute > 0, "No CPU compute kernels in " + trace.file);
      assert.deepEqual(trace.kernels, {CPUExecutionProvider: count}, trace.file);
      console.log(label, graph, count, "CPU kernels");
    }
  }
}
console.log("Maximum embedding difference", summary.maxDelta);
