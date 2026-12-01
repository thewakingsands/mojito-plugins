# 有序观测

> 本章介绍的功能从 Plugin API 2.2 开始提供。使用它的插件，请把 manifest 中的 `apiVersion` 设为 `^2.2.0` 或更高。

大多数插件只需要分别订阅事件、游戏状态或者原始数据包。但有一类插件需要的是一份**完整、有序的记录**，例如把战斗过程写成日志文件，供其他工具分析。本章介绍为这类需求设计的有序观测，以及怎样把记录保存到用户选择的文件中。

## 为什么需要有序观测

透镜草从游戏中得到的数据有三种来源：服务器发来的数据包、透镜草从数据包中解析出的事件，以及透镜草从游戏内存中读到的状态。插件可以分别订阅它们，例如用 `context.events.subscribe` 订阅事件，用 `context.game.subscribe` 订阅小队。

分别订阅的问题在于，**不同订阅之间没有确定的先后顺序**。即使两份数据的时间戳相同，它们的回调谁先被调用也是不确定的。所以，如果一个插件同时订阅了“角色倒下”的事件和小队的变化，它无法确定某个角色倒下的时候，这个角色是否还在小队中。对于显示一个统计数字的插件来说，这通常没有关系；但对于要把整个过程如实记录下来的插件，这就是一个问题。

有序观测解决的就是这个问题。`context.observations.subscribe` 把你选择的数据包、事件和内存变化，按照它们在数据来源中出现的顺序，放进**同一个订阅**中送出。在这个订阅中，数据的先后顺序就是它们在数据来源中出现的顺序。

## 第一个例子

