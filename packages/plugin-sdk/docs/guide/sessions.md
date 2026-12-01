# 会话、角色与时钟

插件读到的每一份游戏数据，都来自某个具体的数据来源：可能是用户正在玩的游戏，也可能是一段录制好的回放。用户会重新启动游戏、换一个角色登录，或者打开另一段回放，所以插件之前收集到的数据随时可能不再属于“当前”。本章介绍透镜草怎样标记数据的出处，什么时候数据会过期，以及插件怎样在这些时刻正确地清空自己的状态。

阅读本章之前，建议先了解[读取会话与游戏状态](./game-state.md)和[订阅与批次](./subscriptions.md)。

## 什么是会话

**会话**指透镜草与一个数据来源之间的一次连接。数据来源有两种：

- 一个正在运行的游戏进程。透镜草连接游戏以后，会话的状态为 `live`。
- 一段录制的回放。用户在透镜草中回放录制文件时，会话的状态为 `replay`。

没有连接任何数据来源时，会话的状态为 `idle`。这是一个正常的状态，例如透镜草刚刚启动、游戏还没有运行的时候，会话就处于 `idle`。

声明了 `session.read` 权限以后，插件可以订阅会话的变化：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  const subscription = context.session.subscribe((batch) => {
    for (const session of batch.items) {
      context.log.info('会话变化', { state: session.state, sessionId: session.sessionId })
    }
  })
  await subscription.ready
}
```

会话的订阅在任何时候都可以建立，即使没有连接游戏也一样，它会在插件运行期间一直有效。每次透镜草连接新的数据来源、断开连接，或者会话中的其他信息发生变化，插件都会收到一份新的 `SessionSnapshot`。本章会用到其中的这几个字段：

| 字段 | 内容 |
| --- | --- |
| `state` | `idle`、`live` 或 `replay`。 |
| `sessionId` | 这次连接的 ID。每次连接新的数据来源，都会得到一个新的 ID；状态为 `idle` 时为 `null`。 |
| `characterGeneration` | 角色的代数，见下文。 |
| `clock` | 时钟的当前状态，其中的 `generation` 是时钟的代数，见下文。 |
| `login`、`character` | 玩家是否已经登录，以及当前角色的 actor ID 和 content ID。 |

完整的字段列表见[数据类型](../reference/data.md)。

## 数据的出处

除了会话本身，插件通过查询和订阅得到的数据都是 `Sample`。数据本身在 `value` 中，`meta` 则说明了这份数据从哪里来：

| `meta` 的字段 | 内容 |
| --- | --- |
| `sessionId` | 数据属于哪一次会话。 |
| `characterGeneration` | 数据属于这次会话中的第几个角色。 |
| `clockGeneration` | 数据属于时钟的第几代。 |
| `source` | `live` 表示来自游戏，`replay` 表示来自回放。 |
| `observedAt` | 观测到这份数据的时间。 |
| `timeBase` | `observedAt` 使用的时间基准。连接游戏时为 `host-monotonic-unix`，播放回放时为 `packet-unix`。 |

`sessionId`、`characterGeneration` 和 `clockGeneration` 这三个值合在一起，确定了数据属于哪一段连续的游戏过程。只有这三个值都相同时，两份数据才能放在一起比较或者计算。例如，比较两份数据的 `observedAt` 之前，请先确认它们的这三个值相同。

## 什么时候数据会过期

有三种变化会让之前的数据过期。

**会话变化。** 透镜草连接了另一个游戏进程、开始播放另一段回放，或者断开了连接时，`sessionId` 就会变化。断开连接以后，会话回到 `idle`，`sessionId` 变为 `null`。

**角色变化。** 在同一次会话中，以下情况会让 `characterGeneration` 增加：

- 玩家退出到角色选择界面；
- 玩家重新登录，即使登录的是同一个角色；
- 玩家换了一个角色；
- 玩家的 actor ID 发生了变化。

如果透镜草只是暂时读不到角色的信息，之后又读到了同一个角色，角色的代数不会变化。

**时钟重置。** 播放回放时，如果录制文件中的时间跳回了较早的时刻，透镜草会重置时钟，时钟的代数随之增加，详见下文的[时钟重置](#时钟重置)。

这三种变化发生时，透镜草会结束一部分订阅和等待中的操作，让插件知道之前的数据已经不再有效：

| 变化 | 事件的订阅 | 原始数据包的订阅 | 游戏状态的订阅 | 等待中的 `clock.sleep` |
| --- | --- | --- | --- | --- |
| 会话变化 | 结束，错误码为 `stale_session` | 结束，错误码为 `stale_session` | 结束，错误码为 `stale_session` | 失败，错误码为 `stale_session` |
| 角色变化 | 结束，错误码为 `stale_session` | 结束，错误码为 `stale_session` | 结束，错误码为 `stale_session` | 不受影响 |
| 时钟重置 | 结束，错误码为 `source_incomplete` | 继续，之后的数据带有新的 `clockGeneration` | 结束，错误码为 `stale_session` | 失败，错误码为 `clock_reset` |

时钟重置时，透镜草会重新开始解析回放中的数据包，所以事件的订阅以 `source_incomplete` 结束。有序观测在这些情况下的表现略有不同，详见[有序观测](./observations.md)。

另外，在没有连接游戏的时候，只有会话的订阅可以建立。读取游戏状态、建立事件订阅或者游戏状态的订阅，都会失败，错误码为 `unavailable`。所以，这类订阅需要在会话开始以后再建立，在会话变化以后重新建立。

把这些规则合在一起，就得到了一个通用的结构：

1. 在 `activate` 中订阅会话。
2. 每当 `sessionId`、`characterGeneration` 或 `clock.generation` 发生变化，就取消之前的订阅，清空插件保存的状态。
3. 如果新的会话不是 `idle`，再建立新的订阅。

[读取会话与游戏状态](./game-state.md)已经介绍过这个结构的基本写法。下一节用一个完整的例子，说明为什么每一步都是必要的。

## 例子：按会话统计

我们来写一个统计“本次会话中有多少角色倒下”的插件。它需要 `session.read` 和 `events.read` 权限，统计结果通过 `context.views` 发布给页面。

### 第一版

最直接的写法是在 `activate` 中订阅 `actorDied` 事件，每收到一个事件就把计数加一：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

// 第一版：有问题
export async function activate(context: PluginContext) {
  let deaths = 0
  const subscription = context.events.subscribe('actorDied', (batch) => {
    deaths += batch.items.length
    context.views.set('deaths', deaths)
  })
  await subscription.ready
}
```

