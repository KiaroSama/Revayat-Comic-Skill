import assert from "node:assert/strict";
import { existsSync, realpathSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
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

test("v1 respects a configured path with a trailing separator", async () => {
  const directory = fileURLToPath(new URL("../../skills/", import.meta.url));
  const config = { skills: { paths: [directory] } };
  const hooks = await legacy.default();
  await hooks.config(config);
  assert.deepEqual(config.skills.paths, [directory]);
});

test("v1 respects actual directory identity on case-sensitive and insensitive volumes", async () => {
  const original = fileURLToPath(new URL("../../skills", import.meta.url));
  const alternate = join(original, "..", "SKILLS");
  const hooks = await legacy.default();
  const config = { skills: { paths: [alternate, "./skills", "/missing/skills"] } };
  await hooks.config(config);
  assert.deepEqual(config.skills.paths.slice(0, 3), [alternate, "./skills", "/missing/skills"]);
  const same = existsSync(alternate) && realpathSync.native(alternate) === realpathSync.native(original);
  assert.deepEqual(config.skills.paths.slice(3), same ? [] : [original]);
});

test("repeated v2 discovery registers all five native skills once", async () => {
  const result: Skill[] = [];
  for (let round = 0; round < 2; round++) {
    await plugin.setup({ skill: { transform(apply) {
      apply({
        get(id) { return result.find(skill => skill.id === id); },
        add(skill) { result.push(skill); },
      });
    } } });
  }
  const names = ["revayat-comic", "persian", "persian-writing", "avoid-ai-writing", "ux-writing"];
  assert.deepEqual(result.map(skill => skill.id), names);
  for (const entry of result) {
    assert.equal(entry.name, entry.id);
    assert.ok(entry.description.length > 0);
    assert.ok(existsSync(entry.path));
  }
  const [skill] = result;
  assert.equal(skill.id, "revayat-comic");
  assert.equal(skill.name, skill.id);
  assert.ok(skill.description.includes("Persian"));
  assert.match(skill.content, /^# Revayat Comic/);
  assert.ok(existsSync(skill.path));
  assert.ok(existsSync(join(skill.path, "..", "references", "voice", "index.md")));
  assert.ok(existsSync(join(skill.path, "..", "assets", "fonts", "Vazir-Regular.ttf")));
});

test("v2 preserves an existing native skill and registers the others", async () => {
  const existing: Skill = { id: "persian", name: "persian", description: "Existing", path: "/existing", content: "Existing" };
  const result = [existing];
  await plugin.setup({ skill: { transform(apply) {
    apply({
      get(id) { return result.find(skill => skill.id === id); },
      add(skill) { result.push(skill); },
    });
  } } });
  assert.equal(result[0], existing);
  assert.deepEqual(result.map(skill => skill.id).sort(), ["avoid-ai-writing", "persian", "persian-writing", "revayat-comic", "ux-writing"]);
});
