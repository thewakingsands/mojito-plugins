# Game data

In events and game state, actions, statuses and zones are represented by numeric IDs. For example, an `actionEffect` event only tells you that the action's ID is `7`, and to show the action's name or icon you need to look in the game's own data. This chapter covers how to read the game's names, sheets, icons, textures and maps through `context.data`.

Using `context.data` requires declaring the `data.read` permission.

## Where game data comes from

This data is stored in the game client directory on the user's computer. LookingGrass opens these files and the plugin reads them through `context.data`, so what it reads always matches the game version the user has installed, and a plugin doesn't need to ship its own copy of the data.

When LookingGrass starts, it opens the game data it used last time; once connected to the game, it switches to the data of the connected client. So a plugin can usually read game data even when the game isn't running. However, it isn't always available:

- When LookingGrass hasn't opened any game data yet, for example on first use before it has ever connected to the game, all methods of `context.data` fail with the error code `unavailable`.
- When LookingGrass connects to a different game client, or the user changes “国际服资料来源” (International server data source) or “国际服数据语言” (International server data language) in the settings, LookingGrass reopens the game data. If this happens during a call, that call fails (usually with the error code `stale_session`), and you can simply call again.

## Names

The most common need is to turn an ID into a name. `data.name` can read these kinds of names directly:

| `kind` | Content |
| --- | --- |
| `action` | The name of an action. |
| `status` | The name of a status. |
| `placeName` | A place name. |
| `territoryType` | The name of a zone. |
| `map` | The name of a map. |

You also need to specify a language when calling. Which language the game data LookingGrass currently has open uses can be found in `dataLanguage` of the session snapshot, and you can usually just use that:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function actionName(context: PluginContext, actionId: number) {
  const session = await context.session.get()
  const language = session.dataLanguage ?? 'en'
  return context.data.name('action', actionId, language)
}
```

This code also needs the `session.read` permission. The language codes are `ja`, `en`, `de`, `fr`, `chs`, `cht`, `ko` and `tc`, and which languages are available in the user's game client depends on the client version.

Names rarely change, but each read needs a cross-process call. If a plugin needs to show the same set of names repeatedly, for example the name of each action in a damage meter, keep the names you've read in memory and use them directly next time.

## Sheets

Data other than names, such as job abbreviations and duty information, is stored in the game's sheets. Each sheet consists of many rows, each row has a numeric ID (row ID), and each field in a row is called a cell.

### Reading rows

`data.rows(sheet, ids, language)` reads the rows with the given IDs. The following code reads a few rows of the ClassJob sheet and takes the first two cells of each row, which are the job's name and abbreviation:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function classJobs(context: PluginContext, ids: number[], language: string) {
  const rows = await context.data.rows('ClassJob', ids, language)
  for (const row of rows) {
    const [name, abbreviation] = row.subrows[0]?.cells ?? []
    if (name?.type === 'string' && abbreviation?.type === 'string') {
      context.log.info('Job', { id: row.rowId, name: name.value, abbreviation: abbreviation.value })
    }
  }
}
```

The sheet name must match the game's spelling exactly, including case, for example `ClassJob` and `Action`. If any requested row doesn't exist, the whole call fails, so read only rows that really exist, for example IDs returned by `rowIds`, or IDs you got from events or other sheets.

The return value is an array with one item per row:

- `rowId` is the ID of the row.
- `subrows` are the row's subrows. In an ordinary sheet each row has only one subrow, and its `subrowId` is `null`; in some sheets a row contains several subrows, each with its own `subrowId`.
- The `cells` of each subrow is an array of cells. Each cell has a `type` (`string`, `number`, `boolean` or `bigint`) and a `value` of the matching type.

Cells are arranged in the original order declared by the EXH file in the game client. Column positions may change between game versions, so when you read cells by position, check their type and, if necessary, whether their value is reasonable, and don't assume a column is always in the same position.

### Language-neutral sheets

The language you use when reading a sheet must be one that the sheet supports. Some sheets aren't language-specific, such as TerritoryType, Map and World, and when you read them the language must be written as `none`:

```ts
const [row] = await context.data.rows('World', [id], 'none')
```

Conversely, language-specific sheets, such as Action and ClassJob, need an explicit language.

### Listing all rows

