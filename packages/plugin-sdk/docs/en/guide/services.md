# Services between plugins

The result computed by one plugin is sometimes needed by other plugins too. For example, a combat statistics plugin computes damage data for each fight, and several overlay plugins want to show that data. If every overlay computed the statistics again on its own, that would not only waste resources, but the numbers shown by the overlays might also disagree.

**Services** solve this problem: a plugin exposes some of its functionality as a service, and other plugins call it through LookingGrass. The plugin that offers the service is called the **provider**, and a plugin that uses the service is called a **consumer**. This chapter covers how to provide and consume services, and what LookingGrass does for services regarding startup order, permissions and the installation UI.

## How services work

The provider declares the name and version of the service in its manifest, and then registers it in `activate`. The consumer declares in its manifest which service it wants to use, and at runtime exchanges data with the provider through `context.services`. All communication between two plugins goes through LookingGrass, and their backgrounds still run isolated from each other.

There are two ways for a consumer and a provider to interact:

- **Requests**: The consumer calls a method of the service, and the provider handles it and returns a result, just like calling an asynchronous function.
- **Events**: The provider publishes an event, and every consumer that subscribed to it receives it. This suits pushing continuously changing data to consumers.

The parameters and return values of requests and the contents of events use the same data types as communication with pages: they can be JSON data, and can also contain `bigint` and `Uint8Array`.

## An example: Combat count

Below we'll write two plugins. The first plugin, `example.combat-counter`, counts how many times the player enters combat and provides it as a service. The second plugin, `example.combat-panel`, uses this service and shows the count in its own page.

### Declaring a service

The provider lists the services it provides in `services.provides` in the manifest, and declares the `services.provide` permission:

```json
{
  "schemaVersion": 1,
  "id": "example.combat-counter",
  "name": "Combat Counter",
  "version": "1.0.0",
  "apiVersion": "^1.0.0",
  "category": "feature",
  "entry": { "kind": "worker", "path": "entry.mjs" },
  "capabilities": ["session.read", "game.read", "services.provide"],
  "networkOrigins": [],
  "services": {
    "provides": [{ "name": "combat-count", "version": "1.0.0" }]
  }
}
```

`name` is the name of the service inside the provider. It only needs to say what the service does, and doesn't need to include the plugin ID. It may only use lowercase letters and digits, optionally separated by dots, hyphens or underscores. LookingGrass prefixes it with the provider's plugin ID, so the full name other plugins see is `example.combat-counter/combat-count`.

`version` is the service's own version number, in SemVer format. It is unrelated to the plugin's version: a plugin may be updated many times, and as long as the way to use the service hasn't changed, the service's version can stay the same.

Providing a service doesn't change the plugin's `category`. People install the combat counter to count fights, so it writes `"feature"`. Even if overlays are the main users of its service, the plugin still picks by its own main use.

### Providing a service

In the background, register the service with `context.services.provide` and pass a function that handles requests:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'
import { pluginError } from '@ffcafe/mojito-plugin-sdk/errors'

export async function activate(context: PluginContext) {
  let combats = 0
  let inCombat = false

  await context.services.provide({ name: 'combat-count', version: '1.0.0' }, (request) => {
    if (request.method === 'get') return { combats }
    throw pluginError('invalid_argument', `Unknown method: ${request.method}`)
  })

  // Next, subscribe to the player's combat state and publish an event when the count changes (see the next section)
}
```

The name and version passed to `provide` must be exactly the same as one of the entries in `services.provides` in the manifest; otherwise the call fails with the error code `permission_denied`. Within one activation, a name can be registered only once; registering it again fails with the error code `invalid_argument`.

The handler function receives one request at a time. `request.method` is the method name the consumer called, and `request.payload` is the parameter the consumer sent. Which methods the service has and what parameters each method accepts are up to the provider. The handler's return value (which can also be a Promise) is passed to the consumer as is.

If the handler throws a `PluginError`, the consumer's call fails with the same error code; if it throws any other error, the consumer receives the error code `internal`. So use `pluginError` to create meaningful errors, such as the `invalid_argument` returned for an unknown method in the example above.

The handler also receives a second parameter with two properties:

- `consumerId` is the ID of the plugin that made the request. If some methods should only be open to specific plugins, you can decide based on it.
- `signal` is an `AbortSignal`. It aborts when the consumer cancels the request, or when the consumer or the provider stops. When handling a long-running request, listen to it and finish the work promptly.

### Publishing events

A consumer usually also wants to know immediately when the count changes, without calling `get` over and over. The provider can publish events with `context.services.publish`.

Now we add the part that subscribes to the player's state. Like other plugins that read game state, this plugin organizes its subscriptions the way described in [Reading Sessions and Game State](./game-state.md#game-state-exists-only-in-a-session): the session subscription, `key`, `subscriptions` and `keep` are written exactly as there, so only `startSession` and `stopSession` are listed here. Whenever the player enters combat, the count goes up by one and a `changed` event is published:

```ts
function startSession(session: SessionSnapshot) {
  keep(() =>
    context.game.subscribe(
      'player',
      async (batch) => {
        for (const sample of batch.items) {
          const field = sample.value.inCombat
          if (field?.state !== 'ok') continue
          if (field.value && !inCombat) {
            combats++
            await context.services.publish('combat-count', 'changed', { combats })
          }
          inCombat = field.value
        }
      },
      { fields: ['inCombat'] },
    ),
  )
}

