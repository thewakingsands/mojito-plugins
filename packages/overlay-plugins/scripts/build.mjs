import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { readFile, writeFile } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { build } from 'vite'
import { officialTemplates } from '../../../scripts/overlay-templates/templates.mjs'
import { verifyTemplate } from '../../../scripts/overlay-templates/verify.mjs'

const directory = fileURLToPath(new URL('../', import.meta.url))
const result = spawnSync(
  process.execPath,
  [path.join(directory, '../../scripts/overlay-templates/build.mjs'), ...process.argv.slice(2)],
  {
    stdio: 'inherit',
  },
)
assert.equal(result.status, 0, 'Template build failed')
for (const name of process.argv.length > 2 ? process.argv.slice(2) : officialTemplates) {
  const define = {}
  if (name === 'glass') {
    // The worker and the packaged Glass page use the same pinned skill table.
    const skills = path.join(directory, '../../.tmp/overlay-templates/glass/src/data/skills.ts')
    const { SKILLS } = await import(pathToFileURL(skills).href)
    define.__GLASS_COOLDOWNS__ = JSON.stringify(
      Object.fromEntries(
        Object.values(SKILLS)
          .filter(({ cooldown }) => cooldown > 0)
          .map(({ id, cooldown }) => [id, cooldown * 1000]),
      ),
    )
  }
  await build({
    configFile: false,
    define,
    root: directory,
    build: {
      outDir: `dist/${name}`,
      emptyOutDir: false,
      rolldownOptions: {
        input: path.join(directory, `src/${name}.ts`),
        preserveEntrySignatures: 'strict',
        output: { entryFileNames: 'entry.mjs', codeSplitting: false },
      },
    },
  })
  const output = path.join(directory, `dist/${name}`)
  const { source } = await verifyTemplate(output, name)
  const manifest = JSON.parse(await readFile(path.join(directory, `plugins/${name}.json`), 'utf8'))
  manifest.homepage = source
  await writeFile(path.join(output, 'plugin.json'), `${JSON.stringify(manifest, null, 2)}\n`)
}
