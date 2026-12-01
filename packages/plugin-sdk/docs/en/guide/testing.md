# Unit testing

A plugin's background often contains logic worth checking carefully, such as counting fights, resubscribing when the session changes, or handling commands sent by pages. Checking it all by hand in LookingGrass after every change takes time, and it's hard to cover every situation, such as the game not having started yet, or the user switching characters midway.

Unit tests can check this logic automatically. But every step of the background goes through `context`, and `context` can originally only be provided by LookingGrass. For this reason, the SDK provides `createTestContext`, which creates a `context` that doesn't depend on LookingGrass: what each method the background calls returns, and what data subscriptions receive, are decided by the test code.

This chapter uses [Vitest](https://vitest.dev/) to write unit tests for the background of a small plugin. The repository of LookingGrass's official plugins also uses Vitest; if you're more used to another test framework, what this chapter describes applies equally.

## Setup

Install Vitest in the plugin's project and add a script to `package.json` for running tests:

```sh
npm install --save-dev vitest
npm pkg set scripts.test="vitest run"
```

Vitest finds all files in the project whose names end in `.test.ts` and runs them. We'll put the test next to the background's source:

```text
my-plugin/
├─ plugin.json
└─ src/
   ├─ worker.ts        background
   └─ worker.test.ts   tests for the background
```

Tests run in Node.js and don't need LookingGrass to be started, so they can only test the background's logic, not pages.

## The background to test

The plugin we're going to test counts how many times the player enters combat and publishes the count to the page; the page can send a `reset` command to set the count back to zero. The way it subscribes to the player's state is the same as in [Reading Sessions and Game State](./game-state.md#game-state-exists-only-in-a-session): it subscribes to the session first, subscribes to the player state for each session in `startSession`, and `keep` is written as there too.

```ts
// src/worker.ts
import type { PluginContext, SessionSnapshot, Subscription } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  let key: string | null = null
  let subscriptions: Subscription[] = []
  let inCombat: boolean | null = null
  let combats = 0

  const show = () => context.views.set('combat', { inCombat, combats })

  function startSession(session: SessionSnapshot) {
    keep(() =>
      context.game.subscribe(
        'player',
        (batch) => {
          for (const sample of batch.items) {
            const field = sample.value.inCombat
            const next = field?.state === 'ok' ? field.value : null
            // Going from "not in combat" or "unknown" to "in combat" counts as a new fight
            if (next === true && inCombat !== true) combats++
            inCombat = next
          }
          show()
        },
        { fields: ['inCombat'] },
      ),
    )
  }

  function stopSession() {
    for (const subscription of subscriptions) subscription.dispose()
    subscriptions = []
    inCombat = null
    show()
  }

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
      if (context.signal.aborted || key !== current || !subscriptions.includes(subscription)) return
      subscriptions = subscriptions.filter((item) => item !== subscription)
      if (established) keep(open)
      else context.log.warn('Subscription failed', { reason })
    })
  }

  const sessions = context.session.subscribe((batch) => {
    for (const session of batch.items) {
      const next = `${session.sessionId}:${session.characterGeneration}:${session.clock.generation}`
      if (next === key) continue
      key = next
      stopSession()
      if (session.state !== 'idle') startSession(session)
    }
  })
  await sessions.ready

  await context.views.onCommand('reset', async () => {
    combats = 0
    show()
    await context.views.flush()
    return combats
  })

  await context.ui.registerFeature({ id: 'main', name: 'Combat count', entry: 'main.html' })
}
```

We want the tests to check the following:

- A page is registered at startup;
- Each time the player enters combat, the count goes up by one;
- When there is no session, the plugin doesn't subscribe to the player state;
- When the page sends a `reset` command, the count is cleared.

## Creating a test `context`

`createTestContext` is imported from `@ffcafe/mojito-plugin-sdk/testing`, and it takes three parameters:

```ts
createTestContext(hello, limits, methods)
```

### `hello`: The plugin's identity and environment

`hello` describes the basics of this "activation", that is, the information LookingGrass gives the plugin when it starts it:

```ts
// src/worker.test.ts
import { limitNames, limitsSnapshot } from '@ffcafe/mojito-plugin-sdk'
import { createTestContext } from '@ffcafe/mojito-plugin-sdk/testing'
import { describe, expect, it } from 'vitest'
import { activate } from './worker.js'

const hello: Parameters<typeof createTestContext>[0] = {
  apiVersion: '2.6.0',
  identity: {
    id: 'example.combat-counter',
    version: '0.1.0',
    activationId: 'test-activation',
    mode: 'worker',
    environment: 'development',
  },
  capabilities: {
    'session.read': { state: 'available' },
    'game.read': { state: 'available' },
    'ui.register': { state: 'available' },
  },
  clock: { now: null, base: null, source: null, generation: 0, paused: false },
}
```

- `apiVersion` is LookingGrass's Plugin API version.
- `identity` is the `context.identity` in the background.
- `capabilities` is the state of each permission, and what the background gets when it calls `context.capabilities.get()`. To test how the plugin behaves when the user denies a sensitive permission, you can set its state to `{ state: 'denied' }`.
- `clock` is the clock's initial state, from which `context.clock.now()` and `context.clock.state()` are computed. Here it means there is no clock yet.

The type of `hello` isn't exported separately from the SDK's entry point, so we get it here with `Parameters<typeof createTestContext>[0]`, and the editor can check each field.

### `limits`: The limits

`limits` is the `context.limits` in the background. Create it with `limitsSnapshot` and provide a value for every limit in `limitNames`:

```ts
const limits = limitsSnapshot({
  schemaVersion: 1,
  revision: 'test',
  values: Object.fromEntries(limitNames.map((name) => [name, 1000])),
})
```

Here all limits are set to 1000. If the background reads a certain limit, for example deciding the subscription interval from `game.watchMinMs`, set a reasonable value for it.

### `methods`: The methods the background calls

Every method the background calls through `context` becomes a request sent to LookingGrass. `methods` provides handlers for these requests, and a handler's return value is the result the background gets:

```ts
function setup() {
  return createTestContext(hello, limits, {
    'ui.registerFeature': () => 'feature-1',
    'views.onCommand': () => 'command-1',
    'views.set': () => null,
  })
}
```

Most request names correspond one to one with methods on `context`; for example, `context.session.get()` corresponds to `session.get`, `context.config.get()` to `config.get`, and `context.views.set()` to `views.set`. For methods that register pages, commands and services, LookingGrass returns a registration ID, which the SDK uses to produce the cancel function, so the handler can return any string. The request name and parameters for each method can be found in the SDK's [client.ts](https://github.com/thewakingsands/mojito-plugins/blob/main/packages/plugin-sdk/src/client.ts).

A request without a handler fails with the error code `unavailable`. This is handy for testing how the plugin behaves when a feature is unavailable. A handler can also throw a `PluginError` to simulate other errors.

`createTestContext` returns an object that includes:

| Property | Purpose |
| --- | --- |
| `context` | The `context` to pass to `activate`. |
| `requests` | All requests the background sent. Each item contains the request name `method` and the parameters `params`. |
| `publish(topic, items, options)` | Sends a batch of data to the background's subscriptions. |
| `call(method, params, signal)` | Simulates a request LookingGrass sends to the background, such as a command sent by a page. |
| `close()` | Ends this activation. |

## The first test: Checking requests

Let's start by testing the simplest thing: a page is registered at startup. Run `activate`, then check whether `requests` contains the matching request:

```ts
describe('Combat count', () => {
  it('registers the page at startup', async () => {
    const test = setup()
    await activate(test.context)

    expect(test.requests).toContainEqual({
      method: 'ui.registerFeature',
      params: { id: 'main', name: 'Combat count', entry: 'main.html' },
    })
    test.close()
  })
})
```

`requests` records every request the background sent, including the `log.write` requests that `context.log` makes when writing logs. So when checking requests, you usually filter by `method` first, or use `toContainEqual` as here to check just one of them.

At the end of each test, call `close()`. It ends the activation, the background's `context.signal` aborts, and all subscriptions end too.

## Sending data to subscriptions

Most of a plugin's logic is driven by subscription data. `publish` can simulate LookingGrass sending a batch of data to subscriptions.

The first parameter of `publish` is the kind of subscription, which corresponds to the method the background uses:

| Method the background uses | `topic` |
| --- | --- |
| `context.session.subscribe` | `session` |
| `context.game.subscribe` | `game` |
| `context.events.subscribe` | `events` |
| `context.packets.subscribe` | `packets` |
| `context.memory.watch` | `memory` |
| `context.observations.subscribe` | `observations` |
| `context.services.subscribe` | `services` |

The second parameter is the `items` of this batch, and the third parameter is optional settings:

- `initial`: whether this batch is the first one after the subscription is established.
- `gapBefore`: simulates a gap in the data source before this batch; see [Subscriptions and Batches](./subscriptions.md).
- `match`: send only to subscriptions that satisfy the condition. It receives each subscription's parameters; for example, the parameters of `game.subscribe` contain `topic`, so `match: (params) => (params as { topic: string }).topic === 'player'` sends only to subscriptions for player state. If it isn't set, all subscriptions of the same kind receive the batch.

Test data must be built to look the same as the data LookingGrass sends. We'll write two small functions, one to create a session snapshot and one to create a player state:

```ts
// A session snapshot
function session(state: 'idle' | 'live') {
  return {
    state,
    sessionId: state === 'idle' ? null : 'session-1',
    characterGeneration: 1,
    process: null,
    build: null,
    opcodeVersion: null,
    region: null,
    login: 'unknown',
    character: null,
    uiLanguage: 'zh',
    dataLanguage: null,
    capabilities: {},
    clock: { now: null, base: null, source: null, generation: 0, paused: false },
  }
}

// A player state that contains only the inCombat field
function player(inCombat: boolean) {
  return {
    meta: {
      sessionId: 'session-1',
      characterGeneration: 1,
      source: 'live',
      observedAt: 0,
      timeBase: 'host-monotonic-unix',
      clockGeneration: 0,
      sampleStartedAt: null,
      sampleEndedAt: null,
    },
    value: {
      inCombat: { state: 'ok', value: inCombat, observedAt: 0, timeBase: 'host-monotonic-unix', from: 'memory' },
    },
  }
}
```

### Waiting for the callback to process the data

`publish` only sends the data out, and the background's callback runs asynchronously. Also, the SDK acknowledges a batch only after the background's callback has processed it; until then, the test can't send the next batch to the same subscription, or `publish` throws an error. So after every `publish`, wait for the background to finish processing the batch:

```ts
// Wait for the callback to finish processing this batch of data
const settle = () => new Promise((resolve) => setTimeout(resolve, 0))
```

### Testing the count

Now we can test the counting logic. The background must first receive a `live` session before it subscribes to the player state, so the test sends data in that order too:

```ts
it('adds one each time combat is entered', async () => {
  const test = setup()
  await activate(test.context)

  test.publish('session', [session('live')], { initial: true })
  await settle()
  test.publish('game', [player(true)], { initial: true })
  await settle()
  test.publish('game', [player(false), player(true)])
  await settle()
  await test.context.views.flush()

  const sets = test.requests.filter((request) => request.method === 'views.set')
  expect(sets.at(-1)?.params).toEqual({ channel: 'combat', payload: { inCombat: true, combats: 2 } })
  test.close()
})
```

The player first enters combat, then leaves, then enters again, so the count should be 2.

`context.views.set` doesn't send a request immediately; the SDK sends at most once every 200 milliseconds (see [Page and Background Communication](./views.md)). So before checking, the test calls `test.context.views.flush()` to send out any values not yet sent. A test can call methods on `context` directly like this.

### Testing the no-session case

The same approach can test how the plugin behaves when there is no session. When the session is `idle`, the background shouldn't subscribe to the player state, so even if the test sends a player state, no subscription receives it, and the count the page receives stays 0:

```ts
it('does not subscribe to player state when there is no session', async () => {
  const test = setup()
  await activate(test.context)

  test.publish('session', [session('idle')], { initial: true })
  await settle()
  test.publish('game', [player(true)], { initial: true })
  await settle()
  await test.context.views.flush()

  const sets = test.requests.filter((request) => request.method === 'views.set')
  expect(sets.at(-1)?.params).toEqual({ channel: 'combat', payload: { inCombat: null, combats: 0 } })
  test.close()
})
```

## Simulating requests from LookingGrass

Some requests go the other way: from LookingGrass to the plugin, such as when a page calls a command of the background. `call(method, params)` can simulate such a request, and it returns the result of the background's handler:

```ts
it('clears the count when the page sends the reset command', async () => {
  const test = setup()
  await activate(test.context)
  test.publish('session', [session('live')], { initial: true })
  await settle()
  test.publish('game', [player(true)], { initial: true })
  await settle()

  const view = { viewId: 'view-1', kind: 'feature', definitionId: 'main', instanceId: null, placement: 'sidebar' }
  const result = await test.call('views.command', { channel: 'reset', payload: null, view })

  expect(result).toBe(0)
  test.close()
})
```

When a page calls `view.command(channel, value)`, what the background receives is a `views.command` request, in which `channel` is the command's name, `payload` is the value the page sent, and `view` is the identity of the page that sent the command.

LookingGrass sends the plugin the following kinds of requests:

| `method` | When it happens | `params` |
| --- | --- | --- |
| `views.command` | A page calls a command the background registered with `views.onCommand`. | `{ channel, payload, view }` |
| `services.call` | Another plugin calls a service this plugin provides with `services.provide`. | `{ name, consumerId, method, payload }`, where `name` is the service's name inside the plugin. |
| `tts.synthesize` | LookingGrass asks the plugin to synthesize speech with a voice it provides through `tts.provide`. | `{ voice, text }` |

If the background's handler throws an error, the Promise returned by `call` fails with the same error code. The third parameter of `call` is an optional `AbortSignal`; aborting it simulates LookingGrass cancelling the request, and the `signal` the background handler received aborts with it.

## Running the tests

Put the above in `src/worker.test.ts`, then run:

```sh
npm test
```

When everything passes, Vitest prints a result like this:

```text
 Test Files  1 passed (1)
      Tests  4 passed (4)
```

## What the test `context` can and can't do

The SDK part of `createTestContext` is exactly the same as in the real runtime: establishing subscriptions, acknowledging batches, merging `views.set` sends, and cancel functions all use the same code. What differs is the other end: the LookingGrass side is entirely supplied by the test, so:

- It doesn't check permissions. If the background calls a method not declared in the manifest, the test doesn't fail as long as the test provides a handler for it.
- It doesn't check parameters. Whether the parameters meet LookingGrass's requirements must be confirmed by running the plugin in the developer tools.
- It doesn't produce data automatically. Situations such as having no session or the game not running must be simulated by the test, for example by not sending data, or by having a handler throw an `unavailable` error.

So unit tests are good for checking the plugin's own logic; how the plugin works together with LookingGrass still has to be confirmed by actually running it in the developer tools; see [Development and Debugging](./debugging.md).

::: tip Tests can also find problems at stop time
`close()` ends all subscriptions just as when a plugin stops. If the background still calls a method on `context` when a subscription ends, such as `views.set` above, without checking `context.signal.aborted` first, the call fails and Vitest reports an unhandled error. This is exactly the problem a real plugin runs into when it stops.
:::

## Summary

- `createTestContext(hello, limits, methods)` creates a `context` that doesn't depend on LookingGrass, and `methods` decides what result each request from the background gets.
- `requests` records the requests the background sent, and you can use it to check what the background did.
- `publish` sends data to subscriptions. After each send, wait for the background to finish processing before continuing.
- `call` simulates requests LookingGrass sends to the plugin, such as commands sent by pages.
- The test `context` doesn't check permissions and parameters, so how the plugin works together with LookingGrass still has to be confirmed in the developer tools.
