// Story 4.7 chart render tests: each feed's stale threshold reaches the control plane from
// `control-plane.freshness` (48h per daily feed and 168h for the air-gapped bundle by default).
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  armouryContainer,
  controlPlane,
  environment,
  render,
} from "./chart-render.mjs";

const SETTINGS = {
  "staleAfter.vulnerabilityDb": "ARMOURY_STALE_AFTER_VULNERABILITY_DB",
  "staleAfter.kev": "ARMOURY_STALE_AFTER_KEV",
  "staleAfter.epss": "ARMOURY_STALE_AFTER_EPSS",
  "staleAfter.cveList": "ARMOURY_STALE_AFTER_CVE_LIST",
  "staleAfter.osv": "ARMOURY_STALE_AFTER_OSV",
  "staleAfter.endOfLife": "ARMOURY_STALE_AFTER_END_OF_LIFE",
  bundleStaleAfter: "ARMOURY_BUNDLE_STALE_AFTER",
};
const planeEnv = (docs) =>
  environment(docs, armouryContainer(controlPlane(docs)));

test("by default each daily feed is stale after 48h and the bundle after 168h", () => {
  const plane = planeEnv(render().docs);
  for (const [key, name] of Object.entries(SETTINGS)) {
    const expected = key === "bundleStaleAfter" ? "168h" : "48h";
    assert.equal(plane.get(name), expected, `${key} -> ${name}`);
  }
});

test("each threshold value reaches its own setting", () => {
  const values = Object.keys(SETTINGS).map((key, index) => [
    key,
    `${index + 1}h`,
  ]);
  const { docs } = render(
    ...values.flatMap(([key, value]) => [
      "--set",
      `control-plane.freshness.${key}=${value}`,
    ]),
  );
  const plane = planeEnv(docs);
  for (const [key, value] of values) {
    assert.equal(plane.get(SETTINGS[key]), value, `${key} -> ${SETTINGS[key]}`);
  }
});
