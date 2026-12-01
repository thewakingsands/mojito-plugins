# 页面与后台通信

上一章介绍了页面：页面不能使用 `context`，并且用户一离开就会被销毁。所以，插件的数据和状态都保存在后台，页面需要一种方式向后台读取它们，并在用户操作时通知后台。

透镜草为页面和后台提供了两种通信方式：

- **channel**：后台把某项状态的最新值发布到一个 channel 上，页面订阅这个 channel，在值变化时得到新的值。数据从后台流向页面。
- **命令**：后台注册一个命令，页面调用它，并得到命令的返回值。页面通过它请求后台做某件事。

本章用一个例子把这两种方式串起来：先做一个每秒加一的计数器，再把它改成一个备注列表，最后让页面可以添加备注。

## 第一步：发布一个值

先看后台。后台用 `context.views.set(channel, value)` 发布一个值，`channel` 是你为这项状态起的名称：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  let count = 0
  context.views.set('counter', count)

  const timer = setInterval(() => {
    count++
    context.views.set('counter', count)
  }, 1000)
  context.signal.addEventListener('abort', () => clearInterval(timer))

  await context.ui.registerFeature({ id: 'main', name: '计数器', entry: 'main.html' })
}
```

后台每秒把计数加一，并把新的值发布到 `counter` 上。`views.set` 不需要声明权限，也不需要等待：它只是把值交给 SDK，由 SDK 负责发送。

再看页面。页面先调用 `connectView()` 连接到自己的后台，再订阅同一个 channel：

```ts
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'

const output = document.querySelector('output')!

const view = await connectView()
const subscription = view.subscribe('counter', (batch) => {
  for (const count of batch.items) {
    output.textContent = String(count)
  }
})
await subscription.ready
```

页面的 HTML 中只需要一个 `<output>` 元素。打开页面，就能看到数字每秒加一。离开页面再回来，数字会从后台当前的值继续增加，不会归零，因为计数保存在后台。

### 订阅收到的是什么

订阅的回调每次收到一个**批次**，`batch.items` 中是这段时间内发布的值，按发布的顺序排列。与订阅游戏数据时一样，请等 `subscription.ready` 完成以后，再依赖收到的数据。

订阅建立后的第一个批次带有 `initial: true`：

- 如果后台已经发布过这个 channel，第一个批次中就是它当前的值。所以，页面一打开就能显示后台的最新状态，不需要等下一次变化。
- 如果后台从来没有发布过这个 channel，第一个批次是空的，`items` 中没有任何值。

之后，后台每次发布新的值，页面都会在新的批次中收到它。

### 为什么页面收不到每一个值

`views.set` 发布的是一项状态的**最新值**，它并不保证页面能收到每一个中间的值。SDK 最多每 200 毫秒发送一次；同一个 channel 在这段时间内变化了几次，只会发送最后一次的值。

这样设计，是因为后台可能在每个游戏事件中都更新一次状态，一秒钟可能有几十次。页面只需要显示最新的状态，把每一次变化都送到页面，只会白白占用资源。

所以，请把 channel 当作“当前状态”来使用，每次都发布完整的状态。如果页面需要知道发生过的每一件事，例如每一次技能命中，请在后台把它们整理成一个列表，再把整个列表作为状态发布。

## 第二步：发布一个列表

接下来，我们把计数器换成一个备注列表。后台用一个数组保存备注，并把整个数组发布到 `notes` 上：

```ts
let notes: string[] = ['记得带上食物']
context.views.set('notes', notes)

function addNote(text: string) {
  // 创建一个新的数组，不修改已经交给 set 的数组
  notes = [...notes, text]
  context.views.set('notes', notes)
}
```

注意 `addNote` 中的写法：它创建了一个新的数组，没有用 `push` 修改原来的数组。这一点很重要。SDK 在调用 `set` 时不会复制这个值，要等到真正发送时才读取它，真正发送可能发生在 200 毫秒以后。如果你在这段时间内修改了交给 `set` 的对象，页面收到的就是发送那一刻的内容，可能是一份只修改了一半的数据。所以，**交给 `set` 的值，之后请不要再修改**。下面是错误的写法：

```ts
// 错误：修改了已经交给 set 的数组
notes.push(text)
context.views.set('notes', notes)
```

页面订阅 `notes`，并把列表显示出来。每个值都是完整的列表，所以页面只需要显示批次中的最后一个值：

```ts
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'

const list = document.querySelector('ul')!

const view = await connectView()
const subscription = view.subscribe('notes', (batch) => {
  const notes = batch.items.at(-1) as string[] | undefined
  if (notes === undefined) return
  list.replaceChildren(
    ...notes.map((text) => {
      const item = document.createElement('li')
      item.textContent = text
      return item
    }),
  )
})
await subscription.ready
```

页面收到的值的类型是 `Value`，SDK 不知道它具体是什么结构，所以这里用 `as` 写明了类型。如果你希望在类型上更安全，可以把 channel 的名称和值的类型定义在一个后台和页面共用的文件中。

## 第三步：从页面调用命令

现在页面只能显示备注。为了让用户在页面中添加备注，我们需要用到命令。

后台用 `context.views.onCommand(name, handler)` 注册一个命令。页面调用这个命令时，透镜草会调用 `handler`，把页面传来的参数交给它，再把 `handler` 的返回值交还给页面：

```ts
import { pluginError } from '@ffcafe/mojito-plugin-sdk/errors'

