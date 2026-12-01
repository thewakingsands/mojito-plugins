# 订阅与批次

会话、游戏状态和游戏事件都在不断变化。本章介绍插件怎样通过**订阅**持续地接收这些变化，订阅送来的**批次**中有什么，以及订阅在什么情况下结束、结束以后怎样处理。

## 为什么要订阅

假设你想在玩家进入战斗时开始计时。一种直接的想法是每隔一段时间查询一次：

```ts
setInterval(async () => {
  const sample = await context.game.getPlayer({ fields: ['inCombat'] })
  // …
}, 500)
```

这种做法有几个问题。查询的间隔长了，插件会错过短暂的变化，反应也慢；间隔短了，大多数查询都是白白浪费的。更麻烦的是，两次查询之间发生了什么，插件完全不知道。

订阅解决了这些问题。插件告诉透镜草自己关心什么，透镜草在数据变化时主动送来，并且保证同一个订阅中的数据按发生的顺序到达。所以，凡是需要跟踪变化的地方，都请使用订阅。

## 建立订阅

透镜草中有多种订阅，它们的用法是一样的。下面以会话订阅为例：

::: tip 关于本章的例子
游戏状态和事件的订阅只能在会话中建立，所以在实际的插件中，它们应当放在[读取会话与游戏状态](./game-state.md#游戏状态只在会话中存在)介绍的 `startSession` 中。本章为了集中说明订阅本身，有些例子省略了这部分结构。
:::

```ts
const subscription = context.session.subscribe((batch) => {
  for (const session of batch.items) context.views.set('state', session.state)
})
```

`subscribe` 会立即返回一个 `Subscription` 对象，但此时订阅还没有真正建立：透镜草需要先检查权限和参数，才能开始送出数据。`Subscription` 有以下成员：

| 成员 | 作用 |
| --- | --- |
| `ready` | 一个 Promise，在订阅建立以后完成。如果订阅没能建立，它会失败，并带有失败的原因。 |
| `closed` | 一个 Promise，在订阅结束时完成，结果中有结束的原因 `reason`，有时还有错误 `error`。 |
| `dispose()` | 取消订阅。 |

请先等待 `ready`，确认订阅已经建立，再依赖它送来的数据：

```ts
// 等待订阅建立。如果订阅失败，这里会抛出错误
await subscription.ready

// 订阅结束时，可以得到结束的原因
void subscription.closed.then(({ reason, error }) => {
  context.log.info('会话订阅已结束', { reason, message: error?.message ?? null })
})

// 不再需要时，取消订阅
subscription.dispose()
```

订阅失败时，`ready` 抛出的是 `PluginError`，它的 `code` 说明了原因，例如缺少权限时为 `permission_denied`，没有连接游戏时订阅游戏状态为 `unavailable`：

```ts
import { PluginError } from '@ffcafe/mojito-plugin-sdk'

try {
  const subscription = context.game.subscribe('party', (batch) => { /* … */ })
  await subscription.ready
} catch (error) {
  if (error instanceof PluginError) context.log.warn('无法订阅小队', { code: error.code })
}
```

订阅没能建立时，`closed` 也会完成，`reason` 就是失败的错误码。所以，如果你只关心订阅什么时候不再工作，只监听 `closed` 就可以了，不需要另外处理 `ready` 的失败。

插件停止时，透镜草会自动取消这次激活中的所有订阅，你不需要在清理函数中逐一调用 `dispose()`。`dispose()` 主要用于在插件运行期间取消不再需要的订阅。

### 用 `signal` 取消订阅

每个 `subscribe` 方法都接受一个 `signal` 选项。传入一个 `AbortSignal`，它中止时，订阅就会被取消，效果与调用 `dispose()` 相同。如果你已经在用 `AbortController` 管理一组工作，这种写法会更方便：

```ts
const controller = new AbortController()
context.game.subscribe('zone', (batch) => { /* … */ }, { signal: controller.signal })

// 之后，中止 controller 就会取消订阅
controller.abort()
```

## 批次

订阅的回调每次收到一个**批次**（`Batch`），一个批次中可能有多项数据。这是因为游戏中的变化常常集中发生，例如一个范围技能会在同一时刻命中许多目标。把这些变化放进同一批中一起送出，插件就可以一次处理完，并且只在处理完以后更新一次页面。

批次中最重要的是 `items`，也就是这一批数据，它们按发生的顺序排列。请按顺序处理每一项：

```ts
context.session.subscribe((batch) => {
  for (const session of batch.items) {
    // 按顺序处理每一份快照
  }
})
```

除了 `items`，批次中还有以下字段：

| 字段 | 含义 |
| --- | --- |
| `initial` | 这一批是否是订阅建立后的第一批数据。对于会话和游戏状态，它就是当前的状态。 |
| `complete` | 从订阅开始到现在，数据是否一直是完整的。只要出现过一次缺口，它就会一直为 `false`。 |
| `gapBefore` | 在这一批数据之前，是否检测到了一个缺口。从 Plugin API 2.5 开始，事件和原始数据包的订阅会设置它。 |
| `batchId`、`firstSeq`、`lastSeq` | 批次的编号，以及这一批数据的序号范围。它们随批次递增，主要用于调试。 |
| `subscriptionId` | 订阅的 ID。 |

每批数据的数量有上限，所以一次变化较多时，数据会分成几批送达。当前状态和之后的变化也总是分在不同的批次中。

### 空的批次

有时你会收到一个 `items` 为空的批次，这是正常的：

- 事件和原始数据包的订阅建立以后，第一批是一个空的批次，它的 `initial` 为 `true`。事件只描述变化，没有“当前的状态”，所以这一批中没有数据。
- 数据来源出现缺口时，即使缺口之后没有符合条件的数据，你也可能收到一个带有 `gapBefore: true` 的空批次。

请像处理其他批次一样处理空的批次，不要假设 `items` 中至少有一项。

### 数据的缺口

数据来源可能出现缺口，例如透镜草在一段时间内没能收到游戏的数据包。缺口中发生的事情，插件永远也收不到了。

对于事件，缺口意味着插件累计的结果可能不准确，例如统计的伤害少了一部分。所以，请检查 `gapBefore` 或 `complete`，并在页面中如实地说明数据不完整：

```ts
let incomplete = false
context.events.subscribe('actionEffect', (batch) => {
  if (batch.gapBefore) incomplete = true
  // …
})
```

游戏状态的订阅不会设置 `gapBefore`。它每次送来的都是完整的当前状态，缺口的影响会体现在字段的状态上，例如出现缺口以后，玩家的 `inCombat` 会变为 `unknown`，直到透镜草再次观测到它。

## 异步的回调

回调可以是 `async` 函数。如果回调返回了 Promise，SDK 会等它完成以后，才把下一批数据交给这个订阅：

```ts
const subscription = context.session.subscribe(async (batch) => {
  for (const session of batch.items) {
    await context.config.set('lastState', session.state)
  }
})
```

这保证了同一个订阅的回调不会同时运行，插件不需要自己处理并发的问题。但是，回调运行得越久，后面的数据就积压得越多。

透镜草不会无限地等待插件。对每个订阅，透镜草每次最多等待 300 毫秒。如果超时，透镜草会暂时不再等待这个订阅，直到它处理完当时已经收到的数据为止，插件日志中也会留下一条记录。在这段时间里，插件查询到的游戏状态（例如角色的名字）可能已经比它正在处理的事件更新。

如果插件迟迟不处理，积压的数据还会继续增加。一个插件所有订阅中积压的数据总量有上限（见 `context.limits` 中的 `queue.pluginItems`），超过上限时，订阅会结束，错误码为 `overflow`。

所以，回调中只适合处理与这批数据直接相关的工作，例如更新内存中的状态。耗时的工作，例如写文件、发起网络请求，请放到回调返回之后：

```ts
let count = 0
let dirty = false
context.events.subscribe('actionEffect', (batch) => {
  // 回调中只更新内存中的状态
  count += batch.items.length
  dirty = true
})

// 耗时的工作放到回调之外，例如每 5 秒保存一次
const timer = setInterval(async () => {
  if (!dirty) return
  dirty = false
  await context.config.set('count', count)
}, 5000)
context.signal.addEventListener('abort', () => clearInterval(timer))
```

### 回调出错时

如果回调抛出了错误，或者返回的 Promise 失败了，订阅会立即结束，`closed` 的原因为 `listener_error`。订阅不会自动恢复，所以，如果回调中有可能出错的代码，请在回调内部用 `try`/`catch` 处理，不要让错误传出回调。

## 多个订阅之间的顺序

同一个订阅中的数据总是按发生的顺序到达。但不同订阅的回调，先后顺序是不确定的，即使两份数据的时间戳相同也是如此。

如果需要知道几种事件之间的先后顺序，请在同一次 `events.subscribe` 中列出这些事件，详见[游戏事件](./events.md#同时订阅多种事件)。如果需要把原始数据包、事件和内存的变化按顺序合在一起，请使用[有序观测](./observations.md)。

## 先订阅，再查询

有时你既需要当前的值，又需要之后的每一次变化，而订阅本身只提供变化。例如，`playerCombatChanged` 事件只在战斗状态变化时发出，如果会话开始时玩家已经在战斗中，插件就收不到这个事件。这时，需要把订阅和查询结合起来。

顺序很重要：请**先订阅，再查询**。如果先查询再订阅，那么查询返回以后、订阅建立之前发生的变化，就会被漏掉。

先订阅也有一个需要处理的情况：如果查询还没有返回，订阅就已经送来了新的数据，那么查询的结果就已经过期了。即使两者的时间戳相同，也请丢弃查询的结果。你可以用一个计数器来判断。下面的 `trackCombat` 沿用[读取会话与游戏状态](./game-state.md#游戏状态只在会话中存在)中的 `subscriptions`，在 `startSession` 中调用：

```ts
let inCombat: boolean | null = null

async function trackCombat() {
  let revision = 0
  const subscription = context.events.subscribe('playerCombatChanged', (batch) => {
    for (const { value } of batch.items) {
      revision++
      inCombat = value.data.inCombat
    }
  })
  subscriptions.push(subscription)
  await subscription.ready

  const before = revision
  const sample = await context.game.getPlayer({ fields: ['inCombat'] })
  // 会话已经变化，或者查询期间收到了事件，查询的结果都已经过期，丢弃它
  if (!subscriptions.includes(subscription) || revision !== before) return
  const field = sample.value.inCombat
  if (field?.state === 'ok') inCombat = field.value
}

function startSession(session: SessionSnapshot) {
  trackCombat().catch((error) => context.log.warn('无法跟踪战斗状态', { message: String(error) }))
}
```

注意，计数器在处理每一项数据时增加。如果每收到一批就增加，事件订阅第一个空的批次也会被算进去。

`stopSession` 会取消订阅并清空 `subscriptions`，所以会话变化以后，旧的查询结果也会被丢弃。请在 `stopSession` 中把 `inCombat` 恢复为 `null`，等新的会话开始时再执行一次这个过程。如果事件订阅在会话中途结束，例如数据来源中断了，同样请清空 `inCombat`，然后重新调用 `trackCombat`。

## 订阅什么时候结束

订阅可能在插件不知情的情况下结束。`closed` 的 `reason` 说明了原因：

| `reason` | 含义 | 怎样处理 |
| --- | --- | --- |
| `cancelled` | 插件调用了 `dispose()`，或者传入的 `signal` 中止了。 | 不需要处理。 |
| `stale_session` | 会话或角色发生了变化，或者回放的时钟被重置，订阅中的数据已经不属于当前的会话。 | 清空之前的状态，为新的会话重新订阅。 |
| `source_incomplete` | 数据来源中断了，或者无法再保持完整。例如回放的时钟被重置时，事件订阅会以它结束。 | 说明数据可能不完整，然后重新订阅。 |
| `unavailable` | 透镜草无法再提供这些数据，例如用户撤回了订阅需要的敏感权限。 | 让对应的功能停用，等情况变化时再订阅。 |
| `overflow` | 积压的数据超过了上限。 | 检查回调是否做了太多工作，然后重新订阅。 |
| `listener_error` | 回调抛出了错误。 | 修正回调中的错误。 |
| `plugin_stopped` | 插件正在停止。 | 不需要处理。 |

订阅没能建立时，`reason` 就是失败的错误码，例如 `permission_denied`、`invalid_argument` 或 `unavailable`。另外，[有序观测](./observations.md)的订阅还可能以 `completed` 或 `clock_reset` 结束。

对于游戏状态和事件，最常见的是 `stale_session` 和 `source_incomplete`。[读取会话与游戏状态](./game-state.md#游戏状态只在会话中存在)中介绍了一种可靠的处理方法：在 `activate` 中只订阅会话；会话、角色或时钟变化时，取消旧的订阅、清空状态，并为新的会话建立订阅；会话没有变化、订阅却中途结束时，重新订阅一次。

无论是哪种原因，订阅失败、被中止、数据来源结束或者数据缺失时，都请在插件的页面上如实地反映出来，例如显示“数据不完整”或者“等待游戏启动”，不要继续显示过期的数据。

## 用 `for await` 处理批次

如果你更习惯用 `for await` 逐批处理数据，可以使用 SDK 导出的 `iterateBatches`。它把一个订阅转换为异步迭代器：

```ts
import { iterateBatches } from '@ffcafe/mojito-plugin-sdk'
import type { SessionSnapshot } from '@ffcafe/mojito-plugin-sdk'

for await (const batch of iterateBatches<SessionSnapshot>((listener) => context.session.subscribe(listener))) {
  for (const session of batch.items) context.log.info('会话变化', { state: session.state })
}
```

`iterateBatches` 接受一个函数，这个函数用传入的 `listener` 建立订阅并返回它。使用时，请注意以下几点：

- 请在类型参数中写明数据的类型，例如 `iterateBatches<SessionSnapshot>`，否则 TypeScript 无法推断出 `batch.items` 的类型。
- 每取下一批数据时，上一批数据才会被确认。所以，循环体运行的时间，就相当于回调运行的时间，前面关于异步回调的限制同样适用。
- 用 `break` 或 `return` 离开循环时，订阅会被取消。
- 订阅因为错误而结束时，循环会抛出相应的 `PluginError`；订阅正常结束时，循环也会正常结束。

## 小结

- 需要跟踪变化时，请使用订阅。先等待 `ready`，再依赖订阅的数据；通过 `closed` 得知订阅何时、为何结束。
- 回调每次收到一个批次，请按顺序处理 `items`，并允许 `items` 为空。用 `gapBefore` 和 `complete` 判断数据是否完整。
- 回调要尽快返回，耗时的工作放到回调之外。回调中的错误会结束订阅。
- 同时需要当前的值和之后的变化时，先订阅，再查询，并丢弃已经过期的查询结果。
- 订阅可能因为会话变化等原因结束，请根据 `reason` 决定是否重新订阅。
