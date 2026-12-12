import { readFile, writeFile } from 'node:fs/promises'
import { parseArgs } from 'node:util'
import { category } from '@ffcafe/mojito-plugin-sdk/schema'
import { buildCommunity } from './build.js'

const { values } = parseArgs({
  options: {
    key: { type: 'string' },
    id: { type: 'string' },
    name: { type: 'string' },
    version: { type: 'string' },
    // Collected as a list so that a repeated option is refused instead of the last value winning.
    category: { type: 'string', multiple: true },
    out: { type: 'string' },
    entry: { type: 'string', multiple: true },
    timeline: { type: 'string', multiple: true },
  },
})
if (
  !values.key ||
  !values.id ||
  !values.name ||
  !values.version ||
  values.category?.length !== 1 ||
  !values.out ||
  !values.entry?.length
) {
  throw new Error(
    'Usage: --key private-key.json --id author.raidboss-pack --name Name --version 1.0.0 --category feature|overlay --entry rule.ts [--entry another.js] [--timeline file.txt] --out plugin.lgpkg',
  )
}
// Checked before the key is read, so an invalid category is reported as such.
const pluginCategory = category(values.category[0])
await writeFile(
  values.out,
  await buildCommunity({
    privateJwk: await readFile(values.key, 'utf8'),
    id: values.id,
    name: values.name,
    version: values.version,
    category: pluginCategory,
    entries: values.entry,
    timelines: values.timeline,
  }),
)
process.stdout.write(`Wrote ${values.out}\n`)
