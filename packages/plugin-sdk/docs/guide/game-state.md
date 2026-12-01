# 读取会话与游戏状态

大多数插件都需要知道游戏中正在发生什么：玩家是谁、在哪里、是否在战斗中，周围有哪些人，选中了哪个目标。本章介绍怎样读取这些信息。我们先从**会话**开始，因为所有的游戏数据都属于某一个会话；然后介绍怎样查询和订阅游戏状态，以及怎样处理暂时未知的数据。

本章用到的权限是 `session.read` 和 `game.read`，它们都是普通权限。

## 会话

**会话**指透镜草与数据来源之间的一次连接。数据来源可能是一个正在运行的游戏进程，也可能是一段录制的回放。会话有以下状态：

| `state` | 含义 |
| --- | --- |
| `idle` | 没有连接任何数据来源，例如游戏还没有启动。 |
| `live` | 正在读取运行中的游戏。 |
| `replay` | 正在播放一段录制的回放。 |

`idle` 是一个完全正常的状态。用户可能先启动透镜草，过一会儿才启动游戏；也可能退出游戏以后，让透镜草继续运行。插件需要在这几种状态之间来回切换。

### 读取会话

`context.session.get()` 返回当前的会话快照，`context.session.subscribe()` 则会在会话变化时送来新的快照。大多数情况下，你需要的是订阅：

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

订阅建立以后，插件会先收到一次当前的快照。之后每当会话发生变化，例如连接或断开游戏、更换角色，或者用户修改了插件的权限，插件都会再收到一份新的快照。订阅的工作方式详见[订阅与批次](./subscriptions.md)。

会话订阅在没有连接游戏时也能正常建立，所以你可以放心地在 `activate` 中订阅它。

### 会话快照中有什么

会话快照（`SessionSnapshot`）中常用的字段如下：

