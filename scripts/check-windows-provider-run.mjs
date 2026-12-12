// Verify a collected folder against the original kit before reviewing hardware suitability.
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";
import {join} from "node:path";
import {fileURLToPath} from "node:url";

const [kit, run, mode] = process.argv.slice(2);
assert.ok(kit && run && ["directml", "fallback"].includes(mode),
  "Usage: node scripts/check-windows-provider-run.mjs <original-kit> <results> directml|fallback");
const sha = path => createHash("sha256").update(readFileSync(path)).digest("hex").toUpperCase();
const read = file => JSON.parse(readFileSync(join(run, file)));
const machine = read("machine.json");
const summary = read("collection.json");
assert.equal(machine.kitSha256, sha(join(kit, "kit.json")), "Wrong kit");
assert.equal(summary.reportSha256, sha(join(run, "paired.json")), "Changed probe report");
assert.equal(summary.machineSha256, sha(join(run, "machine.json")), "Changed computer inventory");
assert.equal(summary.startupSha256, sha(join(run, "startup.log")), "Changed startup log");
assert.ok(machine.windows && machine.adapters.length > 0 && machine.adapters.every(a => a.Name && a.DriverVersion));
assert.equal(read("paired.json").adapterSelection, "default");
const checker = fileURLToPath(new URL("./check-provider-traces.mjs", import.meta.url));
execFileSync(process.execPath, [checker, join(run, "paired.json"), mode], {stdio:"inherit"});
console.log(machine.windows, machine.adapters);
console.log("Provider traces verified. Check hardware support independently and review startup.log.");
