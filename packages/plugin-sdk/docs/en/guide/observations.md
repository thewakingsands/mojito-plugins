# Ordered observations

> The features in this chapter are available from Plugin API 2.2. A plugin that uses them should set `apiVersion` in its manifest to `^2.2.0` or higher.

Most plugins only need to subscribe to events, game state or raw packets separately. But some plugins need a **complete, ordered record**, for example writing the course of a fight to a log file for other tools to analyze. This chapter covers ordered observations, designed for that need, and how to save the record to a file the user chooses.

## Why ordered observations

LookingGrass gets data from the game in three ways: packets sent by the server, events LookingGrass parses from the packets, and state LookingGrass reads from the game's memory. A plugin can subscribe to each of them separately, for example with `context.events.subscribe` for events and `context.game.subscribe` for the party.

The problem with separate subscriptions is that **there is no defined order between different subscriptions**. Even when two pieces of data have the same timestamp, which callback is called first is undefined. So if a plugin subscribes to both "actor died" events and party changes, it can't tell whether an actor was still in the party at the moment it died. For a plugin that displays a statistic, this usually doesn't matter; but for a plugin that needs to record the whole process faithfully, it's a problem.

Ordered observations solve this. `context.observations.subscribe` puts the packets, events and memory changes you choose into **one subscription**, in the order they appeared in the data source. Within this subscription, the order of the data is the order in which it appeared in the data source.

## A first example

