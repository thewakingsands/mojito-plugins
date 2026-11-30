import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { convertCatalog, wikiLicense } from './build-data.mjs'

const read = (name) => JSON.parse(readFileSync(new URL(`../data/${name}.json`, import.meta.url), 'utf8'))
const inputs = Object.fromEntries(['sources', 'monsters', 'floors', 'territories'].map((name) => [name, read(name)]))

test('the offline catalog is deterministic and uses the confirmed client IDs', () => {
  const catalog = convertCatalog(inputs)
  assert.equal(JSON.stringify(catalog), JSON.stringify(convertCatalog(structuredClone(inputs))))
  assert.equal(catalog.nameColumn, 0)
  for (const [dungeon, id, name] of [
    ['PotD', 5298, '名门骑士'],
    ['EO', 12161, '正统阿帕斯'],
    ['EO', 12210, '正统深瞳'],
    ['PT', 14114, '得到宽恕的无知'],
  ]) {
    const monster = catalog.monsters.find(({ nameId, dungeons }) => nameId === id && dungeons.includes(dungeon))
    assert.equal(monster?.upstreamName, name)
    assert(monster.notes.zhCN)
  }
  assert(catalog.monsters.some((monster) => monster.undead === null && monster.weakness.slow === 'unknown'))
  assert(catalog.monsters.some((monster) => Object.keys(monster.notes).length === 0))
  assert.match(wikiLicense(inputs.sources), /oldid=2358766.*CC BY-NC-SA 3\.0/)
})

test('the same BNpcName ID may have different records in two dungeons', () => {
  const first = inputs.monsters[0]
  const second = { ...first, dungeon: 'PT' }
  assert.equal(convertCatalog({ ...inputs, monsters: [first, second] }).monsters.length, 2)
})

test('invalid source data fails the build', () => {
  const first = inputs.monsters[0]
  const floor = inputs.floors[0]
  for (const [overrides, error] of [
    [{ monsters: [] }, /Empty monster catalog/],
    [{ monsters: [first, first] }, /Duplicate monster/],
    [{ monsters: [{ ...first, weakness: { ...first.weakness, stun: 'typo' } }] }, /Invalid control resistances/],
    [{ monsters: [{ ...first, sources: [{ ...first.sources[0], revision: 1 }] }] }, /Unknown source/],
    [{ floors: [{ ...floor, redirect: 'missing' }] }, /Broken floor redirect/],
    [{ floors: [{ ...floor, redirect: floor.key }] }, /Broken floor redirect/],
  ]) {
    assert.throws(() => convertCatalog({ ...inputs, ...overrides }), error)
  }
})
