# Reading the session and game state

Most plugins need to know what is going on in the game: who the player is, where they are, whether they are in combat, who is nearby, and which target is selected. This chapter explains how to read this information. We start with the **session**, because all game data belongs to a session. Then we cover how to query and subscribe to game state, and how to handle data that is temporarily unknown.

The permissions used in this chapter are `session.read` and `game.read`. Both are regular permissions.

## Sessions

A **session** is one connection between LookingGrass and a data source. The data source can be a running game process, or a recorded replay. A session has the following states:

| `state` | Meaning |
| --- | --- |
| `idle` | No data source is connected, for example because the game hasn't been started. |
| `live` | Reading from a running game. |
| `replay` | Playing a recorded replay. |

`idle` is a perfectly normal state. A user may start LookingGrass first and start the game a while later, or quit the game and leave LookingGrass running. Your plugin needs to switch back and forth between these states.

### Reading the session

`context.session.get()` returns the current session snapshot, and `context.session.subscribe()` delivers new snapshots when the session changes. Most of the time, what you need is the subscription:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  const subscription = context.session.subscribe((batch) => {
    for (const session of batch.items) {
      context.log.info('Session changed', { state: session.state, sessionId: session.sessionId })
    }
  })
  await subscription.ready
}
```

After the subscription is created, the plugin first receives the current snapshot once. After that, whenever the session changes, for example when the game connects or disconnects, the character changes, or the user changes the plugin's permissions, the plugin receives a new snapshot. For how subscriptions work, see [Subscriptions and batches](./subscriptions.md).

A session subscription can be created even when no game is connected, so you can safely subscribe to it in `activate`.

### What is in a session snapshot

These are the commonly used fields of a session snapshot (`SessionSnapshot`):

| Field | Content |
| --- | --- |
| `state` | `idle`, `live`, or `replay`. |
| `sessionId` | The ID of this session. It changes every time a new data source is connected, and is `null` when `idle`. |
| `characterGeneration` | The generation of the character. It increases when the character changes within the same session. |
| `login` | The login state: `unknown`, `logged-out`, or `logged-in`. |
| `character` | The `actorId` and `contentId` of the current character, or `null` if the character isn't known yet. Without `identity.read`, `actorId` is a stand-in ID and `contentId` is `null`. |
| `build` | The version of the game client. |
| `opcodeVersion` | The version LookingGrass uses to parse packets, for example `7.57`. It is `null` when no parser is available. See [Game events](./events.md#opcodeversion). |
| `region` | The region version the game client belongs to. |
| `uiLanguage`, `dataLanguage` | The language of the LookingGrass interface, and the language of the game data. |
| `capabilities` | The current state of every permission the plugin declares. See [Permissions](./permissions.md#designing-for-missing-permissions). |
| `clock` | The state of the current clock. See [Sessions, characters, and clocks](./sessions.md). |

`sessionId`, `characterGeneration`, and the clock generation together tell you where the current data belongs. After the character changes, the game restarts, or the replay clock resets, earlier data is no longer valid. This chapter only covers the most common way to handle this. For a fuller explanation, see [Sessions, characters, and clocks](./sessions.md).

## Game state exists only in a session

Game state, such as the player, entities, party, and zone, exists only while the session is `live` or `replay`. Understanding this is important for writing reliable plugins:

- When the session is `idle`, querying game state fails and subscribing to game state fails, both with the error code `unavailable`. For a subscription, this means `ready` fails. The same applies to subscriptions to [game events](./events.md) and raw packets.
- When the session or the character changes, existing game state subscriptions and event subscriptions end with the reason `stale_session`. When the time in a replay jumps far back, LookingGrass resets the clock. Game state subscriptions then end with `stale_session`, and event subscriptions end with `source_incomplete`. See [Sessions, characters, and clocks](./sessions.md#when-data-becomes-stale).

Only a session subscription can be created while the session is `idle`. So don't subscribe to game state directly in `activate` and wait for it to be established: if the user hasn't started the game yet, the subscription fails, `activate` fails with it, and the plugin can't start.

The right approach is to organize subscriptions by session:

1. Subscribe to the session in `activate`.
2. Whenever the session, the character, or the clock changes, cancel all subscriptions from the previous session and clear the state the plugin has saved.
3. If the new session isn't `idle`, create new game state and event subscriptions for it.

Let's implement this approach step by step with a plugin that shows the current zone.

### Step 1: track session changes

The `sessionId`, `characterGeneration`, and `clock.generation` in the session snapshot together decide where the data belongs. If any of them changes, all earlier data is invalid. We join them into a string that identifies the current session, and call `stopSession` and `startSession` when it changes:

```ts
import type { PluginContext, SessionSnapshot, Subscription } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  let key: string | null = null
  let subscriptions: Subscription[] = []

  // Write stopSession, startSession, and keep here, as shown in steps 2 and 3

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