下面的后台在同一个订阅中接收“角色倒下”的事件和小队成员的变化：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  const subscription = context.observations.subscribe(
    { events: { types: ['actorDied'] }, memory: ['party'] },
    (batch) => {
      for (const { meta, value } of batch.items) {
        if (value.kind === 'event' && value.event.type === 'actorDied') {
          context.log.info('角色倒下', { at: meta.observedAt, actorId: value.event.data.actorId })
        } else if (value.kind === 'memory' && value.memory.kind === 'party') {
          context.log.info('小队变化', { at: meta.observedAt, members: value.memory.memberIds })
        }
      }
    },
  )
  subscription.ready.catch((error) => context.log.warn('无法建立有序观测', { error: String(error) }))
}
```

`subscribe` 的第一个参数称为 `selection`，它说明了要接收哪些数据。回调收到的每一项都是一个 `Sample`，`meta` 说明了数据的出处，`value` 是一条观测记录。记录的 `kind` 说明了它是哪一种数据，TypeScript 会根据 `kind` 推断出其余字段的类型。

这个例子只是为了展示订阅的写法。一个有序观测的订阅只覆盖一个数据来源，数据来源结束以后，它也随之结束，详见下文的[订阅的生命周期](#订阅的生命周期)。

## 选择数据

`selection` 中至少要选择 `packets`、`events` 和 `memory` 中的一项：

| 字段 | 内容 |
| --- | --- |
| `packets` | 原始数据包。可以使用 `directions`、`channels`、`opcodes` 和 `types` 筛选，写法与 `context.packets.subscribe` 相同。默认只接收服务器发给客户端的 zone 频道的数据包。 |
| `events` | 游戏事件。`types` 是事件类型的列表，`filters` 可以用 `actorIds`、`actionIds` 和 `statusIds` 筛选，写法与 `context.events.subscribe` 相同。 |
| `memory` | 内存中的状态变化，可以选择 `combatant`（实体）、`party`（小队）、`zone`（区域）和 `player`（玩家）中的一项或多项。 |
| `initial` | 设为 `true` 时，订阅会先送出当前的状态，见下文。 |

### 需要的权限

需要哪些权限，取决于选择了哪些数据：

| 选择 | 需要的权限 |
| --- | --- |
| `packets` | `packets.read` |
| `events` | `events.read` |
| `memory` | `game.read` |
| `initial: true` | `game.read` 和 `session.read` |

请注意，选择 `memory` 需要的权限是 `game.read`。有序观测送出的是透镜草从内存中整理出的状态，插件不会直接读取游戏内存，所以不需要 `memory.read`。

`packets.read` 是敏感权限。选择了 `packets` 时，如果插件没有声明这项权限，或者用户拒绝了它，订阅会失败，错误码为 `unavailable`。这一点与 `context.packets.subscribe` 不同：后者在缺少权限时仍然可以建立，只是收不到数据。

### 玩家的真实身份

如果插件获得了 `identity.read` 权限，订阅中的玩家 ID 和名字就是真实的；否则，它们会换成只在当前会话中使用的替身身份，与其他订阅的规则相同，详见[权限](./permissions.md)。

当插件已经获得了 `identity.read`，并且选择了 `events`、`memory` 或者 `initial` 时，订阅还会依赖这项权限：如果用户在记录期间撤回了它，订阅会结束，错误码为 `unavailable`。这样，用户撤回权限以后，还没有送出的真实身份也不会再交给插件。

所以，如果你的记录要求包含玩家的真实身份，请在开始记录之前检查这项权限当前是否可用：

```ts
const identity = context.capabilities.get()['identity.read']
if (identity?.state !== 'available') {
  // 提示用户：没有授权读取角色身份，记录中的玩家会显示为替身
}
```

## 观测记录的种类

回调收到的记录有以下几种：

| `kind` | 内容 |
| --- | --- |
| `packet` | 一个原始数据包，在 `packet` 中。 |
| `event` | 一个游戏事件，在 `event` 中，结构与事件订阅收到的相同。 |
| `memory` | 一次内存中的状态变化，在 `memory` 中，见下表。 |
| `snapshotStart`、`snapshotCombatant`、`snapshotPlayer`、`snapshotParty`、`snapshotZone`、`snapshotEnd` | 当前的状态，只在设置了 `initial: true` 时出现，见下文。 |

`memory` 记录中的 `memory.kind` 有以下几种：

| `memory.kind` | 内容 |
| --- | --- |
| `combatant` | 一个实体的最新状态，在 `combatant` 中。 |
| `combatantRemove` | 一个实体从内存中消失了，`actorId` 是它的 ID。选择 `combatant` 时会收到这种记录。 |
| `party` | 小队的人数 `memberCount` 和成员的 ID `memberIds`。 |
| `zone` | 当前的区域 `territoryType` 和地图 `mapId`。 |
| `player` | 玩家自己的状态，在 `player` 中。 |

## 当前的状态

一份完整的记录，通常需要从“开始记录时是什么状态”写起。例如，记录小队的变化时，需要先知道小队中现在有哪些人。设置 `initial: true` 以后，订阅会在送出其他数据之前，先送出当前的状态。

当前的状态由一组记录组成，以 `snapshotStart` 开始，以 `snapshotEnd` 结束：

1. `snapshotStart`：其中的 `source` 是这时的会话快照。
2. 每个实体一条 `snapshotCombatant`。其中的 `presentInMemory` 表示这个实体是否确实存在于游戏内存中；为 `false` 时，表示透镜草只在数据包中见过它。
3. `snapshotPlayer`、`snapshotParty` 和 `snapshotZone`：玩家、小队和区域的状态。它们的值都是 `Field`，可能是未知的。
4. `snapshotEnd`：当前的状态到此结束，之后的记录都是新发生的变化。

这些记录可能分成几批送达，所以请以 `snapshotEnd` 为准，判断当前的状态是否已经收全：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export function watchParty(context: PluginContext) {
  let members: number[] | null = null
  let ready = false
  return context.observations.subscribe({ memory: ['party'], initial: true }, (batch) => {
    for (const { value } of batch.items) {
      switch (value.kind) {
        case 'snapshotParty':
          // 当前的状态中，小队也可能是未知的
          members = value.party.state === 'ok' ? value.party.value.memberIds : null
          break
        case 'snapshotEnd':
          ready = true
          break
        case 'memory':
          if (value.memory.kind === 'party') members = value.memory.memberIds
          break
      }
    }
    if (ready) context.views.set('party', members)
  })
}
```

关于当前的状态，还有几点需要了解：

- 当前的状态是透镜草根据数据来源中已经出现过的记录整理出来的，透镜草不会在这一刻重新读取一次游戏。所以，它只包含实际观测到的字段。重建状态时，请只使用这些字段，并且区分 `presentInMemory` 为 `true` 和 `false` 的实体。
- 如果数据来源暂时还没有时钟，当前的状态会推迟发送，等到数据来源有了时钟、即将送出第一条记录之前再发送。
- 在没有连接游戏时建立的订阅，会在下一个数据来源送出第一条记录之前发送当前的状态。这时透镜草还没有观测到任何数据，所以其中没有实体，各个字段也都是未知的。如果数据来源在送出第一条记录之前就结束了，例如一段空的回放，就不会有当前的状态。

