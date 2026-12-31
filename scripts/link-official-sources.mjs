import { readFile, writeFile } from 'node:fs/promises'
import { officialNativePlugins } from './official-plugins.mjs'
import { officialTemplates } from './overlay-templates/templates.mjs'
import { gitRevision, pluginRepository } from './source-links.mjs'

const root = new URL('../', import.meta.url)
const revision = gitRevision(root)
for (const [, directory] of officialNativePlugins) {
  const file = new URL(`${directory}/dist/plugin.json`, root)
  const manifest = JSON.parse(await readFile(file, 'utf8'))
  manifest.homepage = `${pluginRepository}/tree/${revision}/${directory}`
  await writeFile(file, `${JSON.stringify(manifest, null, 2)}\n`)
}

// Cached templates keep their pinned upstream, but the patch link belongs to this checkout.
for (const name of officialTemplates) {
  const directory = new URL(`packages/overlay-plugins/dist/${name}/`, root)
  const { source, patch } = JSON.parse(await readFile(new URL('SOURCE.json', directory), 'utf8'))
  await writeFile(new URL('SOURCE.txt', directory), `${source}\n${pluginRepository}/blob/${revision}/${patch}\n`)
}