在开发时，如果游戏正好在运行，这段代码看起来能够正常工作。但它有几个问题：

- 如果用户先启动透镜草、后启动游戏，订阅会失败，`await subscription.ready` 会抛出错误，插件也就启动失败了。
- 用户换一个角色登录以后，订阅会以 `stale_session` 结束，插件就再也收不到新的事件了。
- 即使订阅一直有效，计数也会把上一个会话的数字累加到下一个会话中。

### 跟随会话

解决的办法是以会话的订阅为准：每当会话、角色或者时钟发生变化，就清空计数，取消旧的事件订阅，并在新的会话中重新订阅。我们把 `sessionId`、`characterGeneration` 和 `clock.generation` 拼成一个 key，key 变化了，就说明需要重新开始：

```ts
import type { PluginContext, Subscription } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  let key: string | null = null
  let deaths = 0
  let events: Subscription | null = null

  const publish = () => context.views.set('deaths', { counting: key !== null, deaths })

  function subscribeEvents(current: string) {
    const subscription = context.events.subscribe('actorDied', (batch) => {
      for (const { meta } of batch.items) {
        // 只统计属于当前这段游戏过程的数据
        if (`${meta.sessionId}/${meta.characterGeneration}/${meta.clockGeneration}` !== current) continue
        deaths++
      }
      publish()
    })
    subscription.ready.catch((error) => context.log.warn('无法订阅事件', { error: String(error) }))
    return subscription
  }

  const session = context.session.subscribe((batch) => {
    for (const snapshot of batch.items) {
      const next =
        snapshot.state === 'idle' || snapshot.sessionId === null
          ? null
          : `${snapshot.sessionId}/${snapshot.characterGeneration}/${snapshot.clock.generation}`
      if (next === key) continue
      // 会话、角色或时钟变了：清空统计，换一个新的订阅
      key = next
      deaths = 0
      events?.dispose()
      events = next === null ? null : subscribeEvents(next)
      publish()
    }
  })
  await session.ready
}
```

这一版有几处值得注意：

- `activate` 只等待会话的订阅。会话的订阅在没有连接游戏时也能建立，所以插件总能顺利启动。
- 事件订阅在会话开始以后才建立。会话回到 `idle` 时，插件取消订阅，并且不再建立新的订阅。
- key 中包含了时钟的代数。时钟重置时，事件订阅会结束，之前的统计也不再对应回放中的时间，所以插件同样清空计数、重新订阅。
- 事件订阅失败时，插件只是在日志中留下一条记录，不会让整个插件出错。你也可以在页面上显示“统计暂不可用”。
- 回调中再次检查了每个事件的 `meta`。不同订阅之间的先后顺序是不确定的，旧订阅中还没有处理的数据，可能在新的会话快照之后才送达，检查 `meta` 可以把它们排除在外。

