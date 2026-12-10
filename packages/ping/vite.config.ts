import { copyFile } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vite'

const root = fileURLToPath(new URL('.', import.meta.url))
export default defineConfig({
  root,
  base: './',
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    rolldownOptions: {
      input: {
        overlay: path.join(root, 'overlay.html'),
        settings: path.join(root, 'settings.html'),
      },
      output: { entryFileNames: 'assets/[name]-[hash].js' },
    },
  },
  plugins: [
    {
      name: 'plugin-manifest',
      async closeBundle() {
        await copyFile(path.join(root, 'plugin.json'), path.join(root, 'dist/plugin.json'))
      },
    },
  ],
})
