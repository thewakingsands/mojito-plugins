import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { officialTemplates } from './templates.mjs'

const [reportPath, ...selected] = process.argv.slice(2)
assert(reportPath, 'Usage: node scripts/overlay-templates/verify-browser-release.mjs <report.json> [template ...]')
const report = JSON.parse(await readFile(reportPath, 'utf8'))
assert(typeof report.host === 'string' && report.host.length > 0, 'Record the tested LookingGrass build')
assert(Array.isArray(report.templates), 'Missing browser acceptance results')
for (const name of selected.length ? new Set(selected) : officialTemplates) {
  assert(officialTemplates.includes(name), `Not an official release template: ${name}`)
  const output = new URL(`../../packages/overlay-plugins/dist/${name}/`, import.meta.url)
  const manifest = JSON.parse(await readFile(new URL('plugin.json', output), 'utf8'))
  const provenance = JSON.parse(await readFile(new URL('SOURCE.json', output), 'utf8'))
  const rows = report.templates.filter((result) => result.name === name)
  assert(rows.length === 1, `Expected one browser acceptance record for ${name}`)
  const [row] = rows
  assert(
    row.version === manifest.version && row.source === provenance.source,
    `Browser acceptance is stale for ${name}`,
  )
  assert(
    row.fragment === 'pass' && row.browser === 'pass' && row.obs === 'pass',
    `Browser acceptance incomplete for ${name}`,
  )
  assert(typeof row.evidence === 'string' && row.evidence.trim(), `Missing browser acceptance evidence for ${name}`)
  console.log(`${name}: browser acceptance record verified`)
}
