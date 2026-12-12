// OpenCode loads TypeScript directly. The CLI has no JavaScript runtime dependency.
import { readFile } from "node:fs/promises";
import { join } from "node:path";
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
      if (!paths.includes(directory)) paths.push(directory);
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

interface Context {
  skill: {
    transform(apply: (draft: { add(skill: Skill): void }) => void): void | Promise<void>;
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
      draft.add({ id, name: id, description, path, content });
    });
  },
};
