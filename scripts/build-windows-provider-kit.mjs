// Assemble a private offline diagnostic for an owner-controlled Windows PC.
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {createHash} from "node:crypto";
import {constants, copyFileSync, mkdirSync, readFileSync, writeFileSync} from "node:fs";
import {dirname, isAbsolute, join, relative, resolve} from "node:path";

const [models, fixtures, output] = process.argv.slice(2);
assert.ok(process.platform === "win32" && process.arch === "x64" && models && fixtures && output,
  "From the Windows x64 checkout run node scripts/build-windows-provider-kit.mjs <models> <v4-fixtures> <new-folder>");
const sha = file => createHash("sha256").update(readFileSync(file)).digest("hex");
for (const root of [models, fixtures, process.cwd()]) {
  const path = relative(resolve(root), resolve(output));
  assert.ok(isAbsolute(path) || path.startsWith("..\\"), "Use a fresh folder outside the inputs and checkout");
}
const manifest = join(fixtures, "fixtures.json");
assert.equal(sha(manifest), "4844bf194b56af5acd7a7104b0ddfa9deca7d1441556fa50f2f1c7ea88784dda");
const images = JSON.parse(readFileSync(manifest));
const assets = JSON.parse(readFileSync(join(models, "manifest.json"))).models;
const cargo = execFileSync("cargo", ["test", "--manifest-path", "src-tauri/Cargo.toml", "--lib",
  "--locked", "--offline", "--no-run", "--message-format=json"], {encoding:"utf8", maxBuffer:32*1024*1024});
const binaries = cargo.trim().split(/\r?\n/).map(line => JSON.parse(line))
  .filter(row => row.executable && row.target.name === "open_photo_lib" && row.profile.test);
assert.equal(binaries.length, 1, "Expected exactly one library test executable");
const executable = binaries[0].executable;
const files = [];
mkdirSync(output);
function copy(source, path, expected = sha(source)) {
  assert.equal(sha(source), expected, path);
  const dest = join(output, path);
  mkdirSync(dirname(dest), {recursive:true});
  copyFileSync(source, dest, constants.COPYFILE_EXCL);
  assert.equal(sha(dest), expected, path);
  files.push({path, sha256:expected});
}
copy(executable, "probe.exe");
copy(join(dirname(executable), "DirectML.dll"), "DirectML.dll");
copy("scripts/collect-windows-provider-run.ps1", "Collect.ps1");
copy(manifest, "fixtures/fixtures.json");
for (const {file, sha256} of images) copy(join(fixtures,file), "fixtures/" + file, sha256);
for (const name of ["faces-yunet.onnx", "faces-sface.onnx", "ocr-detector.onnx", "ocr-recognizer.onnx"]) {
  const asset = assets.find(item => item.name === name);
  assert.match(asset.sha256, /^[0-9a-f]{64}$/);
  copy(join(models, name), "models/" + name, asset.sha256);
}
for (const name of ["manifest.json", "NOTICE.md", "LICENSE-YuNet.txt", "LICENSE-SFace.txt",
  "LICENSE-PaddleOCR.txt", "LICENSE-RapidOCR.txt", "LICENSE-DirectML.txt"]) copy(join(models,name), "models/" + name);
copy("docs/WINDOWS_PROVIDER_KIT.txt", "READ-ME.txt");
const index = join(output, "kit.json");
writeFileSync(index, JSON.stringify({files}, null, 2), {flag:"wx"});
console.log("Kit manifest SHA-256", sha(index));
