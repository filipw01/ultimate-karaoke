import { mkdirSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import solid from '@solidjs/vite-plugin';
import { defineConfig } from 'vite';

const root = import.meta.dirname;

/** One HTML file that opens without a server: local/demo.html (not in git). */
export default defineConfig({
  root,
  plugins: [
    solid(process.env['SOLID_DEV'] ? { dev: true } : {}),
    {
      name: 'one-file',
      enforce: 'post',
      generateBundle(_, bundle) {
        const parts = Object.values(bundle);
        const page = parts.find(part => part.fileName === 'index.html');
        const script = parts.find(part => part.type === 'chunk');
        const style = parts.find(part => part.fileName.endsWith('.css'));
        if (page?.type !== 'asset' || script?.type !== 'chunk' || style?.type !== 'asset') throw new Error('not one page, one script, one style');
        const html = String(page.source)
          .replace(/<script type="module"[^>]*><\/script>/, '').replace(/<link rel="stylesheet"[^>]*>/, () => `<style>${String(style.source)}</style>`)
          .replace('</body>', () => `<script type="module">${script.code.replaceAll('</script', '<\\/script')}</script></body>`);
        const folder = resolve(root, '../local');
        mkdirSync(folder, { recursive: true });
        writeFileSync(resolve(folder, 'demo.html'), html);
        for (const { fileName } of parts) delete bundle[fileName];
      },
    },
  ],
  build: { target: 'safari18', outDir: resolve(root, '../local/vite'), emptyOutDir: false, assetsInlineLimit: 10_000_000 },
});
