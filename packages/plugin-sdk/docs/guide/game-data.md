# 游戏数据

事件和游戏状态中，技能、状态、区域都以数字 ID 表示。例如，`actionEffect` 事件只告诉你技能的 ID 是 `7`，要显示技能的名称或者图标，就需要查阅游戏自己的数据。本章介绍怎样通过 `context.data` 读取游戏的名称、表格、图标、贴图和地图。

使用 `context.data` 需要声明 `data.read` 权限。

## 游戏数据从哪里来

这些数据保存在用户电脑上的游戏客户端目录中。透镜草会打开这些文件，插件通过 `context.data` 读取，所以读到的内容总是与用户安装的游戏版本一致，插件不需要自己附带一份数据。

透镜草启动时，会打开上一次使用的游戏数据；连接游戏以后，会换成所连接的客户端的数据。所以，即使游戏没有运行，插件通常也可以读取游戏数据。不过，它并不总是可用：

- 透镜草还没有打开游戏数据时，例如第一次使用、还没有连接过游戏的时候，`context.data` 的所有方法都会失败，错误码为 `unavailable`。
- 透镜草连接了另一个游戏客户端，或者用户在设置中修改了“国际服资料来源”或“国际服数据语言”时，透镜草会重新打开游戏数据。如果这发生在一次调用期间，这次调用会失败（错误码通常为 `stale_session`），重新调用即可。

## 名称

最常见的需求是把 ID 换成名称。`data.name` 可以直接读取以下几种名称：

| `kind` | 内容 |
| --- | --- |
| `action` | 技能的名称。 |
| `status` | 状态的名称。 |
| `placeName` | 地名。 |
| `territoryType` | 区域的名称。 |
| `map` | 地图的名称。 |

调用时还需要指定语言。透镜草当前打开的游戏数据使用哪种语言，可以从会话快照的 `dataLanguage` 中得到，通常直接使用它即可：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function actionName(context: PluginContext, actionId: number) {
  const session = await context.session.get()
  const language = session.dataLanguage ?? 'en'
  return context.data.name('action', actionId, language)
}
```

这段代码还需要 `session.read` 权限。语言代码有 `ja`、`en`、`de`、`fr`、`chs`、`cht`、`ko` 和 `tc`，用户的游戏客户端中有哪些语言，取决于客户端的版本。

名称很少变化，但每次读取都需要一次跨进程的调用。如果插件需要反复显示同一批名称，例如在伤害统计中显示每个技能的名称，请把读到的名称保存在内存中，下次直接使用。

## 表格

名称以外的数据，例如职业的简称、副本的信息，都保存在游戏的表格（sheet）中。每个表格由许多行组成，每一行有一个数字 ID（row ID），行中的每一格称为一个单元格。

### 读取行

`data.rows(sheet, ids, language)` 读取指定 ID 的若干行。下面的代码读取 ClassJob 表格中的几行，并取出每一行的前两个单元格，也就是职业的名称和简称：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function classJobs(context: PluginContext, ids: number[], language: string) {
  const rows = await context.data.rows('ClassJob', ids, language)
  for (const row of rows) {
    const [name, abbreviation] = row.subrows[0]?.cells ?? []
    if (name?.type === 'string' && abbreviation?.type === 'string') {
      context.log.info('职业', { id: row.rowId, name: name.value, abbreviation: abbreviation.value })
    }
  }
}
```

表格的名称要与游戏中的写法完全一致，包括大小写，例如 `ClassJob`、`Action`。如果请求的某一行不存在，整次调用都会失败，所以请只读取确实存在的行，例如 `rowIds` 返回的 ID，或者从事件、其他表格中得到的 ID。

返回值是一个数组，每一项对应一行：

- `rowId` 是这一行的 ID。
- `subrows` 是这一行的子行。普通的表格每行只有一个子行，它的 `subrowId` 为 `null`；有些表格的一行包含多个子行，每个子行都有自己的 `subrowId`。
- 每个子行的 `cells` 是单元格的数组。每个单元格都有一个 `type`（`string`、`number`、`boolean` 或 `bigint`）和对应类型的 `value`。

单元格是按照游戏客户端中 EXH 文件声明的原始顺序排列的。不同的游戏版本中，列的位置可能会变化，所以按位置读取单元格时，请检查它的类型，必要时检查它的值是否合理，不要假设某一列永远在同一个位置。

### 不区分语言的表格