await context.views.onCommand('add-note', async (value) => {
  if (typeof value !== 'string' || value.trim() === '') {
    throw pluginError('invalid_argument', '备注不能为空')
  }
  addNote(value.trim())
  await context.views.flush() // 命令返回时，页面已经收到新的列表
  return notes.length
})
```

这段代码有几处值得说明：

- **请检查参数。** 参数来自页面，它的类型是 `Value`，可能是任何结构。后台在使用它之前，应当先检查它是不是预期的类型和取值。
- **`flush()` 会立即发送。** 前面说过，`set` 发布的值最多要等 200 毫秒才会发送。`await context.views.flush()` 会立即发送所有还没有发送的值，并等到透镜草处理完它们。在命令返回之前调用它，页面收到命令的返回值时，就已经收到了新的列表。
- **返回值会交给页面。** 这里返回了备注的数量。如果命令不需要返回任何内容，请返回 `null`。

页面用 `view.command(name, value)` 调用命令，它返回一个 Promise，完成时得到命令的返回值：

```ts
import { PluginError } from '@ffcafe/mojito-plugin-sdk'

const form = document.querySelector('form')!
const input = form.querySelector('input')!
const status = document.querySelector('output')!

form.addEventListener('submit', async (event) => {
  event.preventDefault()
  try {
    const count = await view.command('add-note', input.value)
    input.value = ''
    status.textContent = `共 ${count} 条备注`
  } catch (error) {
    status.textContent = error instanceof PluginError ? error.message : '添加失败'
  }
})
```

用户提交表单时，页面把输入的文字交给后台。后台把备注加入列表，发布新的列表，再返回备注的数量。页面通过订阅收到新的列表，通过 `command` 的返回值得到数量。

注意，页面不会自己把新的备注加到列表中，新的列表由后台发布。这样，列表始终只有后台这一份，同时打开的其他页面和悬浮窗也会看到同样的内容。

### 命令出错时

如果 `handler` 抛出了错误，页面中的 `view.command` 也会失败，抛出一个 `PluginError`：

- 如果 `handler` 抛出的是 `PluginError`，例如上面用 `pluginError('invalid_argument', '备注不能为空')` 创建的错误，页面会收到相同的错误码和信息。
- 如果 `handler` 抛出的是其他错误，例如普通的 `Error`，页面只会收到错误码 `internal`，看不到原来的错误信息。

所以，如果希望页面能把出错的原因显示给用户，请在后台用 `pluginError` 创建错误。以下情况也会让 `command` 失败：

| 情况 | 错误码 |
| --- | --- |
| 后台没有注册这个命令 | `not_found` |
| 命令在执行期间被取消了注册 | `unavailable` |

命令失败时，页面需要自己处理，例如像上面的例子一样，把错误显示给用户。

### 命令的注册规则

- 同一个命令的名称只能注册一次。重复注册时，`onCommand` 会失败，错误码为 `invalid_argument`。如果需要换一个 `handler`，请先调用之前得到的取消函数。
- 命令的名称和 channel 的名称互不影响，同一个名称可以既是 channel，又是命令。
- 命令和 channel 的名称都不能为空，也不能包含控制字符。
- `handler` 的第二个参数是调用这个命令的页面的身份，即下文介绍的 `view.identity`。如果多个页面调用同一个命令，后台可以据此区分它们，例如为每个悬浮窗分别保存设置，详见[悬浮窗](./overlays.md)。

## `connectView()`

页面中的所有通信都从 `connectView()` 开始。关于它，有以下几点需要了解：

- 在同一个页面中多次调用 `connectView()`，得到的是同一个对象。所以，你可以在页面的各个模块中分别调用它，不需要自己保存和传递。
- 如果 10 秒内没能与透镜草建立连接，它会失败，错误码为 `timeout`。只有透镜草加载的页面才能连接成功，直接用浏览器打开 HTML 文件，就会出现这种情况。
- 页面被销毁时，连接会自动关闭，页面中的订阅也都会随之结束。

如果连接失败，页面无法得到任何数据，最好给用户一个提示：

```ts
try {
  const view = await connectView()
  // …
} catch (error) {
  document.body.textContent = '无法连接到插件的后台。'
}
```

### 读取一次当前的值

如果页面只需要读取一次某个 channel 当前的值，不需要之后的变化，可以使用 `view.snapshot(channel)`：

```ts
const notes = await view.snapshot('notes')
```

如果后台从来没有发布过这个 channel，`snapshot` 返回 `null`。需要注意的是，如果后台发布的值本身就是 `null`，页面无法区分这两种情况。需要随着状态更新显示时，请使用 `subscribe`。

### 页面的身份

`view.identity` 说明了当前页面的身份：

| 属性 | 内容 |
| --- | --- |
| `kind` | 页面的类型：功能页为 `feature`，悬浮窗为 `overlay`。 |
| `definitionId` | 注册页面时使用的 `id`。 |
| `placement` | 功能页显示的位置：`sidebar`、`home` 或 `settings`。悬浮窗为 `null`。 |
| `instanceId` | 悬浮窗实例的 ID，见[悬浮窗](./overlays.md)。功能页为 `null`。 |
| `viewId` | 这一次加载的页面的 ID。页面每次重新加载，都会得到一个新的 `viewId`。 |

### 透镜草发给页面的事件

`view.on(name, listener)` 用来接收透镜草发给页面的事件，它返回一个函数，调用这个函数就会停止接收。目前只有一种事件 `navigate-to-preference-item`，它只会发给设置页：用户在透镜草的设置搜索中选中插件的某个设置项时，透镜草会打开插件的设置页，并发送这个事件。用法见[设置搜索](./settings-search.md)。

页面可能在注册监听函数之前就收到了事件。这时，SDK 会为每种事件保留最近的一个，交给第一个注册的监听函数，所以你不会错过它。

## 可以传递哪些值

channel 的值、命令的参数和返回值，都需要是以下类型之一，或者由它们组成的数组和普通对象：

- `null`、布尔值、字符串；
- 有限的数字，也就是说，不能是 `NaN` 或 `Infinity`；
- `bigint`；
- `Uint8Array`，也就是二进制数据。

`undefined`、`Date`、`Map`、`Set`、类的实例和函数都不能传递。对象中值为 `undefined` 的属性也不行，请删掉这个属性，或者改用 `null`。时间请用毫秒数表示，例如 `Date.now()` 的返回值。使用 TypeScript 时，编辑器通常会直接指出这些错误。

此外，一次传递的数据有大小的限制，上限见 `context.limits` 中的 `transport.messageBytes`，目前为 4 MiB。

### 传递图标等二进制数据

二进制数据可以直接用 `Uint8Array` 传递。以游戏图标为例，后台在命令中读取图标，并把它返回给页面（读取图标需要 `data.read` 权限）：

```ts
await context.views.onCommand('icon', async (value) => {
  if (typeof value !== 'number') throw pluginError('invalid_argument', '图标 ID 需要是数字')
  const icon = await context.data.icon(value)
  return icon ? { ...icon } : null
})
```

`data.icon` 返回的对象中，`data` 是 PNG 图片的字节，`mime` 是 `image/png`。页面收到以后，用它创建一个 Blob URL，再交给 `<img>` 显示：

```ts
async function showIcon(img: HTMLImageElement, id: number) {
  const icon = (await view.command('icon', id)) as { mime: string; data: Uint8Array<ArrayBuffer> } | null
  if (!icon) return
  const url = URL.createObjectURL(new Blob([icon.data], { type: icon.mime }))
  img.addEventListener('load', () => URL.revokeObjectURL(url), { once: true })
  img.src = url
}
```

图片加载完成以后，Blob URL 就可以释放了，图片仍然会继续显示。如果你需要保留 Blob URL，例如把它缓存起来，用在多个地方，请在不再需要它时调用 `URL.revokeObjectURL` 释放它。

图标这样的二进制数据通常比较大，请在页面需要时通过命令获取，不要把它们放进经常发布的 channel 中。否则，每次状态变化时，这些数据都会被重新发送一遍。

### 透镜草拒绝了发布的值时

如果 `views.set` 发布的值不能传递，例如其中含有 `NaN`，或者超过了大小的限制，透镜草会拒绝这个值。因为 `set` 不会等待发送的结果，所以这个错误不会在调用 `set` 时抛出。SDK 会这样处理：

- 在插件日志中写入一条警告，内容为 `View update rejected`，并注明 channel 的名称；
- 在下一次调用 `set` 或 `flush` 时，抛出这个错误；
- 透镜草继续使用这个 channel 之前接受的值，页面看到的也仍然是之前的值。

所以，如果你在插件日志中看到这条警告，请检查对应的 channel 发布了什么值。

## 常见的错误

- **把状态保存在页面中。** 页面随时可能被销毁，状态请放在后台，由页面订阅。
- **修改了交给 `set` 的对象。** 每次更新状态时，请创建新的对象或数组。
- **用 channel 传递事件。** channel 只保证页面能看到最新的值，中间的值可能被合并掉。
- **页面自己修改显示的数据。** 页面调用命令以后，请等后台发布新的状态，不要在页面中自己修改，以免页面与后台的状态不一致。
- **在命令中抛出普通的 `Error`。** 页面只会收到 `internal`，请用 `pluginError` 创建带有错误码和信息的错误。

## 小结

- 后台用 `views.set` 发布状态的最新值，页面用 `subscribe` 订阅它。订阅的第一个批次就是当前的值。
- `set` 最多每 200 毫秒发送一次，并且只发送最新的值。交给 `set` 的值不要再修改；需要立即发送时，调用 `flush()`。
- 后台用 `views.onCommand` 注册命令，页面用 `command` 调用它，并得到返回值。请在后台检查参数，用 `pluginError` 报告错误。
- 传递的值可以包含 `bigint` 和 `Uint8Array`，但不能包含 `undefined`、`Date` 这类值。