## 订阅的生命周期

一个有序观测的订阅只覆盖**一个数据来源**。

- 在连接着游戏或者播放着回放时建立的订阅，从当前的数据来源开始记录。
- 在没有连接游戏时建立的订阅也能成功建立。它会等待下一个数据来源，从那里开始记录。
- 数据来源正常结束时，例如回放播放完毕，或者连接被正常停止，订阅也会正常结束，`closed` 的原因为 `completed`。

### 确认与 `finish()`

与其他订阅一样，如果回调返回了一个 Promise，SDK 会等它完成以后，再确认这一批数据，并送出下一批数据。对于要写文件的插件，这意味着只要你在回调中 `await` 了写入，一批数据被确认时，它就已经写进了文件。

如果插件想主动结束记录，例如用户点击了“停止”，请调用订阅对象的 `finish()`。它与 `dispose()` 的区别如下：

- `finish()` 会让订阅不再接收新的数据，并等待已经收到的每一批数据都被确认，然后订阅正常结束，原因为 `completed`。`finish()` 返回的 Promise 在这时完成。如果订阅因为其他原因结束，这个 Promise 会失败。
- `dispose()` 会立即取消订阅，不会等待还没有处理完的数据，原因为 `cancelled`。

### 记录不再完整的情况

在以下情况下，订阅会提前结束，记录也就不再完整：

| 原因 | 错误码 |
| --- | --- |
| 数据来源出现了缺口、因为错误而结束，或者透镜草重新启动了数据包的解析 | `source_incomplete` |
| 回放中的时间向前跳回 | `clock_reset` |
| 透镜草连接了新的数据来源，或者角色发生了变化 | `stale_session` |
| 用户撤回了订阅需要的权限 | `unavailable` |
| 积压的数据超过了上限 | `overflow` |

你可以通过 `closed` 区分正常结束和提前结束：

```ts
void subscription.closed.then((result) => {
  if (result.reason === 'completed') context.log.info('数据来源已结束，记录完整')
  else context.log.warn('记录不完整', { reason: result.reason, error: result.error?.message ?? null })
})
```

会话、角色和时钟的变化，详见[会话、角色与时钟](./sessions.md)。

## 保存到用户选择的文件

记录写好以后，通常需要交给用户。`context.host.openWriteFile` 会打开系统的保存对话框，让用户选择文件的位置和名称。它不需要声明任何权限，因为每次保存都由用户亲自确认。这个方法从 Plugin API 2.2 开始提供。

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function save(context: PluginContext) {
  const file = await context.host.openWriteFile({ extensions: ['txt'] })
  if (!file) return // 用户取消了
  const encoder = new TextEncoder()
  await file.write(encoder.encode('第一行\n'))
  await file.write(encoder.encode('第二行\n'))
  await file.close()
  context.log.info('已保存', { name: file.name })
}
```

- `extensions` 是保存对话框中可以选择的扩展名，只能使用字母和数字，不带点。
- 用户取消时，`openWriteFile` 返回 `null`。
- 用户确认后，你会得到一个写入对象。它的 `name` 是文件名，不包含所在的目录。
- 每次 `await file.write(bytes)` 完成时，这一块数据就已经写入了文件。多次调用 `write` 会按调用的顺序依次写入。写入大文件时，请分成多块写入。
- `await file.close()` 会等到之前的写入全部完成、文件关闭以后再返回。关闭以后再调用 `write` 会失败，错误码为 `cancelled`。
- 写入对象只在这次激活中有效。插件停止时，请在清理函数中关闭还没有关闭的文件。

## 例子：记录小队的变化

现在我们把前面的内容组合起来，写一个按发生顺序记录小队变化的插件。它在用户点击“开始”时打开保存对话框，先写入当前的小队成员，再写入之后的每一次变化，直到用户点击“停止”或者数据来源结束。插件需要 `game.read` 和 `session.read` 权限。

### 记录函数

首先是负责记录的函数。它打开文件，建立订阅，并返回几个供调用者使用的值：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

async function recordParty(context: PluginContext) {
  const file = await context.host.openWriteFile({ extensions: ['txt'] })
  if (!file) return null
  const encoder = new TextEncoder()
  let initialized = false
  const subscription = context.observations.subscribe({ memory: ['party'], initial: true }, async (batch) => {
    for (const { value } of batch.items) {
      if (value.kind === 'snapshotEnd') initialized = true
      if (value.kind === 'snapshotParty' && value.party.state === 'ok')
        await file.write(encoder.encode(`${value.party.value.memberIds.join(',')}\n`))
      if (initialized && value.kind === 'memory' && value.memory.kind === 'party')
        await file.write(encoder.encode(`${value.memory.memberIds.join(',')}\n`))
    }
  })
  const done = subscription.closed.then(async (result) => {
    await file.close()
    if (result.reason !== 'completed') throw new Error(result.error?.message ?? result.reason)
  })
  return { ready: subscription.ready, done, stop: () => subscription.finish(), close: () => file.close() }
}
```