`activate` only waits for the session subscription to be established. That succeeds even without a game, so the plugin can always start. When other fields of the session snapshot change, for example when the user changes a permission, `key` stays the same and the existing subscriptions are kept.

### Step 2: create and cancel subscriptions within a session

`startSession` creates subscriptions for the new session and records them in `subscriptions`. `stopSession` cancels them and resets the page to the unknown state:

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

If the plugin keeps session-related data in memory, such as an entity list or a fight in progress, clear it in `stopSession` too.

### Step 3: handle subscriptions that end in the middle of a session

A subscription can end even when the session hasn't changed. For example, when the data source is interrupted, event subscriptions end with `source_incomplete`. `keep` handles this: it creates the subscription, and subscribes again if an established subscription ends midway. If a subscription couldn't be established in the first place, it only records the reason and doesn't retry, to avoid getting stuck in an endless retry loop:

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
    // Nothing to do if the plugin is stopping, the session has changed, or the plugin cancelled the subscription itself
    if (context.signal.aborted || key !== current || !subscriptions.includes(subscription)) return
    subscriptions = subscriptions.filter((item) => item !== subscription)
    // An established subscription ended midway, for example because the data source was interrupted. Subscribe again
    if (established) keep(open)
    else context.log.warn('Subscription failed', { reason })
  })
}
```

Note that the parameter of `keep` is a **function that creates the subscription**, so that it can create the subscription again when needed.

This way, the plugin keeps up whether the user starts LookingGrass or the game first, and whether the character changes, the game quits, or the replay clock resets along the way. In the rest of this documentation, any code that subscribes to game state and events should go in `startSession` and create its subscriptions through `keep`.

## Querying the player and entities

These methods query game state directly:

- `context.game.getPlayer({ fields })` queries the player's own state.
- `context.game.getCombatants({ ids, fields, limit })` queries the surrounding entities, such as other players, NPCs, and enemies.

Like subscriptions, queries only work within a session. When the session is `idle` they fail with the error code `unavailable`. In a query, list the fields you need in `fields`. Reading only the fields you need reduces the work LookingGrass has to do:

```ts
const sample = await context.game.getPlayer({ fields: ['name', 'level', 'inCombat'] })
const { name, level } = sample.value
if (name?.state === 'ok' && level?.state === 'ok') {
  context.log.info(`${name.value}, level ${level.value}`)
}
```

Commonly used player fields are `actorId`, `name`, `classJob`, `level`, `hpCur`, `hpMax`, `mpCur`, `mpMax`, `position`, `targetId`, `inCombat`, and `statuses`. Commonly used entity fields are `name`, `objectKind`, `classJob`, `level`, `hpCur`, `hpMax`, `position`, `ownerId`, `targetId`, `cast`, and `statuses`. For the full list of fields, see [Data types](../reference/data.md).

`getCombatants` returns the entities it found in `entities`, and the requested IDs it didn't find in `missingIds`. If you don't pass `ids`, it returns all currently known entities, and `limit` caps the number returned. In the following example, `partyIds` is a group of entity IDs the plugin saved earlier:

```ts
const { value } = await context.game.getCombatants({ ids: partyIds, fields: ['name', 'hpCur', 'hpMax'] })
for (const combatant of value.entities) {
  const hp = combatant.hpCur
  context.log.info('Entity', { id: combatant.id, hp: hp?.state === 'ok' ? hp.value : null })
}
if (value.missingIds.length > 0) context.log.info('These entities are not nearby', { ids: value.missingIds })
```

A query returns a `Sample`: the data is in `value`, and where the data comes from is in `meta`. See [Samples and sources](#samples-and-sources) below. If the session changes during a query, the query fails with the error code `stale_session`. Discard the result in that case.

## Subscribing to game state

A query only gives you the state at one moment. To keep tracking changes, use `context.game.subscribe(topic, listener, options)`. It supports these topics:

| Topic | Content |
| --- | --- |
| `player` | The player's own state, with the same fields as `getPlayer`. |
| `target` | The ID of the player's currently selected target, of type `Field<number \| null>`. |
| `targetEnmity` | The current target and the enmity list. Available since Plugin API 2.6, see below. |
| `entities` | The surrounding entities, with the same content as the result of `getCombatants`. |
| `party` | Whether the player is in a party (`isInParty`), and the party members (`members`). Each member has `slot`, `id`, `name`, and `ownParty`. |
| `zone` | The current zone (`territoryType`) and map (`mapId`), see below. |

`target`, `targetEnmity`, `party`, and `zone` can only be read through subscriptions. They have no corresponding query methods.

You can pass these options when subscribing:

- `fields`: the fields you need. Only applies to `player` and `entities`. When omitted, all fields are read.
- `ids`: track only these entities. Only applies to `entities`.
- `intervalMs`: the interval at which LookingGrass re-reads the state. For the allowed range and the default, see `game.watchMinMs`, `game.watchMaxMs`, and `game.watchDefaultMs` in `context.limits.values`.

```ts
function startSession(session: SessionSnapshot) {
  keep(() =>
    context.game.subscribe(
      'entities',
      (batch) => {
        for (const { value } of batch.items) {
          for (const combatant of value.entities) context.log.debug('Entity', { id: combatant.id })
        }
      },
      { ids: partyIds, fields: ['name', 'hpCur', 'hpMax'], intervalMs: 1000 },
    ),
  )
}
```

After the subscription is created, the first batch is the current state, and its `initial` is `true`. After that, the plugin receives the latest state whenever the state changes and also every `intervalMs`, so the state you receive isn't necessarily different from the last one. Each item is a complete state, so just use it to replace the value you saved before.

A game state subscription cares about “what things look like now”, so LookingGrass may merge several changes within a short time into one and only deliver the latest state. If you need every change, such as every change in HP, use [game events](./events.md) instead.

## Data can be unknown

Game data isn't always available. The game may have just started and LookingGrass hasn't received the data yet; the current client version may not support a piece of data; or the recording of a replay may not contain it. So every data field is represented as a `Field<T>`, whose `state` tells you whether the field can be used:

| `state` | Meaning | Attached content |
| --- | --- | --- |
| `ok` | The field has a value and can be used. | The value `value`; the time it was observed, `observedAt`, and the time base, `timeBase`; and the source of the data, `from`, where `memory` means it came from memory and `packet` means it came from a packet. |
| `unknown` | Not known yet, but may become known later. For example, the zone is loading. | A reason, `reason`. |
| `unavailable` | LookingGrass can't provide this data, for example because a replay didn't record it, or because reading it failed. | A reason, `reason`. |

Also, fields that weren't requested may not appear in the result at all, so every field in `PlayerState` is optional.

### Unknown is not zero

The most common mistake when handling a `Field` is treating an unknown value as `0`, an empty string, or `false`. For example, if the player's HP is `unknown` and you show it as `0`, the user will think the character has fallen. If `inCombat` isn't `ok` and you treat it as `false`, the plugin may end its timer while combat is still going on.

Only use `value` when `state` is `ok`, and show everything else as unknown. You can write a small function that turns a field into “the value or `null`”:

```ts
import type { Field } from '@ffcafe/mojito-plugin-sdk'