The following background receives "actor died" events and party member changes in the same subscription:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  const subscription = context.observations.subscribe(
    { events: { types: ['actorDied'] }, memory: ['party'] },
    (batch) => {
      for (const { meta, value } of batch.items) {
        if (value.kind === 'event' && value.event.type === 'actorDied') {
          context.log.info('Actor died', { at: meta.observedAt, actorId: value.event.data.actorId })
        } else if (value.kind === 'memory' && value.memory.kind === 'party') {
          context.log.info('Party changed', { at: meta.observedAt, members: value.memory.memberIds })
        }
      }
    },
  )
  subscription.ready.catch((error) => context.log.warn('Unable to establish the ordered observation', { error: String(error) }))
}
```

The first parameter of `subscribe` is called the `selection`, and it says which data to receive. Each item the callback receives is a `Sample`: `meta` says where the data came from, and `value` is one observation record. The record's `kind` says which kind of data it is, and TypeScript infers the types of the other fields from `kind`.

This example is only meant to show how to write a subscription. An ordered observation subscription covers only one data source, and ends when that data source ends; see [Subscription lifecycle](#subscription-lifecycle) below for details.

## Choosing data

A `selection` must choose at least one of `packets`, `events` and `memory`:

| Field | Content |
| --- | --- |
| `packets` | Raw packets. You can filter with `directions`, `channels`, `opcodes` and `types`, written the same way as in `context.packets.subscribe`. By default, only zone-channel packets sent from the server to the client are received. |
| `events` | Game events. `types` is a list of event types, and `filters` can filter by `actorIds`, `actionIds` and `statusIds`, written the same way as in `context.events.subscribe`. |
| `memory` | State changes in memory. You can choose one or more of `combatant` (entities), `party`, `zone` and `player`. |
| `initial` | When set to `true`, the subscription first sends the current state; see below. |

### Required permissions

Which permissions you need depends on which data you choose:

| Selection | Required permission |
| --- | --- |
| `packets` | `packets.read` |
| `events` | `events.read` |
| `memory` | `game.read` |
| `initial: true` | `game.read` and `session.read` |

Note that choosing `memory` requires the `game.read` permission. Ordered observations send state that LookingGrass has organized from memory, and the plugin doesn't read game memory directly, so `memory.read` isn't needed.

`packets.read` is a sensitive permission. When `packets` is chosen and the plugin hasn't declared this permission, or the user has denied it, the subscription fails with the error code `unavailable`. This differs from `context.packets.subscribe`, which can still be established without the permission and just receives no data.

### The player's real identity

If the plugin has been granted the `identity.read` permission, the player IDs and names in the subscription are real; otherwise they are replaced by stand-in identities that are only used within the current session, the same as in other subscriptions. See [Permissions](./permissions.md) for details.

When the plugin has been granted `identity.read` and has chosen `events`, `memory` or `initial`, the subscription also depends on this permission: if the user revokes it during recording, the subscription ends with the error code `unavailable`. This way, after the user revokes the permission, real identities that haven't been sent yet are no longer handed to the plugin.

So if your record needs to contain players' real identities, check whether this permission is currently available before starting to record:

```ts
const identity = context.capabilities.get()['identity.read']
if (identity?.state !== 'available') {
  // Tell the user: reading character identities isn't authorized, so players in the record will appear as stand-ins
}
```

## Kinds of observation records

The callback can receive these kinds of records:

| `kind` | Content |
| --- | --- |
| `packet` | A raw packet, in `packet`. |
| `event` | A game event, in `event`, with the same structure as received by an event subscription. |
| `memory` | A state change in memory, in `memory`; see the table below. |
| `snapshotStart`, `snapshotCombatant`, `snapshotPlayer`, `snapshotParty`, `snapshotZone`, `snapshotEnd` | The current state. They appear only when `initial: true` is set; see below. |

The `memory.kind` in a `memory` record can be:

| `memory.kind` | Content |
| --- | --- |
| `combatant` | The latest state of an entity, in `combatant`. |
| `combatantRemove` | An entity disappeared from memory, and `actorId` is its ID. You receive this record when you choose `combatant`. |
| `party` | The party size `memberCount` and the member IDs `memberIds`. |
| `zone` | The current zone `territoryType` and map `mapId`. |
| `player` | The player's own state, in `player`. |

## The current state

A complete record usually needs to start from "what the state was when recording began". For example, to record party changes, you first need to know who is in the party now. After you set `initial: true`, the subscription sends the current state before sending any other data.

The current state consists of a group of records, beginning with `snapshotStart` and ending with `snapshotEnd`:

1. `snapshotStart`: its `source` is the session snapshot at that moment.
2. One `snapshotCombatant` per entity. Its `presentInMemory` says whether the entity actually exists in game memory; when it is `false`, LookingGrass has only seen it in packets.
3. `snapshotPlayer`, `snapshotParty` and `snapshotZone`: the state of the player, the party and the zone. Their values are `Field`, which may be unknown.
4. `snapshotEnd`: the current state ends here, and all later records are new changes.

These records may arrive in several batches, so rely on `snapshotEnd` to tell whether the current state has been fully received:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export function watchParty(context: PluginContext) {
  let members: number[] | null = null
  let ready = false
  return context.observations.subscribe({ memory: ['party'], initial: true }, (batch) => {
    for (const { value } of batch.items) {
      switch (value.kind) {
        case 'snapshotParty':
          // In the current state, the party may also be unknown
          members = value.party.state === 'ok' ? value.party.value.memberIds : null
          break
        case 'snapshotEnd':
          ready = true
          break
        case 'memory':
          if (value.memory.kind === 'party') members = value.memory.memberIds
          break
      }
    }
    if (ready) context.views.set('party', members)
  })
}
```

A few more things to know about the current state:

- The current state is organized by LookingGrass from records that have already appeared in the data source, and LookingGrass doesn't read the game again at that moment. So it contains only fields that were actually observed. When rebuilding state, use only these fields, and tell apart entities whose `presentInMemory` is `true` from those where it is `false`.
- If the data source doesn't have a clock yet, the current state is delayed until the data source has a clock and is about to send its first record.
- A subscription established when no game is connected sends the current state just before the next data source sends its first record. At that point LookingGrass hasn't observed any data yet, so there are no entities and every field is unknown. If the data source ends before sending its first record, for example an empty replay, there is no current state.

