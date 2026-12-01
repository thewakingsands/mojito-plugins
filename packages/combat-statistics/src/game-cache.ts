import type { DataService, LogService, StorageService } from '@ffcafe/mojito-plugin-sdk'

/** The storage the cache may take; the combat log keeps out of it */
export const GAME_CACHE_BYTES = 16 * 1024 * 1024
/** Names kept of each kind; the oldest go first */
const NAME_LIMIT = 8000
/** How long after the last change the index and the names are written */
const FLUSH_MS = 2000
/** A name or column that could not be read is asked for again after this long */
const RETRY_MS = 60_000
const DIRECTORY = 'game-data'
const INDEX = `${DIRECTORY}/index.json`
const namesFile = (language: string) => `${DIRECTORY}/names-${language}.json`
/** Where older versions kept the icons, all in one file and before that one file per icon; the host serves them now */
const OLD_ICON_FILE = `${DIRECTORY}/icons.bin`
const OLD_ICONS = `${DIRECTORY}/icons`
/** The column each value is read from, Action's CooldownGroup and Status's StatusCategory */
const COLUMNS = {
  cooldownGroup: { sheet: 'Action', index: 41 },
  statusCategory: { sheet: 'Status', index: 6 },
} as const

/** The reads of the game data the cache makes */
export type GameData = Pick<DataService, 'version' | 'name' | 'rows'>
export type NameKind = 'action' | 'status' | 'territoryType'
export type ColumnKind = keyof typeof COLUMNS
interface Index {
  format: 3
  version: string | null
  language: string | null
  cooldownGroup: [number, number][]
  statusCategory: [number, number][]
}
type Names = Record<NameKind, [number, string][]>

/** The host has no game data open, as opposed to a row the open data lacks. */
function unavailable(error: unknown) {
  return (error as { code?: string } | null)?.code === 'unavailable'
}
const notFound = (error: unknown) => (error as { code?: string } | null)?.code === 'not_found'
const pairs = (value: unknown): [unknown, unknown][] =>
  Array.isArray(value)
    ? value.filter((item): item is [unknown, unknown] => Array.isArray(item) && item.length === 2)
    : []
const isId = (value: unknown): value is number => typeof value === 'number' && Number.isInteger(value) && value >= 0
const numbers = (value: unknown) =>
  new Map(pairs(value).filter((item): item is [number, number] => isId(item[0]) && typeof item[1] === 'number'))

/**
 * Names and columns read from the game data, kept in the plugin storage so a review shows them without asking
 * the game data again, even while it is closed. Everything is dropped when the version of the game data changes.
 */
export class GameDataCache {
  /** The version the stored files belong to */
  private version: string | null = null
  /** The language of the names in memory */
  private language: string | null = null
  /** The language of the open game data; null while none is open, when only what is cached can be given */
  private open: string | null = null
  /** Whether what is read may be written, once the version of the open game data is known */
  private writable = false
  private names: Record<NameKind, Map<number, string>> = {
    action: new Map(),
    status: new Map(),
    territoryType: new Map(),
  }
  private columnValues: Record<ColumnKind, Map<number, number>> = {
    cooldownGroup: new Map(),
    statusCategory: new Map(),
  }
  /** When something could not be read, by `${kind}:${id}`; never stored */
  private missing = new Map<string, number>()
  private indexDirty = false
  private namesDirty = false
  private timer: ReturnType<typeof setTimeout> | null = null
  private warned = false
  private checking: Promise<void> = Promise.resolve()
  /** Storage operations run one at a time, so a clear never races a write */
  private writing: Promise<unknown> = Promise.resolve()

  constructor(
    private readonly storage: StorageService,
    private readonly data: GameData,
    private readonly log: Pick<LogService, 'warn'>,
    private readonly limits: { rowIds: number },
    private readonly now: () => number = Date.now,
  ) {}

