# Permissions

A plugin can read game data, access the network, and show content over the game screen, and users often install plugins from authors they don't know. To let users install plugins with confidence, LookingGrass requires every plugin to declare in advance what it is going to do. Users can see these declarations when they install the plugin, and they can deny the most sensitive ones. While the plugin runs, LookingGrass also makes sure it can only do what it has declared and what the user has allowed.

These declarations are called **permissions** (capabilities). This chapter explains how to declare permissions, what users see, and how to keep a plugin working properly when a permission is missing.

## Declaring permissions

Every permission your plugin uses must be listed in `capabilities` in the manifest. For example, a plugin that reads the session, registers a page, and uploads combat records to a website declares this in its manifest:

```json
{
  "capabilities": ["session.read", "ui.register", "http.request"],
  "networkOrigins": ["https://api.example.com"]
}
```

The chapter that introduces each method says which permission it needs. For the full mapping, see [Service API](../reference/context.md).

What happens if the plugin calls a method that needs a permission, but the permission isn't declared in `capabilities`? That depends on the type of the permission.

## Regular and sensitive permissions

Permissions are either regular or sensitive.

**Regular permissions** cover common features such as reading general game state, registering pages, and playing sounds. They are granted together with the installation, and users can't deny them one by one. If a plugin uses a regular permission it hasn't declared, the call fails with the error code `permission_denied`. This is a programming error. Add the permission to the manifest.

**Sensitive permissions** concern the player's privacy and security: reading the player's real identity, raw packets, and game memory, making network requests in the background, and using the microphone. Users can deny these permissions one by one, and can also revoke them while the plugin is running.

The table below lists the commonly used permissions. For the full list with descriptions, see [Capability list](../reference/capabilities.md).

| Permission | Type | Purpose |
| --- | --- | --- |
| `session.read` | Regular | Read the state of the session and its changes. |
| `game.read` | Regular | Read game state such as the player, entities, party, and zone. |
| `events.read` | Regular | Subscribe to parsed game events. |
| `data.read` | Regular | Read the game's table data, icons, and maps. |
| `ui.register` | Regular | Register pages and overlays. |
| `identity.read` | Sensitive | Read the player's real identity. |
| `packets.read` | Sensitive | Subscribe to raw packets. |
| `memory.read` | Sensitive | Read game memory. |
| `http.request` | Sensitive | Make HTTP requests in the background. |
| `microphone.record` | Sensitive | Record audio in a page. |

## What users see

When a user installs a plugin, LookingGrass shows an “安装插件” (Install plugin) confirmation screen. Its “权限” (Permissions) section lists all the permissions the plugin declares:

- Sensitive permissions are placed in a separate “敏感权限” (Sensitive permissions) group. Each permission gets its own row with a switch and a description of what the plugin can do once it is turned on. For example, the description of `identity.read` is “插件将可以获取可追踪的游戏角色身份；关闭后将向插件提供模糊化的角色名和身份” (the plugin will be able to get traceable game character identities; when turned off, the plugin receives obfuscated character names and identities). `http.request` also lists every address in `networkOrigins`.
- Regular permissions are collapsed under “其他权限” (Other permissions). Users can expand them to take a look, but there are no switches.

The switches for sensitive permissions have these defaults:

- **When a new plugin is installed**, all sensitive permissions are on by default.
- **When a plugin is updated**, permissions the user turned off earlier stay off, and sensitive permissions added by the new version are on by default.

After installation, users can change these switches at any time in the “权限” section of the plugin details in the “插件” (Plugins) page, including while the plugin is running.

::: tip Permissions of development instances
For a development instance registered in the Developer tools, all sensitive permissions are off by default. If your plugin needs a sensitive permission, first turn on the switch in the “权限” section of the development plugin's details, and then start the plugin. You can't change these switches while the plugin is running. See [Development and debugging](./debugging.md) for details.
:::

Native plugins aren't limited by permission management: they have every permission automatically and don't need to declare any, see [Native plugins](./native.md).

## What happens when a sensitive permission is missing