function stopSession() {
  for (const subscription of subscriptions) subscription.dispose()
  subscriptions = []
  // After the session changes, we don't yet know whether the player is in combat
  inCombat = false
}
```

The first parameter of `publish` is the name of the service inside the provider (`combat-count`, without the plugin ID), the second is the event name, and the third is the content of the event. Method names and event names can be chosen freely, as long as they aren't empty and don't contain control characters.

An event is only delivered to consumers that have already subscribed to it when it is published. If no consumer is subscribed, `publish` still completes normally, and nobody receives the event. LookingGrass doesn't store events that have been published, so a consumer that subscribes later doesn't receive earlier events. So, as in this example, a provider should also offer a method that reads the current state, so consumers can read it once after subscribing.

### Declaring the services to use

Now let's write the consumer. A consumer must declare the `services.consume` permission in its manifest, and list the services it wants to use in `services.consumes`:

```json
{
  "schemaVersion": 1,
  "id": "example.combat-panel",
  "name": "Combat Panel",
  "version": "0.1.0",
  "apiVersion": "^1.0.0",
  "category": "feature",
  "entry": { "kind": "worker", "path": "entry.mjs" },
  "capabilities": ["services.consume", "ui.register"],
  "networkOrigins": [],
  "services": {
    "consumes": [
      { "name": "example.combat-counter/combat-count", "versionRange": "^1.0.0", "optional": false }
    ]
  }
}
```

Here `name` must be the full name `pluginId/name`. `versionRange` is the range of service versions the consumer accepts, written the same way as `apiVersion`. `optional` indicates whether the plugin can still work without this service; it is described in detail in [Required and Optional Services](#required-and-optional-services) below.

Note that the consumer doesn't declare `game.read`. It doesn't read game state, and only gets the provider's prepared results from the service.

### Connecting to and using a service

In the background, first look up the service with `context.services.connect`, then subscribe to events and send requests:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

const service = 'example.combat-counter/combat-count'

export async function activate(context: PluginContext) {
  const provider = await context.services.connect(service, '^1.0.0')
  if (!provider) {
    context.log.warn('Combat counter service not found')
    return
  }

  let combats = 0
  const show = (value: number) => {
    // The count only increases, so accept only larger values, to keep an earlier value from overwriting a newer one
    if (value <= combats) return
    combats = value
    context.views.set('combats', combats)
  }

  const subscription = context.services.subscribe({ service, event: 'changed' }, (batch) => {
    for (const item of batch.items) show((item as { combats: number }).combats)
  })
  await subscription.ready

  const current = (await context.services.request(service, 'get', null)) as { combats: number }
  show(current.combats)
}
```

Let's go through this code step by step:

1. `connect(service, versionRange)` looks up the service. If the provider is running and the service's version meets the requirement, it returns `{ service, version }`, where `version` is the version the provider actually provides; otherwise it returns `null`. If the service isn't listed in `services.consumes` in the manifest, the call fails with the error code `permission_denied`.
2. `subscribe({ service, event }, listener)` subscribes to an event of the service. Like subscribing to game data, it returns a `Subscription`, and the callback receives a batch of events each time; see [Subscriptions and Batches](./subscriptions.md).
3. `request(service, method, payload)` calls a method of the service and gets the return value of the provider's handler function.

