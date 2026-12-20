import test from "node:test";
import assert from "node:assert/strict";
import { consolidateSections, familyKey, splitFamily } from "../src/grouping.ts";

test("różne wersje tej samej paczki mają wspólny klucz", () => {
  assert.equal(familyKey("Fabulously Optimized 26.4"), familyKey("Fabulously Optimized 26.2"));
  assert.equal(familyKey("Fabulously Optimized (26.4)"), familyKey("fabulously-optimized_26.2"));
  assert.equal(familyKey("Fabulously Optimized [1.21.1]"), familyKey("Fabulously Optimized v26.2"));
  assert.equal(familyKey("Fabulously Optimized"), familyKey("Fabulously Optimized 26.4"));
  assert.equal(familyKey("Create 1.20.1-fabric"), familyKey("Create 1.19.2"));
});

test("alias FO łączy się tylko z Fabulously Optimized", () => {
  assert.equal(familyKey("FO 26.4"), familyKey("Fabulously Optimized 26.2"));
  assert.notEqual(familyKey("FOO 26.4"), familyKey("Fabulously Optimized 26.2"));
});

test("obce paczki i nazwy złożone z samej wersji nie łączą się", () => {
  assert.notEqual(familyKey("Create 1.2"), familyKey("Create Live 1.2"));
  assert.notEqual(familyKey("Better MC"), familyKey("Fabulously Optimized"));
  assert.equal(splitFamily("1.20.1").base, "1.20.1");
  assert.equal(splitFamily("Fabulously Optimized 26.4").version, "26.4");
});

test("rodzina z różnych sekcji trafia do jednej", () => {
  const items = [
    { id: "a", name: "Fabulously Optimized 26.4", lastPlayed: 10, created: 1 },
    { id: "b", name: "Fabulously Optimized 26.2", lastPlayed: 5, created: 2 },
    { id: "c", name: "Solo", lastPlayed: 0, created: 3 },
  ];
  const sec: Record<string, string> = { a: "g1", b: "ungrouped", c: "ungrouped" };
  const m = consolidateSections(items, (id) => sec[id], "favorites");
  assert.equal(m.get("a"), "g1");
  assert.equal(m.get("b"), "g1");
  assert.equal(m.get("c"), "ungrouped");
  sec.b = "favorites";
  const f = consolidateSections(items, (id) => sec[id], "favorites");
  assert.equal(f.get("a"), "favorites");
});