| 字段 | 内容 |
| --- | --- |
| `state` | `idle`、`live` 或 `replay`。 |
| `sessionId` | 这次会话的 ID。每次连接新的数据来源，它都会变化；`idle` 时为 `null`。 |
| `characterGeneration` | 角色的代数。同一次会话中更换了角色，它就会增加。 |
| `login` | 登录状态：`unknown`、`logged-out` 或 `logged-in`。 |
| `character` | 当前角色的 `actorId` 和 `contentId`；还不知道角色时为 `null`。没有 `identity.read` 时，`actorId` 是替身 ID，`contentId` 为 `null`。 |
| `build` | 游戏客户端的版本。 |
| `opcodeVersion` | 透镜草解析数据包时使用的版本，例如 `7.57`。没有可用的解析器时为 `null`，详见[游戏事件](./events.md#opcodeversion)。 |
| `region` | 游戏客户端所属的地区版本。 |
| `uiLanguage`、`dataLanguage` | 透镜草界面的语言，以及游戏数据的语言。 |
| `capabilities` | 插件声明的每项权限的当前状态，见[权限](./permissions.md#为缺少权限而设计)。 |
| `clock` | 当前时钟的状态，见[会话、角色与时钟](./sessions.md)。 |

`sessionId`、`characterGeneration` 和时钟的代数一起说明了“现在的数据属于哪里”。更换角色、重新启动游戏，或者回放的时钟重置以后，之前的数据就不再有效。本章只介绍最常见的处理方法，更完整的说明见[会话、角色与时钟](./sessions.md)。

## 游戏状态只在会话中存在

游戏状态，例如玩家、实体、小队和区域，只有在会话为 `live` 或 `replay` 时才存在。理解这一点，对写出可靠的插件非常重要：

- 会话为 `idle` 时，查询游戏状态会失败，订阅游戏状态也会失败，错误码都是 `unavailable`。对于订阅，就是 `ready` 会失败。[游戏事件](./events.md)和原始数据包的订阅也是如此。
- 会话或角色发生变化时，已经建立的游戏状态订阅和事件订阅都会结束，原因为 `stale_session`。回放中的时间大幅跳回时，透镜草会重置时钟，这时游戏状态订阅以 `stale_session` 结束，事件订阅则以 `source_incomplete` 结束。详见[会话、角色与时钟](./sessions.md#什么时候数据会过期)。

只有会话订阅在 `idle` 时也能正常建立。所以，请不要在 `activate` 中直接订阅游戏状态并等待它建立：如果用户还没有启动游戏，订阅会失败，`activate` 也会随之失败，插件就无法启动。

正确的做法是以会话为单位组织订阅：

1. 在 `activate` 中订阅会话。
2. 每当会话、角色或者时钟发生变化，就取消上一次会话中的所有订阅，并清空插件保存的状态。
3. 如果新的会话不是 `idle`，为它建立新的游戏状态和事件订阅。

下面我们用一个显示当前区域的插件，一步一步地实现这种做法。

### 第一步：跟踪会话的变化

会话快照中的 `sessionId`、`characterGeneration` 和 `clock.generation` 一起决定了数据属于哪里。只要其中任何一个变化，之前的数据就都失效了。我们把它们拼成一个字符串，作为当前会话的标识，并在它变化时分别调用 `stopSession` 和 `startSession`：

```ts
import type { PluginContext, SessionSnapshot, Subscription } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  let key: string | null = null
  let subscriptions: Subscription[] = []

  // 第二步和第三步在这里编写 stopSession、startSession 和 keep

  const subscription = context.session.subscribe((batch) => {
    for (const session of batch.items) {
      const next = `${session.sessionId}:${session.characterGeneration}:${session.clock.generation}`
      if (next === key) continue
      key = next
      stopSession()
      if (session.state !== 'idle') startSession(session)
    }
  })
  await subscription.ready
}
```

`activate` 只等待会话订阅建立，它在没有游戏时也能成功，所以插件总能正常启动。会话快照中的其他字段变化时，例如用户修改了权限，`key` 不变，已有的订阅也会保留。

### 第二步：建立和取消会话中的订阅

`startSession` 为新的会话建立订阅，并把它们记在 `subscriptions` 中；`stopSession` 取消这些订阅，并把页面恢复为未知的状态：

```ts
function startSession(session: SessionSnapshot) {
  keep(() =>
    context.game.subscribe('zone', (batch) => {
      for (const sample of batch.items) {
        const territory = sample.value.territoryType
        context.views.set('zone', territory.state === 'ok' ? territory.value : null)
      }
    }),
  )
}

function stopSession() {
  for (const subscription of subscriptions) subscription.dispose()
  subscriptions = []
  context.views.set('zone', null)
}
```

如果插件在内存中保存了与会话有关的数据，例如实体列表或者正在进行的战斗，也请在 `stopSession` 中清空它们。

### 第三步：处理会话中途结束的订阅

会话没有变化时，订阅也可能结束。例如，数据来源中断时，事件订阅会以 `source_incomplete` 结束。`keep` 负责处理这种情况：它建立订阅，在已经建立的订阅中途结束时重新订阅；如果订阅一开始就没能建立，只记录原因，不再重试，以免陷入不停重试的循环：

```ts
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
    // 插件正在停止、会话已经变了，或者订阅是插件自己取消的，都不需要处理
    if (context.signal.aborted || key !== current || !subscriptions.includes(subscription)) return
    subscriptions = subscriptions.filter((item) => item !== subscription)
    // 已经建立的订阅在会话中途结束，例如数据来源中断了，重新订阅即可
    if (established) keep(open)
    else context.log.warn('订阅失败', { reason })
  })
}
```

注意 `keep` 的参数是一个**建立订阅的函数**，这样它才能在需要时再建立一次订阅。

这样，无论用户先启动透镜草还是先启动游戏，无论中途更换角色、退出游戏，还是回放的时钟发生了重置，插件都能跟上。本文档后面的例子中，凡是订阅游戏状态和事件的代码，都应当放在 `startSession` 中，通过 `keep` 建立。

## 查询玩家和实体

以下方法可以直接查询游戏状态：

- `context.game.getPlayer({ fields })` 查询玩家自己的状态。
- `context.game.getCombatants({ ids, fields, limit })` 查询周围的实体，例如其他玩家、NPC 和敌人。

和订阅一样，查询也只能在会话中进行，会话为 `idle` 时会失败，错误码为 `unavailable`。查询时，需要用 `fields` 列出你需要的字段。只读取需要的字段，可以减少透镜草的工作量：

```ts
const sample = await context.game.getPlayer({ fields: ['name', 'level', 'inCombat'] })
const { name, level } = sample.value
if (name?.state === 'ok' && level?.state === 'ok') {
  context.log.info(`${name.value}，${level.value} 级`)
}
```

玩家常用的字段有 `actorId`、`name`、`classJob`、`level`、`hpCur`、`hpMax`、`mpCur`、`mpMax`、`position`、`targetId`、`inCombat` 和 `statuses`。实体常用的字段有 `name`、`objectKind`、`classJob`、`level`、`hpCur`、`hpMax`、`position`、`ownerId`、`targetId`、`cast` 和 `statuses`。完整的字段列表见[数据类型](../reference/data.md)。

`getCombatants` 返回找到的实体 `entities`，以及请求了、但没有找到的 ID `missingIds`。如果不传入 `ids`，就返回当前已知的所有实体；`limit` 可以限制返回的数量。下面的例子中，`partyIds` 是插件之前保存的一组实体 ID：

```ts
const { value } = await context.game.getCombatants({ ids: partyIds, fields: ['name', 'hpCur', 'hpMax'] })
for (const combatant of value.entities) {
  const hp = combatant.hpCur
  context.log.info('实体', { id: combatant.id, hp: hp?.state === 'ok' ? hp.value : null })
}
if (value.missingIds.length > 0) context.log.info('这些实体不在附近', { ids: value.missingIds })
```

查询返回的是 `Sample`：数据在 `value` 中，数据的出处在 `meta` 中，见下文的[样本与来源](#样本与来源)。如果查询期间会话发生了变化，查询会失败，错误码为 `stale_session`，丢弃这次的结果即可。

## 订阅游戏状态

查询只能得到某一时刻的状态。如果要持续地跟踪变化，请使用 `context.game.subscribe(topic, listener, options)`。它支持以下主题：

| 主题 | 内容 |
| --- | --- |
| `player` | 玩家自己的状态，字段与 `getPlayer` 相同。 |
| `target` | 玩家当前选中的目标的 ID，类型为 `Field<number \| null>`。 |
| `targetEnmity` | 当前的目标和仇恨列表，从 Plugin API 2.6 开始提供，见下文。 |
| `entities` | 周围的实体，内容与 `getCombatants` 的结果相同。 |
| `party` | 是否在小队中（`isInParty`），以及小队成员（`members`），每个成员有 `slot`、`id`、`name` 和 `ownParty`。 |
| `zone` | 当前的区域（`territoryType`）和地图（`mapId`），见下文。 |

`target`、`targetEnmity`、`party` 和 `zone` 只能通过订阅读取，没有对应的查询方法。

订阅时可以传入以下选项：

- `fields`：需要的字段，只适用于 `player` 和 `entities`。不传入时，会读取所有字段。
- `ids`：只跟踪这些实体，只适用于 `entities`。
- `intervalMs`：透镜草重新读取状态的间隔。允许的范围和默认值见 `context.limits.values` 中的 `game.watchMinMs`、`game.watchMaxMs` 和 `game.watchDefaultMs`。

```ts
function startSession(session: SessionSnapshot) {
  keep(() =>
    context.game.subscribe(
      'entities',
      (batch) => {
        for (const { value } of batch.items) {
          for (const combatant of value.entities) context.log.debug('实体', { id: combatant.id })
        }
      },
      { ids: partyIds, fields: ['name', 'hpCur', 'hpMax'], intervalMs: 1000 },
    ),
  )
}
```

订阅建立以后，第一批数据就是当前的状态，它的 `initial` 为 `true`。之后，状态变化时，以及每隔 `intervalMs`，插件都会收到最新的状态，所以收到的状态不一定与上一次不同。每一项都是完整的状态，直接用它替换之前保存的值即可。

游戏状态的订阅关心的是“现在是什么样子”，所以透镜草可能把短时间内的多次变化合并为一次，只送来最新的状态。如果你需要每一次变化，例如每一次血量的变化，请改用[游戏事件](./events.md)。

## 数据可能未知

游戏数据并不总是可用的。游戏可能刚刚启动，透镜草还没有收到相应的数据；当前的客户端版本可能不支持某项数据；回放的录制文件中也可能没有记录它。所以，每个数据字段都用 `Field<T>` 表示，它的 `state` 说明了这个字段能否使用：

| `state` | 含义 | 附带的内容 |
| --- | --- | --- |
| `ok` | 字段有值，可以使用。 | 值 `value`；观测到它的时间 `observedAt` 和时间的基准 `timeBase`；数据的来源 `from`，`memory` 表示来自内存，`packet` 表示来自数据包。 |
| `unknown` | 现在还不知道，之后可能会知道。例如区域正在加载。 | 原因 `reason`。 |
| `unavailable` | 透镜草无法提供这项数据，例如回放中没有记录它，或者读取失败。 | 原因 `reason`。 |

另外，没有请求的字段可能根本不会出现在结果中，所以 `PlayerState` 中的每个字段都是可选的。

### 未知不等于零

处理 `Field` 时，最常见的错误是把未知的值当作 `0`、空字符串或者 `false`。例如，玩家的血量为 `unknown` 时，如果显示为 `0`，用户会以为角色已经倒下了；`inCombat` 不是 `ok` 时，如果当作 `false`，插件就可能在战斗进行中结束计时。

请只在 `state` 为 `ok` 时使用 `value`，其他情况都显示为未知。你可以写一个小函数，把字段转换为“值或者 `null`”：

```ts
import type { Field } from '@ffcafe/mojito-plugin-sdk'

function known<T>(field: Field<T> | undefined): T | null {
  return field?.state === 'ok' ? field.value : null
}
```

然后，在显示时区分 `null`：

```ts
const { value: player } = await context.game.getPlayer({ fields: ['hpCur', 'hpMax'] })
const hp = known(player.hpCur)
const hpMax = known(player.hpMax)
const text = hp === null || hpMax === null ? '未知' : `${hp} / ${hpMax}`
```

注意，有些字段本身的值就可以是 `null`，例如 `targetId` 为 `null` 表示没有选中目标。所以，如果需要区分“没有目标”和“不知道有没有目标”，请直接检查 `state`，不要只依赖 `known` 的返回值。

## 样本与来源

查询和订阅得到的数据都是 `Sample<T>`。数据本身在 `value` 中，数据的出处在 `meta` 中：

- `sessionId` 和 `characterGeneration` 说明数据属于哪次会话、哪个角色；
- `source` 说明数据来自 `live` 还是 `replay`；
- `observedAt`、`timeBase` 和 `clockGeneration` 说明数据是什么时候观测到的。

如果插件同时使用多份数据，例如把一个订阅中的数据与另一个查询的结果合在一起，请先确认它们的 `sessionId`、`characterGeneration` 和 `clockGeneration` 都相同，再比较它们的时间。详见[会话、角色与时钟](./sessions.md)。

## 区域与地图

`zone` 主题中有 `territoryType` 和 `mapId` 两个字段，类型都是 `Field<number>`。`territoryType` 是当前的区域，`mapId` 是角色当前所在位置的地图。

有些区域分为多个楼层或分区，例如公馆的各个楼层，或者住宅区的普通区和扩建区，`mapId` 对应的就是当前的楼层或分区。所以，即使 `territoryType` 没有变化，`mapId` 也可能变化。如果插件要显示地图，请跟踪 `mapId`，不要只在区域变化时更新。

连接游戏时：

- 如果还不知道当前的区域，例如正在加载新的区域，两个字段都为 `unknown`。
- 如果已经知道区域，但还不知道地图，只有 `mapId` 为 `unknown`。
- 如果读取失败，两个字段都为 `unavailable`，之后读取成功时会恢复。

播放回放时，地图来自录制文件，与本机的游戏数据无关：

- 旧的录制文件中，非零的地图值保持原样，值为零的地图显示为 `unknown`。
- 只录制了数据包的文件中没有地图的记录，`mapId` 为 `unavailable`。
- 在任何回放中，切换区域以后、收到新的区域记录之前，`mapId` 都为 `unavailable`。

录制文件中没有记录下来的加载状态，在回放时无法还原。

## 目标与仇恨

从 Plugin API 2.6 起，`targetEnmity` 主题提供当前的目标和仇恨列表。使用它的插件，请把 `apiVersion` 写为 `^2.6.0`。

- `selectedId` 是玩家自己当前选中的目标。
- `hate` 是仇恨列表，`hate.targetId` 是这份列表所属的敌人。切换目标时，它可能会短暂地与 `selectedId` 不同。`hate.entries[].enmity` 是游戏中原始的数值，页面可以在同一份列表中计算百分比。
- `hater` 按照玩家自己的敌对列表的顺序，列出每个敌人的血量，以及它当前的目标。`target.value.isMe` 表示这个敌人正在以玩家自己为目标。

`hate` 和 `hater` 分别说明自己是否可用，请分别检查。使用仇恨列表之前，请确认它所属的敌人就是当前的目标：

```ts
// 在 startSession 中
keep(() =>
  context.game.subscribe('targetEnmity', ({ items }) => {
    for (const { value } of items) {
      if (
        value.hate.state === 'ok' &&
        value.selectedId.state === 'ok' &&
        value.hate.value.targetId === value.selectedId.value
      ) {
        const entries = value.hate.value.entries.map((entry) => ({ id: entry.actorId, enmity: entry.enmity }))
        context.views.set('enmity', entries)
      }
    }
  }),
)
```

## 玩家的身份

玩家的真实身份受敏感权限 `identity.read` 保护。如果插件没有获得这项权限，游戏状态中的玩家 ID 和名字都会换成只在当前会话中有效的替身身份：ID 是一个替身 ID，名字显示为种族和职业的简称。NPC、敌人和其他数据不受影响。

替身身份足以满足大多数显示的需要，例如“哪个队友的血量低”。但它在下一次会话中会变化，所以不能用来长期记录某个玩家。详见[权限](./permissions.md#缺少敏感权限时会发生什么)。

## 战斗状态

玩家的 `inCombat` 字段表示玩家自己是否在战斗中。它来自玩家自己的数据包，所以只要有 `game.read` 就能读取，不需要原始数据包或内存的权限。

还没有观测到战斗状态时，例如新的会话刚开始、更换了角色，或者在战斗中切换了区域，`inCombat` 为 `unavailable`；数据来源出现缺口以后，它变为 `unknown`，原因为 `capture_gap`。这两种情况都请把战斗状态显示为未知，不要当作脱离战斗。`inCombat` 变化时还会发出 `playerCombatChanged` 事件，详见[游戏事件](./events.md#战斗状态)。

## 小结

- 会话的状态为 `idle`、`live` 或 `replay`，`idle` 是正常的状态。会话订阅随时都能建立。
- 游戏状态和事件只在会话中存在。请在 `activate` 中只订阅会话；会话、角色或时钟变化时，取消旧的订阅、清空状态，并为新的会话建立订阅。
- `getPlayer` 和 `getCombatants` 用于查询，`game.subscribe` 用于跟踪 `player`、`target`、`targetEnmity`、`entities`、`party` 和 `zone` 的变化。
- 每个字段都是 `Field`。只在 `state` 为 `ok` 时使用它的值，其他情况显示为未知，不要当作零。
