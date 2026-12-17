import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import test from 'node:test'
import vm from 'node:vm'

// The page scripts the patch changes, in the order index.html loads them
const files = [
  'shared/jobs.js',
  'shared/combat-clock.js',
  'shared/haeru-core.js',
  'js/previewLog.js',
  'js/core.js',
  'js/process.js',
  'js/theme.js',
]
const directory = new URL('../../packages/overlay-plugins/dist/mopimopi2/', import.meta.url)
const sources = await Promise.all(files.map((file) => readFile(new URL(file, directory), 'utf8'))).catch((error) => {
  if (error.code !== 'ENOENT') throw error
  return null
})
const options = {
  skip: sources === null && 'Template not built; run node scripts/overlay-templates/build.mjs mopimopi2',
}

/** The page's scripts in a context with the parts of the browser and of ui.js they use */
function createPage() {
  const storage = new Map()
  const context = vm.createContext({
    console,
    localStorage: { getItem: (key) => storage.get(key) ?? null, setItem: (key, value) => storage.set(key, value) },
    document: {
      documentElement: { style: {} },
      head: { appendChild: (element) => element },
      createElement: () => ({ sheet: { cssRules: [], insertRule() {}, deleteRule() {} } }),
      getElementById: () => null,
      querySelector: () => null,
      querySelectorAll: () => [],
    },
    addEventListener() {},
  })
  context.window = context
  vm.runInContext(
    `var view = 'main', lang = 'EN', settings = { q: { ns: 0, dpsType: 1, dmgType: 1, perType: 1, ds: '.', gs: ',', unit: 0,
      swap: 0, act_rd: 1, act_rh: 1, act_md: 1, act_mh: 1, act_rank: 1, act_max: 1, mhh: 0, max_unit: 0, pets: 0,
      overlayBg: 0, overlayBgImg: '', resolution: '62.5%' }, Alias: {} }`,
    context,
  )
  files.forEach((file, i) => {
    vm.runInContext(sources[i], context, { filename: file })
  })
  return context
}

const row = (name, job, damage, healed) => ({
  name,
  Job: job,
  damage: String(damage),
  healed: String(healed),
  damagetaken: '1000',
  healstaken: '500',
  swings: '40',
  hits: '38',
  misses: '2',
  crithits: '9',
  DirectHitCount: '11',
  CritDirectHitCount: '3',
  deaths: '0',
  duration: '01:00',
  DURATION: '60',
  encdps: (damage / 60).toFixed(2),
  enchps: (healed / 60).toFixed(2),
  dps: (damage / 60).toFixed(2),
  hps: (healed / 60).toFixed(2),
  ENCDPS: (damage / 60).toFixed(0),
  ENCHPS: (healed / 60).toFixed(0),
  maxhit: 'Fire IV-30000',
  MAXHIT: '30000',
})

/** CombatData shaped like the host's output: no overHeal, damageShield, heals or Last180DPS */
function combatData({ active, damage = 1200000, you = true }) {
  const Combatant = {
    [you ? 'YOU' : 'Mira Kanata@Chocobo [10a1]']: row(you ? 'YOU' : 'Mira Kanata', 'BLM', damage, 0),
    'Ana Lys@Moogle [10a2]': row('Ana Lys', 'WHM', 300000, 600000),
  }
  const total = damage + 300000
  return {
    Encounter: {
      title: 'Striking Dummy',
      CurrentZoneName: 'Middle La Noscea',
      duration: '01:00',
      DURATION: '60',
      damage: String(total),
      healed: '600000',
      encdps: (total / 60).toFixed(2),
      enchps: '10000.00',
      ENCDPS: (total / 60).toFixed(0),
      ENCHPS: '10000',
    },
    Combatant,
    isActive: String(active),
  }
}

test('MopiMopi2 uses no image when the background is disabled or empty', options, () => {
  const page = createPage()
  const render = () => {
    vm.runInContext("htmlStyleKey = ''; applyPageStyle()", page)
    return page.document.documentElement.style.backgroundImage
  }
  assert.equal(render(), 'none')
  page.settings.q.overlayBg = 1
  assert.equal(render(), 'none')
})

