# Subscriptions and batches

Sessions, game state, and game events keep changing. This chapter explains how a plugin receives these changes continuously through **subscriptions**, what the **batches** a subscription delivers contain, and when a subscription ends and what to do afterwards.

## Why subscribe

Suppose you want to start a timer when the player enters combat. A straightforward idea is to query at regular intervals:

```ts
setInterval(async () => {
  const sample = await context.game.getPlayer({ fields: ['inCombat'] })
  // …
}, 500)
```

This approach has several problems. If the interval is long, the plugin misses short changes and reacts slowly. If it is short, most queries are wasted. Worse, the plugin has no idea what happened between two queries.

Subscriptions solve these problems. The plugin tells LookingGrass what it cares about, LookingGrass sends the data as it changes, and the data in one subscription is guaranteed to arrive in the order it happened. So whenever you need to track changes, use a subscription.

## Creating a subscription

LookingGrass has several kinds of subscriptions, and they all work the same way. Here is a session subscription as an example:

::: tip About the examples in this chapter
Subscriptions to game state and events can only be created within a session, so in a real plugin they belong in the `startSession` introduced in [Reading the session and game state](./game-state.md#game-state-exists-only-in-a-session). To focus on subscriptions themselves, some examples in this chapter leave that structure out.
:::

```ts
const subscription = context.session.subscribe((batch) => {
  for (const session of batch.items) context.views.set('state', session.state)
})
```

`subscribe` returns a `Subscription` object right away, but the subscription isn't really established at that point: LookingGrass has to check the permissions and parameters first before it can start sending data. A `Subscription` has these members:

| Member | Purpose |
| --- | --- |
| `ready` | A Promise that completes once the subscription is established. If the subscription couldn't be established, it fails with the reason. |
| `closed` | A Promise that completes when the subscription ends. Its result has the reason for ending, `reason`, and sometimes an error, `error`. |
| `dispose()` | Cancels the subscription. |

Wait for `ready` first to confirm the subscription is established, and only then rely on the data it delivers:

```ts
// Wait for the subscription to be established. If it fails, an error is thrown here
await subscription.ready

// When the subscription ends, you get the reason
void subscription.closed.then(({ reason, error }) => {
  context.log.info('Session subscription ended', { reason, message: error?.message ?? null })
})

// Cancel the subscription when it is no longer needed
subscription.dispose()
```

When a subscription fails, `ready` throws a `PluginError`, and its `code` gives the reason. For example, it is `permission_denied` when a permission is missing, and `unavailable` when you subscribe to game state while no game is connected:

```ts
import { PluginError } from '@ffcafe/mojito-plugin-sdk'

try {
  const subscription = context.game.subscribe('party', (batch) => { /* … */ })
  await subscription.ready
} catch (error) {
  if (error instanceof PluginError) context.log.warn('Cannot subscribe to the party', { code: error.code })
}
```

When a subscription can't be established, `closed` also completes, and its `reason` is the error code of the failure. So if you only care about when the subscription stops working, listening to `closed` is enough, and you don't need to handle the failure of `ready` separately.

When the plugin stops, LookingGrass automatically cancels all subscriptions of this activation, so you don't need to call `dispose()` on each of them in a cleanup function. `dispose()` is mainly for cancelling subscriptions you no longer need while the plugin is running.

### Cancelling with `signal`

Every `subscribe` method accepts a `signal` option. Pass an `AbortSignal`, and when it aborts, the subscription is cancelled, with the same effect as calling `dispose()`. If you already manage a group of work with an `AbortController`, this form is more convenient:

```ts
const controller = new AbortController()
context.game.subscribe('zone', (batch) => { /* … */ }, { signal: controller.signal })

// Later, aborting the controller cancels the subscription
controller.abort()
```

## Batches

The callback of a subscription receives one **batch** (`Batch`) at a time, and a batch may contain several items. This is because changes in the game often happen together. For example, an area-of-effect skill hits many targets at the same moment. By delivering these changes in one batch, the plugin can process them all at once and update the page only once afterwards.

The most important part of a batch is `items`, the data in this batch, arranged in the order it happened. Process the items in order:

```ts
context.session.subscribe((batch) => {
  for (const session of batch.items) {
    // Process each snapshot in order
  }
})
```

Besides `items`, a batch has these fields:

| Field | Meaning |
| --- | --- |
| `initial` | Whether this is the first batch of data after the subscription was established. For the session and game state, it is the current state. |
| `complete` | Whether the data has been complete from the start of the subscription until now. Once a gap has occurred, it stays `false`. |
| `gapBefore` | Whether a gap was detected before this batch of data. Since Plugin API 2.5, event and raw packet subscriptions set it. |
| `batchId`, `firstSeq`, `lastSeq` | The number of the batch and the range of sequence numbers of the data in it. They increase with the batches and are mainly for debugging. |
| `subscriptionId` | The ID of the subscription. |

The amount of data in a batch has an upper limit, so when many changes occur at once, the data arrives in several batches. The current state and the changes after it are also always placed in different batches.

### Empty batches

Sometimes you receive a batch whose `items` is empty. This is normal:

- After an event or raw packet subscription is established, the first batch is an empty batch, and its `initial` is `true`. Events only describe changes and have no “current state”, so this batch has no data.
- When the data source has a gap, you may receive an empty batch with `gapBefore: true` even if no matching data follows the gap.

Handle an empty batch like any other batch, and don't assume `items` has at least one item.

### Gaps in the data

The data source can have gaps, for example when LookingGrass fails to receive the game's packets for a period of time. The plugin can never receive what happened during the gap.

For events, a gap means the results the plugin accumulates may be inaccurate, for example because part of the damage is missing from the statistics. So check `gapBefore` or `complete`, and tell the user honestly on the page that the data is incomplete:

```ts
let incomplete = false
context.events.subscribe('actionEffect', (batch) => {
  if (batch.gapBefore) incomplete = true
  // …
})
```

Game state subscriptions don't set `gapBefore`. Each delivery is the complete current state, and the effect of a gap shows up in the state of the fields. For example, after a gap, the player's `inCombat` becomes `unknown` until LookingGrass observes it again.

## Async callbacks

A callback can be an `async` function. If the callback returns a Promise, the SDK waits for it to complete before handing the next batch to this subscription:

```ts
const subscription = context.session.subscribe(async (batch) => {
  for (const session of batch.items) {
    await context.config.set('lastState', session.state)
  }
})
```

This guarantees that the callbacks of the same subscription never run at the same time, so the plugin doesn't have to deal with concurrency. However, the longer a callback runs, the more data piles up behind it.

LookingGrass doesn't wait for a plugin indefinitely. For each subscription, LookingGrass waits at most 300 milliseconds at a time. If that times out, LookingGrass stops waiting for this subscription for the moment, until it has processed the data received so far, and a record is left in the plugin log. During this time, the game state the plugin queries (such as a character's name) may already be newer than the events it is processing.