The code subscribes to events first, and reads the current count after the subscription is established. If the order were reversed, changes that happen between the read and the subscription would be lost. However, events and request results reach you by different paths, so an event published after the subscription is established may arrive later than the request's result, or earlier. In the example the count only increases, so `show` accepts only larger values. If your data doesn't have such a pattern, you can have the provider attach an increasing version number to every piece of data, and have the consumer use only data with a larger version number.

## The provider's permissions

A service request is handled by the provider, so the provider responds to requests with **its own permissions**. In the example above, the consumer has no `game.read` permission, yet it can get results computed from game state through the service.

This means that providing a service amounts to sharing part of what your permissions allow with other plugins. When designing a service, think carefully about what data each method returns. If the provider holds a sensitive permission, such as reading the player's real identity, and the service returns that data unchanged, every plugin that uses the service can get it. If a method shouldn't be open to all plugins, you can check `consumerId` in the handler function.

On the consumer's side, beyond the `services.consume` permission and the declaration in `services.consumes`, no other authorization is needed, and the user isn't asked again on each call to the service. Users see these service relationships when they install the plugin; see [What Users See](#what-users-see) below.

## Required and optional services

The `optional` field of each entry in `services.consumes` determines how LookingGrass treats the service.

### Required services

When `optional` is `false`, the service is a precondition for the plugin to run, and LookingGrass guarantees on your behalf that it is available:

- Before enabling the consumer, LookingGrass checks whether the provider is installed, whether it is enabled, and whether the service's version meets the requirement. If not, the plugin doesn't start and stays disabled. The user sees the corresponding reason, such as “依赖的插件未安装：example.combat-counter” (The plugin it depends on isn't installed: example.combat-counter), “依赖的插件未开启：战斗计数” (The plugin it depends on isn't enabled: Combat Counter), or “依赖的插件版本不兼容：战斗计数（需要 example.combat-counter/combat-count ^1.0.0）” (The version of the plugin it depends on is incompatible: Combat Counter (requires example.combat-counter/combat-count ^1.0.0)).
- When LookingGrass starts, it starts the provider first and then the consumer.
- When the user disables the provider, the plugins that depend on it are disabled along with it, and LookingGrass shows “已同时停用依赖它的插件：……” (Plugins that depend on it were also disabled: ...). Before the provider is uninstalled or its data is cleared, the confirmation dialog also lists these plugins.

So for a required service, `connect` in `activate` normally succeeds. If the provider is enabled but isn't running properly, for example because it failed to start, the consumer also fails to start, with the error code `unavailable`. Still, a provider can stop at any time, so it remains good practice to check the return value of `connect`.

### Optional services

When `optional` is `true`, the plugin can start without the service, and only the related features are unavailable. LookingGrass doesn't adjust the startup order because of it, so even if the user has installed and enabled the provider, it may start later than your plugin. In that case, `connect` in `activate` returns `null`.

So when using an optional service, call `connect` at the moment you actually need it, rather than looking it up just once in `activate`:

```ts
const service = 'example.combat-counter/combat-count'

await context.views.onCommand('combats', async () => {
  // Look up the service each time it's needed: the provider may start later than this plugin, or may have stopped
  if (!(await context.services.connect(service, '^1.0.0'))) return null
  const value = (await context.services.request(service, 'get', null)) as { combats: number }
  return value.combats
})
```

When the page receives `null`, it can show a hint such as "Install the Combat Counter plugin", and other features keep working as usual.

## When the provider stops

A service is available only while the provider is running. After the provider stops, the consumer's requests to it fail with the error code `unavailable`, and the consumer's event subscriptions to it end, and `subscription.closed` completes.

A provider can stop for many reasons: the user disabled it, it crashed, or it is being updated. During an update, the provider stops and then starts again while the consumer keeps running, so the consumer's subscriptions end as well. LookingGrass doesn't notify the consumer when the provider recovers, and doesn't resubscribe on the consumer's behalf.

You can listen to `closed` and degrade the features that depend on the service when it becomes unavailable:

```ts
void subscription.closed.then(({ reason }) => {
  // The subscription also ends when the plugin itself stops; nothing to handle then
  if (context.signal.aborted) return
  context.log.warn('Combat counter service stopped', { reason })
  context.views.set('combats', null)
})
```

If you still need the service later, call `connect` again, and resubscribe once it succeeds.

Also, other plugins can find the provider's service only after its `activate` has completed. So a provider should let `activate` finish as soon as possible, as described in [Activation and Cleanup](./activation.md).

## Service versions

A consumer declares the versions it accepts in `versionRange`. When the provider's version isn't in that range, `connect` returns `null`, and `request` and `subscribe` fail with the error code `incompatible_version`.

We recommend maintaining the service's version according to the SemVer rules:

- When you only add new methods or events, or add new fields to a return value, raise the minor version, for example from `1.0.0` to `1.1.0`. Older consumers that use `^1.0.0` keep working.
- When you remove a method, or change the meaning of a parameter or return value, raise the major version, for example to `2.0.0`. Older consumers won't find the service because the version doesn't match, instead of getting data in a different format.

When a consumer uses a method added in a certain minor version, raise the lower bound of `versionRange` accordingly, for example to `^1.1.0`.

## What users see

A consumer can use the provider's permissions through a service, so LookingGrass shows service relationships in the installation UI and in the plugin details.

When installing a plugin, the "权限" (Permissions) section of the installation UI contains a "插件间服务" (Services between plugins) list:

- For each service the plugin wants to use, the list says “此插件将可以通过战斗计数提供的服务，使用战斗计数已获得的全部权限” (This plugin will be able to use all the permissions Combat Counter has been granted, through the services Combat Counter provides), and lists the sensitive permissions the provider has been granted. If the provider isn't installed yet, the list shows “尚未安装 example.combat-counter” (example.combat-counter isn't installed yet) and offers a "浏览仓库" (Browse repository) button.
- For other plugins that are already installed and will use the services this plugin provides, the list says they “将可以通过 combat-count 服务，使用此插件已获得的全部权限” (will be able to use all the permissions this plugin has been granted, through the combat-count service).

