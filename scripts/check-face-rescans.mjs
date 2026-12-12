// Offline regression check for the Windows face_resolution_confirmation_probe reports.
// Approximate face centers were checked on the four existing zero-result group fixtures.
// Coordinates for the field team use the 1500px-wide review image, scaled to source pixels.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";

const centers = {
  "ascan-1996": [
    [830,376], [930,410], [1120,385], [1211,430], [1367,405], [1540,416], [1715,356],
    [1875,372], [2070,369], [2240,374], [2446,385], [2652,444], [2817,423], [3005,414],
    [3210,372], [238,600], [352,541], [572,552], [702,562], [886,613], [1135,552],
    [1380,564], [1610,638], [1890,529], [2160,600], [2424,546], [2642,617], [2816,558],
    [3040,586], [3222,492], [3475,627], [458,810], [715,861], [980,876], [1208,856],
    [1466,845], [1717,828], [1991,862], [2250,864], [2517,899], [2785,876], [3080,904],
    [3389,891],
  ],
  "field-team": [
    [123,365], [173,330], [237,334], [305,340], [370,359], [421,358], [451,355],
    [488,375], [526,372], [574,385], [609,370], [658,386], [694,346], [750,384],
    [789,368], [837,390], [864,366], [921,360], [940,393], [986,374], [1024,387],
    [1070,363], [1103,398], [1147,388], [1185,414], [1268,405], [1340,398], [1400,405],
  ].map(point => point.map(value => value * 2048 / 1500)),
  "rocky-hillside": [[780,116], [603,244], [670,280]],
  "sts-107-30": [[383,263], [413,288], [443,272], [482,290], [518,266], [541,290], [577,275]],
  "sts-135-30": [[400,300], [458,300], [515,300], [567,304]],
};

const manifests = new Set([
  "d5af57f91ae52d29f044cc1cac5cbfbd458170c1e72865edb9c2cef7391d2b9d",
  "b8438083be587f82274439bb3d9fe0a3b0573abfb1fcc7c57219b3b157424cec",
  "2e40757e6d35bd1c08dd822a1061d03cd7523fe4dc8f12e6e4477db287214bbf",
]);
// The optional fourth report enables the partial-group and duplicate checks.
const includeGroups = process.argv.length === 6;
if (includeGroups) manifests.add("d8c049c9daa8d2840de0132df555f4c3a5683a759d165d922f599e13989a3fa7");
const seen = new Set();
let negatives = 0;
let matched = 0;
for (const path of process.argv.slice(2)) {
  const report = JSON.parse(readFileSync(path, "utf8"));
  assert.ok(manifests.delete(report.fixtureSha256), `Unexpected or duplicate manifest in ${path}`);
  for (const row of report.result.observations) {
    const {id, groupRescan} = row;
    assert.ok(!seen.has(id), `Repeated fixture ${id}`);
    seen.add(id);
    if (includeGroups && row.productionFaces > 0) {
      assert.ok(Array.isArray(groupRescan?.added), `Rerun the group rescan probe for ${id}`);
      assert.equal(row.productionFaces + groupRescan.added.length, row.expectedFaces, id);
      if (id !== "ascan-1996") assert.equal(groupRescan.added.length, 0, id);
    }
    if (row.expectedFaces !== 0 && !Object.hasOwn(centers, id)) continue;
    const points = centers[id] ?? [];
    assert.equal(row.expectedFaces, points.length, id);
    let boxes = row.emptyRescanDetections;
    if (id === "ascan-1996") {
      assert.equal(row.productionFaces, 42, id);
      assert.equal(groupRescan.reviewedPreserved, 42, id);
      boxes = [
        ...row.keptPrimaryIndices.map(index => row.primary[index]),
        ...row.recovered,
        ...groupRescan.added,
      ];
    } else {
      assert.equal(row.productionFaces, 0, id);
      assert.equal(row.emptyRescanFaces, points.length, id);
    }
    assert.equal(boxes.length, points.length, id);
    if (!points.length) negatives++;
    const used = new Set();
    for (const [x, y] of points) {
      const hits = boxes.filter(box => x >= box.x && x <= box.x + box.width
        && y >= box.y && y <= box.y + box.height);
      assert.equal(hits.length, 1, `Expected one box at ${x},${y} in ${id}`);
      assert.ok(!used.has(hits[0]), `One box covers multiple faces in ${id}`);
      used.add(hits[0]);
      matched++;
    }
  }
}
assert.equal(manifests.size, 0, "Supply the confirmation, NASA and recovery holdout reports");
assert.equal(seen.size, includeGroups ? 54 : 44);
assert.equal(negatives, includeGroups ? 27 : 18);
assert.equal(matched, includeGroups ? 85 : 42);
console.log(`${matched} distinct face locations matched, ${negatives} negative controls stayed empty`);
