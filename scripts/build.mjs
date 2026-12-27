import { build } from 'esbuild';
import { execFileSync } from 'node:child_process';
import { mkdir, copyFile, writeFile } from 'node:fs/promises';
import { join, resolve, relative } from 'node:path';

const output = resolve(process.argv[2] || 'dist');
execFileSync('cargo', ['build', '--release', '--locked', '--bins'], { stdio: 'inherit', windowsHide: true });
const binaries = resolve(process.env.CARGO_TARGET_DIR || 'target', 'release');
await mkdir(join(output, 'ui/assets'), { recursive: true });
const files = ['ModelTide.exe', 'ModelTide-Details.exe', 'ModelTide-Watcher.exe', 'modeltide-mcp.exe'];
for (const file of files) await copyFile(join(binaries, file), join(output, file));
const {outputFiles} = await build({
  entryPoints: ['src/ui/index.tsx'], outdir: join(output, 'ui'), bundle: true,
  splitting: true, format: 'esm', minify: true, write: false,
  define: { 'process.env.NODE_ENV': '"production"' }, target: 'chrome110'
});
for (const file of outputFiles) await writeFile(file.path, file.contents);
for (const file of ['index.html', 'assets/character.png', 'assets/logo.png']) {
  await copyFile(join('src/ui', file), join(output, 'ui', file));
}
await copyFile('LICENSE', join(output, 'LICENSE.txt'));
if (output === resolve('release/win-unpacked')) {
  const runtime = [...files, 'LICENSE.txt', 'ui\\index.html', 'ui\\assets\\character.png', 'ui\\assets\\logo.png', ...outputFiles.map(f => relative(output, f.path))];
  await writeFile('release/runtime-files.json', JSON.stringify(runtime));
}
