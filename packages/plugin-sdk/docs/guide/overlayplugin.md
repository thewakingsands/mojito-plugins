# 兼容 OverlayPlugin 的悬浮窗

很多玩家在 ACT 中通过 OverlayPlugin 使用伤害统计悬浮窗，例如 Kagerou、Skyline 和 MopiMopi。这些悬浮窗都是网页，它们从 OverlayPlugin 提供的接口中读取 ACT 格式的战斗数据。

如果你已经有一个这样的悬浮窗，不需要为透镜草重写它。你可以把它的页面原样放进插件包，在注册悬浮窗时声明它使用哪一种 OverlayPlugin 接口。透镜草会在页面中提供同样的接口，插件的后台则负责提供 ACT 格式的数据。透镜草官方的 Kagerou、Skyline 等悬浮窗插件，都是这样制作的。

如果你要从零开始编写一个新的悬浮窗，请使用普通的悬浮窗，见[悬浮窗](./overlays.md)。本章只介绍怎样运行为 ACT 编写的现有页面。

## 它是怎样工作的

在 ACT 中，战斗数据由 ACT 统计，OverlayPlugin 把它送给悬浮窗。在透镜草中，这些工作分给了几个部分：

1. **战斗统计插件**（`ffcafe.combat-statistics`）统计战斗数据，并通过 `ffcafe.combat-statistics/overlay` 服务，把它整理成 ACT 格式的状态提供给其他插件。
2. **你的插件的后台**使用这项服务，把收到的状态发布到一个 channel 中。
3. **透镜草**打开悬浮窗页面时，在页面中安装一个兼容层。兼容层从这个 channel 读取状态，再通过 OverlayPlugin 的接口，把它交给页面。

所以，一个兼容插件通常只需要很少的后台代码，主要的内容就是原有悬浮窗的页面文件。

## 选择协议

为 ACT 编写的悬浮窗，通过几种不同的接口读取数据。注册悬浮窗时，你需要用 `protocol` 告诉透镜草页面使用的是哪一种：

| `protocol` | 适用的页面 |
| --- | --- |
| `modern` | 为 ngld 版 OverlayPlugin 编写的页面，通常引用了 `common.js`，并通过 `addOverlayListener`、`callOverlayHandler` 订阅事件和调用功能。 |
| `legacy-dom` | 为早期 OverlayPlugin 编写的页面，通过 `document.addEventListener('onOverlayDataUpdate', …)` 接收数据。 |
| `actws` | 通过 ACTWebSocket 接收数据的页面，它们从地址中的 `HOST_PORT` 参数得到 WebSocket 的地址。 |

如果不确定，可以在页面的源码中搜索 `onOverlayDataUpdate`、`OVERLAY_WS` 和 `HOST_PORT` 这几个名字，看页面用的是哪一种。

使用 `modern` 和 `actws` 时，透镜草会在页面的地址后面加上 `OVERLAY_WS` 或 `HOST_PORT` 参数，参数的值是一个只在页面内部处理的地址。页面按照原来的方式连接 WebSocket 时，连接会交给兼容层处理，不会访问真正的网络，所以页面通常不需要做任何修改。

## 第一步：准备插件包

把悬浮窗构建好的页面文件复制到插件的目录中。下面的例子把页面放在 `overlay` 目录中，其中 `index.html` 是悬浮窗本身，`config.html` 是悬浮窗打开的设置窗口：

```text
my-meter/
├─ plugin.json
├─ entry.mjs          后台
└─ overlay/
   ├─ index.html
   ├─ config.html
   └─ …               页面用到的脚本、样式、图片和字体
```

然后编写 `plugin.json`：

```json
{
  "schemaVersion": 1,
  "id": "example.my-meter",
  "name": "我的伤害统计",
  "version": "0.1.0",
  "apiVersion": "^2.0.0",
  "entry": { "kind": "worker", "path": "entry.mjs" },
  "capabilities": ["ui.register", "ui.overlayplugin", "services.consume"],
  "networkOrigins": [],
  "services": {
    "consumes": [
      { "name": "ffcafe.combat-statistics/overlay", "versionRange": "^1.0.0", "optional": false }
    ]
  }
}
```

这里声明了三项权限：

