import type { DataRow } from '@ffcafe/mojito-plugin-sdk'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { type GameData, GameDataCache } from './game-cache.js'
import { memoryStorage } from './log/storage.test-helper.js'

/** Game data whose Action rows have the cooldown group 58; it counts every request */
function fakeData() {
  const calls: string[] = []
  const state = {
    version: 'v1' as string | null,
    closed: false,
  }
  const open = () => {
    if (state.closed) throw { code: 'unavailable' }
  }
  const data: GameData = {
    version: async () => {
      open()
      return state.version
    },
    name: async (kind, id, language) => {
      open()
      calls.push(`name:${kind}:${id}`)
      return id === 0 ? '' : `${kind} ${id} ${language}`
    },
    rows: async (sheet, ids) => {
      open()
      calls.push(`rows:${sheet}:${ids.join(',')}`)
      return ids.map((rowId): DataRow => {
        const cells: DataRow['subrows'][number]['cells'] = Array.from({ length: 42 }, () => ({
          type: 'number',
          value: 0,
        }))
        cells[41] = { type: 'number', value: 58 }
        cells[6] = { type: 'number', value: 1 }
        return { rowId, subrows: [{ subrowId: null, cells }] }
      })
    },
  }
  return { data, calls, state }
}

function setup(memory = memoryStorage(), game = fakeData(), { now }: { now?: () => number } = {}) {
  const warnings: string[] = []
  const reads: string[] = []
  const writes: string[] = []
  const storage = {
    ...memory.storage,
    read: (path: string) => {
      reads.push(path)
      return memory.storage.read(path)
    },
    write: (path: string, bytes: Uint8Array) => {
      writes.push(path)
      return memory.storage.write(path, bytes)
    },
  }
  const cache = new GameDataCache(
    storage,
    game.data,
    { warn: (message) => warnings.push(message) },
    { rowIds: 100 },
    now,
  )
  return { cache, memory, game, warnings, reads, writes }
}
const stored = (files: Map<string, Uint8Array>) =>
  [...files.keys()].filter((name) => name.startsWith('game-data/')).sort()
const INDEX = 'game-data/index.json'
const json = (bytes: Uint8Array | undefined) => JSON.parse(new TextDecoder().decode(bytes))
beforeEach(() => {
  vi.useFakeTimers()
})
afterEach(() => {
  vi.useRealTimers()
})

it('reads a name and a column once', async () => {
  const { cache, game } = setup()
  await cache.validate('chs')
  for (let i = 0; i < 2; i++) {
    expect(await cache.name('action', 7)).toEqual({ name: 'action 7 chs', complete: true })
    expect((await cache.columns('cooldownGroup', [7])).values.get(7)).toBe(58)
  }
  expect(game.calls).toEqual(['name:action:7', 'rows:Action:7'])
})

it('gives what an earlier cache stored without reading the game data, even while it is closed', async () => {
  const first = setup()
  await first.cache.validate('chs')
  await first.cache.name('status', 3)
  await first.cache.columns('statusCategory', [3])
  await first.cache.flush()
  expect(stored(first.memory.files)).toEqual([INDEX, 'game-data/names-chs.json'])

  const game = fakeData()
  game.state.closed = true
  const second = setup(first.memory, game)
  await second.cache.load()
  await second.cache.validate(null)
  expect(second.cache.cached('status', 3)).toBe('status 3 chs')
  expect(await second.cache.name('status', 3)).toEqual({ name: 'status 3 chs', complete: true })
  expect(await second.cache.columns('statusCategory', [3])).toEqual({ values: new Map([[3, 1]]), complete: true })
  expect(game.calls).toEqual([])
  // What it lacks cannot be read while the game data is closed.
  expect(await second.cache.name('status', 4)).toEqual({ name: null, complete: false })
  expect(await second.cache.columns('statusCategory', [3, 4])).toMatchObject({ complete: false })
})

it('drops everything when the version of the game data changes', async () => {
  const { cache, memory, game } = setup()
  await cache.validate('chs')
  await cache.name('action', 7)
  await cache.flush()
  expect(stored(memory.files)).toContain(INDEX)
  game.state.version = 'v2'
  await cache.validate('chs')
  expect(stored(memory.files)).toEqual([])
  expect(cache.cached('action', 7)).toBeNull()
  await cache.name('action', 7)
  expect(game.calls).toEqual(['name:action:7', 'name:action:7'])
  await cache.flush()
  expect(new TextDecoder().decode(memory.files.get('game-data/index.json'))).toContain('"version":"v2"')
})

it('keeps working in memory on a host that cannot tell the version', async () => {
  const { cache, memory, game } = setup()
  game.data.version = async () => {
    throw { code: 'unavailable' }
  }
  await cache.validate('chs')
  expect(await cache.name('action', 7)).toEqual({ name: 'action 7 chs', complete: true })
  await cache.flush()
  expect(stored(memory.files)).toEqual([])
  await cache.name('action', 7)
  expect(game.calls).toEqual(['name:action:7'])
})

it('keeps everything in memory only while the game data has no version', async () => {
  const { cache, memory, game } = setup()
  game.state.version = null
  await cache.validate('chs')
  await cache.name('action', 7)
  await vi.advanceTimersByTimeAsync(5000)
  await cache.flush()
  expect(stored(memory.files)).toEqual([])
  await cache.name('action', 7)
  expect(game.calls).toEqual(['name:action:7'])
})

