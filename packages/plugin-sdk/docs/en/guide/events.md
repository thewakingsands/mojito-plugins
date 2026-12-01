# Game events

[Game state](./game-state.md) describes “what things look like now”, such as the player's current HP. But many plugins care about “what happened”: who used which skill on whom, how much damage it did, and which status was applied or ran out. This information is provided by **game events**.

This chapter explains which events there are, how to subscribe to and filter them, what to watch out for when computing combat data, and finally how to read raw, unparsed packets.

Subscribing to events needs the `events.read` permission, which is a regular permission.

## How events differ from state

Before we start, let's compare events and state. It helps you decide which one to use:

| | Game state | Game events |
| --- | --- | --- |
| Describes | How things look at one moment | Every change that happens |
| What you receive first when subscribing | The current state | An empty batch |
| Several changes in a short time | May be merged into one | Every one is delivered |
| Good for | Showing current values, such as HP and the current zone | Statistics and records, such as damage and skill usage |

If you want to show a teammate's current HP, subscribing to game state is simpler. If you want to count the damage each person dealt in a fight, you have to use events, because no single hit may be missed.

## Subscribing to events

Subscribe to events with `context.events.subscribe(type, listener, options)`. The first argument is the type of the event. Like game state, events exist only within a session, so create event subscriptions through `keep` inside the `startSession` introduced in [Reading the session and game state](./game-state.md#game-state-exists-only-in-a-session):

```ts
function startSession(session: SessionSnapshot) {
  keep(() =>
    context.events.subscribe('castStarted', (batch) => {
      for (const { meta, value } of batch.items) {
        context.log.info('Cast started', {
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

Each item in a batch is a `Sample`: `meta` says which session the event belongs to and when it was observed, and `value` is the event itself. An event has these properties:

- `type`: the type of the event, such as `castStarted`.
- `data`: the content of the event. It differs between types of events.
- `packet`: information about the packet that produced this event, including the sequence number `seq`, the timestamp `timestamp`, the source `sourceActorId`, and the target `targetActorId`. Events that come from memory reads don't have this, see below.

### The lifecycle of an event subscription

Events exist only while the session is `live` or `replay`:

- When the session is `idle`, the subscription fails with the error code `unavailable`. The same happens when LookingGrass has no packet parser available.
- When the session or the character changes, the subscription ends with the reason `stale_session`.
- When the data source is interrupted, or the replay clock is reset, the subscription ends with the reason `source_incomplete`.

`startSession` and `keep` already handle these cases: when the session changes, the old subscriptions are cancelled and new ones are created in the new session. When the session hasn't changed but a subscription ends midway, `keep` subscribes again.

After a subscription is established, the first batch is an empty batch, and its `initial` is `true`. Only the batches after that hold events that actually happened.

To keep things short, the examples later in this chapter only show the call to `events.subscribe`. In a real plugin, put them in `startSession` too and create them through `keep`.

## Events at a glance

The table below lists all events by purpose. For the full fields of each event, see [Data types](../reference/data.md), or look at the SDK's type definition `GameEventMap` directly in your editor.

| Category | Event | When it happens |
| --- | --- | --- |
| Skills | `castStarted` | A character starts casting, including the skill being cast, the target, the duration, and the position. |
| | `castCancelled` | A cast is cancelled or interrupted. |
| | `actionEffect` | A skill takes effect, including the source, the skill, each target, and the effect on each target. |
| HP and death | `hpChanged` | A character's HP changes. `origin` says which kind of packet the value came from. |
| | `overTimeTick` | A damage-over-time or heal-over-time effect ticks once. |
| | `actorDied` | A character dies, and the character that caused the death. |
| Statuses | `statusesReplaced` | A character's status list is updated as a whole. |
| | `statusChanged` | One status slot of a character changes. |
| | `statusSlotsChanged` | After a status update, which slots changed, and which statuses appeared and which disappeared. |
| Characters | `actorProfileChanged` | A character's job, level, or owner changes. |
| | `actorMoved`, `actorPositionSet` | A character moved, or its position was set directly. |
| | `npcSpawn` | An NPC appeared. |
| | `nameplateChanged` | A character's nameplate is shown or hidden. |
| | `targetableChanged` | A character becomes targetable or untargetable. It is also emitted once when LookingGrass first sees the character. |
| | `actorControl` | An ActorControl packet related to a character was received, with the raw category and parameters. |
| Player | `playerCombatChanged` | The player enters or leaves combat. |
| | `jobGaugeChanged` | The player's job gauge changed. |
| | `playerStatsChanged` | The player's critical hit and direct hit stats changed. |
| | `cutsceneChanged` | The player starts or finishes watching a cutscene. |
| Zones and instances | `zoneChanged` | The player entered a new zone. |
| | `mapEffect` | A field effect in an instance changed. |
| | `countdownStarted`, `countdownCancelled` | Someone started or cancelled a countdown. |
| Text | `systemLogMessage` | A system message. |
| | `npcYell` | An NPC shout. |
| | `battleTalk` | An NPC dialog box in combat. |
| | `gameLog` | A chat record. Only plugins that have `identity.read` receive it. |

Many IDs in events are row numbers of game tables. For example, `actionId` corresponds to the `Action` table and `statusId` to the `Status` table. A plugin can look up their names and icons through [game data](./game-data.md).

## Subscribing to several events at once

The first argument of `events.subscribe` can also be an array, to receive several kinds of events in one subscription:

```ts
context.events.subscribe(['castStarted', 'actionEffect', 'actorDied'], (batch) => {
  for (const { value: event } of batch.items) {
    switch (event.type) {
      case 'castStarted':
        context.log.info('Cast started', { action: event.data.actionId })
        break
      case 'actionEffect':
        context.log.info('Action took effect', { action: event.data.actionId, targets: event.data.targets.length })
        break
      case 'actorDied':
        context.log.info('Died', { actor: event.data.actorId })
        break
    }
  }
})
```

In TypeScript, after you check `event.type` with `switch` or `if`, the type of `event.data` is narrowed accordingly, and the editor can suggest the fields of each event accurately.

Why not subscribe to these events separately? Because **events in the same subscription arrive in the order they happened, while the order between different subscriptions is not defined**. For example, if a skill's `actionEffect` and the `actorDied` it caused are in two subscriptions, the plugin may receive the death first and the damage that caused it afterwards. So if the plugin needs to know the order among several kinds of events, put them in the same subscription.

## Filtering events

A fight produces a very large number of events. If the plugin only cares about some of them, you can pass filter conditions when subscribing to receive only the events you need. This is more efficient than receiving all events and filtering them yourself:

| Option | Receive only | Applicable events |
| --- | --- | --- |
| `actorIds` | Events related to these characters | All events except `zoneChanged`, `mapEffect`, `systemLogMessage`, `gameLog`, and `cutsceneChanged` |
| `actionIds` | Events related to these skills | `castStarted`, `castCancelled`, and `actionEffect` |
| `statusIds` | Events related to these statuses | `statusesReplaced`, `statusChanged`, `statusSlotsChanged`, and `overTimeTick` |

The following example creates two subscriptions with filters in `startSession`. The player's own ID comes from `character.actorId` in the session snapshot:

```ts
import type { Batch, GameEvent, Sample } from '@ffcafe/mojito-plugin-sdk'

function listener(batch: Batch<Sample<GameEvent>>) {
  for (const { value: event } of batch.items) context.log.debug('Event', { type: event.type })
}

function startSession(session: SessionSnapshot) {
  // Only receive the casts of two skills
  keep(() => context.events.subscribe('castStarted', listener, { actionIds: [7, 8] }))

  // Only receive changes of two statuses related to the player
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

The filtering rules are as follows:

- When several IDs are listed in the same option, an event is received if it is related to any one of them.
- When several options are used together, an event has to satisfy every option.
- What “related” means depends on the event. For example, an `actionEffect` is received if its source or any of its targets is in `actorIds`, and a `castStarted` is received if its caster or its target is in it.
- If an option doesn't apply to one of the events in the subscription, for example `actionIds` specified for `actorDied`, the subscription fails with the error code `invalid_argument`.

Without `identity.read`, the player ID the plugin sees is a stand-in ID. An `actorIds` filter set with a stand-in ID still works, and LookingGrass converts it for you.

## Combat-related events

When computing combat data such as damage and healing, you use events such as `actionEffect`, `statusSlotsChanged`, `actorProfileChanged`, `overTimeTick`, `jobGaugeChanged`, and `playerStatsChanged`. This section covers what to watch out for when handling them.

### Combat state

The player's combat state comes from the player's own ToggleAggro packet. With the `game.read` or `events.read` permission you can read it, and you don't need the permissions for raw packets or memory.

When a valid value is first obtained, LookingGrass emits a `playerCombatChanged` event. After that, receiving the same value only updates the observation time and doesn't emit the event again. In the following cases, the player's `inCombat` becomes unknown:

- The session changed.
- The data source had a gap. Its state is then `unknown` with the reason `capture_gap`.
- The zone changed while the player was in combat, or the character receiving the data changed.

In these cases, LookingGrass does **not** send a follow-up event with the value `false`. So if the plugin relies only on `playerCombatChanged` to tell when a fight ends, it may stay stuck in “in combat”. Also subscribe to `inCombat` in the game state, and when it becomes unknown, treat the combat state as unknown too.

### Events from memory

`targetableChanged` and `cutsceneChanged` come from reading game memory, so they have no `packet`. Old recordings, or clients that lack the corresponding memory signatures, may not provide these two events. `actorProfileChanged`, `statusSlotsChanged`, and `gameLog` may also have no `packet`, so check before using it.

### Status changes

The events related to statuses are connected as follows:

- `statusesReplaced` delivers the complete status list of a character. Each status keeps the slot `slot` it was in, and status changes correspond by slot.
- `statusChanged` delivers the change of a single slot.
- `statusSlotsChanged` is delivered after a status update or a whole status list update, and if the same packet has a `statusesReplaced`, it follows `statusesReplaced`. It lists the slots whose content changed, and the statuses that appeared and disappeared, in order. When a status is refreshed, it shows up as the old status disappearing and a new status appearing.

If the plugin needs to know “when a status was applied and when it ran out”, the `changes` in `statusSlotsChanged` is usually the most convenient.

### `opcodeVersion`

Every time the game updates, the format of packets may change, and LookingGrass has to update its parser accordingly. The `opcodeVersion` in the session snapshot says which parser version LookingGrass is currently using, for example `7.57`.

If the plugin's calculations depend on the packet format of a certain version, check the session snapshot's `opcodeVersion` in `startSession`. When it doesn't match the version the plugin depends on, stop the corresponding calculations and explain the reason on the page, so that wrong results aren't shown:

```ts
const supported = new Set(['7.57'])

function startSession(session: SessionSnapshot) {
  const usable = session.opcodeVersion !== null && supported.has(session.opcodeVersion)
  context.views.set('usable', usable)
  if (!usable) return
  // Create the event subscriptions needed for the statistics …
}
```

### combat-model

If you need to compute results such as damage breakdowns, you can refer to the public [combat-model](https://github.com/thewakingsands/mojito-plugins/tree/main/packages/combat-model) in the repository, which LookingGrass's combat statistics plugin also depends on.

## Handling gaps

The data source can have gaps, and the events in a gap can never be received. Since Plugin API 2.5, an event subscription sets `gapBefore: true` on the first batch after a gap, and even when no matching event follows the gap, an empty batch with this flag may still be delivered. The batch's `complete` says whether there has been no gap from the start of the subscription until now.

A statistics plugin should mark the results for the period as incomplete when a gap occurs:

```ts
let damage = 0
let incomplete = false
context.events.subscribe('actionEffect', (batch) => {
  if (batch.gapBefore) incomplete = true
  for (const { value } of batch.items) {
    // Accumulate damage …
  }
  context.views.set('damage', { damage, incomplete })
})
```

For a detailed description of batches, see [Subscriptions and batches](./subscriptions.md#gaps-in-the-data).

## Raw packets

The vast majority of plugins only need the parsed events. If the information you need isn't in any event, you can also subscribe to the raw, unparsed packets (IPC packets) between the game client and the server.

Subscribing to raw packets needs the sensitive permission `packets.read`. If the plugin hasn't declared this permission or the user has denied it, the subscription can still be created, but receives no data. So design features that depend on raw packets as optional. See [Permissions](./permissions.md#designing-for-missing-permissions) for details.

```ts
const subscription = context.packets.subscribe(
  'ipc',
  (batch) => {
    for (const { value: packet } of batch.items) {
      context.log.debug('Packet', { opcode: packet.opcode, type: packet.type, bytes: packet.data.length })
    }
  },
  { opcodes: [0x0123] },
)
```

Each packet has a direction `direction`, a channel `channel`, an `opcode`, the type name `type` that LookingGrass recognized (`null` when it can't be recognized), the actor IDs of the source and target, and the raw bytes `data`.

When subscribing, you can filter packets with these options:

- `directions`: `recv` means packets sent from the server to the client, and `send` means packets sent by the client. By default only `recv` is received.
- `channels`: the channel of the packets. The default is `zone`, and currently only `zone` is supported.
- `opcodes`: only receive packets with these opcodes.
- `types`: only receive packets of these types.

In the following cases, the subscription fails with the error code `unavailable`:

- The session is `idle`.
- A channel other than `zone` is chosen.
- Packets sent by the client (`send`) are chosen in a replay.

Like an event subscription, a raw packet subscription ends when the session changes, and sets `gapBefore` after a gap. If you need to merge raw packets with events in the order they happened, use [ordered observations](./observations.md).

## Summary

- Events describe every change that happens and suit statistics and records. Game state describes how things look now and suits display.
- Events exist only within a session. Subscribe to events through `keep` in `startSession`, and cancel the old subscriptions when the session changes.
- When you need to know the order among several kinds of events, list them in the same subscription.
- Use `actorIds`, `actionIds`, and `statusIds` to receive only the events you need.
- `playerCombatChanged` doesn't send a follow-up event when the combat state becomes unknown, so also watch the state of `inCombat`.
- Raw packets need the sensitive permission `packets.read`, and without it the subscription receives no data.