If a plugin hasn't declared a sensitive permission, or the user has denied it, the result is the same as when the feature is temporarily unavailable: the call fails with the error code `unavailable`; a subscription can be created but receives no data; or you get substitute data. Which one it is depends on the permission:

| Permission | When the permission is missing |
| --- | --- |
| `identity.read` | The player IDs the plugin sees are stand-in IDs that are only used in the current session, and names are shown as short race and job names. The plugin also can't get the content ID or chat content (`gameLog` events). Filters set with stand-in IDs still work. |
| `packets.read` | A raw packet subscription can be created, but receives no data. |
| `memory.read` | The call fails with the error code `unavailable` and a reason. |
| `http.request` | The call fails with the error code `unavailable` and a reason. |
| `microphone.record` | When a page calls `getUserMedia({ audio: true })`, the browser refuses to record, with a `NotAllowedError`. |

The stand-in identity affects player IDs, names, and the parameters of some events. A stand-in ID is only valid in the current session, so don't save it as a long-term identity of a player.

## Designing for missing permissions

It is perfectly normal for users to turn off sensitive permissions, so design the features that rely on them as **optional**: when the permission is missing, only that part is unavailable, the rest of the plugin works as usual, and the user is told what happened.

Let's use a plugin that uploads combat records as an example. Uploading needs `http.request`, but the statistics themselves don't. We want the plugin to keep collecting statistics locally after the user turns off network requests, only without uploading, and to explain the reason on the page.

### Reading the permission state

`context.capabilities.get()` returns an object that holds the current state of every permission the plugin declares:

- `{ state: 'available' }`: it can be used.
- `{ state: 'denied' }`: the user denied the permission.
- `{ state: 'unavailable', reason }`: LookingGrass can't provide the feature right now, and `reason` explains why.

Permissions the plugin hasn't declared don't appear in this object.

Before uploading, check whether `http.request` is available:

```ts
import type { Capability, PluginContext } from '@ffcafe/mojito-plugin-sdk'

function uploadState(context: PluginContext): Capability | undefined {
  return context.capabilities.get()['http.request']
}
```

Users can change their choice at any time, so read the state **every time you need it** instead of reading it once in `activate` and saving it.

### Still handle failed calls

Even after the check passes, the user may revoke the permission before the request completes. The request then fails with the error code `unavailable`. So the check only lets you skip calls that are bound to fail. It doesn't replace error handling:

```ts
import { PluginError } from '@ffcafe/mojito-plugin-sdk'

async function upload(context: PluginContext, report: Uint8Array): Promise<boolean> {
  if (uploadState(context)?.state !== 'available') return false
  try {
    await context.http.request('https://api.example.com/reports', { method: 'POST', body: report, timeoutMs: 10_000 })
    return true
  } catch (error) {
    // The user may have revoked the permission after the check and before the request completed
    if (error instanceof PluginError && error.code === 'unavailable') return false
    throw error
  }
}
```

When `upload` returns `false`, the plugin just keeps the record locally, and the statistics are not affected.

### Updating the page when permissions change

Finally, we want the page to tell the user why nothing is uploaded, and to make that message disappear right away when the user turns the switch on.

When the user changes a permission, LookingGrass sends a new session snapshot to the plugins that subscribe to the session, and the `capabilities` in the snapshot hold the latest permission states. So by subscribing to the session (which needs `session.read`), you get notified when permissions change:

```ts
function describe(capability: Capability | undefined): string | null {
  switch (capability?.state) {
    case 'available':
      return null
    case 'denied':
      return 'Uploading is turned off. You can allow “网络请求” (Network requests) under “权限” (Permissions) in the plugin details.'
    case 'unavailable':
      return `Uploading is temporarily unavailable: ${capability.reason}`
    default:
      return 'The plugin has not declared the network request permission.'
  }
}

export async function activate(context: PluginContext) {
  const subscription = context.session.subscribe((batch) => {
    for (const session of batch.items) {
      context.views.set('upload', { notice: describe(session.capabilities['http.request']) })
    }
  })
  await subscription.ready
}
```

