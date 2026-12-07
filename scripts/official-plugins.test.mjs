import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import test from 'node:test'
import { officialNativePlugins } from './official-plugins.mjs'
import { officialTemplates } from './overlay-templates/templates.mjs'

// SPDX identifiers of the licenses official plugins use; a plugin under another license adds its identifier here.
// NOASSERTION is SPDX for "no license determined": MopiMopi2's source carries none, so the package states that
// rather than a license it does not have.
const licenses = new Set(['AGPL-3.0-only', 'Apache-2.0', 'GPL-3.0-only', 'GPL-3.0-or-later', 'MIT', 'NOASSERTION'])

const manifests = [
  ...officialNativePlugins.map(([, directory]) => `${directory}/plugin.json`),
  ...officialTemplates.map((name) => `packages/overlay-plugins/plugins/${name}.json`),
]

test('every official plugin names its author, describes itself and states an SPDX license', async () => {
  for (const file of manifests) {
    const manifest = JSON.parse(await readFile(new URL(`../${file}`, import.meta.url), 'utf8'))
    assert.ok(manifest.author?.trim(), `${file} has no author`)
    assert.ok(manifest.description?.trim(), `${file} has no description`)
    assert.ok(licenses.has(manifest.license), `${file} has license ${JSON.stringify(manifest.license)}`)
  }
})
