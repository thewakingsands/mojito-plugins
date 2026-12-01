# Sessions, characters and clocks

Every piece of game data a plugin reads comes from a specific data source: it might be the game the user is playing, or it might be a recorded replay. Users restart the game, log in with a different character, or open another replay, so data the plugin collected earlier can stop belonging to the "current" state at any time. This chapter explains how LookingGrass marks where data comes from, when data becomes stale, and how a plugin should clear its state correctly at those moments.

Before reading this chapter, we recommend getting familiar with [Reading the session and game state](./game-state.md) and [Subscriptions and batches](./subscriptions.md).

## What a session is

A **session** is one connection between LookingGrass and a data source. There are two kinds of data sources:

- A running game process. Once LookingGrass connects to the game, the session state is `live`.
- A recorded replay. When the user plays back a recording in LookingGrass, the session state is `replay`.

When no data source is connected, the session state is `idle`. This is a normal state; for example, right after LookingGrass starts and before the game is running, the session is `idle`.

After declaring the `session.read` permission, a plugin can subscribe to session changes:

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

A session subscription can be established at any time, even when no game is connected, and stays valid for as long as the plugin runs. Each time LookingGrass connects to a new data source, disconnects, or other information in the session changes, the plugin receives a new `SessionSnapshot`. This chapter uses these fields from it:

| Field | Content |
| --- | --- |
| `state` | `idle`, `live` or `replay`. |
| `sessionId` | The ID of this connection. Each connection to a new data source gets a new ID; it is `null` when the state is `idle`. |
| `characterGeneration` | The character generation; see below. |
| `clock` | The current state of the clock. Its `generation` is the clock generation; see below. |
| `login`, `character` | Whether the player is logged in, and the current character's actor ID and content ID. |

For the full list of fields, see [Data types](../reference/data.md).

## Where data comes from

Apart from the session itself, the data a plugin gets from queries and subscriptions is a `Sample`. The data itself is in `value`, and `meta` says where the data came from:

| `meta` field | Content |
| --- | --- |
| `sessionId` | Which session the data belongs to. |
| `characterGeneration` | Which character in this session the data belongs to. |
| `clockGeneration` | Which clock generation the data belongs to. |
| `source` | `live` means it came from the game, and `replay` means it came from a replay. |
| `observedAt` | The time the data was observed. |
| `timeBase` | The time base that `observedAt` uses. It is `host-monotonic-unix` when connected to the game and `packet-unix` when playing a replay. |

Together, `sessionId`, `characterGeneration` and `clockGeneration` identify which continuous stretch of gameplay the data belongs to. Two pieces of data can only be compared or combined when all three values are the same. For example, before comparing the `observedAt` of two pieces of data, first make sure their three values match.

## When data becomes stale

Three kinds of change make earlier data stale.

**Session change.** When LookingGrass connects to another game process, starts playing another replay, or disconnects, `sessionId` changes. After a disconnect, the session returns to `idle` and `sessionId` becomes `null`.

**Character change.** Within the same session, `characterGeneration` increases in these cases:

- The player exits to the character selection screen.
- The player logs in again, even with the same character.
- The player switches to a different character.
- The player's actor ID changes.

If LookingGrass is only temporarily unable to read the character's information and later reads the same character again, the character generation doesn't change.

