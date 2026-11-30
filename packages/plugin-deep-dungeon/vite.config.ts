import { copyFile, mkdir } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vite'

const root = fileURLToPath(new URL('.', import.meta.url))
const generated = path.join(root, 'src/generated')
const output = path.join(root, 'dist')
export default defineConfig({
  root,
  base: './',
  resolve: { alias: { 'deep-dungeon:catalog': path.join(generated, 'catalog.json') } },
  build: {
    outDir: output,
    emptyOutDir: true,
    rolldownOptions: {
      preserveEntrySignatures: 'strict',
      input: Object.fromEntries([
        ['entry', path.join(root, 'src/entry.ts')],
        ...['overlay', 'reference', 'settings'].map((name) => [name, path.join(root, `${name}.html`)]),
      ]),
      output: { entryFileNames: (chunk) => (chunk.name === 'entry' ? 'entry.mjs' : 'assets/[name]-[hash].js') },
    },
  },
  plugins: [
    {
      name: 'deep-dungeon-data',
      async writeBundle() {
        await copyFile(path.join(root, 'plugin.json'), path.join(output, 'plugin.json'))
        await mkdir(path.join(output, 'licenses'), { recursive: true })
        await copyFile(path.join(generated, 'Wiki-data.md'), path.join(output, 'licenses/Wiki-data.md'))
      },
    },
  ],
})
