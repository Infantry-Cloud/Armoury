// Story 4.6 chart render tests: the trusted public keys of an offline bundle import reach the control
// plane from `control-plane.feeds.bundle.trustedPublicKeys` (default none), apart from the checkpoint keys.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import {
  CHART,
  REPO,
  armouryContainer,
  controlPlane,
  environment,
  render,
} from "./chart-render.mjs";

const VALUE = "control-plane.feeds.bundle.trustedPublicKeys";
const SETTING = "ARMOURY_BUNDLE_TRUSTED_PUBLIC_KEYS";
const planeEnv = (docs) =>
  environment(docs, armouryContainer(controlPlane(docs)));
const BLOCKS = /-----BEGIN PUBLIC KEY-----\n[^-]+\n-----END PUBLIC KEY-----/g;
const block = (body) =>
  `-----BEGIN PUBLIC KEY-----\n${body}\n-----END PUBLIC KEY-----\n`;

test("by default no key is trusted, so every import is refused", () => {
  for (const args of [[], ["--set", "airGapped=true"]]) {
    const value = planeEnv(render(...args).docs).get(SETTING) ?? "";
    assert.equal(
      value.match(BLOCKS),
      null,
      `${args.join(" ") || "default"}: no trusted key`,
    );
  }
});

test("each trusted key reaches the control plane whole and in order, apart from the checkpoint keys", () => {
  const keys = [
    block("Zmlyc3QgYnVuZGxlIGtleQ=="),
    block("c2Vjb25kIGJ1bmRsZSBrZXk="),
  ];
  const { docs } = render("--set-json", `${VALUE}=${JSON.stringify(keys)}`);
  const env = planeEnv(docs);
  const value = env.get(SETTING);
  assert.ok(value, `the control plane gets ${SETTING}`);
  assert.deepEqual(
    value.match(BLOCKS),
    keys.map((key) => key.trimEnd()),
  );
  assert.equal(
    value.replace(BLOCKS, "").trim(),
    "",
    "only whitespace stands between the keys",
  );
  // A bundle key never verifies a ledger checkpoint (`signing.previousPublicKeys`).
  assert.equal(
    (env.get("ARMOURY_SIGNING_PREVIOUS_PUBLIC_KEYS") ?? "").match(BLOCKS),
    null,
  );
});

test("the README documents the value and the way out of a refused import", () => {
  const text = readFileSync(join(REPO, CHART, "README.md"), "utf8");
  assert.ok(text.includes(`| \`${VALUE}\` |`), `README documents ${VALUE}`);
  // DW-160: a bundle without `--scope` carries a CVE List baseline; DW-86: a restart needs the import again.
  const paragraphs = text.split(/\n\s*\n/);
  assert.ok(
    paragraphs.some(
      (paragraph) =>
        /--scope/.test(paragraph) &&
        /baseline/.test(paragraph) &&
        /import/i.test(paragraph),
    ),
    "README names a bundle without --scope as the way out",
  );
  assert.ok(
    paragraphs.some(
      (paragraph) =>
        /restart/i.test(paragraph) &&
        /import/i.test(paragraph) &&
        /bundle/.test(paragraph),
    ),
    "README says that a restart needs the bundle imported again",
  );
});