## Subscription lifecycle

An ordered observation subscription covers only **one data source**.

- A subscription established while connected to the game or playing a replay starts recording from the current data source.
- A subscription established when no game is connected can also be established successfully. It waits for the next data source and starts recording from there.
- When the data source ends normally, for example when a replay finishes or the connection is stopped normally, the subscription also ends normally, and the reason in `closed` is `completed`.

### Acknowledgement and `finish()`

As with other subscriptions, if the callback returns a Promise, the SDK waits for it to finish before acknowledging the batch and sending the next one. For a plugin that writes files, this means that as long as you `await` the write in the callback, a batch has already been written to the file by the time it is acknowledged.

If the plugin wants to end recording itself, for example because the user clicked “停止” (Stop), call `finish()` on the subscription object. It differs from `dispose()` as follows:

- `finish()` makes the subscription stop receiving new data and waits until every batch already received has been acknowledged, then the subscription ends normally with the reason `completed`. The Promise returned by `finish()` resolves at that point. If the subscription ends for another reason, this Promise rejects.
- `dispose()` cancels the subscription immediately without waiting for data that hasn't been processed, with the reason `cancelled`.

### When the record is no longer complete

In the following cases, the subscription ends early, and the record is no longer complete:

| Reason | Error code |
| --- | --- |
| The data source had a gap, ended because of an error, or LookingGrass restarted packet parsing | `source_incomplete` |
| Time in the replay jumped back | `clock_reset` |
| LookingGrass connected to a new data source, or the character changed | `stale_session` |
| The user revoked a permission the subscription needs | `unavailable` |
| The backlog of data exceeded the limit | `overflow` |

You can tell a normal end from an early one through `closed`:

```ts
void subscription.closed.then((result) => {
  if (result.reason === 'completed') context.log.info('The data source has ended, and the record is complete')
  else context.log.warn('The record is incomplete', { reason: result.reason, error: result.error?.message ?? null })
})
```

For session, character and clock changes, see [Sessions, characters and clocks](./sessions.md).

## Saving to a file the user chooses

Once a record is written, it usually needs to be handed to the user. `context.host.openWriteFile` opens the system's save dialog and lets the user choose the file's location and name. It requires no permission, because every save is confirmed by the user in person. This method is available from Plugin API 2.2.

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function save(context: PluginContext) {
  const file = await context.host.openWriteFile({ extensions: ['txt'] })
  if (!file) return // The user cancelled
  const encoder = new TextEncoder()
  await file.write(encoder.encode('First line\n'))
  await file.write(encoder.encode('Second line\n'))
  await file.close()
  context.log.info('Saved', { name: file.name })
}
```

- `extensions` are the extensions the user can choose in the save dialog. They can only use letters and digits, without a dot.
- When the user cancels, `openWriteFile` returns `null`.
- After the user confirms, you get a write object. Its `name` is the file name, without the directory it's in.
- When each `await file.write(bytes)` completes, that chunk of data has been written to the file. Multiple calls to `write` are written in the order they were called. When writing a large file, write it in several chunks.
- `await file.close()` returns after all earlier writes have finished and the file has been closed. Calling `write` after closing fails with the error code `cancelled`.
- The write object is only valid within this activation. When the plugin stops, close any files that are still open in the cleanup function.

## Example: Recording party changes

Now let's put the earlier material together and write a plugin that records party changes in the order they happen. When the user clicks “开始” (Start), it opens the save dialog, first writes the current party members, then writes each later change, until the user clicks “停止” or the data source ends. The plugin needs the `game.read` and `session.read` permissions.

### The recording function

First is the function that does the recording. It opens the file, establishes the subscription, and returns a few values for the caller:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

async function recordParty(context: PluginContext) {
  const file = await context.host.openWriteFile({ extensions: ['txt'] })
  if (!file) return null
  const encoder = new TextEncoder()
  let initialized = false
  const subscription = context.observations.subscribe({ memory: ['party'], initial: true }, async (batch) => {
    for (const { value } of batch.items) {
      if (value.kind === 'snapshotEnd') initialized = true
      if (value.kind === 'snapshotParty' && value.party.state === 'ok')
        await file.write(encoder.encode(`${value.party.value.memberIds.join(',')}\n`))
      if (initialized && value.kind === 'memory' && value.memory.kind === 'party')
        await file.write(encoder.encode(`${value.memory.memberIds.join(',')}\n`))
    }
  })
  const done = subscription.closed.then(async (result) => {
    await file.close()
    if (result.reason !== 'completed') throw new Error(result.error?.message ?? result.reason)
  })
  return { ready: subscription.ready, done, stop: () => subscription.finish(), close: () => file.close() }
}
```

