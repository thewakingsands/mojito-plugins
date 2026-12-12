import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import test from 'node:test'
import { manifest } from '@ffcafe/mojito-plugin-sdk/schema'
import { officialNativePlugins } from './official-plugins.mjs'
import { officialTemplates } from './overlay-templates/templates.mjs'

// SPDX identifiers of the licenses official plugins use; a plugin under another license adds its identifier here.
const licenses = new Set(['AGPL-3.0-only', 'Apache-2.0', 'GPL-3.0-only', 'GPL-3.0-or-later', 'MIT'])

// Listed apart from the release lists so that a plugin entering or leaving them, or changing its category, shows up
// here. Combat statistics serves the skins data, but people install it for the statistics.
const categories = {
  'ffcafe.act-log': 'feature',
  'ffcafe.combat-statistics': 'feature',
  'ffcafe.tts-deepseek': 'feature',
  'ffcafe.matcha': 'overlay',
  'ffcafe.skill-display': 'overlay',
  'ffcafe.raidboss': 'overlay',
  'ffcafe.ping': 'overlay',
  ...Object.fromEntries(
    [
      'amethyst',
      'cmskin',
      'ember',
      'faceroll',
      'glass',
      'horizoverlay',
      'ikegami',
      'kagerou',
      'klondike',
      'mopimopi1',
      'skyline',
    ].map((name) => [`ffcafe.overlay-${name}`, 'overlay']),
  ),
}

const manifests = [
  ...officialNativePlugins.map(([, directory]) => `${directory}/plugin.json`),
  ...officialTemplates.map((name) => `packages/overlay-plugins/plugins/${name}.json`),
]
const read = async (file) => JSON.parse(await readFile(new URL(`../${file}`, import.meta.url), 'utf8'))

test('every official plugin names its author, describes itself and states an SPDX license', async () => {
  for (const file of manifests) {
    const manifest = await read(file)
    assert.ok(manifest.author?.trim(), `${file} has no author`)
    assert.ok(manifest.description?.trim(), `${file} has no description`)
    assert.ok(licenses.has(manifest.license), `${file} has license ${JSON.stringify(manifest.license)}`)
  }
})

test('the official release has 3 feature plugins and 15 overlays, each as its author declares', async () => {
  const declared = {}
  for (const file of manifests) {
    const parsed = manifest(await read(file))
    declared[parsed.id] = parsed.category
  }
  assert.deepEqual(declared, categories)
  const counts = { feature: 0, overlay: 0 }
  for (const category of Object.values(declared)) counts[category]++
  assert.deepEqual(counts, { feature: 3, overlay: 15 })
})

test('MopiMopi2 stays out of the official release but keeps a valid manifest', async () => {
  assert.ok(!officialTemplates.includes('mopimopi2'))
  assert.equal(manifest(await read('packages/overlay-plugins/plugins/mopimopi2.json')).category, 'overlay')
})
