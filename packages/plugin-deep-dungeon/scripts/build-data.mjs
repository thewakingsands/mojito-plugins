import assert from 'node:assert/strict'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'

const dungeons = ['PotD', 'HoH', 'EO', 'PT']
const aggroTypes = ['Undefined', 'Sight', 'Sound', 'Proximity', 'Boss', 'Bloodlust', 'Magic']
const threatLevels = ['Undefined', 'Easy', 'Caution', 'Dangerous', 'Vicious']
const controls = ['stun', 'heavy', 'slow', 'sleep', 'bind']
const controlStates = ['effective', 'immune', 'unknown']
const positiveInt = (value) => Number.isSafeInteger(value) && value > 0
const text = (value) => typeof value === 'string' && value.trim().length > 0
const record = (value) => value !== null && typeof value === 'object' && !Array.isArray(value)
const notes = (value) =>
  record(value) && Object.entries(value).every(([key, val]) => ['en', 'zhCN'].includes(key) && text(val))
const sourceKey = ({ page, revision }) => JSON.stringify([page, revision])
const dungeonKey = (dungeon, key) => JSON.stringify([dungeon, key])

export function convertCatalog({ sources, monsters, floors, territories }) {
  assert([sources, monsters, floors, territories].every(Array.isArray), 'Invalid catalog fields')
  assert(monsters.length, 'Empty monster catalog')
  const pageKeys = new Set()
  for (const source of sources) {
    assert(record(source) && text(source.page) && positiveInt(source.revision), 'Invalid source page fields')
    pageKeys.add(sourceKey(source))
  }
  const checkSources = (references, key) => {
    assert(Array.isArray(references) && references.length, `${key}: Missing source references`)
    for (const source of references) {
      assert(
        record(source) && text(source.page) && positiveInt(source.revision) && text(source.section),
        `${key}: Invalid source fields`,
      )
      assert(pageKeys.has(sourceKey(source)), `${key}: Unknown source ${source.page} @ ${source.revision}`)
    }
  }

  const monsterKeys = new Set()
  const converted = monsters.map((monster) => {
    const { dungeon, nameId, name, aggro, threat, weakness, undead, notes: guide, sources: references } = monster
    const key = dungeonKey(dungeon, nameId)
    assert(dungeons.includes(dungeon) && positiveInt(nameId) && text(name), `${key}: Invalid monster identity`)
    assert(aggroTypes.includes(aggro) && threatLevels.includes(threat), `${key}: Invalid perception or threat`)
    assert(
      record(weakness) &&
        Object.keys(weakness).length === controls.length &&
        controls.every((control) => controlStates.includes(weakness[control])),
      `${key}: Invalid control resistances`,
    )
    assert((undead === null || typeof undead === 'boolean') && notes(guide), `${key}: Invalid type or guide`)
    assert(!monsterKeys.has(key), `Duplicate monster ${key}`)
    monsterKeys.add(key)
    checkSources(references, key)
    return { nameId, upstreamName: name, dungeons: [dungeon], aggro, threat, weakness, undead, notes: guide }
  })

  const floorGroups = new Map()
  for (const floor of floors) {
    const { dungeon, key, redirect, notes: guide, sources: references } = floor
    const id = dungeonKey(dungeon, key)
    assert(dungeons.includes(dungeon) && text(key) && notes(guide), `${id}: Invalid floor fields`)
    assert(redirect === undefined || text(redirect), `${id}: Invalid floor redirect`)
    assert(!floorGroups.has(id), `${id}: Duplicate floor key`)
    floorGroups.set(id, floor)
    checkSources(references, id)
  }
  for (const { dungeon, key, redirect } of floors) {
    const visited = new Set([key])
    let next = redirect
    while (next !== undefined) {
      const target = floorGroups.get(dungeonKey(dungeon, next))
      assert(target && !visited.has(next), `${dungeon} ${key}: Broken floor redirect via ${next}`)
      visited.add(next)
      next = target.redirect
    }
  }

  for (const { dungeon, first, last } of territories)
    assert(
      dungeons.includes(dungeon) && positiveInt(first) && positiveInt(last) && first <= last,
      'Invalid territory fields',
    )

  return {
    monsters: converted,
    floors: floors.map(({ dungeon, key, redirect, notes }) => ({ dungeon, key, redirect, notes })),
    territories: territories.map(({ dungeon, first, last }) => ({ dungeon, first, last })),
    nameColumn: 0,
  }
}

export function wikiLicense(sources) {
  const rows = sources.map(({ page, revision }) => {
    const title = page.split('/').map(encodeURIComponent).join('/')
    return `| ${page} | [${revision}](https://ff14.huijiwiki.com/wiki/${title}?oldid=${revision}) | CC BY-NC-SA 3.0 |`
  })
  return [
    '# 灰机 Wiki 攻略资料署名',
    '',
    '攻略根据下列最终幻想 XIV 中文维基页面整理或改编。作者见固定版本所对应页面的历史记录。',
    '',
    '| 页面 | 固定版本 | 资料许可 |',
    '| --- | --- | --- |',
    ...rows,
    '',
    '页面提示为 [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/)。[Project:版权（修订 2081651）](https://ff14.huijiwiki.com/wiki/Project:%E7%89%88%E6%9D%83?oldid=2081651) 和 [站点 API 的 rightsinfo](https://ff14.huijiwiki.com/w/api.php?action=query&meta=siteinfo&siprop=rightsinfo&format=json) 指向 CC BY-SA。本图鉴的改编资料按页面提示标注为 CC BY-NC-SA 3.0。',
    '',
    '插件代码采用 AGPL-3.0-only。',
    '',
  ].join('\n')
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const inputs = Object.fromEntries(
    ['sources', 'monsters', 'floors', 'territories'].map((name) => [
      name,
      JSON.parse(readFileSync(new URL(`../data/${name}.json`, import.meta.url), 'utf8')),
    ]),
  )
  const catalog = convertCatalog(inputs)
  const generated = new URL('../src/generated/', import.meta.url)
  mkdirSync(generated, { recursive: true })
  writeFileSync(new URL('catalog.json', generated), `${JSON.stringify(catalog)}\n`)
  writeFileSync(new URL('Wiki-data.md', generated), wikiLicense(inputs.sources))
}
