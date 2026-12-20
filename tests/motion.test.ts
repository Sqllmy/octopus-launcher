import test from "node:test";
import assert from "node:assert/strict";
import { motionState } from "../src/motion.ts";
import { migrateTheme, SPECIAL_THEMES, STANDARD_THEMES } from "../src/theme.ts";

const base = { enabled: true, reducedMotion: false, active: true, gameRunning: false };

test("animacje działają tylko przy fokusie i bez uruchomionej gry", () => {
  assert.equal(motionState(base), "on");
  assert.equal(motionState({ ...base, active: false }), "paused");
  assert.equal(motionState({ ...base, gameRunning: true }), "paused");
});

test("wyłączenie w ustawieniach lub prefers-reduced-motion całkowicie zatrzymuje animacje", () => {
  assert.equal(motionState({ ...base, enabled: false }), "off");
  assert.equal(motionState({ ...base, reducedMotion: true }), "off");
});

test("motyw neon jest migrowany do edgerunner; edgerunner jest motywem specjalnym", () => {
  assert.equal(migrateTheme("neon"), "edgerunner");
  assert.ok(SPECIAL_THEMES.includes("edgerunner"));
  assert.ok(!(SPECIAL_THEMES as string[]).includes("neon"));
  assert.deepEqual(STANDARD_THEMES, ["contrast", "neutral", "warm", "montblanc"]);
});