这个函数有几处值得说明：

- 回调是 `async` 函数，并且 `await` 了每一次写入。这样，一批数据被确认时，它已经写进了文件，`finish()` 完成时，文件中就包含了收到的全部数据。
- `initialized` 在收到 `snapshotEnd` 以后才变为 `true`。在此之前收到的是当前的状态，之后收到的才是新的变化。
- 无论订阅以什么原因结束，`done` 都会关闭文件。只有原因为 `completed` 时，`done` 才会成功完成；否则，它会带着结束的原因失败。

### 连接到页面

接下来，在 `activate` 中注册两个命令，让页面可以开始和停止记录：

```ts
export async function activate(context: PluginContext) {
  let recording: Awaited<ReturnType<typeof recordParty>> = null

  await context.views.onCommand('start', async () => {
    if (recording) return '正在记录'
    const next = await recordParty(context)
    if (!next) return '已取消'
    recording = next
    next.done
      .then(
        () => context.views.set('status', '记录已完成'),
        (error) => context.views.set('status', `记录不完整：${String(error)}`),
      )
      .finally(() => {
        recording = null
        context.views.set('recording', false)
      })
    // 订阅失败时，命令也会失败，页面会收到这个错误
    await next.ready
    context.views.set('recording', true)
    return '已开始记录'
  })

  await context.views.onCommand('stop', async () => {
    await recording?.stop().catch(() => {})
    return null
  })

  return async () => {
    // 插件停止时关闭文件，已经写入的内容会保留下来
    await recording?.close()
  }
}
```

调用 `recordParty` 的代码需要处理两处可能的失败：`ready` 失败表示记录没能开始，`done` 失败表示记录没有完整地结束。只有在 `done` 成功完成以后，才能告诉用户记录已经完整地写入了文件。

页面的写法见[页面与后台通信](./views.md)。

## 常见错误

- **把几种数据分别订阅，再按时间戳排序。** 时间戳相同的数据，仍然无法确定先后顺序。需要按发生的顺序处理几种数据时，请在同一次订阅的 `selection` 中同时选择它们。
- **用 `dispose()` 结束记录。** 这样不会等待还没有处理完的数据，记录的结尾可能缺失。请使用 `finish()`。
- **在回调中写入文件，但没有 `await`。** 这样，数据被确认时可能还没有写入文件，`finish()` 完成时文件也可能还不完整。
- **在收到 `snapshotEnd` 之前，就把当前的状态当作完整的。** 当前的状态可能分成几批送达。
- **在订阅提前结束时，仍然告诉用户记录已完成。** 请检查 `closed` 的原因，只有 `completed` 才表示记录是完整的。

## 小结

- 有序观测把选定的数据包、事件和内存变化，按照它们在数据来源中的顺序放进同一个订阅中。
- 需要的权限取决于选择了哪些数据。选择 `memory` 需要 `game.read`；已经获得 `identity.read` 时，撤回它会结束订阅。
- 设置 `initial: true` 以后，订阅会先送出当前的状态，以 `snapshotEnd` 结束。
- 一个订阅只覆盖一个数据来源。正常结束时原因为 `completed`，其他原因都表示记录不完整。
- 用 `finish()` 结束记录，用 `context.host.openWriteFile` 把记录保存到用户选择的文件中。
