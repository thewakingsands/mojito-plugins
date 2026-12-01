# 数据类型

本页列出插件从透镜草读到的数据的结构。这些类型都可以用 `import type` 从 `@ffcafe/mojito-plugin-sdk` 导入。读取这些数据的方法见[服务 API](./context.md)。

## `Value` 与 `Json`

| 类型 | 可以包含的值 | 用在哪里 |
| --- | --- | --- |
| `Json` | `null`、布尔值、数字、字符串，以及由它们组成的数组和对象。 | 配置（`config`）和日志的附加字段。 |
| `Value` | `Json` 的全部值，加上 `bigint` 和 `Uint8Array`，以及由它们组成的数组和对象。 | 调用 API 的参数和返回值，后台与页面之间、插件之间传递的数据。 |

传递的值还受 `context.limits` 中 `transport.*` 各项的限制，见[服务 API](./context.md#limits)。

## `Field`

单个游戏数据字段用 `Field<T>` 表示，它的 `state` 说明这个字段是否可用。用法见[读取会话与游戏状态](../guide/game-state.md)。

| `state` | 其他字段 | 含义 |
| --- | --- | --- |
| `ok` | `value`、`observedAt`、`timeBase`、`from` | 字段可用。`value` 是值；`observedAt` 是观测到它的时间；`timeBase` 是这个时间的基准；`from` 是数据的来源，`memory` 表示来自内存，`packet` 表示来自数据包。 |
| `unknown` | `reason` | 透镜草暂时不知道这个值，例如还没有收到相应的数据包。 |
| `unavailable` | `reason` | 透镜草无法提供这个值，例如读取失败，或者回放中没有记录它。 |

没有请求的字段可能不会出现在结果中。请不要把 `unknown` 或 `unavailable` 的字段当作 `0`、空字符串或 `false`。

## `Sample` 与 `SourceMeta`

查询和订阅得到的数据大多是 `Sample<T>`，它包含数据本身 `value` 和数据的出处 `meta`。用法见[会话、角色与时钟](../guide/sessions.md)。

`meta` 的类型为 `SourceMeta`：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `sessionId` | `string` | 数据所属的会话。每次连接游戏或开始播放回放，都是一个新的会话。 |
| `characterGeneration` | `number` | 角色的代数。同一个会话中，玩家的角色发生变化时，它会增加。 |
| `source` | `'live' \| 'replay'` | 数据来自正在运行的游戏，还是回放。 |
| `observedAt` | `number` | 观测到这份数据的时间（毫秒）。 |
| `timeBase` | `TimeBase` | 时间的基准。`host-monotonic-unix` 表示透镜草的时钟（连接游戏时），`packet-unix` 表示录制文件中的时钟（播放回放时），它们都以 Unix 毫秒表示。 |
| `clockGeneration` | `number` | 时钟的代数，见[时钟状态](#时钟状态)。 |
| `sampleStartedAt`、`sampleEndedAt` | `number \| null` | 透镜草为这份样本读取内存的开始和结束时间，没有读取内存时为 `null`。 |

比较两份数据的时间之前，请先确认它们的 `sessionId`、`characterGeneration` 和 `clockGeneration` 都相同。

## `Batch`

订阅的回调每次收到一个 `Batch<T>`。用法见[订阅与批次](../guide/subscriptions.md)。

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `subscriptionId` | `string` | 订阅的 ID。 |
| `batchId` | `number` | 批次的编号，在同一个订阅中递增。 |
| `firstSeq`、`lastSeq` | `number` | 这一批数据的序号范围，在同一个订阅中递增。 |
| `initial` | `boolean` | 这一批是否是订阅建立后的第一批数据。对于会话和游戏状态，它就是当前的状态。 |
| `complete` | `boolean` | 从订阅开始到现在，数据是否一直完整。出现过一次缺口以后，它就会一直为 `false`。 |
| `gapBefore` | `boolean`（可选） | 为 `true` 时，表示在这一批数据之前检测到了一个缺口。这一批也可能是空的。事件和原始数据包的订阅从 Plugin API 2.5 开始带有这个字段。 |
| `items` | `T[]` | 这一批数据，按顺序排列。 |

事件和原始数据包的订阅，以及建立时还没有值的页面 channel 订阅，第一批是一个 `items` 为空、`initial` 为 `true` 的批次。

## `Subscription`

订阅方法返回一个 `Subscription` 对象。用法见[订阅与批次](../guide/subscriptions.md)。

| 成员 | 类型 | 说明 |
| --- | --- | --- |
| `ready` | `Promise<void>` | 订阅建立后完成。订阅没能建立时，它以相应的错误拒绝。 |
| `dispose()` | `() => void` | 取消订阅。之后 `closed` 的 `reason` 为 `cancelled`。 |
| `closed` | `Promise<{ reason: string; error?: ApiError }>` | 订阅结束时完成，说明结束的原因。它不会被拒绝。 |

`reason` 的可能取值见[订阅结束的原因](./errors.md#订阅结束的原因)。有序观测返回的 `ObservationSubscription` 还有 `finish()`，见[服务 API](./context.md#observations)。

回调的处理方式：

- 回调可以是异步函数。SDK 等它完成以后，才会确认这一批并送出下一批。
- 对每个订阅，透镜草每次最多等待 300 毫秒。超时以后，透镜草会暂时不再等待这个订阅，直到它处理完当时已经收到的数据为止，插件日志中也会留下一条记录。在这段时间里，插件查询到的游戏状态可能已经比它正在处理的数据更新。
- 积压的数据超过 `queue.pluginItems` 时，订阅结束，错误码为 `overflow`。
- 回调抛出错误，或者返回的 Promise 被拒绝时，订阅结束，`reason` 为 `listener_error`。

SDK 导出的 `iterateBatches(register)` 可以把订阅转换为异步迭代器，取下一批时会确认上一批，见 [SDK 入口](./sdk.md)。

## 会话快照

`session.get` 和 `session.subscribe` 返回 `SessionSnapshot`。用法见[会话、角色与时钟](../guide/sessions.md)。

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `state` | `'idle' \| 'live' \| 'replay'` | `idle` 表示没有连接游戏，`live` 表示连接着游戏，`replay` 表示正在播放回放。 |
| `sessionId` | `string \| null` | 当前会话的 ID，`idle` 时为 `null`。 |
| `characterGeneration` | `number` | 当前角色的代数。 |
| `process` | `{ pid, name } \| null` | 游戏进程，只在 `live` 时有值。 |
| `build` | `string \| null` | 游戏的版本。 |
| `opcodeVersion` | `string \| null` | 透镜草解析数据包所用的 opcode 版本，例如 `7.57`；没有解析器时为 `null`。 |
| `region` | `string \| null` | 游戏的区域，`idle` 时为 `null`。 |
| `login` | `'unknown' \| 'logged-out' \| 'logged-in'` | 玩家是否已经登录角色。 |
| `character` | `{ actorId, contentId } \| null` | 当前的角色，未登录或者不知道时为 `null`。 |
| `uiLanguage` | `string` | 透镜草界面的语言。 |
| `dataLanguage` | `string \| null` | 游戏数据的语言。 |
| `capabilities` | `Record<string, Capability>` | 每项已声明权限的状态，见[权限的状态](./capabilities.md#权限的状态)。 |
| `clock` | `ClockState` | 时钟的状态，见下文。 |

插件没有获得 `identity.read` 时，快照中的玩家 ID 是替身 ID，也看不到 content ID。

## 时钟状态

`clock.state()` 和会话快照的 `clock` 是 `ClockState`。用法见[会话、角色与时钟](../guide/sessions.md)。

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `now` | `number \| null` | 当前的时间（Unix 毫秒），时钟不可用时为 `null`。 |
| `base` | `TimeBase \| null` | 时间的基准，时钟不可用时为 `null`。 |
| `generation` | `number` | 时钟的代数。数据来源开始或结束（包括重新开始播放回放）时，以及回放中的时间向前跳回超过 `context.limits` 中的 `clock.replayBackwardResetMs`（默认为 1 秒）时，它会增加，见[会话、角色与时钟](../guide/sessions.md)。 |
| `source` | `'live' \| 'replay' \| null` | 时钟的来源，时钟不可用时为 `null`。 |
| `paused` | `boolean` | 回放是否已暂停。 |

## 游戏状态

`game.subscribe(topic, …)` 的各个主题，以及每个主题的值的类型（`GameTopics`）：

| 主题 | 值的类型 | 内容 |
| --- | --- | --- |
| `player` | `PlayerState` | 玩家自己的状态。每个请求的字段都是一个 `Field`。 |
| `target` | `Field<number \| null>` | 玩家当前的目标的 ID，没有目标时为 `null`。 |
| `targetEnmity` | `TargetEnmity` | 当前的目标和仇恨列表，从 Plugin API 2.6 开始提供。 |
| `entities` | `{ entities: CombatantState[]; missingIds: number[] }` | 实体的列表，以及请求了、但没有找到的 ID。每个 `CombatantState` 都有 `id`，其余是请求的字段。 |
| `party` | `{ isInParty: Field<boolean>; members: Field<{ slot, id, name, ownParty }[]> }` | 是否在小队中，以及小队成员。`ownParty` 表示这名成员是否在玩家自己的小队中。 |
| `zone` | `{ territoryType: Field<number>; mapId: Field<number> }` | 当前的区域和地图。 |

### `PlayerFields`

`game.getPlayer` 和 `game.subscribe('player', …)` 的 `fields` 从下表中选择。结果中的每个字段都是一个 `Field`，下表的类型是 `ok` 时 `value` 的类型。

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `actorId` | `number \| null` | 玩家的角色 ID。 |
| `contentId` | `bigint` | 玩家的 content ID，需要 `identity.read`。 |
| `name` | `string` | 名字。 |
| `classJob`、`level` | `number` | 职业和等级。 |
| `race` | `number` | `Race` 表中的行号，1 为 Hyur，8 为 Viera。 |
| `hpCur`、`hpMax`、`mpCur`、`mpMax` | `number` | HP 和 MP。 |
| `gpCur`、`gpMax`、`cpCur`、`cpMax` | `number` | GP 和 CP。 |
| `targetId` | `number \| null` | 当前的目标。 |
| `inCombat` | `boolean` | 是否在战斗中。还没有有效的观测时为 `unavailable`，数据来源出现缺口以后为 `unknown`。 |
| `position`、`rotation` | `{ x, y, z }`、`number` | 位置和朝向。 |
| `statuses` | `Status[]` | 身上的状态。 |
| `attributes` | `Record<string, number>` | 属性，键为 `strength`、`dexterity`、`vitality`、`intelligence`、`mind`、`piety`、`tenacity`、`attackPower`、`directHit`、`criticalHit`、`attackMagicPotency`、`healingMagicPotency`、`determination`、`skillSpeed` 和 `spellSpeed`。 |
| `jobGauge` | `Value` | 职业量谱。目前始终为 `unavailable`，请改用 `jobGaugeChanged` 事件。 |

### `CombatantFields`

`game.getCombatants` 和 `game.subscribe('entities', …)` 的 `fields` 从下表中选择。

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `name` | `string` | 名字。 |
| `objectKind`、`subKind` | `number` | 对象的种类（`GameObject` 的 kind）和子类。`objectKind` 为 2 时，`subKind` 是 `BattleNpcSubKind`。 |
| `classJob`、`race`、`level` | `number` | 职业、种族（只对玩家有效）和等级。 |
| `hpCur`、`hpMax`、`mpCur`、`mpMax` | `number` | HP 和 MP。 |
| `position`、`rotation` | `{ x, y, z }`、`number` | 位置和朝向。 |
| `ownerId`、`parentId` | `number \| null` | 主人和父对象的 ID。 |
| `targetId` | `number \| null` | 当前的目标。 |
| `cast` | `{ actionId, currentMs, totalMs } \| null` | 正在咏唱的技能，没有咏唱时为 `null`。 |
| `statuses` | `Status[]` | 身上的状态。 |
| `bNpcBase`、`bNpcName` | `number` | `BNpcBase` 和 `BNpcName` 表中的行号。 |
| `currentWorldId`、`homeWorldId` | `number` | 当前所在的服务器和原始服务器。 |
| `weaponId`、`modelStatus`、`tetherId`、`animationState` | `number` | 武器、模型状态、连线和动画状态。 |

对某种对象没有意义的字段，状态为 `unavailable`。

### `TargetEnmity`

| 字段 | 说明 |
| --- | --- |
| `selectedId` | `Field<number \| null>`，玩家自己当前选中的目标。 |
| `hate` | `Field<{ targetId, entries }>`，仇恨列表。`targetId` 是这份列表所属的敌人，切换目标时可能短暂地与 `selectedId` 不同；`entries` 中每一项为 `{ actorId, name, enmity }`，`enmity` 是游戏中原始的数值。 |
| `hater` | `Field<{ playerId, enemies }>`，按玩家自己的敌对列表的顺序，列出每个敌人的 `actorId`、`name`、`hpCur`、`hpMax`，以及它当前的目标 `target`。除 `actorId` 以外，这些都是 `Field`；`target` 的值中的 `isMe` 表示这个敌人正在以玩家自己为目标。 |

`hate` 和 `hater` 分别说明自己是否可用。插件没有获得 `identity.read` 时，其中的玩家 ID 和名字会换成替身身份。

### `zone` 的取值

`mapId` 是角色当前所在位置的地图。有些区域分为多个楼层或分区，所以即使 `territoryType` 没有变化，`mapId` 也可能变化。

- 连接游戏时，如果还不知道当前的区域，`territoryType` 和 `mapId` 都为 `unknown`；如果已经知道区域、但还不知道地图，只有 `mapId` 为 `unknown`；如果读取失败，它们都为 `unavailable`，之后读取成功时会恢复。
- 播放回放时，地图来自录制文件：旧的录制文件中，值为零的地图为 `unknown`；只录制了数据包的文件中，`mapId` 为 `unavailable`；切换区域以后、收到新的区域记录之前，`mapId` 也为 `unavailable`。

### `Status`

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `statusId` | `number` | 状态的 ID。 |
| `param` | `number` | 状态的参数。 |
| `sourceActorId` | `number \| null` | 附加这个状态的角色。 |
| `durationMs` | `number \| null` | 持续时间（毫秒），不知道时为 `null`。 |
| `observedAt` | `number` | 观测到这个状态的时间。 |

## 游戏事件

`events.subscribe` 送出的每一项都是 `Sample<GameEvent>`。`GameEvent` 的结构为 `{ type, data, packet }`：`type` 是事件类型，`data` 的结构由 `GameEventMap[type]` 决定，`packet` 是产生这个事件的数据包的 `{ seq, timestamp, sourceActorId, targetActorId }`。`actorProfileChanged`、`statusSlotsChanged`、`gameLog`、`targetableChanged` 和 `cutsceneChanged` 的 `packet` 可能不存在。用法见[游戏事件](../guide/events.md)。

| 事件类型 | 报告的内容 |
| --- | --- |
| `actorMoved` | 角色移动了，包含新的位置、朝向和移动类型。 |
| `actorPositionSet` | 角色的位置和朝向被直接设置。 |
| `actorControl` | 一条 ActorControl 指令，包含类别和参数。`self` 为 `true` 时，它来自 ActorControlSelf 数据包。 |
| `actorDied` | 角色死亡，包含造成死亡的角色。 |
| `actorProfileChanged` | 角色的职业、等级或主人发生了变化。透镜草不再记得某个角色时，这几项都为 0。 |
| `npcSpawn` | NPC 出现，包含父对象、连线和动画状态。 |
| `nameplateChanged` | 角色的名牌显示或者隐藏。 |
| `targetableChanged` | 角色变为可以选中或者不可选中。第一次见到某个角色时也会发送一次。 |
| `castStarted` | 开始咏唱技能，包含技能、目标、咏唱时间，以及施法者和咏唱的位置。 |
| `castCancelled` | 咏唱被取消，`interrupted` 表示是否被打断。 |
| `actionEffect` | 技能生效，包含技能、施放者、位置和 `targets`。`targets` 中的每一项是 `EffectTarget`，包含目标的 ID、位置、解析后的效果列表 `effects`，以及数据包中原始的效果条目 `rawEntries`。 |
| `hpChanged` | 角色的 HP 发生变化，`origin` 说明数据来自哪种数据包。只有来自 EffectResult 时才有 `hpMax`；来自 EffectResult 和 EffectResultBasic 时，`sequence` 与对应的 `actionEffect` 相同。 |
| `overTimeTick` | 持续伤害或持续恢复的一次生效。`statusId` 为 0 时，表示目标身上所有此类效果的总和。 |
| `statusesReplaced` | 角色的状态列表被整体替换，每个状态带有原本所在的槽位 `slot`。较旧的已保存事件中可能没有 `slot`。 |
| `statusChanged` | 角色某个槽位的状态发生了变化，`status` 为 `null` 表示这个槽位被清空。 |
| `statusSlotsChanged` | 状态更新以后，内容发生变化的槽位，以及按顺序出现和消失的状态。状态被刷新时，表现为旧的状态消失、新的状态出现。它跟在同一个数据包的 `statusesReplaced` 之后。 |
| `jobGaugeChanged` | 玩家的职业量谱发生了变化。 |
| `playerStatsChanged` | 玩家的战斗属性变化时，报告暴击和直击属性。 |
| `playerCombatChanged` | 玩家自己进入或者离开战斗。 |
| `zoneChanged` | 切换了区域，包含新区域的 `territoryTypeId`。 |
| `mapEffect` | 副本中的地图效果（MapEffect），包含 director、索引和状态。 |
| `cutsceneChanged` | 玩家开始或者结束观看过场动画。 |
| `countdownStarted` | 有人开始了倒计时，包含时长和发起者的名字。 |
| `countdownCancelled` | 倒计时被取消。 |
| `systemLogMessage` | 一条系统消息，包含消息 ID 和参数。 |
| `npcYell` | NPC 喊话。 |
| `battleTalk` | 战斗中的 NPC 对话（BattleTalk），包含显示的时长和参数。 |
| `gameLog` | 一条聊天或游戏日志，发送者和内容是原始的字节。需要 `identity.read`。 |

`targetableChanged` 和 `cutsceneChanged` 来自对内存的读取，旧的录制文件，或者缺少相应内存特征码的客户端，可能不会提供这些事件。各个字段的完整定义见 SDK 中的 `GameEventMap`。

## 原始数据包

`packets.subscribe` 送出的每一项都是 `Sample<Packet>`：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `seq` | `number` | 数据包的序号。 |
| `timestamp` | `number` | 数据包的时间戳。 |
| `direction` | `'recv' \| 'send'` | `recv` 表示服务器发给客户端，`send` 表示客户端发出。 |
| `channel` | `'zone' \| 'chat' \| 'lobby'` | 数据包所在的频道。 |
| `opcode` | `number` | opcode。 |
| `type` | `string \| null` | 透镜草识别出的类型名称，无法识别时为 `null`。 |
| `sourceActor`、`targetActor` | `number` | 数据包头部中的来源和目标角色。 |
| `serverId` | `number` | 服务器 ID。 |
| `ipcTimestamp` | `number` | IPC 头部中的时间戳。 |
| `data` | `Uint8Array` | 数据包的内容。 |

## 有序观测

`observations.subscribe` 送出的每一项都是 `Sample<Observation>`，`Observation` 用 `kind` 区分：

| `kind` | 其他字段 | 内容 |
| --- | --- | --- |
| `packet` | `packet` | 一个原始数据包。 |
| `event` | `event` | 一个游戏事件。 |
| `memory` | `memory` | 一次内存变化，见下表。 |
| `snapshotStart` | `source` | 当前状态的第一条记录，`source` 是当时的会话快照。 |
| `snapshotCombatant` | `combatant`、`presentInMemory` | 当前的一个实体。`presentInMemory` 表示它是否确实存在于内存中，为 `false` 时表示它只在数据包中出现过。 |
| `snapshotPlayer` | `player` | 玩家当前的状态。 |
| `snapshotParty` | `party` | 当前的小队，`Field<{ memberCount, memberIds }>`。 |
| `snapshotZone` | `territoryType`、`mapId` | 当前的区域和地图。 |
| `snapshotEnd` | 无 | 当前状态的最后一条记录。 |

`snapshot*` 只在设置了 `initial: true` 时出现。内存变化 `MemoryObservation` 也用 `kind` 区分：

| `kind` | 其他字段 | 内容 |
| --- | --- | --- |
| `combatant` | `combatant` | 一个实体的状态。 |
| `combatantRemove` | `actorId` | 一个实体从内存中消失。 |
| `party` | `memberCount`、`memberIds` | 小队成员。 |
| `zone` | `territoryType`、`mapId` | 区域和地图。 |
| `player` | `player` | 玩家的状态。 |

用法见[有序观测](../guide/observations.md)。
