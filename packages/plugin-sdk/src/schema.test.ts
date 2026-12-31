import { readFileSync } from 'node:fs'
import { expect, it } from 'vitest'
import { ttsChannels } from './manifest.js'
import { id, manifest, pluginApiVersion, serviceId, supportsApiVersion } from './schema.js'

const base = {
  schemaVersion: 1,
  id: 'example.fixture',
  name: 'Fixture',
  version: '1.0.0',
  apiVersion: '^1.0.0',
  category: 'feature',
  entry: { kind: 'worker', path: 'worker.js' },
  capabilities: ['events.read', 'identity.read'],
  networkOrigins: ['https://example.com', 'http://192.168.1.10:8080'],
}

const native = {
  ...base,
  entry: { kind: 'native', path: 'plugin.dll', os: 'win32', arch: 'x64', abiVersion: 1 },
}

it('requires one of the two categories, for worker and native plugins alike', () => {
  for (const input of [base, native]) {
    for (const category of ['feature', 'overlay']) expect(manifest({ ...input, category }).category).toBe(category)
    const { category: _, ...missing } = input
    expect(() => manifest(missing)).toThrow('Missing field')
    for (const category of [
      '',
      ' ',
      'Feature',
      'OVERLAY',
      ' feature',
      'overlay ',
      'all',
      'tool',
      ['feature'],
      { feature: true },
      0,
      1,
      true,
      false,
      null,
      undefined,
    ])
      expect(() => manifest({ ...input, category }), JSON.stringify(category)).toThrow(
        'Invalid category: expected "feature" or "overlay"',
      )
  }
})

it("keeps the author's category whatever the plugin provides or shows", () => {
  const provider = {
    ...base,
    category: 'feature',
    capabilities: ['events.read', 'ui.register', 'ui.overlayplugin', 'services.provide'],
    services: { provides: [{ name: 'overlay', version: '1.0.0' }] },
  }
  expect(manifest(provider).category).toBe('feature')
  const skin = {
    ...base,
    category: 'overlay',
    services: { consumes: [{ name: 'ffcafe.combat-statistics/overlay', versionRange: '^1.0.0', optional: false }] },
  }
  expect(manifest(skin).category).toBe('overlay')
  expect(manifest({ ...native, category: 'overlay' }).category).toBe('overlay')
})

it('accepts an optional administrator requirement for native plugins', () => {
  expect(manifest(native).requiresAdmin).toBeUndefined()
  for (const requiresAdmin of [true, false])
    expect(manifest({ ...native, requiresAdmin }).requiresAdmin).toBe(requiresAdmin)
})

it('rejects non-boolean values and prevents workers from requesting administrator privileges', () => {
  for (const requiresAdmin of ['true', 1, null])
    expect(() => manifest({ ...native, requiresAdmin })).toThrow('requiresAdmin must be a boolean')
  expect(() => manifest({ ...base, requiresAdmin: true })).toThrow('Only native plugins')
  expect(manifest({ ...base, requiresAdmin: false }).requiresAdmin).toBe(false)
})

it('accepts the capability list and http: or https: origins of the plugin API', () => {
  expect(manifest(base).capabilities).toEqual(['events.read', 'identity.read'])
})

it('keeps unknown fields throughout a worker or native manifest', () => {
  for (const entry of [
    { ...base.entry, future: true },
    { kind: 'native', path: 'plugin.dll', os: 'win32', arch: 'x64', abiVersion: 1, future: true },
  ]) {
    const input = {
      ...base,
      entry,
      future: true,
      storage: { future: true },
      services: {
        future: true,
        provides: [{ name: 'overlay', version: '1.0.0', future: true }],
        consumes: [{ name: 'example.provider/overlay', versionRange: '^1.0.0', optional: true, future: true }],
      },
      tts: { future: true, channels: [{ id: 'alarm', name: '警报', future: true }] },
    }
    expect(manifest(input)).toStrictEqual(input)
  }
})

it('still rejects missing fields and invalid known values alongside unknown fields', () => {
  const { name: _, ...incomplete } = base
  expect(() => manifest({ ...incomplete, future: true })).toThrow('Missing field')
  expect(() => manifest({ ...base, entry: { ...base.entry, path: 42, future: true } })).toThrow(
    'Expected nonempty string',
  )
  expect(() => manifest({ ...base, tts: { channels: [{ id: 'alarm', future: true }] } })).toThrow('Missing field')
})

