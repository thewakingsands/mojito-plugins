import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vite'

const apiKey = process.env.MATCHA_UNIVERSALIS_API_KEY?.trim()

export default defineConfig({
  base: './',
  define: {
    __MATCHA_UNIVERSALIS_API_KEY__: JSON.stringify(apiKey ?? ''),
  },
  build: {
    target: 'es2023',
    emptyOutDir: true,
    rolldownOptions: {
      preserveEntrySignatures: 'strict',
      input: {
        entry: fileURLToPath(new URL('./src/entry.ts', import.meta.url)),
        settings: fileURLToPath(new URL('./settings.html', import.meta.url)),
      },
      output: { entryFileNames: (chunk) => (chunk.name === 'entry' ? 'entry.mjs' : 'assets/[name]-[hash].js') },
    },
  },
})
