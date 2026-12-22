import test from "node:test";
import assert from "node:assert/strict";
import { channelOf, cmpSemver, policyIssues } from "../src/util.ts";

test("klasyfikacja kanałów", () => {
  assert.equal(channelOf("0.1.1"), "stable");
  assert.equal(channelOf("v0.1.1-rc.2"), "rc");
  assert.equal(channelOf("0.1.2-nightly1"), "nightly");
  assert.equal(channelOf("0.1.2", true), "nightly");
  assert.equal(channelOf("abc"), null);
});

test("porządek wersji pre-release", () => {
  assert.ok(cmpSemver("0.1.2-nightly2", "0.1.2-nightly10") < 0);
  assert.ok(cmpSemver("0.1.1-rc.7", "0.1.1") < 0);
  assert.ok(cmpSemver("0.1.1", "0.1.2-nightly1") < 0);
  assert.ok(cmpSemver("0.1.1-rc2", "0.1.1-rc.10") < 0);
});

test("łańcuch pierwszeństwa z docs/versioning.md", () => {
  const chain = ["0.1.1-rc.4", "0.2.0-rc.1", "0.2.0-rc.2", "0.2.0", "0.2.1", "0.10.0"];
  for (let i = 0; i + 1 < chain.length; i++) assert.ok(cmpSemver(chain[i], chain[i + 1]) < 0, `${chain[i]} < ${chain[i + 1]}`);
  assert.ok(cmpSemver("0.2.1-rc.1", "0.2.1") < 0);
});

test("lint polityki wersjonowania", () => {
  assert.deepEqual(policyIssues("0.2.0-rc.1"), []);
  assert.deepEqual(policyIssues("0.2.1"), []);
  assert.deepEqual(policyIssues("0.2.0-rc2"), ["rcNoDot"]);
  assert.deepEqual(policyIssues("0.2.1-rc.1"), ["rcOnPatch"]);
  assert.deepEqual(policyIssues("0.2.01"), ["leadingZero"]);
  assert.deepEqual(policyIssues("0.2"), ["invalid"]);
});