function known<T>(field: Field<T> | undefined): T | null {
  return field?.state === 'ok' ? field.value : null
}
```

Then tell `null` apart when displaying:

```ts
const { value: player } = await context.game.getPlayer({ fields: ['hpCur', 'hpMax'] })
const hp = known(player.hpCur)
const hpMax = known(player.hpMax)
const text = hp === null || hpMax === null ? 'Unknown' : `${hp} / ${hpMax}`
```

Note that the value of some fields can itself be `null`. For example, a `targetId` of `null` means no target is selected. So if you need to tell “no target” apart from “don't know whether there is a target”, check `state` directly instead of relying only on the return value of `known`.

## Samples and sources

The data you get from queries and subscriptions is a `Sample<T>`. The data itself is in `value`, and where it comes from is in `meta`:

- `sessionId` and `characterGeneration` say which session and which character the data belongs to;
- `source` says whether the data comes from `live` or `replay`;
- `observedAt`, `timeBase`, and `clockGeneration` say when the data was observed.

If the plugin uses several pieces of data together, for example combining the data from a subscription with the result of another query, first make sure their `sessionId`, `characterGeneration`, and `clockGeneration` are all the same, and only then compare their times. See [Sessions, characters, and clocks](./sessions.md) for details.

## Zones and maps

The `zone` topic has two fields, `territoryType` and `mapId`, both of type `Field<number>`. `territoryType` is the current zone, and `mapId` is the map of the place where the character currently is.

Some zones are split into several floors or sections, such as the floors of a mansion, or the normal and expanded wards of a housing area. `mapId` corresponds to the current floor or section. So `mapId` can change even when `territoryType` doesn't. If your plugin shows a map, track `mapId` instead of updating only when the zone changes.

While connected to the game:

- If the current zone isn't known yet, for example while a new zone is loading, both fields are `unknown`.
- If the zone is known but the map isn't yet, only `mapId` is `unknown`.
- If reading fails, both fields are `unavailable`, and they recover when a later read succeeds.

When playing a replay, the map comes from the recording and has nothing to do with the game data on this machine:

- In old recordings, non-zero map values are kept as they are, and a map value of zero is shown as `unknown`.
- Files that only recorded packets have no map records, so `mapId` is `unavailable`.
- In any replay, after switching zones and before a new zone record arrives, `mapId` is `unavailable`.

Loading states that weren't recorded in the file can't be restored during a replay.

## Target and enmity

Since Plugin API 2.6, the `targetEnmity` topic provides the current target and the enmity list. A plugin that uses it should set `apiVersion` to `^2.6.0`.

- `selectedId` is the target the player currently has selected.
- `hate` is the enmity list, and `hate.targetId` is the enemy this list belongs to. When the target switches, it may briefly differ from `selectedId`. `hate.entries[].enmity` is the raw value from the game, and a page can calculate percentages within the same list.
- `hater` lists the HP of each enemy in the order of the player's own hostile list, along with the enemy's current target. `target.value.isMe` means this enemy is targeting the player.

`hate` and `hater` each say whether they themselves are available, so check them separately. Before using the enmity list, make sure the enemy it belongs to is the current target:

```ts
// In startSession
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

