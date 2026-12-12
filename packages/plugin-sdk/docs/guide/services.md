# 插件之间的服务

一个插件计算出的结果，有时其他插件也需要。例如，战斗统计插件计算出每场战斗的伤害数据，而好几个悬浮窗插件都要显示这些数据。如果每个悬浮窗都自己再统计一遍，不仅浪费资源，各个悬浮窗显示的数字还可能互不一致。

**服务**解决的就是这个问题：一个插件把自己的功能以服务的形式开放出来，其他插件通过透镜草调用它。提供服务的插件称为**提供者**，使用服务的插件称为**使用者**。本章介绍怎样提供和使用服务，以及透镜草在启动顺序、权限和安装界面上为服务做了哪些处理。

## 服务是怎样工作的

提供者在 manifest 中声明服务的名称和版本，然后在 `activate` 中注册它。使用者在 manifest 中声明要使用哪个服务，运行时通过 `context.services` 与提供者交换数据。两个插件之间的所有通信都经过透镜草，它们的后台仍然各自隔离运行。

使用者与提供者之间有两种交互方式：

- **请求**：使用者调用服务的某个方法，提供者处理后返回结果，就像调用一个异步函数。
- **事件**：提供者发布一个事件，所有订阅了这个事件的使用者都会收到。它适合把持续变化的数据推送给使用者。

请求的参数、返回值和事件的内容，都使用与页面通信相同的数据类型：可以是 JSON 数据，也可以包含 `bigint` 和 `Uint8Array`。

## 一个例子：战斗次数

下面我们编写两个插件。第一个插件 `example.combat-counter` 统计玩家进入战斗的次数，并把它作为服务提供出来；第二个插件 `example.combat-panel` 使用这个服务，在自己的页面中显示次数。

### 声明服务

提供者在 manifest 的 `services.provides` 中列出它提供的服务，并声明 `services.provide` 权限：

```json
{
  "schemaVersion": 1,
  "id": "example.combat-counter",
  "name": "战斗计数",
  "version": "1.0.0",
  "apiVersion": "^1.0.0",
  "category": "feature",
  "entry": { "kind": "worker", "path": "entry.mjs" },
  "capabilities": ["session.read", "game.read", "services.provide"],
  "networkOrigins": [],
  "services": {
    "provides": [{ "name": "combat-count", "version": "1.0.0" }]
  }
}
```

`name` 是服务在提供者内部的名称，只需要说明服务做什么，不需要包含插件 ID。它只能使用小写字母和数字，中间可以用点、短横线或下划线分隔。透镜草会在它前面加上提供者的插件 ID，所以其他插件看到的完整名称是 `example.combat-counter/combat-count`。

`version` 是服务自己的版本号，使用 SemVer 格式。它与插件的版本号无关：插件更新了很多次，只要服务的用法没有变，服务的版本就可以保持不变。

提供服务不会改变插件的 `category`。用户安装战斗计数是为了统计次数，所以它写 `"feature"`；即使它的服务主要供悬浮窗使用，也仍然按插件本身的主要用途选择。

### 提供服务

在后台中，用 `context.services.provide` 注册服务，并传入一个处理请求的函数：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'
import { pluginError } from '@ffcafe/mojito-plugin-sdk/errors'