页面收到的 `counting` 为 `false` 时，表示当前没有连接游戏，页面可以把计数显示为“未连接”，以免用户误以为计数为 0。

::: tip
播放回放时，时钟一直在走，所以会话快照中的 `clock` 也一直在变化，插件会频繁地收到新的快照。请像上面的例子一样，只比较 `sessionId`、`characterGeneration` 和 `clock.generation`，不要把每一份新的快照都当作会话发生了变化。
:::

### 订阅因为其他原因结束

即使会话没有变化，已经建立的事件订阅也可能结束，例如数据来源出现了缺口，或者透镜草重新启动了数据包的解析，这时错误码为 `source_incomplete`。会话的 key 没有变化，上一版的插件就不会重新订阅，统计会停在那里。

所以，我们为已经建立的订阅加上一段处理：如果它在会话没有变化的情况下结束了，就重新订阅。只需要修改 `subscribeEvents`：

```ts
function subscribeEvents(current: string): Subscription {
  let established = false
  const subscription = context.events.subscribe('actorDied', (batch) => {
    for (const { meta } of batch.items) {
      if (`${meta.sessionId}/${meta.characterGeneration}/${meta.clockGeneration}` !== current) continue
      deaths++
    }
    publish()
  })
  subscription.ready.then(
    () => {
      established = true
    },
    (error) => context.log.warn('无法订阅事件', { error: String(error) }),
  )
  void subscription.closed.then((result) => {
    // 插件正在停止、插件自己取消的订阅，或者已经换成了新订阅的旧订阅，不需要处理
    if (context.signal.aborted || events !== subscription || key !== current) return
    if (!established || result.reason === 'stale_session') return
    // 会话没有变化，订阅却结束了：重新订阅，缺口期间的数据无法补回
    context.log.info('事件订阅已结束，重新订阅', { reason: result.reason })
    events = subscribeEvents(current)
  })
  return subscription
}
```

这里有两个判断：

- 如果订阅从来没有建立成功，就不再重试，以免在一个无法提供事件的环境中反复失败。
- 如果订阅以 `stale_session` 结束，说明会话或角色已经变了，新的会话快照很快就会到达，由会话的回调负责重新订阅。

缺口期间发生的事件无法补回。如果你的插件需要完整的数据，请在页面上如实地显示统计不完整。订阅结束的各种原因见[订阅与批次](./subscriptions.md)。

## 时钟

插件经常需要处理与时间有关的事情，例如“读条开始 10 秒后提醒”。在透镜草中，请使用 `context.clock` 计算时间和安排等待，不要使用 `Date.now()` 和全局的 `setTimeout`。原因在于回放：

- 用户可以暂停回放，也可以在“回放速度”中加快或减慢播放的速度。`context.clock` 会随回放暂停，也会随回放的速度加快或减慢；`Date.now()` 和全局的 `setTimeout` 只按现实中的时间计算。
- 回放中的时间是录制时的时间。在 `context.clock` 中，回放里的 10 秒就是 10 秒，与回放的速度无关。

连接游戏时，`context.clock` 使用透镜草自己的时钟，它和现实中的时间一致。所以，只要插件始终使用 `context.clock`，同一段代码在游戏中和在回放中都能得到正确的结果。

### 时钟重置

回放中的时间来自录制文件中每条记录的时间戳，通常一直向前。如果录制文件中的时间跳回了较早的时刻，并且跳回的幅度超过了 `context.limits` 中 `clock.replayBackwardResetMs` 的值（默认为 1 秒），透镜草就会**重置时钟**：时钟的代数 `generation` 增加，回放中的时间从跳回的位置重新开始。幅度不超过这个值的跳回不会重置时钟，时钟保持原来的时间继续走。

时钟重置只由录制文件中的时间决定。用户重新开始播放一段回放时，透镜草会开始一个新的会话，`sessionId` 随之变化，这属于会话变化。

`context.clock` 提供以下方法：

| 方法 | 作用 |
| --- | --- |
| `now()` | 返回当前的时间，单位为毫秒。没有时钟时返回 `null`，例如会话为 `idle`，或者回放还没有送出第一条记录的时候。 |
| `state()` | 返回时钟的完整状态：当前的时间 `now`、时间基准 `base`、时钟的代数 `generation`、来源 `source`（`live`、`replay` 或 `null`），以及是否处于暂停 `paused`。 |
| `sleep(ms)` | 等待指定的时长，返回一个 Promise。 |
| `setTimeout(callback, ms)` | 在指定的时长以后调用 `callback`，返回一个取消函数。 |