- `ui.register` 和 `ui.overlayplugin`：注册兼容 OverlayPlugin 的悬浮窗需要这两项权限。
- `services.consume`：使用战斗统计插件提供的服务。`services.consumes` 中把这项服务声明为必需的，所以用户需要先安装并启用战斗统计，才能启用这个插件，透镜草也会先启动战斗统计。服务的详细介绍见[插件之间的服务](./services.md)。

战斗数据中包含玩家的名字。如果你的插件没有获得 `identity.read` 权限，战斗统计送来的数据中，玩家的名字会被替换为替身名称。如果悬浮窗需要显示真实的名字，请在 `capabilities` 中加上 `identity.read`，并在插件的说明中告诉用户为什么需要它，详见[权限](./permissions.md)。

## 第二步：编写后台

后台要做两件事：把战斗统计送来的状态发布到 channel 中，以及注册悬浮窗：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'
import { overlayProducer, overlayState } from '@ffcafe/mojito-plugin-sdk/overlayplugin'

const service = 'ffcafe.combat-statistics/overlay'

export async function activate(context: PluginContext) {
  const producer = overlayProducer(context.views, 'combat')
  let revision = 0

  // 战斗统计发来的每一份状态都带有一个递增的 revision，只采用比当前更新的那一份
  const receive = async (input: unknown) => {
    const value = input as { revision: number; state: unknown }
    if (value.revision <= revision) return
    revision = value.revision
    await producer.publish(overlayState(value.state))
  }

  const subscription = context.services.subscribe({ service, event: 'state' }, async (batch) => {
    for (const item of batch.items) await receive(item)
  })
  await subscription.ready
  await receive(await context.services.request(service, 'getState', null))

  await context.ui.registerOverlay({
    id: 'meter',
    name: '我的伤害统计',
    defaultSize: { width: 400, height: 300 },
    compatibility: {
      kind: 'overlayplugin',
      protocol: 'modern',
      channel: 'combat',
      source: { kind: 'package', entry: 'overlay/index.html', documents: ['overlay/index.html', 'overlay/config.html'] },
    },
  })
}
```

我们分几部分来看。

### 读取战斗统计的状态

战斗统计的服务提供了一个 `state` 事件和一个 `getState` 方法，两者的内容都是 `{ revision, state }`。`state` 是 ACT 格式的悬浮窗状态，`revision` 是一个递增的序号。代码先订阅 `state` 事件，再用 `getState` 读取当前的状态，这样在订阅之前就已经存在的战斗数据也能显示出来。事件和请求的结果到达的先后顺序不确定，所以 `receive` 只采用 `revision` 更大的状态。

### 用 `overlayProducer` 发布状态

`overlayProducer(context.views, channel)` 来自 `@ffcafe/mojito-plugin-sdk/overlayplugin`，它负责把状态发布到指定的 channel 中。你也可以直接用 `context.views.set` 发布，但 `overlayProducer` 多做了一件重要的事：

`views.set` 在短时间内多次更新同一个 channel 时，只会发送最后一次的值（见[页面与后台通信](./views.md)）。对于同一场战斗，这正是我们想要的，因为页面只需要最新的数据。但是，当一场战斗结束、下一场战斗开始时，如果上一场战斗的最终结果被合并掉了，页面就会漏掉它。`overlayProducer` 会在战斗的 `encounterId` 变化时，先把上一场战斗的最后一份状态发送出去，再发布新的状态。

`overlayState(input)` 会检查状态的格式是否正确，并返回一份副本。战斗统计送来的数据经过服务传输，类型是 `Value`，用它检查以后，就能得到类型为 `OverlayState` 的值。

### 注册悬浮窗

注册兼容的悬浮窗时，用 `compatibility` 代替普通悬浮窗的 `entry`。它的各个字段如下：

| 字段 | 说明 |
| --- | --- |
| `kind` | 固定为 `overlayplugin`。 |
| `protocol` | 页面使用的协议，见上文的[选择协议](#选择协议)。 |
| `channel` | 后台发布状态的 channel，与传给 `overlayProducer` 的相同。兼容层从这里读取状态，页面调用的部分功能也会转换成以它开头的命令，见下文。 |
| `source` | 页面来自哪里。来自插件包时，写作 `{ kind: 'package', entry, documents }`。 |

`source` 中的 `entry` 是悬浮窗打开的页面；`documents` 列出允许加载的所有页面，必须包含 `entry`。悬浮窗中的页面只能跳转到 `documents` 中的页面，也只能用 `window.open` 打开这些页面。所以，如果悬浮窗有单独的设置窗口，例如这里的 `overlay/config.html`，请把它也列进去。

`id`、`name` 和 `defaultSize` 的含义与普通悬浮窗相同。用户添加、移动和锁定悬浮窗的方式也与普通悬浮窗一样，见[悬浮窗](./overlays.md)。

### 结束战斗

很多悬浮窗都有一个“结束战斗”的按钮，它会调用 `OverlayPluginApi.endEncounter()`，或者通过 ACTWebSocket 发送 `RequestEnd`。透镜草收到这样的请求以后，会把页面当前显示的战斗的 `encounterId` 交给后台。后台用 `producer.onEnd` 处理它，并转交给战斗统计：

```ts
await producer.onEnd(async (encounterId) => {
  const value = (await context.services.request(service, 'endEncounter', { encounterId })) as {
    result: 'ended' | 'alreadyEnded' | 'staleEncounter' | 'notFound'
  }
  return value.result
})
```

处理函数需要返回以下结果之一：`ended`（已经结束）、`alreadyEnded`（这场战斗之前就已经结束了）、`staleEncounter`（页面显示的不是当前的战斗）或 `notFound`（找不到这场战斗）。如果页面还没有显示过任何战斗，透镜草会直接返回 `notFound`，不会调用后台。

## 运行并检查

把后台构建为 `entry.mjs`，然后在开发者工具中登记插件目录中的 `plugin.json` 并启动它。悬浮窗会出现在开发插件详情的“视图”一节中，点击“预览”就能打开它，详见[开发与调试](./debugging.md)。

请注意，开发实例只能使用同一个开发配置名称下的其他开发实例提供的服务，看不到已经安装的战斗统计插件（见[插件之间的服务](./services.md#开发时使用服务)）。所以，开发时请把战斗统计也登记为同一个开发配置名称下的开发实例，并先启动它。

## 页面能收到什么

兼容层会把后台发布的状态，转换成 OverlayPlugin 的事件交给页面。状态的类型 `OverlayState` 定义在 `@ffcafe/mojito-plugin-sdk/overlayplugin` 中，它的字段与页面收到的事件对应如下：

| `OverlayState` 中的字段 | `modern` 页面收到的事件 | 说明 |
| --- | --- | --- |
| `combatData` | `CombatData` | ACT 格式的战斗数据，包括 `Encounter`、`Combatant` 和 `isActive`。所有数值都是字符串，与 ACT 相同。 |
| `primaryPlayer` | `ChangePrimaryPlayer` | 当前玩家的 `charID` 和 `charName`。 |
| `zone` | `ChangeZone` | 当前区域的 `zoneID` 和 `zoneName`。 |
| `inCombat` | `InCombat` | 游戏中的战斗状态，即 `inGameCombat`。 |
| （悬浮窗是否锁定） | `OverlayStateUpdate` | 用户锁定或解锁悬浮窗时发送，即 `isLocked`。 |

页面订阅其他事件时，透镜草会返回 `unsupported_event`。

`legacy-dom` 页面会收到 `onOverlayDataUpdate` 事件（内容为 `combatData`）和 `onOverlayStateUpdate` 事件（内容为 `isLocked`）。`actws` 页面会收到 `SendCharName` 和 `CombatData` 两种广播消息。

同一份数据没有变化时，兼容层不会重复发送对应的事件。某个字段为 `null` 时（例如还没有任何战斗），页面也不会收到对应的事件。`OverlayState` 中的 `availability` 说明每个字段是否可用，以及不可用的原因，它只供后台和透镜草使用，不会交给页面。

## 页面的运行环境

兼容页面的运行环境与普通插件页面不同：

- 页面可以使用内联的脚本和样式。
- 页面可以加载插件包中的文件，以及 manifest 的 `networkOrigins` 中列出的网站上的资源。其他网络请求都会被拦截。
- 页面有自己的浏览器存储，例如 `localStorage`。存储按悬浮窗的 `entry` 区分，同一种悬浮窗的多个实例共用一份存储。它会一直保留，透镜草重新启动以后，页面保存的设置仍然存在；用户清除插件的数据时，它会被清空。从悬浮窗打开的设置窗口与悬浮窗共用同一份存储，所以在设置窗口中保存的设置，悬浮窗也能读到。
- 页面中不能使用 `connectView()`，也不能使用透镜草的基础样式。页面与后台之间只通过上文介绍的状态，以及下文介绍的命令通信。

## 透镜草提供的其他功能

除了战斗数据，`modern` 页面还可以通过 `OverlayPluginApi.callHandler` 使用以下功能。其中大多数功能由插件的后台实现：透镜草把页面的调用转换成以 `channel` 开头的命令，交给后台用 `context.views.onCommand` 注册的处理函数。

### 读取角色列表

页面调用 `getCombatants` 时，透镜草会把调用中除 `call` 和 `rseq` 以外的字段，交给后台的 `${channel}/combatants` 命令，也就是本例中的 `combat/combatants`。后台应当按照 OverlayPlugin 的格式返回结果，例如 `{ combatants: [{ ID: 16, Name: '…', Job: 21, Level: 100 }] }`。如果后台没有注册这个命令，页面会收到 `{ error: "unsupported_call" }`。

### 游戏图标

`getGameIcon` 是透镜草额外提供的调用，它让页面可以显示游戏中的图标，例如职业图标：

```js
OverlayPluginApi.callHandler(JSON.stringify({ call: 'getGameIcon', type: 'job', id: 21 }), (result) => {
  const url = JSON.parse(result) // 图标的地址、null，或者 { error }
})
```

透镜草会把 `{ type, id }` 交给后台的 `${channel}/icons` 命令，由后台决定支持哪些类型。官方的悬浮窗插件用 `type: 'job'` 和 ClassJob 的行号表示职业图标，用 `action` 和 `status` 表示技能和状态的图标。后台可以用 `data.read` 权限读取图标，返回 `context.data.image` 得到的地址，找不到时返回 `null`。下面的例子只支持职业图标：

```ts
await context.views.onCommand('combat/icons', async (input) => {
  const { type, id } = input as { type: string; id: number }
  if (type !== 'job' || !Number.isSafeInteger(id) || id < 1) return { error: 'invalid_argument' }
  // 职业图标位于 062000 目录，文件名为 62100 加上 ClassJob 的行号
  const iconId = 62100 + id
  const path = `ui/icon/062000/${String(iconId).padStart(6, '0')}`
  return (await context.data.image(`${path}_hr1.tex`)) ?? context.data.image(`${path}.tex`)
})
```

这段代码需要在 manifest 中声明 `data.read` 权限。读取游戏图片的方法见[游戏数据](./game-data.md)。

插件包中的 `legacy-dom` 页面也可以调用 `getGameIcon`，这是它们唯一能用 `callHandler` 使用的功能。

### 调用插件自己的命令（Plugin API 2.4）

从 Plugin API 2.4 起，`modern` 页面可以调用所属插件注册的任意命令。页面调用 `callHandler` 时，如果调用名不是透镜草自己处理的那些（`subscribe`、`unsubscribe`、`getLanguage`、`endEncounter`、`getCombatants`、`getGameIcon` 和 `makeScreenshot`），并且不为空、不含 `/`，透镜草就会把它转发给后台的 `${channel}/<调用名>` 命令，除 `call` 和 `rseq` 以外的字段都会作为参数交给后台。

例如，让页面可以朗读一段文字。页面中这样调用：

```js
OverlayPluginApi.callHandler(JSON.stringify({ call: 'say', text: '注意减伤' }), (result) => {})
```

后台注册 `combat/say` 命令来处理它（还需要声明 `tts.say` 权限）：

```ts
import type { Value } from '@ffcafe/mojito-plugin-sdk'