it('writes the index and the names a while after the last change', async () => {
  const { cache, memory } = setup()
  await cache.validate('chs')
  await cache.name('action', 7)
  expect(stored(memory.files)).toEqual([])
  await vi.advanceTimersByTimeAsync(2000)
  expect(stored(memory.files)).toEqual(['game-data/index.json', 'game-data/names-chs.json'])
})

it('moves the stored data of an older version over and deletes its icon files behind the activation', async () => {
  const memory = memoryStorage()
  const old = {
    version: 'v1',
    language: 'chs',
    iconIds: [['status:3', 1003]],
    cooldownGroup: [],
    statusCategory: [[3, 1]],
    icons: [[1003, 4]],
  }
  memory.files.set(INDEX, new TextEncoder().encode(JSON.stringify(old)))
  memory.files.set('game-data/icons/1003.png', new Uint8Array(4))
  memory.files.set('game-data/icons/1004.png', new Uint8Array(4))
  const { cache, game } = setup(memory)
  await cache.load()
  await cache.validate('chs')
  expect(await cache.columns('statusCategory', [3])).toEqual({ values: new Map([[3, 1]]), complete: true })
  expect(game.calls).toEqual([])
  await vi.waitFor(() => expect(stored(memory.files)).toEqual([INDEX]))
  await cache.flush()
  expect(json(memory.files.get(INDEX))).toEqual({
    format: 3,
    version: 'v1',
    language: 'chs',
    cooldownGroup: [],
    statusCategory: [[3, 1]],
  })
})

it('deletes the icon file of an older version, and keeps its names and columns', async () => {
  const memory = memoryStorage()
  const old = { format: 2, version: 'v1', language: 'chs', iconIds: [], cooldownGroup: [[7, 58]], statusCategory: [] }
  memory.files.set(INDEX, new TextEncoder().encode(JSON.stringify(old)))
  memory.files.set('game-data/names-chs.json', new TextEncoder().encode(JSON.stringify({ action: [[7, 'old 7']] })))
  memory.files.set('game-data/icons.bin', new Uint8Array(8))
  const { cache, game } = setup(memory)
  await cache.load()
  await cache.validate('chs')
  await vi.waitFor(() => expect(stored(memory.files)).toEqual([INDEX, 'game-data/names-chs.json']))
  expect(cache.cached('action', 7)).toBe('old 7')
  expect((await cache.columns('cooldownGroup', [7])).values.get(7)).toBe(58)
  expect(game.calls).toEqual([])
  await cache.flush()
  expect(json(memory.files.get(INDEX))).toMatchObject({ format: 3 })
})

it('loads without waiting for the icon files of an older version to go', async () => {
  const memory = memoryStorage()
  memory.files.set(INDEX, new TextEncoder().encode(JSON.stringify({ version: 'v1', icons: [[1003, 4]] })))
  memory.files.set('game-data/icons/1003.png', new Uint8Array(4))
  memory.storage.delete = () => new Promise(() => {})
  const { cache } = setup(memory)
  await cache.load()
})

it('drops the oldest names over the limit', async () => {
  const { cache } = setup()
  await cache.validate('chs')
  for (let id = 1; id <= 8001; id++) await cache.name('action', id)
  expect(cache.cached('action', 1)).toBeNull()
  expect(cache.cached('action', 2)).toBe('action 2 chs')
  expect(cache.all('action').size).toBe(8000)
})

it('keeps working in memory when the storage is full, and warns once', async () => {
  const { cache, memory, game, warnings } = setup()
  await cache.validate('chs')
  for (let i = 0; i < 2; i++) memory.failures.push(() => ({ code: 'quota_exceeded' }))
  expect(await cache.name('action', 7)).toMatchObject({ name: 'action 7 chs' })
  expect((await cache.columns('cooldownGroup', [7])).values.get(7)).toBe(58)
  await cache.flush()
  expect(stored(memory.files)).toEqual([])
  expect(await cache.name('action', 7)).toMatchObject({ name: 'action 7 chs' })
  expect(game.calls).toEqual(['name:action:7', 'rows:Action:7'])
  expect(warnings).toEqual(['游戏数据缓存写入失败'])
})

it('asks again after a while for a name the game data lacks, without storing it', async () => {
  let now = 0
  const game = fakeData()
  const memory = memoryStorage()
  const cache = new GameDataCache(memory.storage, game.data, { warn() {} }, { rowIds: 100 }, () => now)
  await cache.validate('chs')
  expect(await cache.name('action', 0)).toEqual({ name: null, complete: true })
  expect(await cache.name('action', 0)).toEqual({ name: null, complete: true })
  now = 60_000
  await cache.name('action', 0)
  expect(game.calls).toEqual(['name:action:0', 'name:action:0'])
})

it('keeps the names of the language of the open game data only', async () => {
  const { cache, memory, game } = setup()
  await cache.validate('chs')
  await cache.name('action', 7)
  await cache.flush()
  await cache.validate('ja')
  expect(cache.cached('action', 7)).toBeNull()
  expect(await cache.name('action', 7)).toMatchObject({ name: 'action 7 ja' })
  await cache.flush()
  expect(stored(memory.files)).toEqual(['game-data/index.json', 'game-data/names-ja.json'])
  expect(game.calls).toEqual(['name:action:7', 'name:action:7'])
})
