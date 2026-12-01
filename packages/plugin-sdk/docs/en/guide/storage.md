# Configuration and storage

Every time a plugin starts, it is a fresh activation, and data kept in variables during the previous activation isn't preserved. Data that you need again at the next start, such as user settings, accumulated statistics, or recorded fights, has to be saved to a place LookingGrass prepares for the plugin.

LookingGrass gives each plugin two ways to save data:

- **Config** (`context.config`): saves JSON values by key. It's suited to user settings and a small amount of state.
- **Storage** (`context.storage`): saves the plugin's own files, whose content is binary data. It's suited to larger or more numerous data, such as a record of each fight.

Both belong to the plugin alone, other plugins can't read them, and you don't need to declare any permission to use them. Both can only be used in the background; when a page needs to read or change settings, hand the work to the background through a [command](./views.md#step-3-call-a-command-from-the-page).

## Config

### Reading and writing

`config.get(key)` reads the value of a key, and `config.set(key, value)` writes the value of a key. If the key has never been written, `get` returns `null`.

Let's use the settings of a statistics plugin as an example. First define the type and defaults of the settings, then read the saved settings in `activate`:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

type Settings = {
  scope: 'party' | 'alliance'
  showNames: boolean
}
const defaults: Settings = { scope: 'party', showNames: true }

export async function activate(context: PluginContext) {
  const saved = (await context.config.get('settings')) as Partial<Settings> | null
  let settings: Settings = { ...defaults, ...saved }
  context.views.set('settings', settings)
  // …
}
```

The first time the plugin runs, `get` returns `null`, and `settings` is the defaults. On every later start, it reads the settings saved last time. Merging with `{ ...defaults, ...saved }` has another benefit: if a new version of the plugin adds a setting that the old config doesn't have, that setting uses its default value.

### Saving from a settings page

Next, let users change the settings in a settings page. The page passes the new settings to the background through a command, and the background validates them, saves them, and publishes the new settings to the page:

```ts
import { pluginError } from '@ffcafe/mojito-plugin-sdk/errors'

await context.views.onCommand('save-settings', async (value) => {
  const next = value as Partial<Settings>
  if (next.scope !== 'party' && next.scope !== 'alliance') throw pluginError('invalid_argument', 'Unknown statistics scope')
  if (typeof next.showNames !== 'boolean') throw pluginError('invalid_argument', 'Show names must be a switch')
  settings = { scope: next.scope, showNames: next.showNames }
  await context.config.set('settings', settings)
  context.views.set('settings', settings)
  return null
})
```

Note the order here: first `await config.set` to confirm the settings are saved, then publish the new settings and return. If saving fails, the command fails, and the page can tell the user about the error instead of leading them to believe the settings were saved.

### What you can save in config

- A key is a string. It can't be empty and can't contain control characters.
- A value must be JSON: `null`, booleans, finite numbers, strings, and arrays and plain objects made of them. `bigint`, `Uint8Array`, `undefined` and `NaN` can't be saved.
- Config has no method for deleting a key. If a key is no longer needed, set it to `null`; reading it then gives the same result as a key that was never written.

When using TypeScript, declare the type of the object you save with `type`, like `Settings` above, rather than `interface`. TypeScript doesn't allow a type declared with `interface` to be passed directly to `set` as a JSON value.

LookingGrass saves all of a plugin's config in a single file, and every `set` rewrites the whole file. So config is suited to a modest number of settings. If you have a lot of data, or it changes frequently, use storage.

## Storage

Storage is a folder that belongs to the plugin. The plugin can read, write, delete and list files in it:

| Method | Effect |
| --- | --- |
| `storage.write(path, bytes)` | Writes a file. If the file already exists, it is replaced entirely. |
| `storage.read(path)` | Reads a file and returns a `Uint8Array`. |
| `storage.delete(path)` | Deletes a file. |
| `storage.list(path)` | Lists all files in a folder. |

### Reading and writing JSON files

File contents in storage are binary data of type `Uint8Array`. To save text or JSON, convert with `TextEncoder` and `TextDecoder`. Here are two helper functions for reading and writing JSON files:

```ts
import { PluginError, type PluginContext } from '@ffcafe/mojito-plugin-sdk'

const encoder = new TextEncoder()
const decoder = new TextDecoder()

async function writeJson(context: PluginContext, path: string, value: unknown) {
  await context.storage.write(path, encoder.encode(JSON.stringify(value)))
}

async function readJson<T>(context: PluginContext, path: string): Promise<T | null> {
  try {
    return JSON.parse(decoder.decode(await context.storage.read(path))) as T
  } catch (error) {
    if (error instanceof PluginError && error.code === 'not_found') return null
    throw error
  }
}
```

Reading a file that doesn't exist makes `read` fail with the error code `not_found`. `readJson` turns this case into `null` and rethrows other errors.

### File paths

Paths are relative to the plugin's storage folder and use `/` as the separator, for example `fights/1764460800000.json`. When you write a file, LookingGrass automatically creates any folders in the path that don't exist yet.

The path rules are the same as for paths in the plugin package: a path can't start with `/`, can't contain `..` or `\`, no part can be empty, and no part can end with a dot or a space. For the full rules, see [Manifest fields](../reference/manifest.md).

### Listing and deleting files

`storage.list(path)` lists all files in the `path` folder, including files in subfolders. It returns full paths relative to the storage folder, sorted by name. To list all files in storage, pass the empty string `''`. If the folder doesn't exist, it returns an empty array.

The following example saves each fight as a file and keeps only the most recent 20:

```ts
type Fight = { zone: string; startedAt: number; durationMs: number }

async function saveFight(context: PluginContext, fight: Fight) {
  await writeJson(context, `fights/${fight.startedAt}.json`, fight)

  // For example ['fights/1764460800000.json', 'fights/1764461400000.json', …]
  const files = await context.storage.list('fights')
  for (const path of files.slice(0, -20)) {
    await context.storage.delete(path)
  }
}
```

The file names use the millisecond timestamp of when the fight started, so sorting by name is sorting by time, and the earliest fight comes first in the list. Deleting a file that doesn't exist makes `delete` fail with the error code `not_found`.

### Writes are complete

`write` first writes the content to a temporary file, then swaps it into the target path. So even if the plugin crashes in the middle of a write, storage never contains a half-written file: what you read is either the old content or the new content. Config is written the same way.

Config and storage operations of the same plugin run one at a time, in the order they were called. So if you `write` a file and then `read` it, you always read back what you just wrote.

## Storage budget

A plugin can declare in the `storage` field of its manifest how much storage space it needs:

```json
{
  "storage": { "totalBytes": 536870912, "fileBytes": 33554432 }
}
```

`totalBytes` is the budget for all of the plugin's data, and `fileBytes` is the budget for a single file. If you don't declare them, the total budget is 32 MiB and the single-file budget is 3 MiB. When you declare them, both must be integers and neither can be lower than the default; the single-file budget also can't exceed the total budget. Native plugins can only use the default single-file budget.

While the plugin runs, it can read these two values from `storage.pluginBytes` and `storage.fileBytes` in `context.limits`.

In Plugin API 2, this budget is declared by the plugin and observed by the plugin itself. LookingGrass shows it to the user, but doesn't reject writes that exceed it. So keep the size of your data under control yourself, for example by keeping only the most recent records, as in the example above.

There is still a limit on the size of each transfer, though. The limit is `transport.messageBytes` in `context.limits`, currently 4 MiB. The content of a single `write` can't exceed this size; split larger data into several files.

## When to save

When a plugin stops, LookingGrass calls its cleanup function, and the plugin can save data there. But if the plugin crashes or LookingGrass is forcibly closed, the cleanup function doesn't run. So **save important data as soon as it changes**, instead of waiting until the plugin stops.

On the other hand, if the data changes very frequently, for example when every combat event updates the statistics, writing on every change is unnecessary. In that case, wait a short time after a change before saving, and save the last time in the cleanup function:

```ts
type Stats = { fights: number; wipes: number }

export async function activate(context: PluginContext) {
  let stats = ((await context.config.get('stats')) as Stats | null) ?? { fights: 0, wipes: 0 }
  let saveTimer: ReturnType<typeof setTimeout> | undefined

  async function save() {
    clearTimeout(saveTimer)
    saveTimer = undefined
    await context.config.set('stats', stats)
  }

  // After the data changes, save at most once every 5 seconds
  function saveSoon() {
    saveTimer ??= setTimeout(() => {
      save().catch((error) => context.log.warn('Failed to save statistics', { error: String(error) }))
    }, 5000)
  }

  await context.views.onCommand('record-fight', async (value) => {
    stats = { fights: stats.fights + 1, wipes: stats.wipes + (value === 'wipe' ? 1 : 0) }
    context.views.set('stats', stats)
    saveSoon()
    return null
  })

  // When the plugin stops, immediately save any data that hasn't been saved
  return save
}
```

This way, even if the plugin ends unexpectedly, you lose at most the last 5 seconds of changes.

## Plugin updates and data formats

After a plugin is updated, the data in config and storage is kept, and the new version reads the data saved by the old version. If the new version changes the data format, recognize the old format when reading and convert it to the new format. To make this possible, you can add a version number to the saved data:

```ts
type SettingsV2 = { version: 2; scope: 'party' | 'alliance'; showNames: boolean }

async function loadSettings(context: PluginContext): Promise<SettingsV2> {
  const saved = (await context.config.get('settings')) as { version?: number; scope?: string; names?: boolean } | null
  if (saved === null) return { version: 2, scope: 'party', showNames: true }
  if (saved.version === 2) return saved as SettingsV2
  // Version 1 has no version number, and saved "show names" as names
  return { version: 2, scope: saved.scope === 'alliance' ? 'alliance' : 'party', showNames: saved.names ?? true }
}
```

If the new version fails to start, or the user rolls the plugin back to the previous version in the plugin details, LookingGrass restores the config to its content from before the update, but the files in storage aren't restored. So if the new version changes files in storage, the old version also needs to be able to read them, or at least ignore them.

## Clearing data and uninstalling

Users can manage a plugin's data in the plugin details:

- “清除数据” (Clear data) deletes the plugin's config and all files in its storage, and disables the plugin. Browser storage in the plugin's pages, such as `localStorage` and IndexedDB, is cleared as well.
- “卸载” (Uninstall) removes the plugin and the pages and overlays it provides, but the plugin's data is kept.

A plugin running in the developer tools (a development instance) has its config and storage saved separately under the “开发配置名称” (development profile name) given when it was registered, so it doesn't affect the formally installed copy of the same plugin. See [Development and debugging](./debugging.md) for details.

::: tip Browser storage in pages
Pages can also use `localStorage` and IndexedDB. Their data is kept until the user clears the plugin's data. But the background can't read this data, so save the plugin's data in the background, in config or storage, and publish it to pages from there.
:::

## Summary

- Config saves JSON values by key and is suited to settings. Reading a key that doesn't exist gives `null`.
- Storage saves the plugin's own files as `Uint8Array`, and is suited to larger or more numerous data.
- The storage budget is declared and observed by the plugin itself, but the size of a single transfer is limited.
- Save important data when it changes, rather than only in the cleanup function.
- Plugin logs aren't stored here; to see how to view logs, see [Development and debugging](./debugging.md).
