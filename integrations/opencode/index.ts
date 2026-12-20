// OpenCode loads TypeScript directly. The CLI has no JavaScript runtime dependency.
import { readFile, realpath } from "node:fs/promises";
import { isAbsolute, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const directory = fileURLToPath(new URL("../../skills", import.meta.url));
const id = "revayat-comic";

interface Config {
  skills?: { paths?: string[] };
}

export async function RevayatPlugin() {
  return {
    async config(config: Config) {
      const skills = (config.skills ??= {});
      const paths = (skills.paths ??= []);
      const target = await realpath(directory);
      for (const path of paths) {
        if (!isAbsolute(path)) continue;
        if (resolve(path) === directory) return;
        try {
          if ((await realpath(path)) === target) return;
        } catch {
          // Other configured skills may be missing or unreadable. Leave their spelling alone.
        }
      }
      paths.push(directory);
    },
  };
}

export interface Skill {
  id: string;
  name: string;
  description: string;
  path: string;
  content: string;
}

interface Editor {
  get(id: string): Skill | undefined;
  add(skill: Skill): void;
}

interface Context {
  skill: {
    transform(apply: (draft: Editor) => void): void | Promise<void>;
  };
}

export default {
  id,
  server: RevayatPlugin,
  async setup(ctx: Context) {
    const path = join(directory, id, "SKILL.md");
    const text = (await readFile(path, "utf8")).replaceAll("\r\n", "\n");
    const header = /^---\n([\s\S]*?)\n---\n/.exec(text);
    const description = header && /^description: (.+)$/m.exec(header[1])?.[1];
    if (!header || !description || !header[1].split("\n").includes(`name: ${id}`)) {
      throw new Error("Revayat Comic needs a skill name and a single-line description");
    }
    const content = text.slice(header[0].length).trimStart();
    await ctx.skill.transform((draft) => {
      if (!draft.get(id)) draft.add({ id, name: id, description, path, content });
    });
  },
};
