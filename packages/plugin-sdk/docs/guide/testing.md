# 单元测试

插件的后台中往往有不少值得仔细检查的逻辑，例如统计战斗的次数、根据会话的变化重新订阅，或者处理页面发来的命令。每次修改以后都在透镜草中手动检查一遍，既费时间，也很难覆盖所有的情况，例如游戏还没有启动、或者用户中途更换了角色。

单元测试可以自动地检查这些逻辑。但后台的每一步都要通过 `context` 完成，而 `context` 原本只有透镜草才能提供。为此，SDK 提供了 `createTestContext`，它可以创建一个不依赖透镜草的 `context`：后台调用的每个方法返回什么、订阅会收到哪些数据，都由测试代码决定。

本章用 [Vitest](https://vitest.dev/) 为一个小插件的后台编写单元测试。透镜草官方插件的仓库也使用 Vitest；如果你更习惯其他测试框架，本章介绍的用法同样适用。

## 准备

在插件的项目中安装 Vitest，并在 `package.json` 中添加一个运行测试的脚本：

```sh
npm install --save-dev vitest
npm pkg set scripts.test="vitest run"
```

Vitest 会找到项目中所有以 `.test.ts` 结尾的文件并运行它们。我们把测试放在后台源码的旁边：

```text
my-plugin/
├─ plugin.json
└─ src/
   ├─ worker.ts        后台
   └─ worker.test.ts   后台的测试
```

测试在 Node.js 中运行，不需要启动透镜草，所以它只能测试后台的逻辑，不能测试页面。

## 要测试的后台

我们要测试的插件统计玩家进入战斗的次数，并把它发布给页面；页面可以发送 `reset` 命令把次数清零。订阅玩家状态的方式与[读取会话与游戏状态](./game-state.md#游戏状态只在会话中存在)中介绍的相同：先订阅会话，在 `startSession` 中为每个会话订阅玩家状态，`keep` 的写法也与那里一样。

```ts
// src/worker.ts
import type { PluginContext, SessionSnapshot, Subscription } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  let key: string | null = null
  let subscriptions: Subscription[] = []
  let inCombat: boolean | null = null
  let combats = 0

  const show = () => context.views.set('combat', { inCombat, combats })

  function startSession(session: SessionSnapshot) {
    keep(() =>
      context.game.subscribe(
        'player',
        (batch) => {
          for (const sample of batch.items) {
            const field = sample.value.inCombat
            const next = field?.state === 'ok' ? field.value : null
            // 从“未在战斗”或“未知”变为“战斗中”时，记为一场新的战斗
            if (next === true && inCombat !== true) combats++
            inCombat = next
          }
          show()
        },
        { fields: ['inCombat'] },
      ),
    )
  }

  function stopSession() {
    for (const subscription of subscriptions) subscription.dispose()
    subscriptions = []
    inCombat = null
    show()
  }

  function keep(open: () => Subscription) {
    const current = key
    const subscription = open()
    subscriptions.push(subscription)
    let established = false
    void subscription.ready.then(
      () => {
        established = true
      },
      () => {},
    )
    void subscription.closed.then(({ reason }) => {
      if (context.signal.aborted || key !== current || !subscriptions.includes(subscription)) return
      subscriptions = subscriptions.filter((item) => item !== subscription)
      if (established) keep(open)
      else context.log.warn('订阅失败', { reason })
    })
  }

  const sessions = context.session.subscribe((batch) => {
    for (const session of batch.items) {
      const next = `${session.sessionId}:${session.characterGeneration}:${session.clock.generation}`
      if (next === key) continue
      key = next
      stopSession()
      if (session.state !== 'idle') startSession(session)
    }
  })
  await sessions.ready

  await context.views.onCommand('reset', async () => {
    combats = 0
    show()
    await context.views.flush()
    return combats
  })

  await context.ui.registerFeature({ id: 'main', name: '战斗次数', entry: 'main.html' })
}
```

我们希望测试以下几件事：

- 启动时注册了页面；
- 玩家每次进入战斗，次数加一；
- 没有会话时，插件不订阅玩家状态；
- 页面发来 `reset` 命令时，次数清零。

## 创建测试用的 `context`

`createTestContext` 从 `@ffcafe/mojito-plugin-sdk/testing` 导入，它接受三个参数：

```ts
createTestContext(hello, limits, methods)
```

### `hello`：插件的身份和环境

`hello` 描述了这次“激活”的基本情况，也就是透镜草启动插件时告诉插件的那些信息：

```ts
// src/worker.test.ts
import { limitNames, limitsSnapshot } from '@ffcafe/mojito-plugin-sdk'
import { createTestContext } from '@ffcafe/mojito-plugin-sdk/testing'
import { describe, expect, it } from 'vitest'
import { activate } from './worker.js'

const hello: Parameters<typeof createTestContext>[0] = {
  apiVersion: '1.0.0',
  identity: {
    id: 'example.combat-counter',
    version: '0.1.0',
    activationId: 'test-activation',
    mode: 'worker',
    environment: 'development',
  },
  capabilities: {
    'session.read': { state: 'available' },
    'game.read': { state: 'available' },
    'ui.register': { state: 'available' },
  },
  clock: { now: null, base: null, source: null, generation: 0, paused: false },
}
```

- `apiVersion` 是透镜草的 Plugin API 版本。
- `identity` 就是后台中的 `context.identity`。
- `capabilities` 是每项权限的状态，后台调用 `context.capabilities.get()` 时得到的就是它。如果要测试用户拒绝了某项敏感权限时插件的表现，可以把它的状态设为 `{ state: 'denied' }`。
- `clock` 是时钟的初始状态，`context.clock.now()` 和 `context.clock.state()` 从它开始计算。这里表示还没有时钟。

`hello` 的类型没有从 SDK 的入口中单独导出，所以这里用 `Parameters<typeof createTestContext>[0]` 得到它，编辑器就能检查每个字段。

### `limits`：各项限制

`limits` 是后台中的 `context.limits`。用 `limitsSnapshot` 创建它，并为 `limitNames` 中的每一项限制提供一个值：

```ts
const limits = limitsSnapshot({
  schemaVersion: 1,
  revision: 'test',
  values: Object.fromEntries(limitNames.map((name) => [name, 1000])),
})
```

这里把所有的限制都设为 1000。如果后台会读取某项限制，例如根据 `game.watchMinMs` 决定订阅的间隔，请为它设置一个合理的值。

### `methods`：后台调用的方法

后台通过 `context` 调用的每个方法，都会变成一个发给透镜草的请求。`methods` 为这些请求提供处理函数，处理函数的返回值就是后台得到的结果：

```ts
function setup() {
  return createTestContext(hello, limits, {
    'ui.registerFeature': () => 'feature-1',
    'views.onCommand': () => 'command-1',
    'views.set': () => null,
  })
}
```

请求的名称大多与 `context` 上的方法一一对应，例如 `context.session.get()` 对应 `session.get`，`context.config.get()` 对应 `config.get`，`context.views.set()` 对应 `views.set`。注册页面、注册命令和提供服务这几类方法，透镜草会返回一个注册的 ID，SDK 用它生成取消函数，所以处理函数返回任意一个字符串即可。每个方法对应的请求名称和参数，可以在 SDK 的 [client.ts](https://github.com/thewakingsands/mojito-plugins/blob/main/packages/plugin-sdk/src/client.ts) 中查到。

没有处理函数的请求会失败，错误码为 `unavailable`。这正好可以用来测试插件在功能不可用时的表现。处理函数也可以抛出 `PluginError`，模拟其他的错误。

`createTestContext` 返回一个对象，其中包括：

| 属性 | 用途 |
| --- | --- |
| `context` | 传给 `activate` 的 `context`。 |
| `requests` | 后台发出的所有请求，每一项包含请求名称 `method` 和参数 `params`。 |
| `publish(topic, items, options)` | 向后台的订阅发送一批数据。 |
| `call(method, params, signal)` | 模拟透镜草发给后台的请求，例如页面发来的命令。 |
| `close()` | 结束这次激活。 |

## 第一个测试：检查请求

先测试最简单的一件事：启动时注册了页面。运行 `activate`，然后检查 `requests` 中有没有对应的请求：

```ts
describe('战斗次数', () => {
  it('启动时注册页面', async () => {
    const test = setup()
    await activate(test.context)

    expect(test.requests).toContainEqual({
      method: 'ui.registerFeature',
      params: { id: 'main', name: '战斗次数', entry: 'main.html' },
    })
    test.close()
  })
})
```

`requests` 中记录了后台发出的每一个请求，包括 `context.log` 写入日志的 `log.write` 请求。所以，检查请求时，通常先按 `method` 筛选，或者像这里一样用 `toContainEqual` 只检查其中的一项。

每个测试结束时，请调用 `close()`。它会结束这次激活，后台的 `context.signal` 随之中止，所有订阅也会结束。

## 向订阅发送数据

插件的大部分逻辑由订阅的数据驱动。`publish` 可以模拟透镜草向订阅发送一批数据。

`publish` 的第一个参数是订阅的种类，它与后台使用的方法对应：

| 后台使用的方法 | `topic` |
| --- | --- |
| `context.session.subscribe` | `session` |
| `context.game.subscribe` | `game` |
| `context.events.subscribe` | `events` |
| `context.packets.subscribe` | `packets` |
| `context.memory.watch` | `memory` |
| `context.observations.subscribe` | `observations` |
| `context.services.subscribe` | `services` |

第二个参数是这一批数据的 `items`，第三个参数是可选的设置：

- `initial`：这一批数据是否是订阅建立后的第一批。
- `gapBefore`：模拟数据来源在这一批之前出现了缺口，见[订阅与批次](./subscriptions.md)。
- `match`：只发送给符合条件的订阅。它会收到每个订阅的参数，例如 `game.subscribe` 的参数中有 `topic`，用 `match: (params) => (params as { topic: string }).topic === 'player'` 就能只发送给玩家状态的订阅。不设置时，同一种类的所有订阅都会收到这批数据。

测试数据需要构造得与透镜草发来的数据一样。我们写两个小函数，分别创建一份会话快照和一份玩家状态：

```ts
// 一份会话快照
function session(state: 'idle' | 'live') {
  return {
    state,
    sessionId: state === 'idle' ? null : 'session-1',
    characterGeneration: 1,
    process: null,
    build: null,
    opcodeVersion: null,
    region: null,
    login: 'unknown',
    character: null,
    uiLanguage: 'zh',
    dataLanguage: null,
    capabilities: {},
    clock: { now: null, base: null, source: null, generation: 0, paused: false },
  }
}

// 一份只包含 inCombat 字段的玩家状态
function player(inCombat: boolean) {
  return {
    meta: {
      sessionId: 'session-1',
      characterGeneration: 1,
      source: 'live',
      observedAt: 0,
      timeBase: 'host-monotonic-unix',
      clockGeneration: 0,
      sampleStartedAt: null,
      sampleEndedAt: null,
    },
    value: {
      inCombat: { state: 'ok', value: inCombat, observedAt: 0, timeBase: 'host-monotonic-unix', from: 'memory' },
    },
  }
}
```

### 等待回调处理完数据

`publish` 只负责把数据送出去，后台的回调是异步运行的。而且，后台的回调处理完一批数据以后，SDK 才会确认这一批数据；在确认之前，测试不能向同一个订阅发送下一批，否则 `publish` 会抛出错误。所以，每次 `publish` 之后，都要等后台处理完这一批数据：

```ts
// 等待回调处理完这一批数据
const settle = () => new Promise((resolve) => setTimeout(resolve, 0))
```

### 测试次数的统计

现在可以测试统计的逻辑了。后台先要收到一份 `live` 的会话，才会订阅玩家状态，所以测试也按照这个顺序发送数据：

```ts
it('每次进入战斗时加一', async () => {
  const test = setup()
  await activate(test.context)

  test.publish('session', [session('live')], { initial: true })
  await settle()
  test.publish('game', [player(true)], { initial: true })
  await settle()
  test.publish('game', [player(false), player(true)])
  await settle()
  await test.context.views.flush()

  const sets = test.requests.filter((request) => request.method === 'views.set')
  expect(sets.at(-1)?.params).toEqual({ channel: 'combat', payload: { inCombat: true, combats: 2 } })
  test.close()
})
```

玩家先进入战斗，然后离开战斗、再次进入战斗，所以次数应当是 2。

`context.views.set` 不会立即发出请求，SDK 最多每 200 毫秒发送一次（见[页面与后台通信](./views.md)）。所以，检查之前，测试先调用 `test.context.views.flush()`，把还没有发送的值立即发送出去。测试可以像这样直接调用 `context` 上的方法。

### 测试没有会话的情况

用同样的方法，可以测试没有会话时插件的表现。会话为 `idle` 时，后台不应该订阅玩家状态，所以即使测试发送了玩家状态，也不会有任何订阅收到它，页面收到的次数仍然是 0：

```ts
it('没有会话时不订阅玩家状态', async () => {
  const test = setup()
  await activate(test.context)

  test.publish('session', [session('idle')], { initial: true })
  await settle()
  test.publish('game', [player(true)], { initial: true })
  await settle()
  await test.context.views.flush()

  const sets = test.requests.filter((request) => request.method === 'views.set')
  expect(sets.at(-1)?.params).toEqual({ channel: 'combat', payload: { inCombat: null, combats: 0 } })
  test.close()
})
```

## 模拟透镜草发来的请求

有些请求的方向是反过来的：由透镜草发给插件，例如页面调用了后台的命令。`call(method, params)` 可以模拟这样的请求，它返回后台处理函数的结果：

```ts
it('页面发来 reset 命令时清零', async () => {
  const test = setup()
  await activate(test.context)
  test.publish('session', [session('live')], { initial: true })
  await settle()
  test.publish('game', [player(true)], { initial: true })
  await settle()

  const view = { viewId: 'view-1', kind: 'feature', definitionId: 'main', instanceId: null, placement: 'sidebar' }
  const result = await test.call('views.command', { channel: 'reset', payload: null, view })

  expect(result).toBe(0)
  test.close()
})
```

页面调用 `view.command(channel, value)` 时，后台收到的就是一个 `views.command` 请求，其中 `channel` 是命令的名称，`payload` 是页面传来的值，`view` 是发出命令的页面的身份。

透镜草发给插件的请求还有以下几种：

| `method` | 何时发生 | `params` |
| --- | --- | --- |
| `views.command` | 页面调用后台用 `views.onCommand` 注册的命令。 | `{ channel, payload, view }` |
| `services.call` | 其他插件调用这个插件用 `services.provide` 提供的服务。 | `{ name, consumerId, method, payload }`，其中 `name` 是服务在插件内部的名称。 |
| `tts.synthesize` | 透镜草请插件用 `tts.provide` 提供的声音合成语音。 | `{ voice, text }` |

如果后台的处理函数抛出了错误，`call` 返回的 Promise 会以同样的错误码失败。`call` 的第三个参数是一个可选的 `AbortSignal`，中止它，就能模拟透镜草取消这个请求，后台处理函数收到的 `signal` 也会随之中止。

## 运行测试

把以上内容放在 `src/worker.test.ts` 中，然后运行：

```sh
npm test
```

全部通过时，Vitest 会输出类似下面的结果：

```text
 Test Files  1 passed (1)
      Tests  4 passed (4)
```

## 测试中的 `context` 能做什么、不能做什么

`createTestContext` 中的 SDK 部分与真实运行时完全相同：订阅的建立、批次的确认、`views.set` 的合并发送、取消函数，都使用同一套代码。不同的是另一端，透镜草的部分全部由测试提供，所以：

- 它不检查权限。后台调用了 manifest 中没有声明的方法，测试也不会失败，只要测试为它提供了处理函数。
- 它不检查参数。参数是否符合透镜草的要求，需要在开发者工具中运行插件时确认。
- 它不会自动产生数据。没有会话、游戏没有运行这些情况，都需要测试自己模拟，例如不发送数据，或者让处理函数抛出 `unavailable` 错误。

所以，单元测试适合检查插件自己的逻辑；插件与透镜草之间的配合，仍然需要在开发者工具中实际运行来确认，见[开发与调试](./debugging.md)。

::: tip 测试也能发现停止时的问题
`close()` 会像插件停止时一样结束所有的订阅。如果后台在订阅结束时还要调用 `context` 的方法，例如上面的 `views.set`，而没有先检查 `context.signal.aborted`，调用就会失败，Vitest 会报告一个未处理的错误。这正是真实的插件在停止时会遇到的问题。
:::

## 小结

- `createTestContext(hello, limits, methods)` 创建一个不依赖透镜草的 `context`，`methods` 决定后台的每个请求得到什么结果。
- `requests` 记录了后台发出的请求，可以用来检查后台做了什么。
- `publish` 向订阅发送数据。每次发送之后，请等后台处理完再继续。
- `call` 模拟透镜草发给插件的请求，例如页面发来的命令。
- 测试中的 `context` 不检查权限和参数，插件与透镜草之间的配合仍然需要在开发者工具中确认。
