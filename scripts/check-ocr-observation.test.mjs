import assert from "node:assert/strict";
import test from "node:test";
import {checkOcrObservation} from "./check-ocr-observation.mjs";

const text = "(park!)\u2003bath-garage ß";
const row = {
  id: "punctuation", expected: ["PARK", "BATH", "GARAGE", "SS"],
  recognized: [text], regions: [{text}], missing: ["BATH", "GARAGE", "SS"],
};

test("match the native whitespace, edge punctuation and ASCII case rules", () => {
  checkOcrObservation(row);
  checkOcrObservation({id: "negative", expected: [], recognized: [], regions: [], missing: []});
});

test("detect stale scores and inconsistent region text", () => {
  for (const changes of [
    {missing: []}, {recognized: []}, {regions: []},
    {missing: [...row.missing, "PARK"]}, {recognized: [], regions: []},
  ]) {
    assert.throws(() => checkOcrObservation({...row, ...changes}), assert.AssertionError);
  }
});