If you don't know which rows exist, first use `data.rowIds(sheet, language)` to get the row IDs that actually exist in the sheet. They are sorted from smallest to largest. If the returned IDs exceed the value of `transport.collectionItems` in `context.limits` (65536 by default), the call fails with the error code `quota_exceeded`.

After you have the IDs, read in batches rather than reading the whole sheet at once, because the amount of data per transfer is limited:

```ts
export async function readSheet(context: PluginContext, sheet: string, language: string) {
  const ids = await context.data.rowIds(sheet, language)
  const rows = []
  for (let i = 0; i < ids.length; i += 128) {
    rows.push(...(await context.data.rows(sheet, ids.slice(i, i + 128), language)))
  }
  return rows
}
```

### Reading by column name

> Available from Plugin API 2.1.

When you read cells by position, you need to know which position each column is in. From Plugin API 2.1 on, you can read by column name instead: specify `columns` in the fourth parameter, and the returned cells are arranged in the order of the column names you requested. Column names use the names in EXDSchema.

```ts
const [row] = await context.data.rows('Map', [mapId], 'none', { columns: ['Id', 'TerritoryType'] })
const [id, territoryType] = row?.subrows[0]?.cells ?? []
```

Currently only the `Map` sheet supports reading by column name, because LookingGrass has only recognized its column layout. When reading other sheets, omit `columns`.

## Icons

Icons of actions and statuses can be read with `data.icon(id)`. It returns an object:

| Field | Content |
| --- | --- |
| `mime` | Always `image/png`. |
| `width`, `height` | The width and height of the icon. |
| `data` | The bytes of the PNG image, as a `Uint8Array`. |

When the icon doesn't exist, `data.icon` returns `null`.

Icons are binary data and not small, so don't put them in state that you publish often. A better approach is to let the background read and return an icon only when a page needs to show it. The background registers a command:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'
import { pluginError } from '@ffcafe/mojito-plugin-sdk/errors'

export async function activate(context: PluginContext) {
  await context.views.onCommand('icon', async (value) => {
    if (typeof value !== 'number') throw pluginError('invalid_argument', 'The icon ID must be a number')
    const icon = await context.data.icon(value)
    return icon ? { ...icon } : null
  })
}
```

After the page receives the PNG bytes, it creates a Blob URL from them and hands it to an `<img>` to display:

```ts
import type { GameIcon } from '@ffcafe/mojito-plugin-sdk'
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'

const view = await connectView()
const image = document.querySelector('img')!

async function showIcon(id: number) {
  const icon = (await view.command('icon', id)) as GameIcon | null
  // Release the memory held by the previous icon
  if (image.src.startsWith('blob:')) URL.revokeObjectURL(image.src)
  if (icon) image.src = URL.createObjectURL(new Blob([icon.data.slice()], { type: icon.mime }))
  else image.removeAttribute('src')
}
```

A Blob URL holds memory until it is released, so when you change icons, release the previous URL with `URL.revokeObjectURL`. When the page closes, the browser releases them automatically.

## Textures and maps

Besides icons, a plugin can also show textures and maps from the game. Both kinds of data are fairly large, so LookingGrass returns a URL that a page can use directly as the `src` of an `<img>`, and the plugin doesn't need to handle the image bytes.

### Textures

`data.image(path)` reads a texture file (`.tex`) from the game, converts it to PNG, and returns a URL. If the file doesn't exist, it returns `null`.

For example, icons in the game are also textures, stored under the `ui/icon` directory. Many icons also have a high-resolution version whose file name ends with `_hr1`, which you can try to read first:

```ts
export async function iconImage(context: PluginContext, iconId: number) {
  const group = String(Math.floor(iconId / 1000) * 1000).padStart(6, '0')
  const name = `ui/icon/${group}/${String(iconId).padStart(6, '0')}`
  return (await context.data.image(`${name}_hr1.tex`)) ?? context.data.image(`${name}.tex`)
}
```

Compared with `data.icon`, `data.image` doesn't need to pass image bytes to the page, which suits showing many images at once.

### Maps

`data.map(id)` returns the URL of a zone map. The `id` here is the value of the `Id` column in the Map sheet, such as `s1d1/00`, which is a different value from the row ID of the Map sheet. When the map doesn't exist, it returns `null`.

`zone.mapId` in game state is the row ID of the Map sheet (see [Reading the session and game state](./game-state.md)), so showing a map takes two steps: first read the `Id` column by row ID, then use it to read the map. The following background puts both steps in one command:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'
import { pluginError } from '@ffcafe/mojito-plugin-sdk/errors'

export async function activate(context: PluginContext) {
  await context.views.onCommand('map', async (value) => {
    if (typeof value !== 'number') throw pluginError('invalid_argument', 'The map ID must be a number')
    // Read the Id column of this row in the Map sheet, for example "s1d1/00"
    const [row] = await context.data.rows('Map', [value], 'none', { columns: ['Id'] })
    const id = row?.subrows[0]?.cells[0]
    if (id?.type !== 'string' || id.value === '') return null
    return context.data.map(id.value)
  })
}
```

