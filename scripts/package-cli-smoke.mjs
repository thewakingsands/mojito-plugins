import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash, generateKeyPairSync } from 'node:crypto'
import { mkdir, mkdtemp, readdir, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const cli = fileURLToPath(
  new URL(`../target/release/mojito-package${process.platform === 'win32' ? '.exe' : ''}`, import.meta.url),
)
const example = fileURLToPath(new URL('../examples/catalog/', import.meta.url))
const examplePackage = path.join(example, 'first.lgpkg')
const exampleBytes = await readFile(examplePackage)
const inspection = JSON.parse(execFileSync(cli, ['verify', examplePackage], { encoding: 'utf8' }))
const manifest = JSON.parse(await readFile(path.join(example, 'plugin/plugin.json'), 'utf8'))
assert.deepEqual(inspection.metadata.manifest, manifest)
assert.equal(manifest.apiVersion, '^1.0.0')
assert.equal(manifest.category, 'feature')
assert.equal(inspection.metadata.manifest.category, 'feature')
assert.deepEqual(manifest.capabilities, [])
for (const file of ['plugin.json', manifest.entry.path]) {
  assert.deepEqual(
    execFileSync(cli, ['read', examplePackage, file]),
    await readFile(path.join(example, 'plugin', file)),
  )
}
const catalog = JSON.parse(await readFile(path.join(example, 'catalog.json'), 'utf8'))
assert.deepEqual(catalog, {
  schemaVersion: 1,
  releases: [
    {
      pluginId: manifest.id,
      version: manifest.version,
      apiVersion: manifest.apiVersion,
      downloadUrl: 'https://plugins.example.test/first.lgpkg',
      size: exampleBytes.length,
      sha256: createHash('sha256').update(exampleBytes).digest('hex'),
      manifest: inspection.metadata.manifest,
      signer: inspection.signer.fingerprint,
    },
  ],
})
for (const language of ['', 'en/']) {
  const guide = new URL(`../packages/plugin-sdk/docs/${language}guide/publishing.md`, import.meta.url)
  const sample = (await readFile(guide, 'utf8')).match(/```json\r?\n([\s\S]*?)\r?\n```/)
  assert.ok(sample, `Missing catalog example in ${guide.pathname}`)
  const documented = JSON.parse(sample[1])
  const { downloadUrl } = documented.releases[0]
  assert.match(
    downloadUrl,
    /^https:\/\/raw\.githubusercontent\.com\/thewakingsands\/mojito-plugins\/[a-f0-9]{40}\/examples\/catalog\/first\.lgpkg$/,
  )
  assert.deepEqual(documented, { ...catalog, releases: [{ ...catalog.releases[0], downloadUrl }] })
}
console.log('Static catalog example signature, source and metadata passed')
const root = await mkdtemp(path.join(tmpdir(), 'package-cli-'))
try {
  const input = path.join(root, '目录 with spaces')
  await mkdir(path.join(input, 'backend'), { recursive: true })
  const manifest = {
    schemaVersion: 1,
    id: 'example.smoke',
    name: 'Package smoke',
    version: '1.0.0',
    apiVersion: '^1.0.0',
    category: 'overlay',
    entry: { kind: 'worker', path: 'backend/index.mjs' },
    capabilities: { required: [], optional: [] },
    networkOrigins: [],
  }
  await writeFile(path.join(input, 'plugin.json'), JSON.stringify(manifest))
  await writeFile(path.join(input, 'backend/index.mjs'), "import './依赖.mjs'; export const activate = () => {}")
  await writeFile(path.join(input, 'backend/依赖.mjs'), 'export default 42')
  const key = path.join(root, 'private.jwk')
  await writeFile(key, JSON.stringify(generateKeyPairSync('ed25519').privateKey.export({ format: 'jwk' })), {
    mode: 0o600,
  })
  for (const compression of ['copy', 'lzma2']) {
    const output = path.join(root, `${compression}.lgpkg`)
    const packed = JSON.parse(execFileSync(cli, ['pack', input, key, output, compression], { encoding: 'utf8' }))
    const verified = JSON.parse(execFileSync(cli, ['verify', output, packed.signer.fingerprint], { encoding: 'utf8' }))
    assert.equal(verified.signatureValid, true)
    assert.deepEqual(verified.metadata.manifest, manifest)
    assert.equal(
      JSON.parse(execFileSync(cli, ['read', output, 'plugin.json'], { encoding: 'utf8' })).category,
      'overlay',
    )
    assert.equal(execFileSync(cli, ['read', output, 'backend/依赖.mjs'], { encoding: 'utf8' }), 'export default 42')
    assert.throws(() => execFileSync(cli, ['verify', output, '0'.repeat(64)], { stdio: 'pipe' }))
    assert.throws(() => execFileSync(cli, ['pack', input, key, output, 'unsupported'], { stdio: 'pipe' }))
    const changed = await readFile(output)
    changed[changed.length - 1] ^= 1
    const tampered = path.join(root, `${compression}-tampered.lgpkg`)
    await writeFile(tampered, changed)
    assert.throws(() => execFileSync(cli, ['verify', tampered], { stdio: 'pipe' }))
  }
  assert.deepEqual((await readdir(input)).sort(), ['backend', 'plugin.json'])
  console.log('CLI packing, signatures, compression and Unicode paths passed')
} finally {
  await rm(root, { recursive: true, force: true })
}
