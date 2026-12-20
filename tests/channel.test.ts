import test from "node:test";
import assert from "node:assert/strict";
import { channelOf, cmpSemver } from "../src/util.ts";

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