Once the page has the URL, it hands it straight to an `<img>`:

```ts
async function showMap(mapId: number) {
  const url = await view.command('map', mapId)
  if (typeof url === 'string') image.src = url
  else image.removeAttribute('src')
}
```

### URL validity

The URLs returned by `data.image` and `data.map` have two limits:

- They are only valid within this activation. After the plugin restarts, you need to get them again.
- They are only valid while the game data hasn't changed. After the user switches the game data, the old URLs can no longer be loaded, and you need to get them again.

So don't save these URLs to config or storage. Also, they can only be used as images, for example as the `src` of an `<img>`, and can't be read with `fetch`.

## Raw resources

If the data you need isn't covered by the methods above, you can use `data.resource(path)` to read the raw bytes of any file in the game. When the file doesn't exist, it returns `null`.

```ts
const bytes = await context.data.resource('exd/Action.exh')
```

What you read is the game file's own format, and the plugin has to parse it itself. If the file exceeds 64 MiB (3 MiB for native plugins), the call fails with the error code `quota_exceeded`.

## Caching and game versions

Some plugins need to build a large result from game data, for example a lookup table of all action names. Rebuilding it at every start would be slow, so a plugin can save the result and use it directly next time.

However, after a game update, the saved result may be out of date. `data.version()` returns the content of the `ffxivgame.ver` file in the game directory, which is the game's version number. It rereads this file on every call, so after a game update the return value changes with it. If the file doesn't exist or is empty, it returns `null`.

The built result is usually large and suited to storage; at the same time, record the version number from when it was built in config. At the next start, comparing version numbers tells you whether it needs to be rebuilt:

```ts
import type { Json, PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function loadNames(context: PluginContext, build: () => Promise<Json>) {
  const version = await context.data.version()
  if (version !== null && (await context.config.get('namesVersion')) === version) {
    const bytes = await context.storage.read('names.json')
    return JSON.parse(new TextDecoder().decode(bytes)) as Json
  }
  const names = await build()
  await context.storage.write('names.json', new TextEncoder().encode(JSON.stringify(names)))
  await context.config.set('namesVersion', version)
  return names
}
```

Here the result is written first, then the version is recorded. This way, even if writing the result fails, it is rebuilt at the next start, and you never read incomplete data.

If the result depends on the language, save the language too and check it as part of the comparison. For how to use config and storage, see [Configuration and storage](./storage.md).

## Common mistakes

- **Letting the plugin fail when game data is unavailable.** The methods of `context.data` can fail with `unavailable`. Show this as a state like "Names unavailable", and let the rest of the plugin keep working.
- **Giving a specific language when reading a language-neutral sheet.** For sheets such as TerritoryType, Map and World, use `none`.
- **Putting icons in state that is published often.** Return icons through a command when a page needs them.
- **Saving the URLs returned by `data.image` and `data.map`.** These URLs are only valid within this activation and while the game data hasn't changed.
- **Assuming a sheet's columns are always in the same position.** A game update may change column positions, so check the cell's type and value.

## Summary

- `context.data` reads data from the user's game client and needs the `data.read` permission. When there is no game data, calls fail with `unavailable`.
- `data.name` reads names, and `data.rows` and `data.rowIds` read sheets. For the language, you can usually use the session's `dataLanguage`.
- `data.icon` returns PNG bytes, which a page shows with a Blob URL; `data.image` and `data.map` return URLs that can be shown directly.
- `data.resource` reads raw files, and `data.version` returns the game version, which is used to tell whether a cache is out of date.
