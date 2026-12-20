import test from "node:test";
import assert from "node:assert/strict";
import { JVM_FLAGS, analyzeJvmArgs, flagOn, toggleFlag } from "../src/jvmFlags.ts";

const f = (id: string) => JVM_FLAGS.find((x) => x.id === id)!;

test("przełączanie flag dokłada i usuwa dokładne tokeny", () => {
  let v = toggleFlag("-Dfoo=bar", f("pause"), true);
  assert.equal(v, "-Dfoo=bar -XX:MaxGCPauseMillis=100");
  assert.ok(flagOn(v, f("pause")));
  v = toggleFlag(v, f("pause"), false);
  assert.equal(v, "-Dfoo=bar");
});

test("wybór kolektora usuwa pozostałe kolektory", () => {
  const v = toggleFlag("-XX:+UseG1GC -XX:+DisableExplicitGC", f("zgc"), true);
  assert.deepEqual(v.split(" ").sort(), ["-XX:+DisableExplicitGC", "-XX:+UseZGC"]);
});

test("walidator wykrywa konflikty", () => {
  const codes = (s: string) => analyzeJvmArgs(s).map((w) => w.code);
  assert.deepEqual(codes("-XX:+UseG1GC -XX:+UseZGC"), ["multiGc"]);
  assert.ok(codes("-Xmx4G").includes("heap"));
  assert.ok(codes("-XX:+AlwaysPreTouch -XX:-AlwaysPreTouch").includes("contradict"));
  assert.ok(codes("-XX:+ZGenerational").includes("zgenNoZgc"));
  assert.deepEqual(codes("-XX:+UseG1GC -Dfoo=bar"), []);
});
