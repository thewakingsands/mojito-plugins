# Data types

This page lists the structure of the data a plugin reads from LookingGrass. All of these types can be imported from `@ffcafe/mojito-plugin-sdk` with `import type`. For the methods that read this data, see the [Service API](./context.md).

## `Value` and `Json`

| Type | Values it can contain | Where it's used |
| --- | --- | --- |
| `Json` | `null`, booleans, numbers, strings, and arrays and objects made of them. | Configuration (`config`) and the extra fields of logs. |
| `Value` | All the values of `Json`, plus `bigint` and `Uint8Array`, and arrays and objects made of them. | The arguments and return values of API calls, and data passed between the backend and pages and between plugins. |

Passed values are also subject to the `transport.*` limits in `context.limits`. See the [Service API](./context.md#limits).

## `Field`

A single game data field is represented by `Field<T>`, whose `state` tells whether the field is available. For usage, see [Reading session and game state](../guide/game-state.md).

| `state` | Other fields | Meaning |
| --- | --- | --- |
| `ok` | `value`, `observedAt`, `timeBase`, `from` | The field is available. `value` is the value. `observedAt` is the time it was observed. `timeBase` is the base of that time. `from` is where the data came from: `memory` means from memory, and `packet` means from a packet. |
| `unknown` | `reason` | LookingGrass doesn't know the value for now, for example because it hasn't received the corresponding packet yet. |
| `unavailable` | `reason` | LookingGrass can't provide the value, for example because reading failed or the replay didn't record it. |

Fields that weren't requested may be absent from the result. Don't treat an `unknown` or `unavailable` field as `0`, an empty string or `false`.

## `Sample` and `SourceMeta`

Most data you get from queries and subscriptions is a `Sample<T>`, which contains the data itself, `value`, and where it came from, `meta`. For usage, see [Sessions, characters and the clock](../guide/sessions.md).

The type of `meta` is `SourceMeta`:

| Field | Type | Description |
| --- | --- | --- |
| `sessionId` | `string` | The session the data belongs to. Every time the game is connected or a replay starts playing, it's a new session. |
| `characterGeneration` | `number` | The character generation. Within the same session, it increases when the player's character changes. |
| `source` | `'live' \| 'replay'` | Whether the data comes from the running game or from a replay. |
| `observedAt` | `number` | The time (in milliseconds) at which this data was observed. |
| `timeBase` | `TimeBase` | The time base. `host-monotonic-unix` means LookingGrass's clock (when connected to the game), and `packet-unix` means the clock in the recording (when playing a replay). Both are expressed in Unix milliseconds. |
| `clockGeneration` | `number` | The clock generation. See [Clock state](#clock-state). |
| `sampleStartedAt`, `sampleEndedAt` | `number \| null` | The start and end times at which LookingGrass read memory for this sample. `null` when no memory was read. |

Before comparing the times of two pieces of data, make sure their `sessionId`, `characterGeneration` and `clockGeneration` are all the same.

## `Batch`

A subscription's callback receives a `Batch<T>` each time. For usage, see [Subscriptions and batches](../guide/subscriptions.md).

| Field | Type | Description |
| --- | --- | --- |
| `subscriptionId` | `string` | The subscription's ID. |
| `batchId` | `number` | The batch number, increasing within the same subscription. |
| `firstSeq`, `lastSeq` | `number` | The range of sequence numbers in this batch, increasing within the same subscription. |
| `initial` | `boolean` | Whether this batch is the first batch of data after the subscription was created. For session and game state, it's the current state. |
| `complete` | `boolean` | Whether the data has been complete from the start of the subscription until now. Once a gap has occurred, it stays `false`. |
| `gapBefore` | `boolean` (optional) | When `true`, it means a gap was detected before this batch. The batch may also be empty. Event and raw packet subscriptions carry this field from Plugin API 2.5. |
| `items` | `T[]` | The data in this batch, in order. |

For event and raw packet subscriptions, and for page channel subscriptions that have no value yet when created, the first batch is a batch with an empty `items` and `initial` set to `true`.

## `Subscription`

Subscription methods return a `Subscription` object. For usage, see [Subscriptions and batches](../guide/subscriptions.md).

| Member | Type | Description |
| --- | --- | --- |
| `ready` | `Promise<void>` | Resolves once the subscription has been created. If the subscription can't be created, it rejects with the corresponding error. |
| `dispose()` | `() => void` | Cancels the subscription. After that, the `reason` of `closed` is `cancelled`. |
| `closed` | `Promise<{ reason: string; error?: ApiError }>` | Resolves when the subscription ends, giving the reason it ended. It never rejects. |

For the possible values of `reason`, see [Why a subscription ended](./errors.md#why-a-subscription-ended). The `ObservationSubscription` returned by ordered observations also has `finish()`. See the [Service API](./context.md#observations).

How callbacks are handled:

- A callback can be an async function. The SDK waits for it to finish before acknowledging the batch and delivering the next one.
- For each subscription, LookingGrass waits at most 300 milliseconds each time. After a timeout, LookingGrass stops waiting for this subscription for the time being, until it has handled the data received so far, and a record is left in the plugin's log. During this time, the game state the plugin queries may already be newer than the data it's processing.
- When the backlog exceeds `queue.pluginItems`, the subscription ends with the error code `overflow`.
- When a callback throws an error or the Promise it returns is rejected, the subscription ends with `reason` set to `listener_error`.

The SDK's `iterateBatches(register)` can turn a subscription into an async iterator, which acknowledges the previous batch when it fetches the next one. See [SDK entry points](./sdk.md).

## Session snapshot

`session.get` and `session.subscribe` return a `SessionSnapshot`. For usage, see [Sessions, characters and the clock](../guide/sessions.md).

| Field | Type | Description |
| --- | --- | --- |
| `state` | `'idle' \| 'live' \| 'replay'` | `idle` means the game isn't connected, `live` means the game is connected, and `replay` means a replay is playing. |
| `sessionId` | `string \| null` | The current session's ID. `null` when `idle`. |
| `characterGeneration` | `number` | The current character's generation. |
| `process` | `{ pid, name } \| null` | The game process. Has a value only when `live`. |
| `build` | `string \| null` | The game's version. |
| `opcodeVersion` | `string \| null` | The opcode version LookingGrass uses to parse packets, for example `7.57`. `null` when there's no parser. |
| `region` | `string \| null` | The game's region. `null` when `idle`. |
| `login` | `'unknown' \| 'logged-out' \| 'logged-in'` | Whether the player has logged in to a character. |
| `character` | `{ actorId, contentId } \| null` | The current character. `null` when not logged in or unknown. |
| `uiLanguage` | `string` | The language of LookingGrass's interface. |
| `dataLanguage` | `string \| null` | The language of the game data. |
| `capabilities` | `Record<string, Capability>` | The state of each declared permission. See [Permission states](./capabilities.md#permission-states). |
| `clock` | `ClockState` | The clock's state. See below. |

When the plugin doesn't have `identity.read`, the player IDs in the snapshot are stand-in IDs, and the content ID isn't visible.

## Clock state

`clock.state()` and the `clock` of the session snapshot are a `ClockState`. For usage, see [Sessions, characters and the clock](../guide/sessions.md).

| Field | Type | Description |
| --- | --- | --- |
| `now` | `number \| null` | The current time (Unix milliseconds). `null` when the clock isn't available. |
| `base` | `TimeBase \| null` | The time base. `null` when the clock isn't available. |
| `generation` | `number` | The clock generation. It increases when a data source starts or ends (including when a replay starts playing again), and when time in a replay jumps back by more than `clock.replayBackwardResetMs` in `context.limits` (1 second by default). See [Sessions, characters and the clock](../guide/sessions.md). |
| `source` | `'live' \| 'replay' \| null` | The clock's source. `null` when the clock isn't available. |
| `paused` | `boolean` | Whether the replay is paused. |

## Game state

The topics of `game.subscribe(topic, …)`, and the value type of each topic (`GameTopics`):

| Topic | Value type | Content |
| --- | --- | --- |
| `player` | `PlayerState` | The player's own state. Each requested field is a `Field`. |
| `target` | `Field<number \| null>` | The ID of the player's current target. `null` when there's no target. |
| `targetEnmity` | `TargetEnmity` | The current target and the enmity list. Available from Plugin API 2.6. |
| `entities` | `{ entities: CombatantState[]; missingIds: number[] }` | The list of entities, and the IDs that were requested but not found. Each `CombatantState` has an `id`, and the rest are the requested fields. |
| `party` | `{ isInParty: Field<boolean>; members: Field<{ slot, id, name, ownParty }[]> }` | Whether the player is in a party, and the party members. `ownParty` tells whether the member is in the player's own party. |
| `zone` | `{ territoryType: Field<number>; mapId: Field<number> }` | The current zone and map. |

### `PlayerFields`

The `fields` of `game.getPlayer` and `game.subscribe('player', …)` are chosen from the table below. Each field in the result is a `Field`, and the type in the table is the type of `value` when it's `ok`.

| Field | Type | Description |
| --- | --- | --- |
| `actorId` | `number \| null` | The player's actor ID. |
| `contentId` | `bigint` | The player's content ID. Needs `identity.read`. |
| `name` | `string` | The name. |
| `classJob`, `level` | `number` | The job and level. |
| `race` | `number` | The row number in the `Race` table. 1 is Hyur and 8 is Viera. |
| `hpCur`, `hpMax`, `mpCur`, `mpMax` | `number` | HP and MP. |
| `gpCur`, `gpMax`, `cpCur`, `cpMax` | `number` | GP and CP. |
| `targetId` | `number \| null` | The current target. |
| `inCombat` | `boolean` | Whether the player is in combat. `unavailable` until there's a valid observation, and `unknown` after the data source has a gap. |
| `position`, `rotation` | `{ x, y, z }`, `number` | Position and facing. |
| `statuses` | `Status[]` | The statuses on the player. |
| `attributes` | `Record<string, number>` | Attributes. The keys are `strength`, `dexterity`, `vitality`, `intelligence`, `mind`, `piety`, `tenacity`, `attackPower`, `directHit`, `criticalHit`, `attackMagicPotency`, `healingMagicPotency`, `determination`, `skillSpeed` and `spellSpeed`. |
| `jobGauge` | `Value` | The job gauge. It's always `unavailable` for now. Use the `jobGaugeChanged` event instead. |

### `CombatantFields`

The `fields` of `game.getCombatants` and `game.subscribe('entities', …)` are chosen from the table below.

| Field | Type | Description |
| --- | --- | --- |
| `name` | `string` | The name. |
| `objectKind`, `subKind` | `number` | The object's kind (the kind of `GameObject`) and its sub-kind. When `objectKind` is 2, `subKind` is a `BattleNpcSubKind`. |
| `classJob`, `race`, `level` | `number` | The job, the race (valid only for players) and the level. |
| `hpCur`, `hpMax`, `mpCur`, `mpMax` | `number` | HP and MP. |
| `position`, `rotation` | `{ x, y, z }`, `number` | Position and facing. |
| `ownerId`, `parentId` | `number \| null` | The IDs of the owner and the parent object. |
| `targetId` | `number \| null` | The current target. |
| `cast` | `{ actionId, currentMs, totalMs } \| null` | The action being cast. `null` when not casting. |
| `statuses` | `Status[]` | The statuses on the entity. |
| `bNpcBase`, `bNpcName` | `number` | Row numbers in the `BNpcBase` and `BNpcName` tables. |
| `currentWorldId`, `homeWorldId` | `number` | The current world and the home world. |
| `weaponId`, `modelStatus`, `tetherId`, `animationState` | `number` | The weapon, model status, tether and animation state. |

For fields that have no meaning for a kind of object, the state is `unavailable`.

### `TargetEnmity`

| Field | Description |
| --- | --- |
| `selectedId` | `Field<number \| null>`, the target the player has currently selected. |
| `hate` | `Field<{ targetId, entries }>`, the enmity list. `targetId` is the enemy this list belongs to, and it may briefly differ from `selectedId` when the target is switched. Each item in `entries` is `{ actorId, name, enmity }`, where `enmity` is the raw value in the game. |
| `hater` | `Field<{ playerId, enemies }>`, which lists each enemy's `actorId`, `name`, `hpCur`, `hpMax` and its current target `target`, in the order of the player's own hostile list. Except for `actorId`, these are all `Field`s. `isMe` in the value of `target` means this enemy is targeting the player. |

`hate` and `hater` each tell whether they themselves are available. When the plugin doesn't have `identity.read`, the player IDs and names in them are replaced with the stand-in identity.

### Values of `zone`

`mapId` is the map of the character's current location. Some zones are divided into several floors or sections, so `mapId` may change even when `territoryType` doesn't.

- When connected to the game, if the current zone isn't known yet, `territoryType` and `mapId` are both `unknown`. If the zone is known but the map isn't yet, only `mapId` is `unknown`. If reading fails, both are `unavailable`, and they recover when a later read succeeds.
- When playing a replay, the map comes from the recording. In old recordings, a map whose value is zero is `unknown`. In files that recorded only packets, `mapId` is `unavailable`. After a zone change and before the new zone record arrives, `mapId` is also `unavailable`.

### `Status`

| Field | Type | Description |
| --- | --- | --- |
| `statusId` | `number` | The status ID. |
| `param` | `number` | The status parameter. |
| `sourceActorId` | `number \| null` | The actor that applied this status. |
| `durationMs` | `number \| null` | The duration (in milliseconds). `null` when unknown. |
| `observedAt` | `number` | The time at which this status was observed. |

## Game events

Each item delivered by `events.subscribe` is a `Sample<GameEvent>`. The structure of `GameEvent` is `{ type, data, packet }`: `type` is the event type, the structure of `data` is determined by `GameEventMap[type]`, and `packet` is `{ seq, timestamp, sourceActorId, targetActorId }` of the packet that produced this event. For `actorProfileChanged`, `statusSlotsChanged`, `gameLog`, `targetableChanged` and `cutsceneChanged`, `packet` may be absent. For usage, see [Game events](../guide/events.md).

| Event type | What it reports |
| --- | --- |
| `actorMoved` | An actor moved. Contains the new position, facing and movement type. |
| `actorPositionSet` | An actor's position and facing were set directly. |
| `actorControl` | An ActorControl command, containing the category and parameters. When `self` is `true`, it comes from an ActorControlSelf packet. |
| `actorDied` | An actor died. Contains the actor that caused the death. |
| `actorProfileChanged` | An actor's job, level or owner changed. When LookingGrass no longer remembers an actor, these are all 0. |
| `npcSpawn` | An NPC appeared. Contains the parent object, tether and animation state. |
| `nameplateChanged` | An actor's nameplate was shown or hidden. |
| `targetableChanged` | An actor became targetable or untargetable. Also sent once when an actor is first seen. |
| `castStarted` | An action started casting. Contains the action, target, cast time, and the positions of the caster and the cast. |
| `castCancelled` | A cast was cancelled. `interrupted` tells whether it was interrupted. |
| `actionEffect` | An action took effect. Contains the action, the caster, the position and `targets`. Each item in `targets` is an `EffectTarget`, containing the target's ID, position, the parsed list of effects `effects`, and the raw effect entries from the packet `rawEntries`. |
| `hpChanged` | An actor's HP changed. `origin` tells which kind of packet the data came from. `hpMax` is present only when it comes from EffectResult. When it comes from EffectResult or EffectResultBasic, `sequence` is the same as that of the corresponding `actionEffect`. |
| `overTimeTick` | One tick of damage or healing over time. When `statusId` is 0, it means the sum of all such effects on the target. |
| `statusesReplaced` | An actor's whole status list was replaced. Each status carries the slot it was in, `slot`. Older saved events may not have `slot`. |
| `statusChanged` | The status in one slot of an actor changed. `status` set to `null` means the slot was cleared. |
| `statusSlotsChanged` | After a status update, the slots whose content changed, and the statuses that appeared and disappeared, in order. When a status is refreshed, it shows up as the old status disappearing and the new one appearing. It follows the `statusesReplaced` of the same packet. |
| `jobGaugeChanged` | The player's job gauge changed. |
| `playerStatsChanged` | When the player's combat attributes change, reports the critical hit and direct hit attributes. |
| `playerCombatChanged` | The player entered or left combat. |
| `zoneChanged` | The zone changed. Contains the new zone's `territoryTypeId`. |
| `mapEffect` | A map effect (MapEffect) in a duty. Contains the director, index and state. |
| `cutsceneChanged` | The player started or finished watching a cutscene. |
| `countdownStarted` | Someone started a countdown. Contains the duration and the initiator's name. |
| `countdownCancelled` | A countdown was cancelled. |
| `systemLogMessage` | A system message, containing the message ID and parameters. |
| `npcYell` | An NPC yelled. |
| `battleTalk` | NPC dialogue in combat (BattleTalk). Contains the display duration and parameters. |
| `gameLog` | A chat or game log entry. The sender and content are raw bytes. Needs `identity.read`. |

`targetableChanged` and `cutsceneChanged` come from reading memory. Old recordings, or clients that lack the matching memory signatures, may not provide these events. For the complete definition of each field, see `GameEventMap` in the SDK.

## Raw packets

Each item delivered by `packets.subscribe` is a `Sample<Packet>`:

| Field | Type | Description |
| --- | --- | --- |
| `seq` | `number` | The packet's sequence number. |
| `timestamp` | `number` | The packet's timestamp. |
| `direction` | `'recv' \| 'send'` | `recv` means the server sent it to the client, and `send` means the client sent it. |
| `channel` | `'zone' \| 'chat' \| 'lobby'` | The channel the packet is on. |
| `opcode` | `number` | The opcode. |
| `type` | `string \| null` | The type name LookingGrass identified. `null` when it can't be identified. |
| `sourceActor`, `targetActor` | `number` | The source and target actors in the packet header. |
| `serverId` | `number` | The server ID. |
| `ipcTimestamp` | `number` | The timestamp in the IPC header. |
| `data` | `Uint8Array` | The packet's content. |

## Ordered observations

Each item delivered by `observations.subscribe` is a `Sample<Observation>`, and `Observation` is distinguished by `kind`:

| `kind` | Other fields | Content |
| --- | --- | --- |
| `packet` | `packet` | A raw packet. |
| `event` | `event` | A game event. |
| `memory` | `memory` | A memory change. See the table below. |
| `snapshotStart` | `source` | The first record of the current state. `source` is the session snapshot at that time. |
| `snapshotCombatant` | `combatant`, `presentInMemory` | One current entity. `presentInMemory` tells whether it really exists in memory. When `false`, it means the entity has only appeared in packets. |
| `snapshotPlayer` | `player` | The player's current state. |
| `snapshotParty` | `party` | The current party, `Field<{ memberCount, memberIds }>`. |
| `snapshotZone` | `territoryType`, `mapId` | The current zone and map. |
| `snapshotEnd` | None | The last record of the current state. |

`snapshot*` records appear only when `initial: true` is set. The memory change `MemoryObservation` is also distinguished by `kind`:

| `kind` | Other fields | Content |
| --- | --- | --- |
| `combatant` | `combatant` | The state of one entity. |
| `combatantRemove` | `actorId` | An entity disappeared from memory. |
| `party` | `memberCount`, `memberIds` | The party members. |
| `zone` | `territoryType`, `mapId` | The zone and map. |
| `player` | `player` | The player's state. |

For usage, see [Ordered observations](../guide/observations.md).
