/**
 * Writes the demo as one HTML file that opens without a server: local/demo.html (not in git). Browsers load no modules from
 * files, so each module goes into the page as a data URL, and an import map gives them their names.
 */
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { dirname, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = import.meta.dirname;
const root = resolve(here, '..');
const modules: Record<string, string> = {};

/** A module and everything it imports. Its name in the page is its path, as "chart/src/duet.ts". */
function add(path: string): string {
  const name = relative(resolve(root, '..'), path).replace(/^game-view\//, '');
  if (name in modules) return name;
  modules[name] = '';
  const code = stripTypeScriptTypes(readFileSync(path, 'utf8')).replace(
    /^((?:import|export)\b[^'";]*?from |import )'([^']+)'/gm,
    (_, before: string, target: string) => `${before}'${add(target.startsWith('.') ? resolve(dirname(path), target)
      : fileURLToPath(import.meta.resolve(target)))}'`,
  );
  modules[name] = `data:text/javascript;base64,${Buffer.from(code).toString('base64')}`;
  return name;
}

add(resolve(here, 'demo.ts'));
const charts = ['note-types', 'duet-p1-p2'];
const fixtures = Object.fromEntries(charts.map(name => [name, readFileSync(resolve(root, `../../fixtures/charts/${name}.txt`), 'utf8')]));
const texts = Object.fromEntries(['en','pl'].map(lang => {
  const rootTexts = JSON.parse(readFileSync(resolve(root, '../../languages/' + lang + '.json'), 'utf8'));
  const common = Object.fromEntries(Object.entries(rootTexts).filter(([key]) => /^(display\.|book\.voice$|difficulty\.|rating\.)/.test(key)));
  return [lang, { ...common, ...JSON.parse(readFileSync(resolve(root, 'languages/' + lang + '.json'), 'utf8')) }];
}));
const page = readFileSync(resolve(here, 'index.html'), 'utf8')
  .replace('/* modules */', () => JSON.stringify({ imports: modules }))
  .replace('<script type="module">', () => `<script>FIXTURES = ${JSON.stringify(fixtures)}; TEXTS = ${JSON.stringify(texts)};</script>\n<script type="module">`);
mkdirSync(resolve(root, 'local'), { recursive: true });
writeFileSync(resolve(root, 'local/demo.html'), page);
console.log(`${resolve(root, 'local/demo.html')} (${Object.keys(modules).length} modules)`);
