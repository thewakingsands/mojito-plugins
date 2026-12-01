# 游戏事件

[游戏状态](./game-state.md)描述的是“现在是什么样子”，例如玩家当前的血量。但很多插件关心的是“发生了什么”：谁对谁使用了什么技能，造成了多少伤害，哪个状态被附加或者消失了。这些信息由**游戏事件**提供。

本章介绍有哪些事件，怎样订阅和筛选它们，计算战斗数据时需要注意什么，最后简单介绍怎样读取未经解析的原始数据包。

订阅事件需要 `events.read` 权限，它是普通权限。

## 事件和状态的区别

在开始之前，我们先比较一下事件和状态，这能帮你判断应该用哪一种：

| | 游戏状态 | 游戏事件 |
| --- | --- | --- |
| 描述的是 | 某一时刻的样子 | 发生的每一次变化 |
| 订阅时首先收到 | 当前的状态 | 一个空的批次 |
| 短时间内的多次变化 | 可能合并为一次 | 每一次都会送来 |
| 适合 | 显示当前的值，例如血量、所在区域 | 统计和记录，例如伤害、技能的使用 |

如果你要显示队友当前的血量，订阅游戏状态更简单；如果你要统计一场战斗中每个人造成的伤害，就必须使用事件，因为每一次伤害都不能遗漏。

## 订阅事件