await context.views.onCommand('combat/say', (input): Value => {
  const { text } = input as { text?: unknown }
  if (typeof text !== 'string') return { error: 'invalid_argument' }
  void context.tts.say(text).catch(() => {})
  return {}
})
```

后台的返回值会转换为 JSON 字符串交给页面的回调。如果后台没有注册这个命令，回调会收到 `{ error: "unsupported_call" }`；如果命令执行失败，回调会收到 `{ error: "unavailable" }`。使用这项功能时，请把 `apiVersion` 设为 `^2.4.0`。

### 截图

`modern` 悬浮窗的主页面可以提供一个截图按钮，在按钮中调用：

```js
OverlayPluginApi.callHandler(JSON.stringify({ call: 'makeScreenshot' }), (result) => {})
```

透镜草会把悬浮窗当前可见的区域复制到系统剪贴板，图片保留透明的背景，调用中的其他字段会被忽略。成功时，回调收到 `{ status: 'copied' }`；失败时，收到包含错误信息的 JSON 字符串。只有悬浮窗本身可以截图，从悬浮窗打开的其他窗口不能使用这项功能。

### 通过 WebSocket 调用

以上调用都以 `callHandler` 为例。如果 `modern` 页面是通过 `OVERLAY_WS` 连接 WebSocket 的，它可以在 WebSocket 上发送同样的 JSON 消息，回复会带上请求中的 `rseq`，与在 OverlayPlugin 中一样。

## 附加自定义数据（Plugin API 2.3）

有时，后台想把战斗数据以外的信息交给页面，例如从插件设置中读取的显示选项。从 Plugin API 2.3 起，可以在 `OverlayState` 的 `custom` 字段中附带任意 JSON 数据：

```ts
await producer.publish({ ...state, custom: { theme: 'compact', showPets: false } })
```

页面监听 `document` 上的 `mojitoOverlayCustomData` 事件，从 `event.detail` 中读取它：

```js
document.addEventListener('mojitoOverlayCustomData', (event) => {
  applyOptions(event.detail)
})
```

`custom` 与状态的其他部分一样，按照 `overlayProducer` 的方式合并发送，也受相同的消息大小限制。只有插件包中的页面才能收到它，从网上加载的页面（见下文）收不到。使用这项功能时，请把 `apiVersion` 设为 `^2.3.0`。

## 从网上加载的页面

有些悬浮窗没有提供可以下载的文件，只能通过网址打开。声明了 `ui.overlayplugin.remote` 权限的插件，可以把 `source` 写作 `{ kind: 'remote', profileId }`，加载这样的页面。

这种页面的地址由用户在透镜草中保存：用户在“悬浮窗”页的“高级 · 远程统计页面”中，为插件添加页面，填写“名称”“网页地址”和“页面协议”。插件用 `profileId` 引用其中属于自己的一个页面，注册时的 `protocol` 必须与用户选择的页面协议一致。用户保存或删除这些页面时，所属的插件会被停用，需要重新启用。

只有与用户填写的地址属于同一个网站（origin）的页面，才能使用兼容的接口。从网上加载的页面也收不到 `custom` 数据。

## 常见问题

| 现象 | 原因和处理方法 |
| --- | --- |
| 插件无法启用，提示依赖的插件未安装或未开启 | 战斗统计没有安装或者没有启用。请先启用战斗统计。 |
| 悬浮窗一直是空白的 | 打开预览窗口以后，点击同一行的“打开 DevTools”，查看 console。常见的原因是 `protocol` 选错了，或者页面引用了插件包以外、并且不在 `networkOrigins` 中的资源。 |
| 设置窗口打不开 | 设置窗口的页面没有列在 `documents` 中。 |
| 显示的名字不是玩家的真实名字 | 插件没有声明 `identity.read`，或者用户拒绝了这项权限。 |
| 调用插件的命令时收到 `unsupported_protocol` | 页面的 `protocol` 不是 `modern`。只有 `modern` 页面可以调用插件的命令和截图。 |
| 调用插件的命令时收到 `unsupported_call` | 后台没有注册对应的 `${channel}/<调用名>` 命令，或者命令的名称与 `channel` 不一致。 |

## 小结

- 为 ACT 编写的悬浮窗页面可以原样放进插件包，用 `compatibility` 注册为悬浮窗。
- 根据页面使用的接口选择 `protocol`：`modern`、`legacy-dom` 或 `actws`。
- 后台使用战斗统计的服务，用 `overlayProducer` 把状态发布到 `channel` 中。
- 页面的 `getCombatants`、`getGameIcon` 和其他调用，会转换成以 `channel` 开头的命令，由后台实现。