The plugin details also have a "依赖" (Dependencies) section that lists the provider of each service the plugin uses. An optional service carries an "可选" (Optional) label. When the provider is installed, it shows whether it is "已启用" (Enabled) or "已停用" (Disabled). When it isn't installed yet and a repository you have added contains the plugin, you can click "查看" (View) to go and install it.

## Using services during development

Development instances running in the developer tools discover and use services just like installed plugins. The provider can be an installed plugin or a development instance under any development profile name. So when you develop a consumer, you don't need to register the provider as a development instance as long as it's installed and enabled.

You start development instances manually, and LookingGrass doesn't arrange the order for you. If the provider is a development instance too, start the provider first, then the consumer. If a required service of the consumer isn't running yet, the consumer fails to start with the error code `unavailable`.

It doesn't work the other way round: installed plugins can only use services provided by installed plugins, and don't see services provided by development instances. When a plugin is installed, LookingGrass tells the user that consumers will be able to use every permission the provider was granted, through its services; development instances skip that step, so LookingGrass doesn't let installed plugins borrow a development instance's permissions. If you're developing a provider, register the plugins that use it as development instances too.

## Common problems

| Symptom | Cause and fix |
| --- | --- |
| `provide` fails with the error code `permission_denied` | The `services.provide` permission isn't declared, or the name and version passed in aren't exactly the same as in `services.provides`. |
| `connect` fails with the error code `permission_denied` | The `services.consume` permission isn't declared, or the service isn't listed in `services.consumes`. Check whether you wrote the full name `pluginId/name`. |
| `connect` returns `null` | The provider isn't running, or the service's version isn't in the `versionRange`. For an optional service, the provider may also not have started yet. |
| `request` fails with the error code `unavailable` | The provider has stopped. |
| `request` fails with the error code `internal` | The provider's handler function threw an error other than `PluginError`. Check the provider's plugin log. |
| The consumer doesn't receive events | Events are only delivered to consumers that have subscribed at the time of publishing. Wait for `subscription.ready` to complete first, then read the current state. |

## Summary

- The provider declares a service in `services.provides`, registers it with `services.provide`, and publishes events with `services.publish`.
- The consumer declares a service by its full name in `services.consumes`, looks it up with `connect`, and uses it with `request` and `subscribe`.
- The provider responds to requests with its own permissions, so decide carefully what data the service returns.
- LookingGrass guarantees that required services start first; optional services may start later than the consumer, so connect when you need them.
- A provider can stop at any time, and a consumer should be able to keep working when the service is unavailable.