export async function activate(context: PluginContext) {
  let combats = 0
  let inCombat = false

  await context.services.provide({ name: 'combat-count', version: '1.0.0' }, (request) => {
    if (request.method === 'get') return { combats }
    throw pluginError('invalid_argument', `Unknown method: ${request.method}`)
  })

  // 接下来订阅玩家的战斗状态，并在次数变化时发布事件，见下一节
}
```

传给 `provide` 的名称和版本，必须与 manifest 中 `services.provides` 的某一项完全相同，否则调用会失败，错误码为 `permission_denied`。同一次激活中，同一个名称只能注册一次，重复注册会失败，错误码为 `invalid_argument`。

处理函数每次收到一个请求，其中 `request.method` 是使用者调用的方法名，`request.payload` 是使用者传来的参数。服务有哪些方法、每个方法接受什么参数，都由提供者自己决定。处理函数的返回值（也可以是一个 Promise）会原样交给使用者。

如果处理函数抛出了 `PluginError`，使用者的调用会以同样的错误码失败；如果抛出的是其他错误，使用者收到的错误码为 `internal`。所以，请用 `pluginError` 创建有意义的错误，例如上面的例子对不认识的方法返回 `invalid_argument`。

处理函数还会收到第二个参数，其中有两个属性：

- `consumerId` 是发起请求的插件的 ID。如果某些方法只应该开放给特定的插件，可以根据它来判断。
- `signal` 是一个 `AbortSignal`。使用者取消了请求，或者使用者、提供者停止时，它会中止。处理耗时较长的请求时，请监听它，及时结束工作。

### 发布事件

使用者通常还想在次数变化时立即知道，不想反复调用 `get`。提供者可以用 `context.services.publish` 发布事件。

下面补充订阅玩家状态的部分。和其他读取游戏状态的插件一样，这个插件按照[读取会话与游戏状态](./game-state.md#游戏状态只在会话中存在)介绍的方式组织订阅：会话订阅、`key`、`subscriptions` 和 `keep` 的写法与那里完全相同，这里只列出 `startSession` 和 `stopSession`。每当玩家进入战斗，就把次数加一，并发布一个 `changed` 事件：

```ts
function startSession(session: SessionSnapshot) {
  keep(() =>
    context.game.subscribe(
      'player',
      async (batch) => {
        for (const sample of batch.items) {
          const field = sample.value.inCombat
          if (field?.state !== 'ok') continue
          if (field.value && !inCombat) {
            combats++
            await context.services.publish('combat-count', 'changed', { combats })
          }
          inCombat = field.value
        }
      },
      { fields: ['inCombat'] },
    ),
  )
}

function stopSession() {
  for (const subscription of subscriptions) subscription.dispose()
  subscriptions = []
  // 换了会话以后，还不知道玩家是否在战斗中
  inCombat = false
}
```

`publish` 的第一个参数是服务在提供者内部的名称（`combat-count`，不带插件 ID），第二个参数是事件名，第三个参数是事件的内容。方法名和事件名都可以自由命名，只要不为空、不包含控制字符即可。

事件只会送给发布时已经订阅了它的使用者。没有使用者订阅时，`publish` 也会正常完成，只是没有人收到。透镜草不会保存已经发布过的事件，后来订阅的使用者收不到之前的事件。所以，像这个例子一样，提供者最好同时提供一个读取当前状态的方法，让使用者在订阅之后先读取一次。

### 声明要使用的服务

现在编写使用者。使用者需要在 manifest 中声明 `services.consume` 权限，并在 `services.consumes` 中列出要使用的服务：

```json
{
  "schemaVersion": 1,
  "id": "example.combat-panel",
  "name": "战斗面板",
  "version": "0.1.0",
  "apiVersion": "^1.0.0",
  "category": "feature",
  "entry": { "kind": "worker", "path": "entry.mjs" },
  "capabilities": ["services.consume", "ui.register"],
  "networkOrigins": [],
  "services": {
    "consumes": [
      { "name": "example.combat-counter/combat-count", "versionRange": "^1.0.0", "optional": false }
    ]
  }
}
```

这里的 `name` 要写完整的名称 `pluginId/name`。`versionRange` 是使用者能够接受的服务版本范围，写法与 `apiVersion` 相同。`optional` 表示没有这项服务时，插件是否还能工作，后文的[必需的服务和可选的服务](#必需的服务和可选的服务)会详细介绍它。

注意，使用者没有声明 `game.read`。它不读取游戏状态，只从服务中得到提供者整理好的结果。

### 连接并使用服务

在后台中，先用 `context.services.connect` 查找服务，再订阅事件、发送请求：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

const service = 'example.combat-counter/combat-count'

export async function activate(context: PluginContext) {
  const provider = await context.services.connect(service, '^1.0.0')
  if (!provider) {
    context.log.warn('没有找到战斗计数服务')
    return
  }

  let combats = 0
  const show = (value: number) => {
    // 次数只会增加，所以只接受更大的值，避免较早的值覆盖较新的值
    if (value <= combats) return
    combats = value
    context.views.set('combats', combats)
  }

  const subscription = context.services.subscribe({ service, event: 'changed' }, (batch) => {
    for (const item of batch.items) show((item as { combats: number }).combats)
  })
  await subscription.ready

  const current = (await context.services.request(service, 'get', null)) as { combats: number }
  show(current.combats)
}
```

我们逐步看一下这段代码：

1. `connect(service, versionRange)` 查找服务。如果提供者正在运行，并且服务的版本符合要求，它返回 `{ service, version }`，其中 `version` 是提供者实际提供的版本；否则返回 `null`。如果这项服务没有写在 manifest 的 `services.consumes` 中，调用会失败，错误码为 `permission_denied`。
2. `subscribe({ service, event }, listener)` 订阅服务的事件。它与订阅游戏数据一样，返回一个 `Subscription`，回调每次收到一批事件，详见[订阅与批次](./subscriptions.md)。
3. `request(service, method, payload)` 调用服务的方法，得到提供者处理函数的返回值。

