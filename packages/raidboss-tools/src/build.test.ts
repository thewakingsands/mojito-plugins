import { execFileSync, spawnSync } from 'node:child_process'
import { generateKeyPairSync } from 'node:crypto'
import { access, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { ttsChannels } from '@ffcafe/mojito-plugin-sdk'
import { afterEach, expect, it } from 'vitest'
import { buildCommunity } from './build.js'

const directories: string[] = []
const cli = fileURLToPath(
  new URL(`../../../target/release/mojito-package${process.platform === 'win32' ? '.exe' : ''}`, import.meta.url),
)
async function readPackage(bytes: Uint8Array) {
  const directory = await mkdtemp(join(tmpdir(), 'raidboss-package-check-'))
  directories.push(directory)
  const file = join(directory, 'plugin.lgpkg')
  await writeFile(file, bytes)
  const inspection = JSON.parse(execFileSync(cli, ['inspect', file], { encoding: 'utf8' }))
  const files = new Map(
    ['entry.mjs', 'collection.json', 'manage.html', 'overlay.html', 'LICENSE-cactbot'].map((name) => [
      name,
      execFileSync(cli, ['read', file, name]),
    ]),
  )
  return { ...inspection, manifest: inspection.metadata.manifest, files }
}
afterEach(async () => {
  for (const path of directories.splice(0)) await rm(path, { recursive: true, force: true })
})
const cliScript = fileURLToPath(new URL('../dist/cli.js', import.meta.url))
const input = async (source: string) => {
  const root = await mkdtemp(join(tmpdir(), 'raidboss-tools-'))
  directories.push(root)
  const entry = join(root, 'rule.ts')
  await writeFile(entry, source)
  return {
    root,
    entry,
    options: {
      privateJwk: JSON.stringify(generateKeyPairSync('ed25519').privateKey.export({ format: 'jwk' })),
      id: 'community.synthetic',
      name: 'Synthetic collection',
      version: '1.0.0',
      category: 'overlay' as 'feature' | 'overlay',
      entries: [entry],
    },
  }
}
it('compiles default and Options registrations without executing input or npm scripts in Node', async () => {
  const f = await input(`
    import Outputs from '@cactbot/resources/outputs';
    globalThis.__raidbossBuildExecuted = true;
    let calls = 0;
    Options.Triggers.push({ id: 'registered', zoneId: 1, triggers: [{ id: 'call', type: 'HeadMarker', netRegex: { id: '003E' }, infoText: () => String(++calls) }] });
    export default { id: 'default', zoneId: 1, timelineFile: 'timeline.txt', triggers: [{ id: 'text', type: 'HeadMarker', netRegex: { id: '003F' }, outputStrings: { text: Outputs.unknown }, infoText: (_data, _matches, output) => output.text() }] };
  `)
  await writeFile(join(f.root, 'package.json'), JSON.stringify({ scripts: { prebuild: 'not-a-real-command' } }))
  await writeFile(join(f.root, 'tsconfig.json'), '{ deliberately invalid local config }')
  const timeline = join(f.root, 'timeline.txt')
  await writeFile(timeline, '0 "Synthetic"')
  const pkg = await readPackage(await buildCommunity({ ...f.options, timelines: [timeline] }))
  expect((globalThis as Record<string, unknown>).__raidbossBuildExecuted).toBeUndefined()
  expect(pkg.metadata.formatVersion).toBe(1)
  expect(pkg.signer.fingerprint).toMatch(/^[a-f0-9]{64}$/)
  expect(pkg.manifest.id).toBe('community.synthetic')
  expect(pkg.manifest.apiVersion).toBe('^1.0.0')
  const official = JSON.parse(
    await readFile(new URL('../../plugin-raidboss/dist/plugin.json', import.meta.url), 'utf8'),
  )
  const channels = [
    { id: 'default', name: '信息' },
    { id: 'alert', name: '注意' },
    { id: 'alarm', name: '警报' },
  ]
  expect(ttsChannels(official)).toEqual(channels)
  expect(ttsChannels(pkg.manifest)).toEqual(channels)
  expect(pkg.manifest.capabilities).toEqual([
    'session.read',
    'game.read',
    'events.read',
    'ui.register',
    'audio.play',
    'tts.say',
    'identity.read',
  ])
  expect(pkg.manifest.capabilities).not.toContain('http.request')
  expect(pkg.files.has('manage.html')).toBe(true)
  expect(pkg.files.has('overlay.html')).toBe(true)
  expect(pkg.files.has('LICENSE-cactbot')).toBe(true)
  const collection = JSON.parse(pkg.files.get('collection.json')!.toString())
  expect(collection.entries).toEqual(['rule.ts'])
  expect(collection.timelines).toEqual(['timeline.txt'])
  expect(pkg.files.get('entry.mjs')!.toString()).toContain('Runtime trigger registration is unsupported')
})
it.each(['node:fs', 'fs', 'https://example.invalid/rule.js', 'uninstalled-package'])(
  'rejects dependency %s that cannot be bundled for the Worker, without evaluating it',
  async (dependency) => {
    const f = await input(`import value from ${JSON.stringify(dependency)}; export default value;`)
    await expect(buildCommunity(f.options)).rejects.toThrow(/Unsupported dependency|Could not resolve/)
  },
)
it('allows local helper modules and rejects a community package using the official identity', async () => {
  const f = await input(
    "import { text } from './helper.ts'; export default { id: 'local', zoneId: 1, triggers: [], timeline: text };",
  )
  await writeFile(join(f.root, 'helper.ts'), 'export const text = "0 Synthetic"')
  expect((await readPackage(await buildCommunity(f.options))).manifest.id).toBe('community.synthetic')
  await expect(buildCommunity({ ...f.options, id: 'ffcafe.raidboss' })).rejects.toThrow('own stable')
})
it('rejects duplicate inputs and timeline names instead of silently replacing registrations', async () => {
  const f = await input('export default { triggers: [] }')
  await expect(buildCommunity({ ...f.options, entries: [f.entry, f.entry] })).rejects.toThrow('Duplicate entry')
  await expect(buildCommunity({ ...f.options, timelines: [f.entry, f.entry] })).rejects.toThrow('Duplicate timeline')
})
it('loads generated registrations and closures into the runtime while keeping unsupported rules visible', async () => {
  const f = await input(`
    let calls = 0;
    Options.Triggers = [{ id: 'registered', zoneId: 1, triggers: [{ id: 'counter', type: 'HeadMarker', netRegex: { id: '003E' }, alertText: () => String(++calls) }] }];
    export default { id: 'default', zoneId: 1, triggers: [{ id: 'unsupported', type: 'UnavailableEvent', netRegex: { flags: '1' }, infoText: 'not supported' }] };
  `)
  const pkg = await readPackage(await buildCommunity(f.options))
  const bundle = join(f.root, 'compiled.mjs')
  await writeFile(bundle, pkg.files.get('entry.mjs')!)
  // Only this synthetic fixture executes in the test process; buildCommunity never imports input.
  const module = await import(pathToFileURL(bundle).href)
  const subscription = () => ({ ready: Promise.resolve(), closed: new Promise(() => {}), dispose() {} })
  let receive!: (batch: unknown) => void, latest: any, catalog: any
  const spoken: { text: string; channel?: string }[] = []
  const meta = {
    sessionId: 'synthetic',
    characterGeneration: 1,
    clockGeneration: 1,
    observedAt: 1000,
    source: 'replay',
    timeBase: 'packet-unix',
    sampleStartedAt: null,
    sampleEndedAt: null,
  }
  const field = (value: unknown) => ({ state: 'ok', value, observedAt: 1000, from: 'memory', timeBase: 'packet-unix' })
  const batch = (value: unknown) => ({
    subscriptionId: 'test',
    batchId: 1,
    firstSeq: 1,
    lastSeq: 1,
    initial: false,
    complete: true,
    items: [value],
  })
  const game: Record<string, unknown> = {
    entities: { entities: [{ id: 1, name: field('Synthetic'), classJob: field(19) }], missingIds: [] },
    player: { name: field('Synthetic'), classJob: field(19), hpCur: field(100), inCombat: field(true) },
    party: { isInParty: field(true), members: field([{ id: 1, name: 'Synthetic', slot: 0, ownParty: true }]) },
    zone: { territoryType: field(1), mapId: field(1) },
  }
  const flush = async () => {
    for (let i = 0; i < 30; i++) await Promise.resolve()
  }
  const ctx = {
    config: { get: async () => null, set: async () => {} },
    capabilities: { get: () => ({ 'tts.say': { state: 'available' } }) },
    clock: {
      now: () => 1000,
      state: () => ({ now: 1000, generation: 1, source: 'replay', base: 'packet-unix', paused: false }),
      setTimeout: () => () => {},
      sleep: async () => {},
    },
    views: {
      set: (channel: string, value: unknown) => {
        if (channel === 'raidboss-catalog') catalog = structuredClone(value)
        else latest = structuredClone(value)
      },
      flush: async () => {},
      onCommand: async () => () => {},
    },
    ui: { registerFeature: async () => () => {}, registerOverlay: async () => () => {} },
    session: {
      subscribe: (fn: (value: unknown) => void) => {
        queueMicrotask(() =>
          fn(batch({ sessionId: 'synthetic', characterGeneration: 1, state: 'replay', clock: ctx.clock.state() })),
        )
        return subscription()
      },
    },
    game: {
      subscribe: (topic: string, fn: (value: unknown) => void) => {
        queueMicrotask(() => fn(batch({ meta, value: game[topic] })))
        return subscription()
      },
    },
    events: {
      subscribe: (_types: unknown, fn: typeof receive) => {
        receive = fn
        return subscription()
      },
    },
    audio: { play: async () => {} },
    tts: {
      say: async (text: string, options: { channel?: string }) => {
        spoken.push({ text, channel: options.channel })
      },
    },
    log: { error() {} },
  }
  const dispose = await module.activate(ctx)
  await flush()
  expect(latest.moduleFault).toBeNull()
  expect(catalog.revision).toBe(latest.catalogRevision)
  expect(catalog.definitions.map((item: any) => item.setId)).toEqual(expect.arrayContaining(['registered', 'default']))
  expect(latest.diagnostics).toEqual(
    expect.arrayContaining([expect.objectContaining({ triggerId: 'unsupported', state: 'unsupported' })]),
  )
  for (let seq = 1; seq <= 2; seq++) {
    receive(
      batch({
        meta,
        value: {
          type: 'actorControl',
          packet: { seq, timestamp: 1000, sourceActorId: 1, targetActorId: 1 },
          data: { actorId: 1, category: 34, params: [0x3e, 0, 0, 0], self: false },
        },
      }),
    )
    await flush()
    expect(latest.alerts.at(-1).text).toBe(String(seq))
  }
  expect(spoken).toEqual([
    { text: '1', channel: 'alert' },
    { text: '2', channel: 'alert' },
  ])
  await dispose()
})
it('rejects runtime module paths that cannot be resolved into the package', async () => {
  const f = await input('export default { id: "dynamic", initData: () => import(globalThis.modulePath) }')
  await expect(buildCommunity(f.options)).rejects.toThrow()
})
it.each(['feature', 'overlay'] as const)("keeps the author's %s category in the signed manifest", async (category) => {
  const f = await input('export default { triggers: [] }')
  const pkg = await readPackage(await buildCommunity({ ...f.options, category }))
  expect(pkg.manifest.category).toBe(category)
})
it('refuses to build without a valid category', async () => {
  const f = await input('export default { triggers: [] }')
  const { category: _, ...missing } = f.options
  await expect(buildCommunity(missing as typeof f.options)).rejects.toThrow('Invalid category')
  for (const category of ['all', 'Feature', '', ['overlay']])
    await expect(buildCommunity({ ...f.options, category } as unknown as typeof f.options)).rejects.toThrow(
      'Invalid category',
    )
})
it.each([
  ['missing', []],
  ['repeated with the same value', ['--category', 'overlay', '--category', 'overlay']],
  ['repeated with different values', ['--category', 'feature', '--category', 'overlay']],
  ['invalid', ['--category', 'all']],
])('CLI exits with an error and writes nothing when the category is %s', async (_, category) => {
  const f = await input('export default { triggers: [] }')
  const key = join(f.root, 'private.jwk')
  await writeFile(key, f.options.privateJwk)
  const run = (out: string) =>
    spawnSync(
      process.execPath,
      [cliScript, '--key', key, '--id', 'community.synthetic', '--name', 'Synthetic', '--version', '1.0.0']
        .concat(category)
        .concat(['--entry', f.entry, '--out', out]),
      { encoding: 'utf8' },
    )
  const absent = join(f.root, 'absent.lgpkg')
  const result = run(absent)
  expect(result.status).not.toBe(0)
  expect(result.stderr).toMatch(category.length === 2 ? /Invalid category/ : /--category feature\|overlay/)
  await expect(access(absent)).rejects.toThrow()
  const existing = join(f.root, 'existing.lgpkg')
  await writeFile(existing, 'previous package')
  expect(run(existing).status).not.toBe(0)
  expect(await readFile(existing, 'utf8')).toBe('previous package')
})