## The player's identity

The player's real identity is protected by the sensitive permission `identity.read`. If the plugin doesn't have this permission, the player ID and name in the game state are replaced with a stand-in identity that is only valid in the current session: the ID is a stand-in ID, and the name is shown as the short race and job names. NPCs, enemies, and other data are not affected.

A stand-in identity is enough for most display needs, such as “which teammate has low HP”. But it changes in the next session, so it can't be used to keep a long-term record of a player. See [Permissions](./permissions.md#what-happens-when-a-sensitive-permission-is-missing) for details.

## Combat state

The player's `inCombat` field says whether the player is in combat. It comes from the player's own packets, so `game.read` is enough to read it. You don't need the permissions for raw packets or memory.

When the combat state hasn't been observed yet, for example when a new session has just started, the character has changed, or the zone changed during combat, `inCombat` is `unavailable`. After a gap in the data source, it becomes `unknown` with the reason `capture_gap`. In both cases, show the combat state as unknown, and don't treat it as having left combat. When `inCombat` changes, a `playerCombatChanged` event is also emitted. See [Game events](./events.md#combat-state) for details.

## Summary

- A session is `idle`, `live`, or `replay`, and `idle` is a normal state. A session subscription can be created at any time.
- Game state and events exist only within a session. In `activate`, subscribe only to the session. When the session, the character, or the clock changes, cancel the old subscriptions, clear the state, and create subscriptions for the new session.
- `getPlayer` and `getCombatants` are for queries, and `game.subscribe` tracks changes to `player`, `target`, `targetEnmity`, `entities`, `party`, and `zone`.
- Every field is a `Field`. Use its value only when `state` is `ok`, show everything else as unknown, and don't treat it as zero.