  /** Reads what an earlier activation stored */
  async load() {
    const index = await this.readJson(INDEX)
    if (!index || typeof index !== 'object') return
    // `icons` is what the oldest version listed of its icon files.
    const value = index as Partial<Record<keyof Index | 'icons', unknown>>
    this.version = typeof value.version === 'string' ? value.version : null
    this.language = typeof value.language === 'string' ? value.language : null
    for (const kind of Object.keys(COLUMNS) as ColumnKind[]) this.columnValues[kind] = numbers(value[kind])
    if (value.format !== 3) {
      // Older versions kept icons, which the host serves now, so their files go. Deleting hundreds of them takes a
      // while, so it runs behind the activation.
      this.indexDirty = true
      const old = [...numbers(value.icons).keys()].map((id) => `${OLD_ICONS}/${id}.png`)
      void this.exclusive(async () => {
        const listed = await this.storage.list(OLD_ICONS).catch(() => [])
        for (const name of new Set([OLD_ICON_FILE, ...old, ...listed])) await this.storage.delete(name).catch(() => {})
      })
    }
    if (this.language) await this.loadNames(this.language)
  }

  /**
   * Follows the game data the host has open, null when none is: drops everything when its version is not the one
   * stored, and switches the names to its language. A version that cannot be read keeps what is cached; a host
   * older than plugin API 1.4.0 has no version at all, so what is read there stays in memory.
   */
  validate(language: string | null): Promise<void> {
    const next = this.checking.then(() => this.check(language))
    this.checking = next.catch(() => {})
    return next
  }
  private async check(language: string | null) {
    this.open = language
    if (language === null) return
    let version: string | null | undefined
    try {
      version = await this.data.version()
    } catch {
      version = undefined
    }
    if (version !== undefined) {
      if (version !== this.version) {
        await this.clear()
        this.version = version
        this.indexDirty = true
      }
      this.writable = version !== null
    }
    if (language !== this.language) {
      // Only the names of one language are kept, so they stay within the storage of the cache.
      const previous = this.language
      if (previous) await this.exclusive(() => this.storage.delete(namesFile(previous)).catch(() => {}))
      this.names = { action: new Map(), status: new Map(), territoryType: new Map() }
      this.namesDirty = false
      this.language = language
      this.indexDirty = true
      await this.loadNames(language)
    }
    this.schedule()
  }

  /** A name the cache has, without reading the game data */
  cached(kind: NameKind, id: number): string | null {
    return this.names[kind].get(id) ?? null
  }
  /** The names of a kind the cache has, as they are now */
  all(kind: NameKind): ReadonlyMap<number, string> {
    return this.names[kind]
  }

  /** A name, read from the game data when the cache lacks it; incomplete when no game data could be read */
  async name(kind: NameKind, id: number): Promise<{ name: string | null; complete: boolean }> {
    await this.checking
    const cached = this.names[kind].get(id)
    if (cached !== undefined) return { name: cached, complete: true }
    const key = `${kind}:${id}`
    if (this.recentlyMissing(key)) return { name: null, complete: true }
    const language = this.open
    if (language === null) return { name: null, complete: false }
    try {
      const name = await this.data.name(kind, id, language)
      if (!name) {
        this.missing.set(key, this.now())
        return { name: null, complete: true }
      }
      // A name read in another language than the one now cached is not kept.
      if (language === this.language) {
        const names = this.names[kind]
        names.set(id, name)
        if (names.size > NAME_LIMIT) names.delete(names.keys().next().value!)
        this.namesDirty = true
        this.schedule()
      }
      return { name, complete: true }
    } catch (error) {
      if (unavailable(error)) return { name: null, complete: false }
      this.missing.set(key, this.now())
      return { name: null, complete: true }
    }
  }