读取表格时使用的语言，必须是这个表格支持的语言。有些表格不区分语言，例如 TerritoryType、Map 和 World，读取它们时，语言要写为 `none`：

```ts
const [row] = await context.data.rows('World', [id], 'none')
```

反过来，区分语言的表格，例如 Action 和 ClassJob，需要写明具体的语言。

### 列出所有的行

如果不知道有哪些行，可以先用 `data.rowIds(sheet, language)` 得到表格中实际存在的行 ID。它们按从小到大的顺序排列。如果返回的 ID 超过了 `context.limits` 中 `transport.collectionItems` 的值（默认为 65536），调用会失败，错误码为 `quota_exceeded`。

得到 ID 以后，请分批读取，不要一次读取整张表格，因为每次传输的数据量是有限制的：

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

### 按列名读取

> 从 Plugin API 2.1 开始提供。

按位置读取单元格时，你需要知道每一列在第几个。从 Plugin API 2.1 起，可以改用列名读取：在第四个参数中写明 `columns`，返回的单元格就会按照你请求的列名的顺序排列。列名使用 EXDSchema 中的名称。

```ts
const [row] = await context.data.rows('Map', [mapId], 'none', { columns: ['Id', 'TerritoryType'] })
const [id, territoryType] = row?.subrows[0]?.cells ?? []
```

目前只有 `Map` 表格支持按列名读取，因为透镜草只识别了它的列布局。读取其他表格时，请省略 `columns`。

## 图标

技能和状态的图标可以通过 `data.icon(id)` 读取。它返回一个对象：

| 字段 | 内容 |
| --- | --- |
| `mime` | 总是 `image/png`。 |
| `width`、`height` | 图标的宽度和高度。 |
| `data` | PNG 图片的字节，类型为 `Uint8Array`。 |

图标不存在时，`data.icon` 返回 `null`。

图标是二进制数据，体积也不小，请不要把它放进经常发布的状态中。更好的做法是在页面需要显示某个图标时，再由后台读取并返回。后台注册一个命令：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'
import { pluginError } from '@ffcafe/mojito-plugin-sdk/errors'

export async function activate(context: PluginContext) {
  await context.views.onCommand('icon', async (value) => {
    if (typeof value !== 'number') throw pluginError('invalid_argument', '图标 ID 需要是数字')
    const icon = await context.data.icon(value)
    return icon ? { ...icon } : null
  })
}
```

页面收到 PNG 的字节以后，用它创建一个 Blob URL，交给 `<img>` 显示：

```ts
import type { GameIcon } from '@ffcafe/mojito-plugin-sdk'
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'

const view = await connectView()
const image = document.querySelector('img')!

async function showIcon(id: number) {
  const icon = (await view.command('icon', id)) as GameIcon | null
  // 释放上一个图标占用的内存
  if (image.src.startsWith('blob:')) URL.revokeObjectURL(image.src)
  if (icon) image.src = URL.createObjectURL(new Blob([icon.data.slice()], { type: icon.mime }))
  else image.removeAttribute('src')
}
```

Blob URL 在释放之前会一直占用内存，所以更换图标时，请用 `URL.revokeObjectURL` 释放之前的 URL。页面关闭时，浏览器会自动释放它们。

## 贴图和地图

除了图标，插件还可以显示游戏中的贴图和地图。这两种数据都比较大，所以透镜草返回一个 URL，页面可以直接把它用作 `<img>` 的 `src`，插件不需要处理图片的字节。

### 贴图

`data.image(path)` 读取游戏中的一个贴图文件（`.tex`），把它转换为 PNG，并返回一个 URL。文件不存在时，返回 `null`。

例如，图标在游戏中也是贴图，保存在 `ui/icon` 目录下。很多图标还有一个文件名以 `_hr1` 结尾的高清版本，可以先尝试读取它：

```ts
export async function iconImage(context: PluginContext, iconId: number) {
  const group = String(Math.floor(iconId / 1000) * 1000).padStart(6, '0')
  const name = `ui/icon/${group}/${String(iconId).padStart(6, '0')}`
  return (await context.data.image(`${name}_hr1.tex`)) ?? context.data.image(`${name}.tex`)
}
```

与 `data.icon` 相比，`data.image` 不需要把图片的字节传给页面，适合一次显示很多图片的场景。

### 地图

`data.map(id)` 返回一张区域地图的 URL。这里的 `id` 是 Map 表格中 `Id` 列的值，例如 `s1d1/00`，它与 Map 表格的行 ID 是两个不同的值。地图不存在时，返回 `null`。

游戏状态中的 `zone.mapId` 是 Map 表格的行 ID（详见[读取会话与游戏状态](./game-state.md)），所以显示地图需要两步：先按行 ID 读取 `Id` 列，再用它读取地图。下面的后台把这两步放进一个命令中：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'
import { pluginError } from '@ffcafe/mojito-plugin-sdk/errors'

export async function activate(context: PluginContext) {
  await context.views.onCommand('map', async (value) => {
    if (typeof value !== 'number') throw pluginError('invalid_argument', '地图 ID 需要是数字')
    // 读取 Map 表格中这一行的 Id 列，例如 "s1d1/00"
    const [row] = await context.data.rows('Map', [value], 'none', { columns: ['Id'] })
    const id = row?.subrows[0]?.cells[0]
    if (id?.type !== 'string' || id.value === '') return null
    return context.data.map(id.value)
  })
}
```

