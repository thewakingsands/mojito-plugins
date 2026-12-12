import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdir, readFile, rm, writeFile } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { manifest } from '@ffcafe/mojito-plugin-sdk/schema'
import { officialNativePlugins } from './official-plugins.mjs'
import { officialTemplates } from './overlay-templates/templates.mjs'

const repository = fileURLToPath(new URL('../', import.meta.url))
const cli = path.join(repository, 'target/release', `mojito-package${process.platform === 'win32' ? '.exe' : ''}`)

/** Each official plugin's ID and its build directory relative to the repository root */
export const officialBuilds = [
  ...officialNativePlugins.map(([id, directory]) => [id, `${directory}/dist`]),
  ...officialTemplates.map((name) => [`ffcafe.overlay-${name}`, `packages/overlay-plugins/dist/${name}`]),
]

/** Signs the build in `input` into `file` with the private JWK at `key` and checks the signer's fingerprint. */
export function signWith(key, fingerprint) {
  return (input, file) => {
    execFileSync(cli, ['pack', input, path.resolve(key), file, 'lzma2'], { stdio: ['ignore', 'pipe', 'pipe'] })
    execFileSync(cli, ['verify', file, fingerprint], { stdio: ['ignore', 'pipe', 'pipe'] })
  }
}

/**
 * Packs every official build under `root` into `output`. All manifests are checked before `output` is touched, so a
 * bad build leaves an earlier release in place rather than a partial one that could be mistaken for this batch.
 */
export async function packOfficial({ root = repository, output = path.join(root, 'dist/official'), sign }) {
  const batch = []
  for (const [id, directory] of officialBuilds) {
    const input = path.join(root, directory)
    const source = await readFile(path.join(input, 'plugin.json'), 'utf8')
    let parsed
    try {
      parsed = manifest(JSON.parse(source))
    } catch (error) {
      throw new Error(`${directory}/plugin.json: ${error.message}`, { cause: error })
    }
    assert.equal(parsed.id, id)
    assert(parsed.homepage && parsed.license, `Build official source and license metadata for ${id} first`)
    batch.push({ input, parsed, filename: `${id}-${parsed.version}.lgpkg` })
  }
  await rm(output, { recursive: true, force: true })
  await mkdir(output, { recursive: true })
  const sums = []
  for (const { input, parsed, filename } of batch) {
    const file = path.join(output, filename)
    sign(input, file)
    assert.deepEqual(JSON.parse(execFileSync(cli, ['read', file, 'plugin.json'], { encoding: 'utf8' })), parsed)
    sums.push(
      `${createHash('sha256')
        .update(await readFile(file))
        .digest('hex')}  ${filename}`,
    )
    console.log(filename)
  }
  await writeFile(path.join(output, 'SHA256SUMS'), `${sums.join('\n')}\n`)
  return batch.map(({ filename }) => filename)
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [key, fingerprint, ...extra] = process.argv.slice(2)
  assert(key && fingerprint && !extra.length, 'Usage: pack:official <private.jwk> <expected-fingerprint>')
  await packOfficial({ sign: signWith(key, fingerprint) })
}