`now()` 返回的时间可以直接交给 `Date` 显示：

```ts
function describeClock(context: PluginContext) {
  const state = context.clock.state()
  if (state.now === null) return '没有时钟'
  return `${state.source} ${state.paused ? '已暂停' : '运行中'} ${new Date(state.now).toLocaleTimeString()}`
}
```

### 等待会被中断

使用 `clock.sleep` 时，请准备好处理它失败的情况：

- 会话变化时，所有等待中的 `sleep` 都会失败，错误码为 `stale_session`。
- 时钟重置时，所有等待中的 `sleep` 都会失败，错误码为 `clock_reset`。
- 没有时钟的时候调用 `sleep`，会立即失败，错误码为 `unavailable`。

这几种情况都表示这次等待已经没有意义了，通常直接放弃即可：

```ts
import { PluginError, type PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function remind(context: PluginContext) {
  try {
    await context.clock.sleep(10_000)
    await context.tts.say('十秒到了')
  } catch (error) {
    // 会话变了、时钟重置了，或者现在还没有时钟：这次提醒不再有意义
    if (error instanceof PluginError && ['stale_session', 'clock_reset', 'unavailable'].includes(error.code)) return
    throw error
  }
}
```

`clock.setTimeout` 是基于 `sleep` 的简便写法。在上面这些情况下，它的回调不会被调用，也不会报告错误。如果需要在时间到达之前取消，调用它返回的取消函数即可：

```ts
const cancel = context.clock.setTimeout(() => {
  context.views.set('phase', 'next')
}, 10_000)

// 不再需要时
cancel()
```

播放回放时，透镜草会让计时器和数据保持录制时的先后顺序：如果一个计时器的到期时间早于某条记录，它会在这条记录送达插件之前触发。所以，即使用户把回放调到很快的速度，插件看到的顺序也和实际发生时一样。

::: tip
页面中的动画、界面上的倒计时刷新这类只与显示有关的定时任务，仍然可以使用浏览器的 `setTimeout` 和 `requestAnimationFrame`。只有与游戏中的时间有关的计算，才需要使用 `context.clock`。
:::

## `stale_session` 错误

查询类的方法也会受到会话变化的影响。例如，调用 `context.game.getPlayer` 时，如果在透镜草返回结果之前会话或角色发生了变化，这次调用就会失败，错误码为 `stale_session`。这表示结果已经过期，直接丢弃即可：

```ts
import { PluginError, type PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function readPlayer(context: PluginContext) {
  try {
    return await context.game.getPlayer({ fields: ['name'] })
  } catch (error) {
    if (error instanceof PluginError && error.code === 'stale_session') return null
    throw error
  }
}
```

读取游戏数据时也有类似的情况：如果调用期间用户切换了游戏数据，`context.data` 的方法会失败，错误码同样为 `stale_session`，详见[游戏数据](./game-data.md)。

## 常见错误

- **在 `activate` 中直接订阅事件或游戏状态，并等待 `ready`。** 没有连接游戏时，这样的订阅会失败，插件也会启动失败。请像本章的例子一样，先订阅会话，在会话开始以后再订阅其他数据。
- **只在启动时订阅一次。** 会话、角色或时钟变化时，事件订阅和游戏状态的订阅都会结束，插件需要重新订阅。
- **把不同会话的数据放在一起计算。** 统计、计时这类状态，需要在会话、角色或时钟变化时清空。
- **使用 `Date.now()` 计算游戏中的时间。** 在回放中，这样算出的时间会随回放的暂停和速度而出错。
- **把替身 ID 当作玩家的长期身份。** 没有 `identity.read` 权限时，插件看到的玩家 ID 只在当前会话中有效，详见[权限](./permissions.md)。

## 小结

- 会话是透镜草与一个游戏进程或者一段回放之间的连接，没有连接时为 `idle`。
- 每份数据的 `meta` 都带有 `sessionId`、`characterGeneration` 和 `clockGeneration`，三者都相同的数据才属于同一段游戏过程。
- 会话变化、角色变化和时钟重置时，之前的数据就过期了。插件应当以会话的订阅为准，在这些时刻清空状态并重新订阅。
- 与游戏中的时间有关的计算，请使用 `context.clock`，并处理 `stale_session` 和 `clock_reset`。