页面拿到 URL 以后，直接交给 `<img>`：

```ts
async function showMap(mapId: number) {
  const url = await view.command('map', mapId)
  if (typeof url === 'string') image.src = url
  else image.removeAttribute('src')
}
```

### URL 的有效期

`data.image` 和 `data.map` 返回的 URL 有两个限制：

- 它们只在这次激活中有效。插件重新启动以后，需要重新获取。
- 它们只在游戏数据没有变化时有效。用户更换了游戏数据以后，旧的 URL 就无法再加载，需要重新获取。

所以，请不要把这些 URL 保存到配置或存储中。另外，它们只能作为图片使用，例如 `<img>` 的 `src`，不能用 `fetch` 读取。

## 原始资源

如果你需要的数据不在上面这些方法的范围内，可以用 `data.resource(path)` 读取游戏中任意一个文件的原始字节。文件不存在时，它返回 `null`。

```ts
const bytes = await context.data.resource('exd/Action.exh')
```

读取到的是游戏文件本身的格式，插件需要自己解析。文件超过 64 MiB 时（原生插件为 3 MiB），调用会失败，错误码为 `quota_exceeded`。

## 缓存与游戏版本

有些插件需要从游戏数据中整理出一份较大的结果，例如把所有技能的名称整理成一个查询表。每次启动都重新整理会很慢，所以插件可以把结果保存起来，下次直接使用。

不过，游戏更新以后，保存的结果可能就过时了。`data.version()` 返回游戏目录中 `ffxivgame.ver` 文件的内容，也就是游戏的版本号。它每次调用都会重新读取这个文件，所以游戏更新以后，返回值也会随之变化。如果文件不存在或者为空，它返回 `null`。

整理好的结果通常比较大，适合保存到存储中；同时，在配置中记下整理时的版本号。下次启动时比较版本号，就能判断是否需要重新整理：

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

这里先写入结果，再记下版本号。这样，即使写入结果时出错，下次启动也会重新整理，不会读到不完整的数据。

如果结果与语言有关，请把语言也一起保存，并在比较时一起检查。配置和存储的用法见[配置与存储](./storage.md)。

## 常见错误

- **在游戏数据不可用时让插件出错。** `context.data` 的方法可能以 `unavailable` 失败。请把这种情况显示为“名称不可用”这类状态，让插件的其他功能继续工作。
- **读取不区分语言的表格时写了具体的语言。** TerritoryType、Map、World 这类表格请使用 `none`。
- **把图标放进经常发布的状态中。** 请在页面需要时，通过命令返回图标。
- **保存 `data.image` 和 `data.map` 返回的 URL。** 这些 URL 只在这次激活中、并且在游戏数据没有变化时有效。
- **假设表格的列永远在同一个位置。** 游戏更新可能改变列的位置，请检查单元格的类型和值。

## 小结

- `context.data` 从用户的游戏客户端中读取数据，需要 `data.read` 权限。没有游戏数据时，调用以 `unavailable` 失败。
- `data.name` 读取名称，`data.rows` 和 `data.rowIds` 读取表格，语言通常使用会话的 `dataLanguage`。
- `data.icon` 返回 PNG 的字节，页面用 Blob URL 显示；`data.image` 和 `data.map` 返回可以直接显示的 URL。
- `data.resource` 读取原始文件，`data.version` 返回游戏版本，用于判断缓存是否过时。