  /** The values of a column by row ID; incomplete when some rows could not be read for want of game data */
  async columns(kind: ColumnKind, ids: number[]): Promise<{ values: Map<number, number>; complete: boolean }> {
    await this.checking
    const known = this.columnValues[kind]
    const values = new Map<number, number>()
    const wanted: number[] = []
    for (const id of ids) {
      const value = known.get(id)
      if (value !== undefined) values.set(id, value)
      else if (!this.recentlyMissing(`${kind}:${id}`)) wanted.push(id)
    }
    if (!wanted.length) return { values, complete: true }
    const language = this.open
    if (language === null) return { values, complete: false }
    const { sheet, index } = COLUMNS[kind]
    let complete = true
    const size = Math.max(1, this.limits.rowIds)
    for (let start = 0; start < wanted.length; start += size) {
      const batch = wanted.slice(start, start + size)
      try {
        const read = new Set<number>()
        for (const row of await this.data.rows(sheet, batch, language)) {
          const cell = row.subrows[0]?.cells[index]
          if (cell?.type !== 'number') continue
          values.set(row.rowId, cell.value)
          known.set(row.rowId, cell.value)
          read.add(row.rowId)
        }
        for (const id of batch) if (!read.has(id)) this.missing.set(`${kind}:${id}`, this.now())
        this.indexDirty = true
      } catch (error) {
        if (unavailable(error)) complete = false
        else for (const id of batch) this.missing.set(`${kind}:${id}`, this.now())
      }
    }
    this.schedule()
    return { values, complete }
  }

  /** Writes the index and the names when they changed */
  async flush() {
    if (this.timer !== null) clearTimeout(this.timer)
    this.timer = null
    if (!this.writable) return
    if (this.namesDirty && this.language) {
      this.namesDirty = false
      const names = Object.fromEntries(
        Object.entries(this.names).map(([kind, map]) => [kind, [...map]]),
      ) as unknown as Names
      await this.write(namesFile(this.language), names)
    }
    if (this.indexDirty) {
      this.indexDirty = false
      const index: Index = {
        format: 3,
        version: this.version,
        language: this.language,
        cooldownGroup: [...this.columnValues.cooldownGroup],
        statusCategory: [...this.columnValues.statusCategory],
      }
      await this.write(INDEX, index)
    }
  }

  /** Drops everything, in memory and in storage */
  async clear() {
    if (this.timer !== null) clearTimeout(this.timer)
    this.timer = null
    const known = [INDEX]
    if (this.language) known.push(namesFile(this.language))
    this.version = null
    this.writable = false
    this.names = { action: new Map(), status: new Map(), territoryType: new Map() }
    this.columnValues = { cooldownGroup: new Map(), statusCategory: new Map() }
    this.missing.clear()
    this.indexDirty = this.namesDirty = false
    await this.exclusive(async () => {
      // The listing fails once there are more files than the host lists, so the known files go as well.
      const listed = await this.storage.list(DIRECTORY).catch(() => [])
      for (const name of new Set([...known, ...listed])) await this.storage.delete(name).catch(() => {})
    })
  }

  private recentlyMissing(key: string) {
    return this.now() - (this.missing.get(key) ?? -Infinity) < RETRY_MS
  }
  private schedule() {
    if (!this.writable || (!this.indexDirty && !this.namesDirty) || this.timer !== null) return
    this.timer = setTimeout(() => {
      this.timer = null
      void this.flush()
    }, FLUSH_MS)
  }
  private async loadNames(language: string) {
    const value = await this.readJson(namesFile(language))
    if (!value || typeof value !== 'object') return
    for (const kind of Object.keys(this.names) as NameKind[])
      for (const [id, name] of pairs((value as Record<string, unknown>)[kind]))
        if (isId(id) && typeof name === 'string') this.names[kind].set(id, name)
  }
  private async readJson(path: string): Promise<unknown> {
    try {
      return JSON.parse(new TextDecoder().decode(await this.storage.read(path)))
    } catch (error) {
      if (!notFound(error)) this.warn('游戏数据缓存读取失败', error)
      return null
    }
  }
  private async write(path: string, value: unknown) {
    const bytes = new TextEncoder().encode(JSON.stringify(value))
    try {
      await this.exclusive(() => this.storage.write(path, bytes))
    } catch (error) {
      this.warn('游戏数据缓存写入失败', error)
    }
  }
  /** A cache that cannot be read or written keeps working in memory, so it says so only once. */
  private warn(message: string, error: unknown) {
    if (this.warned) return
    this.warned = true
    this.log.warn(message, { error: String((error as { message?: string } | null)?.message ?? error) })
  }
  private exclusive<T>(task: () => Promise<T>): Promise<T> {
    const next = this.writing.then(task)
    this.writing = next.catch(() => {})
    return next
  }
}