用 `context.events.subscribe(type, listener, options)` 订阅事件。第一个参数是事件的类型。和游戏状态一样，事件只在会话中存在，所以请在[读取会话与游戏状态](./game-state.md#游戏状态只在会话中存在)介绍的 `startSession` 中，通过 `keep` 建立事件订阅：

```ts
function startSession(session: SessionSnapshot) {
  keep(() =>
    context.events.subscribe('castStarted', (batch) => {
      for (const { meta, value } of batch.items) {
        context.log.info('开始咏唱', {
          caster: value.data.casterId,
          action: value.data.actionId,
          durationMs: value.data.durationMs,
          at: meta.observedAt,
        })
      }
    }),
  )
}
```

批次中的每一项都是一个 `Sample`：`meta` 说明事件属于哪次会话、是什么时候观测到的，`value` 就是事件本身。事件有以下属性：

- `type`：事件的类型，例如 `castStarted`。
- `data`：事件的内容，不同类型的事件内容不同。
- `packet`：产生这个事件的数据包的信息，包括序号 `seq`、时间戳 `timestamp`、来源 `sourceActorId` 和目标 `targetActorId`。来自内存读取的事件没有这一项，见下文。

### 事件订阅的生命周期

事件只在会话为 `live` 或 `replay` 时存在：

- 会话为 `idle` 时，订阅会失败，错误码为 `unavailable`。透镜草没有可用的数据包解析器时也是如此。
- 会话或角色发生变化时，订阅会结束，原因为 `stale_session`。
- 数据来源中断时，或者回放的时钟被重置时，订阅会结束，原因为 `source_incomplete`。

`startSession` 和 `keep` 已经处理了这些情况：会话变化时，旧的订阅被取消，新的会话中重新建立订阅；会话没有变化、订阅却中途结束时，`keep` 会重新订阅。

订阅建立以后，第一批数据是一个空的批次，它的 `initial` 为 `true`。之后的每一批才是实际发生的事件。

本章后面的例子为了简洁，只写出了 `events.subscribe` 的调用。在实际的插件中，请同样把它们放在 `startSession` 中，通过 `keep` 建立。

## 事件一览

下表按用途列出了所有的事件。每个事件的完整字段见[数据类型](../reference/data.md)，或者直接在编辑器中查看 SDK 的类型定义 `GameEventMap`。

| 分类 | 事件 | 发生的时机 |
| --- | --- | --- |
| 技能 | `castStarted` | 某个角色开始咏唱，包括咏唱的技能、目标、时长和位置。 |
| | `castCancelled` | 咏唱被取消或者被打断。 |
| | `actionEffect` | 技能生效，包括来源、技能、每个目标以及对每个目标产生的效果。 |
| 血量与死亡 | `hpChanged` | 某个角色的血量变化。`origin` 说明了这个值来自哪种数据包。 |
| | `overTimeTick` | 持续伤害或持续治疗生效了一次。 |
| | `actorDied` | 某个角色死亡，以及造成死亡的角色。 |
| 状态 | `statusesReplaced` | 某个角色的状态列表被整体更新。 |
| | `statusChanged` | 某个角色的某一个状态槽位发生了变化。 |
| | `statusSlotsChanged` | 状态更新以后，哪些槽位的内容变了，哪些状态出现、哪些状态消失。 |
| 角色 | `actorProfileChanged` | 某个角色的职业、等级或者所有者发生了变化。 |
| | `actorMoved`、`actorPositionSet` | 某个角色移动了，或者位置被直接设定。 |
| | `npcSpawn` | 一个 NPC 出现了。 |
| | `nameplateChanged` | 某个角色的名牌显示或隐藏。 |
| | `targetableChanged` | 某个角色变为可以选中或者不可选中。透镜草第一次看到这个角色时也会发出一次。 |
| | `actorControl` | 收到一个与某个角色有关的 ActorControl 数据包，内容是原始的类别和参数。 |
| 玩家 | `playerCombatChanged` | 玩家自己进入或者离开战斗。 |
| | `jobGaugeChanged` | 玩家的职业量谱发生了变化。 |
| | `playerStatsChanged` | 玩家的暴击和直击属性发生了变化。 |
| | `cutsceneChanged` | 玩家开始或者结束观看过场动画。 |
| 区域与副本 | `zoneChanged` | 玩家进入了新的区域。 |
| | `mapEffect` | 副本中的场地效果发生了变化。 |
| | `countdownStarted`、`countdownCancelled` | 有人开始或者取消了倒计时。 |
| 文字 | `systemLogMessage` | 一条系统消息。 |
| | `npcYell` | NPC 的喊话。 |
| | `battleTalk` | 战斗中 NPC 的对话框。 |
| | `gameLog` | 一条聊天记录。只有获得了 `identity.read` 的插件才能收到。 |

不少事件中的 ID 都是游戏表格中的行号，例如 `actionId` 对应 `Action` 表，`statusId` 对应 `Status` 表。插件可以通过[游戏数据](./game-data.md)查出它们的名称和图标。

## 同时订阅多种事件

`events.subscribe` 的第一个参数也可以是一个数组，在一次订阅中接收多种事件：

```ts
context.events.subscribe(['castStarted', 'actionEffect', 'actorDied'], (batch) => {
  for (const { value: event } of batch.items) {
    switch (event.type) {
      case 'castStarted':
        context.log.info('开始咏唱', { action: event.data.actionId })
        break
      case 'actionEffect':
        context.log.info('技能生效', { action: event.data.actionId, targets: event.data.targets.length })
        break
      case 'actorDied':
        context.log.info('死亡', { actor: event.data.actorId })
        break
    }
  }
})
```

在 TypeScript 中，用 `switch` 或 `if` 检查 `event.type` 以后，`event.data` 的类型也会随之确定，编辑器能准确地提示每种事件的字段。

为什么不分别订阅这些事件呢？因为**同一个订阅中的事件按发生的顺序到达，而不同订阅之间的先后顺序是不确定的**。例如，一个技能的 `actionEffect` 和它导致的 `actorDied`，如果放在两个订阅中，插件可能先收到死亡，再收到造成死亡的伤害。所以，如果插件需要知道几种事件之间的先后顺序，请把它们放在同一次订阅中。

## 筛选事件

一场战斗中的事件非常多。如果插件只关心其中的一部分，可以在订阅时传入筛选条件，只接收需要的事件。这比收到所有事件再自己过滤更高效：

| 选项 | 只接收 | 适用的事件 |
| --- | --- | --- |
| `actorIds` | 与这些角色有关的事件 | 除 `zoneChanged`、`mapEffect`、`systemLogMessage`、`gameLog` 和 `cutsceneChanged` 以外的事件 |
| `actionIds` | 与这些技能有关的事件 | `castStarted`、`castCancelled` 和 `actionEffect` |
| `statusIds` | 与这些状态有关的事件 | `statusesReplaced`、`statusChanged`、`statusSlotsChanged` 和 `overTimeTick` |

下面的例子在 `startSession` 中建立了两个带筛选条件的订阅。玩家自己的 ID 来自会话快照中的 `character.actorId`：

```ts
import type { Batch, GameEvent, Sample } from '@ffcafe/mojito-plugin-sdk'

function listener(batch: Batch<Sample<GameEvent>>) {
  for (const { value: event } of batch.items) context.log.debug('事件', { type: event.type })
}

function startSession(session: SessionSnapshot) {
  // 只接收两个技能的咏唱
  keep(() => context.events.subscribe('castStarted', listener, { actionIds: [7, 8] }))

  // 只接收与玩家自己有关的、两个状态的变化
  const playerId = session.character?.actorId
  if (playerId != null) {
    keep(() =>
      context.events.subscribe(['statusChanged', 'statusSlotsChanged'], listener, {
        actorIds: [playerId],
        statusIds: [49, 50],
      }),
    )
  }
}
```

筛选的规则如下：

- 同一个选项中列出多个 ID 时，只要事件与其中任何一个有关，就会被接收。
- 同时使用多个选项时，事件需要同时满足每一个选项。
- “有关”的含义取决于事件。例如，`actionEffect` 的来源或者任何一个目标在 `actorIds` 中，它就会被接收；`castStarted` 的咏唱者或者目标在其中，也会被接收。
- 如果某个选项不适用于订阅中的某种事件，例如为 `actorDied` 指定了 `actionIds`，订阅会失败，错误码为 `invalid_argument`。

没有 `identity.read` 时，插件看到的玩家 ID 是替身 ID。用替身 ID 设置的 `actorIds` 筛选条件仍然有效，透镜草会替你换算。

## 战斗相关的事件

计算伤害、治疗等战斗数据时，会用到 `actionEffect`、`statusSlotsChanged`、`actorProfileChanged`、`overTimeTick`、`jobGaugeChanged`、`playerStatsChanged` 等事件。这一节介绍处理它们时需要注意的地方。

### 战斗状态

玩家的战斗状态来自玩家自己的 ToggleAggro 数据包。只要有 `game.read` 或 `events.read` 权限，就可以读取它，不需要原始数据包或内存的权限。

第一次得到有效的值时，透镜草会发出 `playerCombatChanged` 事件；之后收到相同的值，只会更新观测时间，不会再发出事件。在以下情况下，玩家的 `inCombat` 会变为未知：

- 会话发生了变化。
- 数据来源出现了缺口。这时它的状态为 `unknown`，原因为 `capture_gap`。
- 切换区域时，玩家正处于战斗中，或者接收数据的角色发生了变化。

在这些情况下，透镜草**不会**补发一个值为 `false` 的事件。所以，如果插件只靠 `playerCombatChanged` 判断战斗是否结束，就可能一直停留在“战斗中”。请同时订阅游戏状态中的 `inCombat`，在它变为未知时，把战斗状态也当作未知处理。

### 来自内存的事件

`targetableChanged` 和 `cutsceneChanged` 来自对游戏内存的读取，所以没有 `packet` 一项。旧的录制文件，或者缺少相应内存特征码的客户端，可能不会提供这两个事件。`actorProfileChanged`、`statusSlotsChanged` 和 `gameLog` 也可能没有 `packet`，使用前请先检查。

### 状态的变化

与状态有关的事件之间的关系如下：

- `statusesReplaced` 送来一个角色完整的状态列表。每个状态保留了它原本所在的槽位 `slot`，状态的变化按槽位对应。
- `statusChanged` 送来单个槽位的变化。
- `statusSlotsChanged` 在状态更新或者整个状态列表更新以后送来，如果同一个数据包中有 `statusesReplaced`，它就跟在 `statusesReplaced` 之后。它列出内容变化了的槽位，以及按顺序出现和消失的状态。状态被刷新时，会表现为旧的状态消失、新的状态出现。

如果插件需要知道“某个状态什么时候被附加、什么时候消失”，`statusSlotsChanged` 中的 `changes` 通常是最方便的。

### `opcodeVersion`

游戏每次更新，数据包的格式都可能变化，透镜草需要相应地更新解析器。会话快照中的 `opcodeVersion` 说明了透镜草当前使用的解析器版本，例如 `7.57`。

如果插件的计算依赖于某个版本的数据包格式，请在 `startSession` 中检查会话快照的 `opcodeVersion`。它与插件所依赖的版本不一致时，请停止相应的计算，并在页面上说明原因，以免显示错误的结果：

```ts
const supported = new Set(['7.57'])

function startSession(session: SessionSnapshot) {
  const usable = session.opcodeVersion !== null && supported.has(session.opcodeVersion)
  context.views.set('usable', usable)
  if (!usable) return
  // 建立统计所需的事件订阅 …
}
```

### combat-model

如果需要计算伤害拆分等结果，可以参考仓库中公开的 [combat-model](https://github.com/thewakingsands/mojito-plugins/tree/main/packages/combat-model)，透镜草的战斗统计插件也依赖它。

## 处理缺口

数据来源可能出现缺口，缺口中的事件永远也收不到了。从 Plugin API 2.5 起，事件订阅会在缺口之后的第一个批次上设置 `gapBefore: true`，即使缺口之后没有符合条件的事件，也可能送来一个带有这个标记的空批次。批次的 `complete` 则说明从订阅开始到现在是否一直没有缺口。

统计类的插件应当在出现缺口时，把这段时间的结果标记为不完整：

```ts
let damage = 0
let incomplete = false
context.events.subscribe('actionEffect', (batch) => {
  if (batch.gapBefore) incomplete = true
  for (const { value } of batch.items) {
    // 累计伤害 …
  }
  context.views.set('damage', { damage, incomplete })
})
```

批次的详细说明见[订阅与批次](./subscriptions.md#数据的缺口)。

## 原始数据包

绝大多数插件只需要解析好的事件。如果你需要的信息不在任何事件中，也可以订阅游戏客户端与服务器之间未经解析的原始数据包（IPC 数据包）。

订阅原始数据包需要敏感权限 `packets.read`。如果插件没有声明这项权限，或者用户拒绝了它，订阅仍然可以建立，但不会收到任何数据。所以，请把依赖原始数据包的功能设计成可选的，详见[权限](./permissions.md#为缺少权限而设计)。

```ts
const subscription = context.packets.subscribe(
  'ipc',
  (batch) => {
    for (const { value: packet } of batch.items) {
      context.log.debug('数据包', { opcode: packet.opcode, type: packet.type, bytes: packet.data.length })
    }
  },
  { opcodes: [0x0123] },
)
```

每个数据包中有方向 `direction`、频道 `channel`、`opcode`、透镜草识别出的类型名 `type`（无法识别时为 `null`）、来源和目标的角色 ID，以及原始的字节 `data`。

订阅时可以用以下选项筛选数据包：

- `directions`：`recv` 表示服务器发给客户端的数据包，`send` 表示客户端发出的数据包。默认只接收 `recv`。
- `channels`：数据包的频道。默认为 `zone`，目前也只支持 `zone`。
- `opcodes`：只接收这些 opcode 的数据包。
- `types`：只接收这些类型的数据包。

以下情况下，订阅会失败，错误码为 `unavailable`：

- 会话为 `idle`。
- 选择了 `zone` 以外的频道。
- 在回放中选择了客户端发出的数据包（`send`）。

原始数据包的订阅与事件订阅一样，会在会话变化时结束，也会在缺口之后设置 `gapBefore`。如果需要把原始数据包与事件按发生的顺序合在一起，请使用[有序观测](./observations.md)。

## 小结

- 事件描述发生的每一次变化，适合统计和记录；游戏状态描述当前的样子，适合显示。
- 事件只在会话中存在。请在 `startSession` 中通过 `keep` 订阅事件，会话变化时取消旧的订阅。
- 需要知道几种事件之间的先后顺序时，请在同一次订阅中列出它们。
- 用 `actorIds`、`actionIds` 和 `statusIds` 只接收需要的事件。
- `playerCombatChanged` 不会在战斗状态变为未知时补发事件，请同时关注 `inCombat` 的状态。
- 原始数据包需要敏感权限 `packets.read`，没有它时订阅不会收到数据。
