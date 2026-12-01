# 配置与存储

插件每次启动都是一次新的激活，上一次激活中保存在变量里的数据都不会保留下来。用户选择的设置、累计的统计、录制下来的战斗记录，这些需要在下次启动时继续使用的数据，都需要保存到透镜草为插件准备的地方。

透镜草为每个插件提供了两种保存数据的方式：

- **配置**（`context.config`）：按 key 保存 JSON 值，适合保存用户的设置和少量的状态。
- **存储**（`context.storage`）：保存插件自己的文件，内容是二进制数据，适合保存数量较多或者体积较大的数据，例如每场战斗的记录。

两者都只属于插件自己，其他插件无法读取，使用时也不需要声明权限。它们都只能在后台中使用；页面需要读取或修改设置时，请通过[命令](./views.md#第三步-从页面调用命令)交给后台处理。

## 配置

### 读取和写入

`config.get(key)` 读取一个 key 的值，`config.set(key, value)` 写入一个 key 的值。如果这个 key 从来没有写入过，`get` 返回 `null`。

我们以一个统计插件的设置为例。先定义设置的类型和默认值，然后在 `activate` 中读取保存过的设置：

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

插件第一次运行时，`get` 返回 `null`，`settings` 就是默认值。之后每次启动，都会读到上次保存的设置。用 `{ ...defaults, ...saved }` 合并，还有一个好处：如果新版本的插件增加了一项设置，旧的配置中没有这一项，它也会使用默认值。

### 从设置页保存

接下来，让用户在设置页中修改设置。设置页通过命令把新的设置交给后台，后台检查以后保存它，并把新的设置发布给页面：

```ts
import { pluginError } from '@ffcafe/mojito-plugin-sdk/errors'

await context.views.onCommand('save-settings', async (value) => {
  const next = value as Partial<Settings>
  if (next.scope !== 'party' && next.scope !== 'alliance') throw pluginError('invalid_argument', '未知的统计范围')
  if (typeof next.showNames !== 'boolean') throw pluginError('invalid_argument', '显示角色名需要是开关')
  settings = { scope: next.scope, showNames: next.showNames }
  await context.config.set('settings', settings)
  context.views.set('settings', settings)
  return null
})
```

请注意这里的顺序：先 `await config.set`，确认设置已经保存，再发布新的设置并返回。如果保存失败，命令会失败，页面可以把错误告诉用户，而不会让用户误以为设置已经保存了。

### 配置中可以保存什么

- key 是一个字符串，不能为空，也不能包含控制字符。
- 值需要是 JSON：`null`、布尔值、有限的数字、字符串，以及由它们组成的数组和普通对象。`bigint`、`Uint8Array`、`undefined` 和 `NaN` 都不能保存。
- 配置没有删除 key 的方法。如果某个 key 不再需要，可以把它设为 `null`，读取时的结果与从来没有写入过一样。

使用 TypeScript 时，请用 `type` 声明要保存的对象的类型，例如上面的 `Settings`，不要使用 `interface`。TypeScript 不允许把 `interface` 声明的类型直接作为 JSON 值传给 `set`。

透镜草把一个插件的所有配置保存在同一个文件中，每次 `set` 都会重新写入整个文件。所以，配置适合保存数量不多的设置项。如果数据很多，或者变化很频繁，请使用存储。

## 存储

存储是插件自己的一个文件夹。插件可以在其中读取、写入、删除和列出文件：

| 方法 | 作用 |
| --- | --- |
| `storage.write(path, bytes)` | 写入一个文件。文件已经存在时，会被整个替换。 |
| `storage.read(path)` | 读取一个文件，得到 `Uint8Array`。 |
| `storage.delete(path)` | 删除一个文件。 |
| `storage.list(path)` | 列出一个文件夹中的所有文件。 |

### 读写 JSON 文件

存储中的文件内容都是二进制数据，类型为 `Uint8Array`。如果要保存文本或 JSON，可以用 `TextEncoder` 和 `TextDecoder` 转换。下面是两个读写 JSON 文件的辅助函数：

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

读取不存在的文件时，`read` 会失败，错误码为 `not_found`。`readJson` 把这种情况转换为 `null`，其他错误则继续抛出。

### 文件路径

路径相对于插件的存储文件夹，使用 `/` 分隔，例如 `fights/1764460800000.json`。写入文件时，透镜草会自动创建路径中还不存在的文件夹。

路径的规则与插件包中的路径相同：不能以 `/` 开头，不能包含 `..` 或 `\`，每一部分都不能为空，也不能以点或空格结尾。完整的规则见 [Manifest 字段](../reference/manifest.md)。

### 列出和删除文件

`storage.list(path)` 列出 `path` 文件夹中的所有文件，包括子文件夹中的文件。它返回的是相对于存储文件夹的完整路径，并按名称排序。如果要列出存储中的所有文件，请传入空字符串 `''`。如果文件夹不存在，它会返回一个空数组。

下面的例子把每场战斗保存为一个文件，并只保留最近的 20 场：

```ts
type Fight = { zone: string; startedAt: number; durationMs: number }

async function saveFight(context: PluginContext, fight: Fight) {
  await writeJson(context, `fights/${fight.startedAt}.json`, fight)

  // 例如 ['fights/1764460800000.json', 'fights/1764461400000.json', …]
  const files = await context.storage.list('fights')
  for (const path of files.slice(0, -20)) {
    await context.storage.delete(path)
  }
}
```

文件名使用了战斗开始时的毫秒时间戳，所以按名称排序也就是按时间排序，列表最前面的就是最早的战斗。删除不存在的文件时，`delete` 会失败，错误码为 `not_found`。

### 写入是完整的

`write` 会先把内容写入一个临时文件，再把它换到目标路径上。所以，即使插件在写入的过程中崩溃，存储中也不会留下写了一半的文件，读到的要么是旧的内容，要么是新的内容。配置也是这样写入的。

同一个插件的配置和存储操作，会按调用的顺序逐个执行。所以，如果你先 `write` 一个文件，再 `read` 它，一定会读到刚刚写入的内容。

## 存储预算

插件可以在 manifest 的 `storage` 中声明自己需要多少存储空间：

```json
{
  "storage": { "totalBytes": 536870912, "fileBytes": 33554432 }
}
```

`totalBytes` 是插件全部数据的预算，`fileBytes` 是单个文件的预算。如果不声明，总预算为 32 MiB，单个文件的预算为 3 MiB。声明时，两者都需要是整数，并且不能低于默认值，单个文件的预算也不能超过总预算。原生插件只能使用默认的单个文件预算。

插件运行时，可以从 `context.limits` 中的 `storage.pluginBytes` 和 `storage.fileBytes` 读到这两个值。

在 Plugin API 2 中，这个预算由插件自己申报、自己遵守。透镜草会向用户显示它，但不会因为超出预算而拒绝写入。所以，请让插件自己控制数据的大小，例如像上面的例子一样，只保留最近的记录。

不过，每次传输的数据大小仍然有限制，上限见 `context.limits` 中的 `transport.messageBytes`，目前为 4 MiB。一次 `write` 的内容不能超过这个大小，更大的数据请分成多个文件保存。

## 什么时候保存

插件停止时，透镜草会调用清理函数，插件可以在其中保存数据。但如果插件崩溃，或者透镜草被强制关闭，清理函数就不会运行。所以，**重要的数据请在它发生变化时就保存**，不要等到插件停止时才保存。

另一方面，如果数据变化得非常频繁，例如每个战斗事件都会更新统计，每次变化都写入一次也没有必要。这时，可以在数据变化以后等待一小段时间再保存，并在清理函数中保存最后一次：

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

  // 数据变化以后，最多等待 5 秒保存一次
  function saveSoon() {
    saveTimer ??= setTimeout(() => {
      save().catch((error) => context.log.warn('保存统计失败', { error: String(error) }))
    }, 5000)
  }

  await context.views.onCommand('record-fight', async (value) => {
    stats = { fights: stats.fights + 1, wipes: stats.wipes + (value === 'wipe' ? 1 : 0) }
    context.views.set('stats', stats)
    saveSoon()
    return null
  })

  // 插件停止时，立即保存还没有保存的数据
  return save
}
```

这样，即使插件意外结束，最多也只会丢失最近 5 秒的变化。

## 插件更新与数据的格式

插件更新以后，配置和存储中的数据都会保留下来，新版本的插件会读到旧版本保存的数据。如果新版本改变了数据的格式，请在读取时识别旧的格式，并把它转换为新的格式。为此，可以在保存的数据中加上一个版本号：

```ts
type SettingsV2 = { version: 2; scope: 'party' | 'alliance'; showNames: boolean }

async function loadSettings(context: PluginContext): Promise<SettingsV2> {
  const saved = (await context.config.get('settings')) as { version?: number; scope?: string; names?: boolean } | null
  if (saved === null) return { version: 2, scope: 'party', showNames: true }
  if (saved.version === 2) return saved as SettingsV2
  // 第 1 版没有版本号，并且把“显示角色名”保存为 names
  return { version: 2, scope: saved.scope === 'alliance' ? 'alliance' : 'party', showNames: saved.names ?? true }
}
```

如果新版本启动失败，或者用户在插件详情中把插件回滚到上一个版本，透镜草会把配置恢复到更新之前的内容，但存储中的文件不会恢复。所以，如果新版本修改了存储中的文件，旧版本也需要能够读取它们，或者至少能够忽略它们。

## 清除数据与卸载

用户可以在插件详情中管理插件的数据：

- “清除数据”会删除插件的配置和存储中的所有文件，并停用插件。插件页面中的 `localStorage`、IndexedDB 等浏览器存储也会一并清除。
- “卸载”会移除插件以及它提供的页面和悬浮窗，但插件的数据会保留下来。

在开发者工具中运行的插件（开发实例），会按登记时填写的“开发配置名称”单独保存配置和存储，与正式安装的同一个插件互不影响。详见[开发与调试](./debugging.md)。

::: tip 页面中的浏览器存储
页面也可以使用 `localStorage` 和 IndexedDB，它们的数据会一直保留，直到用户清除插件的数据。但后台无法读取这些数据，所以，插件的数据请优先由后台保存在配置或存储中，再发布给页面。
:::

## 小结

- 配置按 key 保存 JSON 值，适合保存设置。读取不存在的 key 时，得到 `null`。
- 存储保存插件自己的文件，内容为 `Uint8Array`，适合保存数量较多或体积较大的数据。
- 存储预算由插件自己申报、自己遵守，但单次传输的大小有限制。
- 重要的数据请在变化时就保存，不要只在清理函数中保存。
- 插件日志不保存在这里，查看日志的方法见[开发与调试](./debugging.md)。