**Clock reset.** When playing a replay, if the time in the recording jumps back to an earlier moment, LookingGrass resets the clock, and the clock generation increases with it. See [Clock reset](#clock-reset) below for details.

When one of these three changes happens, LookingGrass ends some of the subscriptions and pending operations, so the plugin knows the earlier data is no longer valid:

| Change | Event subscriptions | Raw packet subscriptions | Game state subscriptions | Pending `clock.sleep` |
| --- | --- | --- | --- | --- |
| Session change | Ended with error code `stale_session` | Ended with error code `stale_session` | Ended with error code `stale_session` | Fails with error code `stale_session` |
| Character change | Ended with error code `stale_session` | Ended with error code `stale_session` | Ended with error code `stale_session` | Not affected |
| Clock reset | Ended with error code `source_incomplete` | Continue; later data carries the new `clockGeneration` | Ended with error code `stale_session` | Fails with error code `clock_reset` |

On a clock reset, LookingGrass starts parsing the packets in the replay again, so event subscriptions end with `source_incomplete`. Ordered observations behave slightly differently in these cases; see [Ordered observations](./observations.md).

Also, when no game is connected, only session subscriptions can be established. Reading the game state, or creating an event subscription or a game state subscription, fails with the error code `unavailable`. So these subscriptions need to be established after a session begins, and established again after the session changes.

Putting these rules together gives a general structure:

1. Subscribe to the session in `activate`.
2. Whenever `sessionId`, `characterGeneration` or `clock.generation` changes, cancel the earlier subscriptions and clear the state the plugin keeps.
3. If the new session isn't `idle`, establish new subscriptions.

[Reading the session and game state](./game-state.md) has already introduced the basic way to write this structure. The next section uses a complete example to show why each step is necessary.

## Example: Counting per session

Let's write a plugin that counts "how many characters have fallen in this session". It needs the `session.read` and `events.read` permissions, and publishes the result to pages through `context.views`.

### The first version

The most direct way is to subscribe to `actorDied` events in `activate` and add one to the count for every event received:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

// First version: has problems
export async function activate(context: PluginContext) {
  let deaths = 0
  const subscription = context.events.subscribe('actorDied', (batch) => {
    deaths += batch.items.length
    context.views.set('deaths', deaths)
  })
  await subscription.ready
}
```

During development, if the game happens to be running, this code seems to work. But it has several problems:

- If the user starts LookingGrass first and the game later, the subscription fails, `await subscription.ready` throws, and the plugin fails to start.
- After the user logs in with a different character, the subscription ends with `stale_session`, and the plugin never receives new events again.
- Even if the subscription stays valid, the count carries the numbers of the previous session over into the next one.

### Following the session

The fix is to treat the session subscription as the source of truth: whenever the session, character or clock changes, clear the count, cancel the old event subscription, and subscribe again in the new session. We join `sessionId`, `characterGeneration` and `clock.generation` into a key, and when the key changes, we know we need to start over:

```ts
import type { PluginContext, Subscription } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  let key: string | null = null
  let deaths = 0
  let events: Subscription | null = null

  const publish = () => context.views.set('deaths', { counting: key !== null, deaths })

  function subscribeEvents(current: string) {
    const subscription = context.events.subscribe('actorDied', (batch) => {
      for (const { meta } of batch.items) {
        // Only count data that belongs to the current stretch of gameplay
        if (`${meta.sessionId}/${meta.characterGeneration}/${meta.clockGeneration}` !== current) continue
        deaths++
      }
      publish()
    })
    subscription.ready.catch((error) => context.log.warn('Unable to subscribe to events', { error: String(error) }))
    return subscription
  }

  const session = context.session.subscribe((batch) => {
    for (const snapshot of batch.items) {
      const next =
        snapshot.state === 'idle' || snapshot.sessionId === null
          ? null
          : `${snapshot.sessionId}/${snapshot.characterGeneration}/${snapshot.clock.generation}`
      if (next === key) continue
      // The session, character or clock changed: clear the count and switch to a new subscription
      key = next
      deaths = 0
      events?.dispose()
      events = next === null ? null : subscribeEvents(next)
      publish()
    }
  })
  await session.ready
}
```

A few things are worth noting in this version:

- `activate` only waits for the session subscription. A session subscription can be established even when no game is connected, so the plugin always starts successfully.
- The event subscription is established only after a session begins. When the session returns to `idle`, the plugin cancels the subscription and doesn't establish a new one.
- The key includes the clock generation. On a clock reset, the event subscription ends and the earlier count no longer corresponds to the time in the replay, so the plugin also clears the count and subscribes again.
- When the event subscription fails, the plugin just leaves a record in the log and doesn't fail as a whole. You could also show "Statistics temporarily unavailable" on the page.
- The callback checks each event's `meta` again. The order between different subscriptions isn't guaranteed, and data from the old subscription that hasn't been handled yet may arrive after the new session snapshot. Checking `meta` keeps it out.

When the page receives `counting` as `false`, no game is connected, and the page can show the count as "Not connected", so users don't mistake it for 0.

::: tip
While a replay plays, the clock keeps running, so the `clock` in session snapshots keeps changing too, and the plugin receives new snapshots frequently. As in the example above, compare only `sessionId`, `characterGeneration` and `clock.generation`, and don't treat every new snapshot as a session change.
:::

### When a subscription ends for other reasons

Even if the session hasn't changed, an established event subscription can still end, for example when the data source has a gap or LookingGrass restarts packet parsing. The error code is then `source_incomplete`. The session key hasn't changed, so the previous version of the plugin doesn't subscribe again, and the count stops there.

So we add some handling for established subscriptions: if one ends while the session hasn't changed, subscribe again. Only `subscribeEvents` needs to change:

```ts
function subscribeEvents(current: string): Subscription {
  let established = false
  const subscription = context.events.subscribe('actorDied', (batch) => {
    for (const { meta } of batch.items) {
      if (`${meta.sessionId}/${meta.characterGeneration}/${meta.clockGeneration}` !== current) continue
      deaths++
    }
    publish()
  })
  subscription.ready.then(
    () => {
      established = true
    },
    (error) => context.log.warn('Unable to subscribe to events', { error: String(error) }),
  )
  void subscription.closed.then((result) => {
    // Nothing to do if the plugin is stopping, the plugin cancelled the subscription itself, or it's an old subscription already replaced by a new one
    if (context.signal.aborted || events !== subscription || key !== current) return
    if (!established || result.reason === 'stale_session') return
    // The session hasn't changed but the subscription ended: subscribe again; data from the gap can't be recovered
    context.log.info('Event subscription ended, subscribing again', { reason: result.reason })
    events = subscribeEvents(current)
  })
  return subscription
}
```

There are two checks here:

- If the subscription was never established successfully, we don't retry, to avoid failing over and over in an environment that can't provide events.
- If the subscription ends with `stale_session`, the session or character has changed, and a new session snapshot will arrive soon, so the session callback is responsible for subscribing again.

Events that happen during the gap can't be recovered. If your plugin needs complete data, honestly show on the page that the count is incomplete. For the various reasons a subscription can end, see [Subscriptions and batches](./subscriptions.md).

## The clock

Plugins often need to deal with time, for example "remind me 10 seconds after a cast starts". In LookingGrass, use `context.clock` to compute time and schedule waits, and don't use `Date.now()` or the global `setTimeout`. The reason is replays:

- Users can pause a replay, and speed it up or slow it down with “回放速度” (Replay speed). `context.clock` pauses with the replay and speeds up or slows down with its speed; `Date.now()` and the global `setTimeout` only follow real-world time.
- Time in a replay is the time at recording. In `context.clock`, 10 seconds in the replay is 10 seconds, regardless of the replay speed.

When connected to the game, `context.clock` uses LookingGrass's own clock, which matches real-world time. So as long as a plugin always uses `context.clock`, the same code gets correct results in the game and in a replay.

### Clock reset

Time in a replay comes from the timestamp of each record in the recording, and normally moves forward. If the time in the recording jumps back to an earlier moment, and the jump is larger than `clock.replayBackwardResetMs` in `context.limits` (1 second by default), LookingGrass **resets the clock**: the clock's generation `generation` increases, and time in the replay restarts from the position it jumped back to. A jump back that doesn't exceed this value doesn't reset the clock, and the clock keeps going from its original time.

A clock reset is decided only by the times in the recording. When the user restarts playing a replay, LookingGrass starts a new session and `sessionId` changes; that is a session change.

`context.clock` provides these methods:

| Method | Effect |
| --- | --- |
| `now()` | Returns the current time in milliseconds. Returns `null` when there is no clock, for example when the session is `idle`, or before a replay has delivered its first record. |
| `state()` | Returns the full state of the clock: the current time `now`, the time base `base`, the clock generation `generation`, the source `source` (`live`, `replay` or `null`), and whether it is paused, `paused`. |
| `sleep(ms)` | Waits for the given duration and returns a Promise. |
| `setTimeout(callback, ms)` | Calls `callback` after the given duration and returns a cancel function. |

The time returned by `now()` can be passed straight to `Date` for display:

```ts
function describeClock(context: PluginContext) {
  const state = context.clock.state()
  if (state.now === null) return 'No clock'
  return `${state.source} ${state.paused ? 'paused' : 'running'} ${new Date(state.now).toLocaleTimeString()}`
}
```

### Waits can be interrupted

When using `clock.sleep`, be prepared to handle it failing:

- When the session changes, all pending `sleep` calls fail with the error code `stale_session`.
- When the clock resets, all pending `sleep` calls fail with the error code `clock_reset`.
- Calling `sleep` when there is no clock fails immediately with the error code `unavailable`.

All of these mean the wait no longer makes sense, and you can usually just give up:

```ts
import { PluginError, type PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function remind(context: PluginContext) {
  try {
    await context.clock.sleep(10_000)
    await context.tts.say('Ten seconds are up')
  } catch (error) {
    // The session changed, the clock reset, or there is no clock yet: this reminder no longer makes sense
    if (error instanceof PluginError && ['stale_session', 'clock_reset', 'unavailable'].includes(error.code)) return
    throw error
  }
}
```

`clock.setTimeout` is a convenient form built on `sleep`. In the cases above, its callback isn't called and no error is reported. If you need to cancel before the time arrives, call the cancel function it returns:

```ts
const cancel = context.clock.setTimeout(() => {
  context.views.set('phase', 'next')
}, 10_000)

// When it's no longer needed
cancel()
```

While a replay plays, LookingGrass keeps timers and data in the order they were recorded: if a timer expires earlier than some record, it fires before that record reaches the plugin. So even if the user sets the replay to a very high speed, the plugin sees the same order as when things actually happened.

::: tip
Timed tasks that only concern display, such as animations in pages and refreshing a countdown in the UI, can still use the browser's `setTimeout` and `requestAnimationFrame`. Only calculations that involve in-game time need `context.clock`.
:::

## The `stale_session` error

Query methods are also affected by session changes. For example, when you call `context.game.getPlayer`, if the session or character changes before LookingGrass returns the result, the call fails with the error code `stale_session`. This means the result is out of date, and you can simply discard it:

```ts
import { PluginError, type PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function readPlayer(context: PluginContext) {
  try {
    return await context.game.getPlayer({ fields: ['name'] })
  } catch (error) {
    if (error instanceof PluginError && error.code === 'stale_session') return null
    throw error
  }
}
```

Reading game data has a similar case: if the user switches the game data during the call, the methods of `context.data` fail with the same error code `stale_session`. See [Game data](./game-data.md) for details.

## Common mistakes

- **Subscribing directly to events or game state in `activate` and waiting for `ready`.** When no game is connected, such a subscription fails, and the plugin fails to start. As in this chapter's example, subscribe to the session first, and subscribe to other data after a session begins.
- **Subscribing only once at startup.** When the session, character or clock changes, event subscriptions and game state subscriptions end, and the plugin needs to subscribe again.
- **Combining data from different sessions in one calculation.** State such as counts and timers needs to be cleared when the session, character or clock changes.
- **Using `Date.now()` to compute in-game time.** In a replay, the time computed this way goes wrong when the replay is paused or its speed changes.
- **Treating a stand-in ID as the player's long-term identity.** Without the `identity.read` permission, the player IDs a plugin sees are only valid within the current session. See [Permissions](./permissions.md) for details.

## Summary

- A session is the connection between LookingGrass and a game process or a replay, and is `idle` when nothing is connected.
- The `meta` of every piece of data carries `sessionId`, `characterGeneration` and `clockGeneration`; only data with all three equal belongs to the same stretch of gameplay.
- When the session changes, the character changes, or the clock resets, earlier data becomes stale. A plugin should treat the session subscription as the source of truth, and clear its state and subscribe again at those moments.
- For calculations that involve in-game time, use `context.clock`, and handle `stale_session` and `clock_reset`.