A few things in this function are worth explaining:

- The callback is an `async` function and `await`s every write. This way, a batch has already been written to the file when it is acknowledged, and when `finish()` completes, the file contains all the data that was received.
- `initialized` becomes `true` only after `snapshotEnd` is received. What arrives before that is the current state, and what arrives after is new changes.
- Whatever reason the subscription ends for, `done` closes the file. `done` completes successfully only when the reason is `completed`; otherwise it rejects with the reason it ended.

### Connecting to a page

Next, register two commands in `activate` so a page can start and stop recording:

```ts
export async function activate(context: PluginContext) {
  let recording: Awaited<ReturnType<typeof recordParty>> = null

  await context.views.onCommand('start', async () => {
    if (recording) return 'Already recording'
    const next = await recordParty(context)
    if (!next) return 'Cancelled'
    recording = next
    next.done
      .then(
        () => context.views.set('status', 'Recording finished'),
        (error) => context.views.set('status', `Recording incomplete: ${String(error)}`),
      )
      .finally(() => {
        recording = null
        context.views.set('recording', false)
      })
    // If the subscription fails, the command fails too, and the page receives this error
    await next.ready
    context.views.set('recording', true)
    return 'Recording started'
  })

  await context.views.onCommand('stop', async () => {
    await recording?.stop().catch(() => {})
    return null
  })

  return async () => {
    // Close the file when the plugin stops; what has been written is kept
    await recording?.close()
  }
}
```

The code that calls `recordParty` needs to handle two possible failures: if `ready` fails, recording couldn't start, and if `done` fails, recording didn't finish completely. Only after `done` completes successfully can you tell the user that the record was written to the file completely.

For how to write the page, see [Page and background communication](./views.md).

## Common mistakes

- **Subscribing to several kinds of data separately and sorting them by timestamp.** Data with the same timestamp still has no defined order. When you need to handle several kinds of data in the order they happened, choose them together in the `selection` of a single subscription.
- **Ending recording with `dispose()`.** This doesn't wait for data that hasn't been processed, and the end of the record may be missing. Use `finish()`.
- **Writing a file in the callback without `await`.** Then data may not have been written to the file when it is acknowledged, and the file may still be incomplete when `finish()` completes.
- **Treating the current state as complete before `snapshotEnd` arrives.** The current state may arrive in several batches.
- **Still telling the user the recording is complete when the subscription ended early.** Check the reason in `closed`; only `completed` means the record is complete.

## Summary

- Ordered observations put the chosen packets, events and memory changes into one subscription, in the order they appeared in the data source.
- The permissions you need depend on which data you choose. Choosing `memory` needs `game.read`; when `identity.read` has been granted, revoking it ends the subscription.
- After you set `initial: true`, the subscription first sends the current state, ending with `snapshotEnd`.
- One subscription covers only one data source. A normal end has the reason `completed`, and any other reason means the record is incomplete.
- End recording with `finish()`, and save the record to a file the user chooses with `context.host.openWriteFile`.
