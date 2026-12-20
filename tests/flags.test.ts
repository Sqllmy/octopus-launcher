import test from "node:test";
import assert from "node:assert/strict";
import { flagFor } from "../src/flags.ts";

test("flagi dla znanych i regionalnych kodów języków", () => {
  assert.equal(flagFor("pl"), "🇵🇱");
  assert.equal(flagFor("en"), "🇬🇧");
  assert.equal(flagFor("zh-cn"), "🇨🇳");
  assert.equal(flagFor("pt-br"), "🇧🇷");
});

test("język własny bez kraju nie ma flagi (fallback: ikona globu)", () => {
  assert.equal(flagFor("klingon"), null);
  assert.equal(flagFor("xx"), null);
});