The page subscribes to the `upload` channel and shows `notice` whenever it isn't `null`. For how to write the page, see [Page and background communication](./views.md).

Note that `describe` gives different messages for `denied` and `unavailable`. `denied` means the user turned the permission off on purpose, so it is enough to tell them where to turn it on. `unavailable` means LookingGrass can't provide it for now, and there is nothing the user can change in the settings.

## Revoking permissions while the plugin runs

When a user turns off a sensitive permission while the plugin is running, the plugin keeps running and isn't restarted. Only the features that depend on the permission become unavailable:

- Operations in progress that depend on the permission end immediately with the error code `unavailable`. For example, an HTTP request that is waiting for a response fails, and a subscription that watches game memory ends.
- A raw packet subscription doesn't end, but stops receiving data from then on.
- After `identity.read` is turned off, player IDs and names in the data received afterwards are replaced with stand-in identities. The ID of the same player changes at that moment, so if the plugin caches data by player ID, clear these caches when permissions change. A subscription to [ordered observations](./observations.md) that depends on `identity.read` ends with the error code `unavailable`.
- `context.capabilities.get()` and the `capabilities` in session snapshots are updated to the new states.

After the user turns the permission back on, new calls can use it normally. Subscriptions that have already ended don't resume on their own, and the plugin needs to subscribe again.

## Features that need no permission

The following features need no permission declarations:

- Opening an external link with `context.host.openExternal(url)`. Before each link is opened, LookingGrass shows the plugin ID and the full address, and the link opens only after the user confirms.
- Saving a file with `context.host.openWriteFile()`. LookingGrass opens the system's save dialog every time, and the user chooses where to save.
- The plugin's own configuration, storage, logs, and notifications, LookingGrass's clock, and the communication between pages and the background.

In a page, you can also read files through the browser's file picker, or save files by downloading them. A page loading data and resources from the sites in `networkOrigins` doesn't need a separate permission either. See [Network requests](./network.md) for details.

## Permissions when using services

A plugin can use the features of other plugins through [services](./services.md). The plugin that provides the service responds to requests with **its own** permissions, so the plugin that uses the service doesn't need to hold the provider's permissions. For example, a plugin can read the statistics through the service of the combat statistics plugin without declaring `events.read` itself.

So that users know about this connection between plugins, the install screen lists which other plugins' services the plugin will use. As long as the plugin declares the `services.consume` permission and lists the services it uses in `services.consumes` in the manifest, it needs no further authorization each time it uses a service.

## Common mistakes

- **Checking permissions only once at startup.** Users can change their choice at any time. Call `context.capabilities.get()` when you need it, or read the latest state from the session snapshot.
- **Treating a missing sensitive permission as an error.** Turning off a sensitive permission is a normal choice. Let the feature quietly switch off and explain the situation on the page. Don't make the plugin fail to start, and don't keep showing notifications.
- **Using `permission_denied` to tell whether the user denied a permission.** `permission_denied` only means the plugin hasn't declared a regular permission. When the user denies a sensitive permission, the plugin gets `unavailable`.
- **Saving stand-in IDs for the long term.** Without `identity.read`, player IDs are only valid in the current session, and the same player may have a different ID in the next session.

::: tip Upgrading from Plugin API 1.x
Plugin API 2 merges all permissions into a single `capabilities` array, renames the speech permission to `tts.say`, and changes service names to the `pluginId/name` form. When you upgrade from 1.x, update your plugin to the current manifest format and rebuild it.
:::

## Summary

- Every permission a plugin uses must be listed in `capabilities`.
- Regular permissions are granted with the installation. Using one without declaring it gives you `permission_denied`.
- Sensitive permissions are decided by the user one by one and can be revoked at any time. When they are missing, the plugin sees `unavailable`, a subscription with no data, or substitute data.
- Design the features that rely on sensitive permissions as optional: check `context.capabilities.get()` when needed, still handle `unavailable`, and update the page through the session subscription when permissions change.
