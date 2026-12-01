# 激活与清理

插件的后台从 `activate` 函数开始运行。本章介绍透镜草在什么时候启动和停止插件，`activate` 中应该做什么，以及插件停止时怎样保存数据。

## 插件什么时候运行

在以下情况下，透镜草会启动插件：

- 用户启动透镜草时，所有已启用的插件都会启动。插件会逐个启动；如果一个插件必须使用另一个插件提供的服务，透镜草会先启动提供服务的插件。
- 用户安装、启用或更新插件以后。
- 开发插件时，你在开发者工具中点击“启动”。

在以下情况下，透镜草会停止插件：

- 用户停用或卸载插件。
- 插件更新时，旧版本会先停止，然后新版本启动。
- 用户退出透镜草。
- 开发插件时，你在开发者工具中点击“停止”。

插件从启动到停止的这段时间，称为一次**激活**。每次启动都是一次新的激活，上一次激活中的变量、订阅和注册都不会保留下来。如果有需要在下次启动时继续使用的数据，请保存到[配置或存储](./storage.md)中。

::: tip
用户拒绝或撤回某项敏感权限时，插件会继续运行，只是这项权限对应的功能变得不可用。详见[权限](./permissions.md)。
:::

## `activate` 函数

后台的入口文件需要导出一个名为 `activate` 的函数。透镜草加载入口文件以后，会调用它，并传入这次激活的 `context`：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  context.log.info('插件已启动', { version: context.identity.version })
}
```

`activate` 可以是普通函数，也可以是 `async` 函数。透镜草会等它执行完成（如果是 `async` 函数，就等它返回的 Promise 完成），然后把插件的状态从“启动中”改为“运行中”。

如果 `activate` 抛出了错误，或者入口文件没有导出 `activate`，插件的状态会变为“启动失败”。在开发者工具中，你可以在插件的详情中看到失败的原因，并在“插件日志”中看到错误的内容和调用堆栈。

### 在 `activate` 中做什么

`activate` 是插件做准备工作的地方。通常，你会在这里：

- 读取之前保存的配置；
- 订阅会话，以便在连接上游戏以后读取游戏数据；
- 注册页面、悬浮窗和页面可以调用的命令；
- 注册插件提供给其他插件的服务。

这些操作大多返回 Promise。请用 `await` 等待它们完成，这样如果某一步失败了，错误会让 `activate` 失败，你就能立即在开发者工具中看到原因：

```ts
export async function activate(context: PluginContext) {
  const settings = (await context.config.get('settings')) ?? { showNames: true }

  const subscription = context.session.subscribe((batch) => {
    // 连接游戏、断开游戏或更换角色时，在这里开始或停止读取游戏数据
  })
  await subscription.ready

  await context.ui.registerFeature({ id: 'main', name: '小队', entry: 'main.html' })
}
```

::: warning 不要在 `activate` 中等待游戏
在 `activate` 完成之前，插件一直处于“启动中”的状态。透镜草启动时会逐个启动插件，所以排在它后面的插件也要一直等待。所以，请不要在 `activate` 中等待某件可能很久才会发生的事情，例如等待游戏启动，或者等待玩家进入某个区域。正确的做法是订阅相应的数据，在回调中处理它，然后让 `activate` 尽快返回。

同样，也请不要在 `activate` 中等待游戏数据的订阅建立。没有连接游戏时，这类订阅会失败，`await subscription.ready` 会抛出错误，插件也就启动失败了。读取游戏数据的正确方式见[读取会话与游戏状态](./game-state.md)。
:::

## `context` 对象

`context` 是插件使用透镜草功能的唯一入口。它按功能分为多个服务，例如：

- `context.session` 和 `context.game` 用于读取会话和游戏的状态；
- `context.events` 用于订阅游戏事件；
- `context.ui` 和 `context.views` 用于注册页面，并与页面通信；
- `context.config` 和 `context.storage` 用于保存数据；
- `context.log` 用于写入日志。

后面的章节会逐一介绍这些服务，完整的列表见[服务 API](../reference/context.md)。

除了各项服务，`context` 上还有几个描述这次激活本身的属性：

| 属性 | 内容 |
| --- | --- |
| `context.identity` | 插件的 ID 和版本，这次激活的 ID，后台的类型（`worker` 或 `native`），以及运行环境。在开发者工具中运行时，运行环境为 `development`；正式安装时为 `production`。 |
| `context.limits` | 这次激活的各项限制，例如单次传输的最大数据量。它是只读的。 |
| `context.signal` | 一个 `AbortSignal`，在这次激活结束时中止。 |

`context` 只在这次激活中有效。激活结束以后，再通过它调用任何方法都会失败。所以，请不要把 `context` 保存到激活之外的地方，例如模块顶层的变量中，期待在下次启动时继续使用它。

## 清理

插件停止时，透镜草会先停止向插件发送新的数据，然后调用插件的**清理函数**。清理函数是 `activate` 的返回值：

```ts
export async function activate(context: PluginContext) {
  let replays = 0
  let last: string | null = null
  const subscription = context.session.subscribe((batch) => {
    for (const session of batch.items) {
      // 统计这次运行期间播放过几段回放
      if (session.state === 'replay' && session.sessionId !== last) replays++
      last = session.sessionId
    }
  })
  await subscription.ready

  return async () => {
    // 插件停止时，保存这次统计的结果
    await context.storage.write('replays.json', new TextEncoder().encode(JSON.stringify({ replays })))
  }
}
```

`activate` 可以返回一个清理函数，也可以什么都不返回。如果返回了函数以外的值，透镜草会认为插件启动失败。

在清理函数运行期间：

- 插件仍然可以调用 `context.config`、`context.storage` 等方法，把还没有保存的数据写下来；
- 插件不能再建立新的订阅，这样做会失败，错误码为 `plugin_stopped`；
- 透镜草最多等待清理函数 10 秒。超过 10 秒，透镜草会强制结束插件。

清理函数返回以后，透镜草会结束插件的运行环境，并自动取消这次激活中所有的订阅、页面、命令和服务。所以，你不需要在清理函数中逐一取消它们，只需要处理透镜草无法替你完成的事情，例如保存数据，或者关闭通过 `context.host.openWriteFile` 打开的文件。

::: warning 不要只在清理时保存数据
如果插件崩溃，或者透镜草被强制关闭，清理函数就不会运行。所以，重要的数据请在它发生变化时就保存，不要等到插件停止时才保存。
:::

### 在激活期间取消注册

注册页面、注册命令时，你会得到一个取消函数；订阅数据时，你会得到一个带有 `dispose()` 方法的订阅对象。插件停止时，透镜草会自动取消它们，所以这些返回值主要用于在**插件运行期间**取消某项注册。例如，用户在设置中关闭了某个功能，插件就可以取消这个功能对应的页面：

```ts
import type { Disposer, PluginContext } from '@ffcafe/mojito-plugin-sdk'

let removePage: Disposer | null = null

async function setPageVisible(context: PluginContext, visible: boolean) {
  if (visible && !removePage) {
    removePage = await context.ui.registerFeature({ id: 'timeline', name: '时间轴', entry: 'timeline.html' })
  } else if (!visible && removePage) {
    await removePage()
    removePage = null
  }
}
```

### 使用 `context.signal`

有些操作需要随插件的停止而取消，例如插件自己用 `setInterval` 安排的定时任务，或者一个耗时较长的循环。你可以监听 `context.signal`，在它中止时结束这些工作：

```ts
const timer = setInterval(() => refresh(context), 60_000)
context.signal.addEventListener('abort', () => clearInterval(timer))
```

插件通过 `context` 发起的调用，在激活结束时都会自动取消，不需要另外传入 `context.signal`。

## 小结

- 插件每次启动都是一次新的激活，激活之间不会保留内存中的状态。
- `activate` 负责做准备工作，请让它尽快完成，不要等待游戏中的事情发生。
- `activate` 可以返回一个清理函数，用来在插件停止时保存数据。订阅和注册会由透镜草自动取消。
- 重要的数据请随时保存，因为清理函数不一定有机会运行。
