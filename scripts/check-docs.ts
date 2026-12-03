import { readdir, readFile, stat } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
async function markdownFiles(directory: string): Promise<string[]> {
  const files: string[] = [];
  for (const entry of await readdir(directory, { withFileTypes: true })) {
    if (['node_modules', '.git', 'target', 'dist', 'research'].includes(entry.name)) continue;
    const full = path.join(directory, entry.name);
    if (entry.isDirectory()) files.push(...(await markdownFiles(full)));
    else if (entry.name.endsWith('.md')) files.push(full);
  }
  return files;
}
const broken: string[] = [];
let checked = 0;
for (const file of await markdownFiles(root)) {
  const content = (await readFile(file, 'utf8')).replace(/```[\s\S]*?```/g, '');
  for (const match of content.matchAll(/\[[^\]]*\]\(([^)]+)\)/g)) {
    const target = match[1]?.split(/\s+["']/)[0]?.replace(/^<|>$/g, '');
    if (!target || /^(?:[a-z][a-z\d+.-]*:|#|\/)/i.test(target)) continue;
    const relative = decodeURIComponent(target.split('#')[0] ?? '');
    if (!relative) continue;
    checked++;
    try {
      await stat(path.resolve(path.dirname(file), relative));
    } catch {
      broken.push(`${path.relative(root, file)} → ${target}`);
    }
  }
}
if (broken.length) {
  console.error(`Broken local documentation targets:\n${broken.join('\n')}`);
  process.exitCode = 1;
} else {
  console.log(
    `Checked ${checked} maintained local documentation links. Historical research is preserved verbatim and excluded.`,
  );
}
