# Activation and cleanup

<!-- Temporary SDK documentation-only CI sample. -->

A plugin's background starts running at the `activate` function. This chapter covers when LookingGrass starts and stops plugins, what `activate` should do, and how to save data when the plugin stops.

## When a plugin runs

LookingGrass starts a plugin in these cases:

- When the user starts LookingGrass, all enabled plugins start. Plugins start one at a time; if a plugin must use a service provided by another plugin, LookingGrass starts the plugin that provides the service first.
- After the user installs, enables or updates a plugin.
- While developing a plugin, when you click "启动" (Start) in the developer tools.

LookingGrass stops a plugin in these cases:

- The user disables or uninstalls the plugin.
- When a plugin is updated, the old version stops first, and then the new version starts.
- The user quits LookingGrass.
- While developing a plugin, when you click "停止" (Stop) in the developer tools.

The time from a plugin starting to it stopping is called one **activation**. Every start is a new activation, and the variables, subscriptions and registrations of the previous activation are not kept. If there is data you want to keep using the next time the plugin starts, save it to [configuration or storage](./storage.md).

::: tip
When a user denies or revokes a sensitive permission, the plugin keeps running; only the features that depend on that permission become unavailable. See [Permissions](./permissions.md).
:::

## The `activate` function

The background's entry file must export a function named `activate`. After LookingGrass loads the entry file, it calls this function and passes in the `context` for this activation:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  context.log.info('Plugin started', { version: context.identity.version })
}
```

`activate` can be a regular function or an `async` function. LookingGrass waits for it to finish (if it is an `async` function, it waits for the returned Promise to settle), and then changes the plugin's state from "starting" to "running".

If `activate` throws an error, or the entry file doesn't export `activate`, the plugin's state becomes "start failed". In the developer tools, you can see the reason for the failure in the plugin's details, and the error and its call stack in the "插件日志" (Plugin logs).

### What to do in `activate`

`activate` is where the plugin does its preparation. Usually, here you will:

- Read previously saved configuration;
- Subscribe to the session, so you can read game data once connected to the game;
- Register pages, overlays and commands that pages can call;
- Register the services the plugin provides to other plugins.

Most of these operations return a Promise. Wait for them with `await`, so that if a step fails, the error makes `activate` fail and you can see the reason right away in the developer tools:

```ts
export async function activate(context: PluginContext) {
  const settings = (await context.config.get('settings')) ?? { showNames: true }

  const subscription = context.session.subscribe((batch) => {
    // When the game connects or disconnects or the character changes, start or stop reading game data here
  })
  await subscription.ready

  await context.ui.registerFeature({ id: 'main', name: 'Party', entry: 'main.html' })
}
```

::: warning Don't wait for the game in `activate`
Until `activate` finishes, the plugin stays in the "starting" state. LookingGrass starts plugins one at a time, so the plugins after it have to wait as well. So don't wait in `activate` for something that may take a long time to happen, such as waiting for the game to start or for the player to enter a certain zone. The right approach is to subscribe to the relevant data, handle it in the callback, and let `activate` return as soon as possible.

Likewise, don't wait in `activate` for a game data subscription to be established. When no game is connected, such subscriptions fail, `await subscription.ready` throws an error, and the plugin fails to start. For the right way to read game data, see [Reading the session and game state](./game-state.md).
:::

## The `context` object

`context` is the plugin's only entry point to LookingGrass's features. It is divided into several services by function, for example:

- `context.session` and `context.game` for reading the state of the session and the game;
- `context.events` for subscribing to game events;
- `context.ui` and `context.views` for registering pages and communicating with them;
- `context.config` and `context.storage` for saving data;
- `context.log` for writing logs.

The following chapters introduce these services one by one; for the full list, see [Service API](../reference/context.md).

Besides the services, `context` has a few properties that describe this activation itself:

| Property | Contents |
| --- | --- |
| `context.identity` | The plugin's ID and version, the ID of this activation, the type of the background (`worker` or `native`), and the runtime environment. The environment is `development` when running from the developer tools and `production` when installed normally. |
| `context.limits` | The limits for this activation, such as the maximum amount of data in a single transfer. It is read-only. |
| `context.signal` | An `AbortSignal` that is aborted when this activation ends. |

`context` is valid only during this activation. After the activation ends, calling any method through it fails. So don't keep `context` anywhere that outlives the activation, such as a variable at the top level of the module, expecting to keep using it the next time the plugin starts.

## Cleanup

When a plugin stops, LookingGrass first stops sending new data to the plugin, and then calls the plugin's **cleanup function**. The cleanup function is the return value of `activate`:

```ts
export async function activate(context: PluginContext) {
  let replays = 0
  let last: string | null = null
  const subscription = context.session.subscribe((batch) => {
    for (const session of batch.items) {
      // Count how many replays were played during this run
      if (session.state === 'replay' && session.sessionId !== last) replays++
      last = session.sessionId
    }
  })
  await subscription.ready

  return async () => {
    // When the plugin stops, save the result of this count
    await context.storage.write('replays.json', new TextEncoder().encode(JSON.stringify({ replays })))
  }
}
```

`activate` can return a cleanup function, or return nothing. If it returns anything other than a function, LookingGrass considers the plugin to have failed to start.

While the cleanup function is running:

- The plugin can still call methods such as `context.config` and `context.storage` to write down data that hasn't been saved yet;
- The plugin can't create new subscriptions. Doing so fails with the error code `plugin_stopped`;
- LookingGrass waits for the cleanup function for at most 10 seconds. After 10 seconds, LookingGrass ends the plugin by force.

After the cleanup function returns, LookingGrass ends the plugin's runtime and automatically cancels all subscriptions, pages, commands and services from this activation. So you don't need to cancel them one by one in the cleanup function. You only need to handle what LookingGrass can't do for you, such as saving data or closing files opened with `context.host.openWriteFile`.

::: warning Don't save data only during cleanup
If the plugin crashes or LookingGrass is forcibly closed, the cleanup function doesn't run. So save important data as soon as it changes, rather than waiting until the plugin stops.
:::

### Canceling registrations during an activation

When you register a page or a command, you get a cancel function; when you subscribe to data, you get a subscription object with a `dispose()` method. LookingGrass cancels them automatically when the plugin stops, so these return values are mainly for canceling a registration **while the plugin is running**. For example, if the user turns off a feature in the settings, the plugin can cancel the page for that feature:

```ts
import type { Disposer, PluginContext } from '@ffcafe/mojito-plugin-sdk'

let removePage: Disposer | null = null

async function setPageVisible(context: PluginContext, visible: boolean) {
  if (visible && !removePage) {
    removePage = await context.ui.registerFeature({ id: 'timeline', name: 'Timeline', entry: 'timeline.html' })
  } else if (!visible && removePage) {
    await removePage()
    removePage = null
  }
}
```

### Using `context.signal`

Some operations need to be canceled when the plugin stops, such as a scheduled task the plugin set up itself with `setInterval`, or a long-running loop. You can listen to `context.signal` and end such work when it aborts:

```ts
const timer = setInterval(() => refresh(context), 60_000)
context.signal.addEventListener('abort', () => clearInterval(timer))
```

Calls the plugin makes through `context` are all canceled automatically when the activation ends, so there is no need to pass `context.signal` separately.

## Summary

- Every time a plugin starts is a new activation, and in-memory state isn't kept between activations.
- `activate` does the preparation work. Let it finish as soon as possible, and don't wait for things to happen in the game.
- `activate` can return a cleanup function to save data when the plugin stops. LookingGrass cancels subscriptions and registrations automatically.
- Save important data as you go, because the cleanup function may not get a chance to run.