If the plugin is slow to process, the backlog keeps growing. The total amount of backlog across all of a plugin's subscriptions has an upper limit (see `queue.pluginItems` in `context.limits`). When the limit is exceeded, the subscription ends with the error code `overflow`.

So a callback should only do work directly related to this batch of data, such as updating state in memory. Time-consuming work, such as writing files or making network requests, should be done outside the callback:

```ts
let count = 0
let dirty = false
context.events.subscribe('actionEffect', (batch) => {
  // The callback only updates state in memory
  count += batch.items.length
  dirty = true
})

// Time-consuming work goes outside the callback, for example saving every 5 seconds
const timer = setInterval(async () => {
  if (!dirty) return
  dirty = false
  await context.config.set('count', count)
}, 5000)
context.signal.addEventListener('abort', () => clearInterval(timer))
```

### When a callback fails

If a callback throws an error, or the Promise it returns fails, the subscription ends immediately and the reason in `closed` is `listener_error`. The subscription doesn't recover on its own, so if the code in a callback may fail, handle it inside the callback with `try`/`catch`, and don't let errors propagate out of the callback.

## Order across multiple subscriptions

The data in one subscription always arrives in the order it happened. But the order of callbacks of different subscriptions is not defined, even if two pieces of data have the same timestamp.

If you need to know the order among several kinds of events, list those events in the same `events.subscribe` call. See [Game events](./events.md#subscribing-to-several-events-at-once) for details. If you need to merge raw packets, events, and memory changes in order, use [ordered observations](./observations.md).

## Subscribe first, then query

Sometimes you need both the current value and every later change, while a subscription only provides changes. For example, the `playerCombatChanged` event is only emitted when the combat state changes, so if the player is already in combat when the session starts, the plugin never receives this event. In this case, you need to combine a subscription with a query.

The order matters: **subscribe first, then query**. If you query first and subscribe afterwards, changes that happen after the query returns and before the subscription is established are missed.

Subscribing first also brings a case you have to handle: if the subscription delivers new data before the query returns, the query result is already outdated. Discard the query result even if the two timestamps are the same. You can use a counter to tell. The `trackCombat` below reuses `subscriptions` from [Reading the session and game state](./game-state.md#game-state-exists-only-in-a-session) and is called in `startSession`:

```ts
let inCombat: boolean | null = null

async function trackCombat() {
  let revision = 0
  const subscription = context.events.subscribe('playerCombatChanged', (batch) => {
    for (const { value } of batch.items) {
      revision++
      inCombat = value.data.inCombat
    }
  })
  subscriptions.push(subscription)
  await subscription.ready

  const before = revision
  const sample = await context.game.getPlayer({ fields: ['inCombat'] })
  // If the session has changed, or an event arrived during the query, the query result is outdated. Discard it
  if (!subscriptions.includes(subscription) || revision !== before) return
  const field = sample.value.inCombat
  if (field?.state === 'ok') inCombat = field.value
}

function startSession(session: SessionSnapshot) {
  trackCombat().catch((error) => context.log.warn('Cannot track the combat state', { message: String(error) }))
}
```

Note that the counter is incremented for each item of data. If you incremented it once per batch, the first empty batch of the event subscription would be counted too.

`stopSession` cancels the subscriptions and clears `subscriptions`, so after the session changes, the old query result is also discarded. In `stopSession`, reset `inCombat` to `null`, and run this process again when the new session starts. If the event subscription ends midway through a session, for example because the data source was interrupted, also clear `inCombat` and then call `trackCombat` again.

## When a subscription ends

A subscription can end without the plugin knowing. The `reason` in `closed` tells you why:

| `reason` | Meaning | What to do |
| --- | --- | --- |
| `cancelled` | The plugin called `dispose()`, or the `signal` it passed was aborted. | Nothing. |
| `stale_session` | The session or character changed, or the replay clock was reset, so the data in the subscription no longer belongs to the current session. | Clear the earlier state and subscribe again for the new session. |
| `source_incomplete` | The data source was interrupted or can no longer stay complete. For example, event subscriptions end with it when the replay clock is reset. | Note that the data may be incomplete, then subscribe again. |
| `unavailable` | LookingGrass can no longer provide this data, for example because the user revoked a sensitive permission the subscription needs. | Switch off the related feature, and subscribe again when the situation changes. |
| `overflow` | The backlog exceeded the limit. | Check whether the callback does too much work, then subscribe again. |
| `listener_error` | The callback threw an error. | Fix the error in the callback. |
| `plugin_stopped` | The plugin is stopping. | Nothing. |

When a subscription can't be established, `reason` is the error code of the failure, such as `permission_denied`, `invalid_argument`, or `unavailable`. In addition, subscriptions to [ordered observations](./observations.md) may also end with `completed` or `clock_reset`.

For game state and events, the most common reasons are `stale_session` and `source_incomplete`. [Reading the session and game state](./game-state.md#game-state-exists-only-in-a-session) introduces a reliable way to handle them: in `activate`, subscribe only to the session. When the session, the character, or the clock changes, cancel the old subscriptions, clear the state, and create subscriptions for the new session. When the session hasn't changed but a subscription ends midway, subscribe once again.

Whatever the reason, when a subscription fails, is aborted, the data source ends, or data is missing, reflect it honestly on the plugin's page, for example by showing “data incomplete” or “waiting for the game to start”. Don't keep showing outdated data.

## Processing batches with `for await`

If you prefer to process data batch by batch with `for await`, you can use `iterateBatches`, exported by the SDK. It turns a subscription into an async iterator:

```ts
import { iterateBatches } from '@ffcafe/mojito-plugin-sdk'
import type { SessionSnapshot } from '@ffcafe/mojito-plugin-sdk'

for await (const batch of iterateBatches<SessionSnapshot>((listener) => context.session.subscribe(listener))) {
  for (const session of batch.items) context.log.info('Session changed', { state: session.state })
}
```

`iterateBatches` takes a function that creates the subscription with the `listener` it is given and returns it. Keep these points in mind when using it:

- Write the data type in the type parameter, for example `iterateBatches<SessionSnapshot>`. Otherwise TypeScript can't infer the type of `batch.items`.
- The previous batch is only acknowledged when the next batch is requested. So the time the loop body takes is equivalent to the time a callback takes, and the limits on async callbacks described above apply as well.
- When you leave the loop with `break` or `return`, the subscription is cancelled.
- When a subscription ends because of an error, the loop throws the corresponding `PluginError`. When a subscription ends normally, the loop also ends normally.

## Summary

- Use subscriptions when you need to track changes. Wait for `ready` before relying on a subscription's data, and use `closed` to learn when and why a subscription ended.
- The callback receives one batch at a time. Process `items` in order, and allow `items` to be empty. Use `gapBefore` and `complete` to judge whether the data is complete.
- Make callbacks return quickly, and do time-consuming work outside them. An error in a callback ends the subscription.
- When you need both the current value and later changes, subscribe first, then query, and discard outdated query results.
- A subscription can end because of a session change or other reasons. Decide whether to subscribe again based on `reason`.