for (const image of ['images/handle.svg', 'https://example.com/background.png', 'data:image/png;base64,aGVsbG8=']) {
  test(`MopiMopi2 preserves the background through disable and re-enable: ${image}`, options, () => {
    const page = createPage()
    const render = () => {
      vm.runInContext("htmlStyleKey = ''; applyPageStyle()", page)
      return page.document.documentElement.style.backgroundImage
    }
    page.settings.q.overlayBgImg = image
    assert.equal(render(), 'none')
    page.settings.q.overlayBg = 1
    assert.equal(render(), `url(${image})`)
    page.settings.q.overlayBg = 0
    assert.equal(render(), 'none')
    assert.equal(page.settings.q.overlayBgImg, image)
    page.settings.q.overlayBg = 1
    assert.equal(render(), `url(${image})`)
  })
}

test('MopiMopi2 keeps one history record per encounter through revisions after the end', options, () => {
  const page = createPage()
  vm.runInContext(
    `var calls = { update: 0, rows: 0 };
    update = (dps, hps) => { lastRendered = [dps, hps]; calls.update++ };
    hiddenTable = () => {};
    showCombatView = () => { firstCombat = true; view = 'main' };
    addHistoryRow = () => { calls.rows++; firstCombat = false }`,
    page,
  )
  const push = (frame) => vm.runInContext(`onCombatData(${JSON.stringify(combatData(frame))})`, page)
  const records = () =>
    JSON.parse(
      vm.runInContext('JSON.stringify(encounters.map((e) => [e.combatKey, e.lastDPS.Encounter.damage]))', page),
    )

  push({ active: true, damage: 600000 })
  push({ active: true, damage: 1000000 })
  push({ active: false, damage: 1200000 })
  push({ active: false, damage: 1300000 })
  assert.deepEqual(records(), [['encounter-1', 1600000]])
  assert.equal(page.calls.rows, 1)
  assert.equal(page.calls.update, 4, 'A revision redraws the main view showing its encounter')

  page.view = 'history'
  push({ active: false, damage: 1400000 })
  assert.deepEqual(records(), [['encounter-1', 1700000]])
  assert.equal(page.view, 'history')
  assert.equal(page.calls.update, 4, 'A revision does not redraw while history is shown')

  page.view = 'main'
  push({ active: true, damage: 100000 })
  push({ active: false, damage: 200000 })
  assert.deepEqual(records(), [
    ['encounter-2', 500000],
    ['encounter-1', 1700000],
  ])
  assert.equal(page.calls.rows, 2)
})

test('MopiMopi2 records an encounter that ends while settings are open', options, () => {
  const page = createPage()
  vm.runInContext(
    `update = (dps, hps) => { lastRendered = [dps, hps] };
    hiddenTable = () => {};
    showCombatView = () => { firstCombat = true };
    addHistoryRow = () => { firstCombat = false }`,
    page,
  )
  const push = (frame) => vm.runInContext(`onCombatData(${JSON.stringify(combatData(frame))})`, page)
  push({ active: true })
  page.view = 'settings'
  push({ active: false, damage: 1250000 })
  push({ active: false, damage: 1350000 })
  const records = JSON.parse(
    vm.runInContext('JSON.stringify(encounters.map((e) => [e.combatKey, e.lastDPS.Encounter.damage]))', page),
  )
  assert.deepEqual(records, [['encounter-1', 1650000]])
})

test('MopiMopi2 shows a dash for values the host did not send', options, () => {
  const page = createPage()
  page.data = combatData({ active: true })
  vm.runInContext("var combat = new Combatant({ detail: data }, 'enchps'), healer = combat.Combatant['Ana Lys']", page)
  assert.equal(vm.runInContext("addData('overHealPct', healer.overHealPct, healer)", page), '—')
  assert.equal(vm.runInContext("addData('mergedEffHealed', healer.mergedEffHealed, healer)", page), '—')
  assert.equal(vm.runInContext("addData('mergedHealed', healer.mergedHealed, healer)", page), '600,000')
})

test('MopiMopi2 summarizes an encounter without the player or its healing totals', options, () => {
  const page = createPage()
  page.data = combatData({ active: true, you: false })
  for (const key of ['healed', 'enchps', 'ENCHPS']) delete page.data.Encounter[key]
  const summary = vm.runInContext(
    "summaryHtml(new Combatant({ detail: data }, 'encdps'), new Combatant({ detail: data }, 'enchps'))",
    page,
  )
  assert.match(summary, /Total DPS 25,000/)
  assert.match(summary, /Total HPS —/)
  assert.match(summary, /My DPS —/)
  assert.match(summary, /My HPS —/)
  assert.match(summary, /Rank —/)
  assert.match(summary, /MaxHit <\/span>—/)
})
