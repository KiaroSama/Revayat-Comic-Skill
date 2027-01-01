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
    const names = [id, "persian", "persian-writing", "avoid-ai-writing", "ux-writing"];
    const entries = await Promise.all(names.map(async (name): Promise<Skill> => {
      const path = join(directory, name, "SKILL.md");
      const text = (await readFile(path, "utf8")).replaceAll("\r\n", "\n");
      const header = /^---\n([\s\S]*?)\n---\n/.exec(text);
      const description = header && /^description: (.+)$/m.exec(header[1])?.[1];
      if (!header || !description || !header[1].split("\n").includes(`name: ${name}`)) {
        throw new Error(`Invalid bundled skill metadata: ${name}`);
      }
      return { id: name, name, description, path, content: text.slice(header[0].length).trimStart() };
    }));
    await ctx.skill.transform((draft) => {
      for (const entry of entries) {
        if (!draft.get(entry.id)) draft.add(entry);
      }
    });
  },
};
