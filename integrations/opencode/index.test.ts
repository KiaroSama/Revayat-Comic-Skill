import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import plugin, { type Skill } from "./index.ts";
import * as legacy from "./v1.ts";

test("v1 keeps the user's paths and registers the checkout once", async () => {
  const config = { skills: { paths: ["/existing"] } };
  const entries = Object.values(legacy);
  assert.equal(entries.length, 1);
  for (const entry of entries) {
    assert.equal(typeof entry, "function");
    const hooks = await entry();
    await hooks.config(config);
    await hooks.config(config);
  }
  assert.equal(config.skills.paths.length, 2);
  assert.equal(config.skills.paths[0], "/existing");
  assert.ok(existsSync(join(config.skills.paths[1], "revayat-comic", "SKILL.md")));
});

test("v2 reads only the main skill and retains its resource directory", async () => {
  const result: Skill[] = [];
  await plugin.setup({ skill: { transform(apply) {
    apply({ add(skill) { result.push(skill); } });
  } } });
  assert.equal(result.length, 1);
  const [skill] = result;
  assert.equal(skill.id, "revayat-comic");
  assert.equal(skill.name, skill.id);
  assert.ok(skill.description.includes("Persian"));
  assert.match(skill.content, /^# Revayat Comic/);
  assert.ok(existsSync(skill.path));
  assert.ok(existsSync(join(skill.path, "..", "references", "voice", "index.md")));
});