it('names a capability the host no longer has', () => {
  expect(() => manifest({ ...base, capabilities: ['host.files'] })).toThrow(/host\.files.*重新构建/)
  expect(() => manifest({ ...base, capabilities: { required: [], optional: [] } })).toThrow()
})

it('rejects origins with a path or another scheme', () => {
  expect(() => manifest({ ...base, networkOrigins: ['https://example.com/api'] })).toThrow()
  expect(() => manifest({ ...base, networkOrigins: ['ftp://example.com'] })).toThrow()
})

it('takes plugin IDs of exactly two lowercase segments', () => {
  for (const ok of ['ffcafe.matcha', 'ffcafe.tts-deepseek', 'some_author.plugin-2', `a.${'b'.repeat(62)}`])
    expect(id(ok)).toBe(ok)
  for (const bad of ['FFCafe.Matcha', 'matcha', 'a.b.c', '.matcha', 'ffcafe.', 'a b.c', `a.${'b'.repeat(63)}`])
    expect(() => id(bad), bad).toThrow('Invalid plugin ID')
  expect(() => id('con.foo')).toThrow('Windows reserved device name')
})

it('takes local service names from providers and full names from consumers', () => {
  const services = {
    provides: [{ name: 'overlay', version: '1.0.0' }],
    consumes: [{ name: 'ffcafe.combat-statistics/overlay', versionRange: '^1.0.0', optional: true }],
  }
  expect(manifest({ ...base, services }).services).toEqual(services)
  expect(() =>
    manifest({ ...base, services: { consumes: [{ name: 'overlay', versionRange: '^1.0.0', optional: true }] } }),
  ).toThrow()
  expect(() => manifest({ ...base, services: { provides: [{ name: 'A/overlay', version: '1.0.0' }] } })).toThrow()
  expect(serviceId('ffcafe.combat-statistics/overlay')).toEqual({
    pluginId: 'ffcafe.combat-statistics',
    name: 'overlay',
  })
  expect(() => serviceId('CombatStatistics/overlay')).toThrow('Invalid plugin ID')
})

it('takes TTS channels whose ids are service names, and always has a default channel', () => {
  const tts = { channels: [{ id: 'alarm', name: '警报' }] }
  expect(ttsChannels(manifest({ ...base, capabilities: ['tts.say'], tts }))).toEqual([
    { id: 'default', name: '默认' },
    { id: 'alarm', name: '警报' },
  ])
  expect(ttsChannels({ tts: { channels: [{ id: 'default', name: '通知' }] } })).toEqual([
    { id: 'default', name: '通知' },
  ])
  expect(ttsChannels({})).toEqual([{ id: 'default', name: '默认' }])
  expect(() => manifest({ ...base, tts: { channels: [{ id: 'Alarm', name: '警报' }] } })).toThrow()
  expect(() => manifest({ ...base, tts: { channels: [{ id: 'alarm', name: '' }] } })).toThrow()
  expect(() => manifest({ ...base, tts: { channels: [tts.channels[0], tts.channels[0]] } })).toThrow(/Duplicate/)
})

it('accepts ranges that include Plugin API 1.0.1 and rejects the rest', () => {
  expect(pluginApiVersion).toBe('1.0.1')
  for (const range of ['^1.0.0', '^1.0.1', '1.x', '>=1.0.0']) expect(supportsApiVersion(range)).toBe(true)
  for (const range of ['1.0.0', '^1.1.0', '^2.0.0', '^2.6.0', '<1.0.0']) expect(supportsApiVersion(range)).toBe(false)
})

it.each([
  'plugin-worker',
  'plugin-native-rust',
  'plugin-views',
  'tts-provider',
  'overlayplugin-fixture',
  'catalog/plugin',
])('the %s example declares a valid category', (example) => {
  const source = JSON.parse(readFileSync(new URL(`../../../examples/${example}/plugin.json`, import.meta.url), 'utf8'))
  expect(manifest(source).category).toBe('feature')
})

it.each(['guide/quick-start', 'guide/tutorial', 'en/guide/quick-start', 'en/guide/tutorial'])(
  'accepts the plugin.json shown in %s',
  (guide) => {
    const doc = readFileSync(new URL(`../docs/${guide}.md`, import.meta.url), 'utf8')
    const example = /```json\r?\n([\s\S]*?)\r?\n```/.exec(doc)
    expect(example).not.toBeNull()
    const plugin = manifest(JSON.parse(example![1]))
    expect(supportsApiVersion(plugin.apiVersion)).toBe(true)
  },
)
