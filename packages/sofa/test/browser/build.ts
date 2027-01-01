/**
 * node --conditions=browser --conditions=development test/browser/build.ts <page.tsx>: the page as one HTML text with the styles and the English texts of its package and of those it shows
 * parts of, on stdout. Without a bundler, as
 * the demo of @uk/game-view: browsers load no modules from files, so each one is a data URL that an import map gives its name.
 */
import { existsSync, readFileSync } from 'node:fs';
import { createRequire, stripTypeScriptTypes } from 'node:module';
import { dirname, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const { transform } = createRequire(import.meta.resolve('@solidjs/vite-plugin'))('@solidjs/compiler') as {
  transform(code: string, options: { filename: string; dev: boolean; generate: 'dom' }): { code: string };
};
const packages = resolve(import.meta.dirname, '../../..');
const page = resolve(process.argv[2]!);
const own = relative(packages, page).split('/')[0]!;
const read = (path: string) => readFileSync(resolve(packages, path), 'utf8');
/** With the package's own style sheets that it imports. */
const readStyle = (path: string): string => read(path).replace(/^@import "(\.\/[^"]+)";$/gm, (_, part: string) => readStyle(`${dirname(path)}/${part}`));
const needs: object = JSON.parse(read(`${own}/package.json`)).dependencies ?? {};
const shown = [...Object.keys(needs).map(name => name.replace('@uk/', '')).filter(name => existsSync(resolve(packages, name, 'languages/en.json'))), own];
const styles = [...['tokens', 'controls', 'layout'].map(name => `../apps/desktop/src/styles/${name}.css`), ...shown.map(name => `${name}/src/style.css`).filter(path => existsSync(resolve(packages, path)))];
const texts = Object.assign({}, ...shown.map(name => JSON.parse(read(`${name}/languages/en.json`))));
const modules: Record<string, string> = {};

/** A module and everything it imports. Gives its name in the page: its path, with a word before it, as a data URL has no folder to start from. */
function add(address: string): string {
  const path = address.replace(/\?raw$/, '');
  const name = `file${address}`;
  if (name in modules) return name;
  modules[name] = '';
  const source = readFileSync(path, 'utf8');
  let code = source;
  if (address !== path) code = `export default ${JSON.stringify(source)}`;
  else if (path.endsWith('.tsx')) code = stripTypeScriptTypes(transform(source, { filename: path, dev: true, generate: 'dom' }).code);
  else if (path.endsWith('.ts')) code = stripTypeScriptTypes(source);
  if (address === path) {
    code = code.replace(/^((?:import|export)\b[^'";]*?from |import )(['"])([^'"]+)\2/gm, (_, before: string, _quote, target: string) =>
      `${before}${JSON.stringify(add(target.startsWith('.') ? resolve(dirname(path), target) : fileURLToPath(import.meta.resolve(target.replace('?raw', ''))) + (target.endsWith('?raw') ? '?raw' : '')))}`);
  }
  modules[name] = `data:text/javascript;base64,${Buffer.from(code).toString('base64')}`;
  return name;
}

const entry = add(page);
process.stdout.write(`<!doctype html><html lang="en" data-theme="dark"><meta charset="utf-8"><style>${styles.map(readStyle).join('\n')}</style><div id="app"></div>
<script>TEXTS = ${JSON.stringify(texts).replaceAll('</', '<\\/')}</script>
<script type="importmap">${JSON.stringify({ imports: modules })}</script>
<script type="module">import ${JSON.stringify(entry)}</script></html>`);