代码先订阅事件，等订阅建立以后，再读取当前的次数。如果顺序反过来，在读取和订阅之间发生的变化就会丢失。不过，事件和请求的结果经过不同的路径送达，订阅建立后发布的事件，有可能比请求的结果更晚到达，也有可能更早。例子中的次数只会增加，所以 `show` 只接受更大的值。如果你的数据没有这样的规律，可以让提供者在每份数据中附带一个递增的版本号，使用者只采用版本号更大的数据。

## 提供者的权限

服务请求由提供者处理，所以提供者是用**它自己的权限**响应请求的。在上面的例子中，使用者没有 `game.read` 权限，却能通过服务得到根据游戏状态计算出的结果。

这意味着，提供一项服务，就等于把自己权限范围内的一部分能力分享给了其他插件。设计服务时，请想清楚每个方法会返回哪些数据。如果提供者拥有敏感权限，例如读取玩家的真实身份，而服务把这些数据原样返回，那么所有使用这项服务的插件都能得到它们。如果某个方法不应该对所有插件开放，可以在处理函数中检查 `consumerId`。

使用者这一侧，除了 `services.consume` 权限和 `services.consumes` 中的声明，不需要其他授权，每次调用服务时也不会再询问用户。用户在安装插件时就会看到这些服务关系，见下文的[用户看到什么](#用户看到什么)。

## 必需的服务和可选的服务

`services.consumes` 中每一项的 `optional`，决定了透镜草怎样对待这项服务。

### 必需的服务

`optional` 为 `false` 时，这项服务是插件运行的前提，透镜草会替你保证它可用：

- 启用使用者之前，透镜草会检查提供者是否已经安装、是否已经启用、服务的版本是否符合要求。如果不满足，插件不会启动，并保持停用状态。用户会看到相应的原因，例如“依赖的插件未安装：example.combat-counter”“依赖的插件未开启：战斗计数”，或者“依赖的插件版本不兼容：战斗计数（需要 example.combat-counter/combat-count ^1.0.0）”。
- 透镜草启动时，会先启动提供者，再启动使用者。
- 用户停用提供者时，依赖它的插件也会一起停用，透镜草会提示“已同时停用依赖它的插件：……”。卸载提供者或清除它的数据之前，确认框中也会列出这些插件。

所以，对于必需的服务，`activate` 中的 `connect` 通常都会成功。如果提供者已经启用、却没能正常运行，例如它启动失败了，使用者也会启动失败，错误码为 `unavailable`。不过，提供者随时可能停止，所以检查一下 `connect` 的返回值仍然是好习惯。

### 可选的服务

`optional` 为 `true` 时，没有这项服务，插件也能启动，只是相关的功能不可用。透镜草不会因为它而调整启动顺序，所以即使用户安装并启用了提供者，它也可能比你的插件晚启动。这时，`activate` 中的 `connect` 会返回 `null`。

因此，使用可选的服务时，请在真正需要它的时候再调用 `connect`，而不要只在 `activate` 中查找一次：

```ts
const service = 'example.combat-counter/combat-count'

await context.views.onCommand('combats', async () => {
  // 每次需要时再查找服务：提供者可能比这个插件晚启动，也可能已经停止
  if (!(await context.services.connect(service, '^1.0.0'))) return null
  const value = (await context.services.request(service, 'get', null)) as { combats: number }
  return value.combats
})
```

页面收到 `null` 时，可以显示“需要安装战斗计数插件”之类的提示，其他功能照常工作。

## 提供者停止时

服务只在提供者运行期间可用。提供者停止以后，使用者对它的请求会失败，错误码为 `unavailable`；使用者对它的事件订阅会结束，`subscription.closed` 随之完成。

提供者停止的原因有很多：用户停用了它，它崩溃了，或者它正在更新。更新时，提供者会先停止再启动，而使用者会继续运行，所以使用者的订阅同样会结束。透镜草不会在提供者恢复时通知使用者，也不会替使用者重新订阅。

你可以监听 `closed`，在服务不可用时让依赖它的功能降级：

```ts
void subscription.closed.then(({ reason }) => {
  // 插件自己停止时，订阅也会结束，这时不需要处理
  if (context.signal.aborted) return
  context.log.warn('战斗计数服务已停止', { reason })
  context.views.set('combats', null)
})
```

之后如果还需要这项服务，可以再次调用 `connect`，成功以后重新订阅。

另外，提供者的服务要等它的 `activate` 完成以后，其他插件才能找到。所以，提供者应该像[激活与清理](./activation.md)中介绍的那样，让 `activate` 尽快完成。

## 服务的版本

使用者在 `versionRange` 中声明自己能接受的版本，提供者的版本不在这个范围内时，`connect` 会返回 `null`，`request` 和 `subscribe` 会失败，错误码为 `incompatible_version`。

我们建议按照 SemVer 的规则维护服务的版本：

- 只增加新的方法或事件，或者在返回值中增加新的字段时，提高次版本号，例如从 `1.0.0` 改为 `1.1.0`。使用 `^1.0.0` 的旧使用者仍然可以正常工作。
- 删除方法、改变参数或返回值的含义时，提高主版本号，例如改为 `2.0.0`。旧的使用者会因为版本不符而找不到服务，而不会拿到格式不同的数据。

使用者用到了某个次版本新增的方法时，请相应地提高 `versionRange` 的下限，例如写成 `^1.1.0`。

## 用户看到什么

使用者可以借助服务使用提供者的权限，所以透镜草会在安装界面和插件详情中展示服务关系。

安装插件时，安装界面的“权限”一节中有一个“插件间服务”列表：

- 对于插件要使用的每一项服务，列表会说明“此插件将可以通过战斗计数提供的服务，使用战斗计数已获得的全部权限”，并列出提供者已经获得的敏感权限。如果提供者还没有安装，列表会显示“尚未安装 example.combat-counter”，并提供“浏览仓库”按钮。
- 对于已经安装、并且会使用这个插件所提供服务的其他插件，列表会说明它们“将可以通过 combat-count 服务，使用此插件已获得的全部权限”。

插件详情中还有一个“依赖”一节，列出插件使用的每一项服务的提供者。可选的服务带有“可选”标记；提供者已经安装时，会显示它“已启用”还是“已停用”；还没有安装时，如果已添加的仓库中有这个插件，可以点击“查看”前往安装。

## 开发时使用服务

在开发者工具中运行的开发实例，与已安装的插件一样可以发现和使用服务。提供者既可以是已安装的插件，也可以是任何开发配置名称下的开发实例。所以，开发一个使用者时，只要提供者已经安装并启用，就不需要再把它登记为开发实例。

开发实例需要你手动启动，透镜草不会替你安排顺序。如果提供者也是开发实例，请先启动提供者，再启动使用者。如果使用者的必需服务还没有运行，它会启动失败，错误码为 `unavailable`。

反过来则不行：已安装的插件只能使用已安装插件提供的服务，看不到开发实例提供的服务。安装插件时，透镜草会提示用户，使用者将可以通过服务用到提供者获得的全部权限；开发实例没有这一步，所以透镜草不让已安装的插件借用开发实例的权限。如果你在开发一个提供者，请把使用它的插件也登记为开发实例。

## 常见问题

| 现象 | 原因和处理方法 |
| --- | --- |
| `provide` 失败，错误码为 `permission_denied` | 没有声明 `services.provide` 权限，或者传入的名称和版本与 `services.provides` 中的不完全相同。 |
| `connect` 失败，错误码为 `permission_denied` | 没有声明 `services.consume` 权限，或者服务没有写在 `services.consumes` 中。请检查是否写了完整的名称 `pluginId/name`。 |
| `connect` 返回 `null` | 提供者没有运行，或者服务的版本不在 `versionRange` 范围内。对于可选的服务，提供者也可能还没有启动。 |
| `request` 失败，错误码为 `unavailable` | 提供者已经停止。 |
| `request` 失败，错误码为 `internal` | 提供者的处理函数抛出了 `PluginError` 以外的错误。请查看提供者的插件日志。 |
| 使用者收不到事件 | 事件只会送给发布时已经订阅的使用者。请先等 `subscription.ready` 完成，再读取当前的状态。 |

## 小结

- 提供者在 `services.provides` 中声明服务，用 `services.provide` 注册它，用 `services.publish` 发布事件。
- 使用者在 `services.consumes` 中用完整的名称声明服务，用 `connect` 查找，用 `request` 和 `subscribe` 使用它。
- 提供者用自己的权限响应请求，所以请谨慎决定服务返回哪些数据。
- 必需的服务由透镜草保证先启动；可选的服务可能晚于使用者启动，请在需要时再连接。
- 提供者随时可能停止，使用者应当能够在服务不可用时继续工作。
