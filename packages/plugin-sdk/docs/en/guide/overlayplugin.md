# Overlays compatible with OverlayPlugin

Many players use damage meter overlays in ACT through OverlayPlugin, such as Kagerou, Skyline and MopiMopi. These overlays are web pages that read ACT-format combat data from the interfaces OverlayPlugin provides.

If you already have such an overlay, you don't need to rewrite it for LookingGrass. You can put its pages into the plugin package as they are, and declare which kind of OverlayPlugin interface it uses when registering the overlay. LookingGrass provides the same interface in the page, and the plugin's background provides the ACT-format data. LookingGrass's official overlay plugins such as Kagerou and Skyline are made this way.

If you're writing a brand-new overlay from scratch, use an ordinary overlay; see [Overlays](./overlays.md). This chapter only covers how to run existing pages written for ACT.

## How it works

In ACT, combat data is computed by ACT, and OverlayPlugin delivers it to overlays. In LookingGrass, this work is split among several parts:

1. **The combat statistics plugin** (`ffcafe.combat-statistics`) computes combat data, and through the `ffcafe.combat-statistics/overlay` service it provides the data to other plugins as ACT-format state.
2. **Your plugin's background** uses this service and publishes the state it receives to a channel.
3. **LookingGrass**, when it opens the overlay page, installs a compatibility layer in the page. The compatibility layer reads the state from this channel and hands it to the page through OverlayPlugin's interfaces.

So a compatible plugin usually needs very little background code, and its main content is the original overlay's page files.

## Choosing a protocol

Overlays written for ACT read data through several different interfaces. When registering an overlay, you use `protocol` to tell LookingGrass which one the page uses:

| `protocol` | Pages it applies to |
| --- | --- |
| `modern` | Pages written for ngld's OverlayPlugin. They usually include `common.js` and subscribe to events and call features through `addOverlayListener` and `callOverlayHandler`. |
| `legacy-dom` | Pages written for early OverlayPlugin versions. They receive data through `document.addEventListener('onOverlayDataUpdate', …)`. |
| `actws` | Pages that receive data through ACTWebSocket. They get the WebSocket address from the `HOST_PORT` parameter in the URL. |

If you're not sure, search the page's source for the names `onOverlayDataUpdate`, `OVERLAY_WS` and `HOST_PORT` to see which kind the page uses.

With `modern` and `actws`, LookingGrass appends an `OVERLAY_WS` or `HOST_PORT` parameter to the page's address. The value of the parameter is an address that is handled only inside the page. When the page connects to the WebSocket the way it always did, the connection is handled by the compatibility layer and doesn't touch the real network, so the page usually needs no changes.

## Step 1: Prepare the plugin package

Copy the overlay's built page files into the plugin's directory. The example below puts the pages in an `overlay` directory, where `index.html` is the overlay itself and `config.html` is the settings window the overlay opens:

```text
my-meter/
├─ plugin.json
├─ entry.mjs          background
└─ overlay/
   ├─ index.html
   ├─ config.html
   └─ …               scripts, styles, images and fonts the pages use
```

Then write `plugin.json`:

```json
{
  "schemaVersion": 1,
  "id": "example.my-meter",
  "name": "My Damage Meter",
  "version": "0.1.0",
  "apiVersion": "^2.0.0",
  "entry": { "kind": "worker", "path": "entry.mjs" },
  "capabilities": ["ui.register", "ui.overlayplugin", "services.consume"],
  "networkOrigins": [],
  "services": {
    "consumes": [
      { "name": "ffcafe.combat-statistics/overlay", "versionRange": "^1.0.0", "optional": false }
    ]
  }
}
```

Three permissions are declared here:

- `ui.register` and `ui.overlayplugin`: registering an OverlayPlugin-compatible overlay requires both of these permissions.
- `services.consume`: uses the service provided by the combat statistics plugin. In `services.consumes` this service is declared as required, so users must install and enable combat statistics before they can enable this plugin, and LookingGrass starts combat statistics first. For details on services, see [Services Between Plugins](./services.md).

Combat data contains players' names. If your plugin hasn't been granted the `identity.read` permission, the player names in the data sent by combat statistics are replaced with stand-in names. If the overlay needs to show real names, add `identity.read` to `capabilities` and tell users in the plugin's description why it is needed; see [Permissions](./permissions.md).

## Step 2: Write the background

The background does two things: it publishes the state sent by combat statistics to a channel, and it registers the overlay:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'
import { overlayProducer, overlayState } from '@ffcafe/mojito-plugin-sdk/overlayplugin'

const service = 'ffcafe.combat-statistics/overlay'

export async function activate(context: PluginContext) {
  const producer = overlayProducer(context.views, 'combat')
  let revision = 0

  // Every state sent by combat statistics carries an increasing revision; only use one newer than the current
  const receive = async (input: unknown) => {
    const value = input as { revision: number; state: unknown }
    if (value.revision <= revision) return
    revision = value.revision
    await producer.publish(overlayState(value.state))
  }

  const subscription = context.services.subscribe({ service, event: 'state' }, async (batch) => {
    for (const item of batch.items) await receive(item)
  })
  await subscription.ready
  await receive(await context.services.request(service, 'getState', null))

  await context.ui.registerOverlay({
    id: 'meter',
    name: 'My Damage Meter',
    defaultSize: { width: 400, height: 300 },
    compatibility: {
      kind: 'overlayplugin',
      protocol: 'modern',
      channel: 'combat',
      source: { kind: 'package', entry: 'overlay/index.html', documents: ['overlay/index.html', 'overlay/config.html'] },
    },
  })
}
```

Let's look at it in several parts.

### Reading combat statistics state

The combat statistics service provides a `state` event and a `getState` method, and the content of both is `{ revision, state }`. `state` is the overlay state in ACT format, and `revision` is an increasing sequence number. The code subscribes to the `state` event first, then reads the current state with `getState`, so combat data that existed before the subscription can also be shown. The order in which events and request results arrive isn't fixed, so `receive` only accepts a state with a larger `revision`.

### Publishing state with `overlayProducer`

`overlayProducer(context.views, channel)` comes from `@ffcafe/mojito-plugin-sdk/overlayplugin`, and it publishes the state to the given channel. You could also publish directly with `context.views.set`, but `overlayProducer` does one more important thing:

When `views.set` updates the same channel several times in a short period, it sends only the last value (see [Page and Background Communication](./views.md)). For one fight, this is exactly what we want, because the page only needs the latest data. But when one fight ends and the next begins, if the last result of the previous fight gets merged away, the page misses it. When a fight's `encounterId` changes, `overlayProducer` first sends out the previous fight's last state, and then publishes the new state.

`overlayState(input)` checks that the state has the correct format and returns a copy. The data sent by combat statistics travels through the service and has the type `Value`; after you check it with this function, you get a value of type `OverlayState`.

### Registering the overlay

When registering a compatible overlay, use `compatibility` in place of an ordinary overlay's `entry`. Its fields are as follows:

| Field | Description |
| --- | --- |
| `kind` | Always `overlayplugin`. |
| `protocol` | The protocol the page uses; see [Choosing a Protocol](#choosing-a-protocol) above. |
| `channel` | The channel the background publishes state to, the same one passed to `overlayProducer`. The compatibility layer reads state from it, and some features the page calls are also converted into commands that start with it; see below. |
| `source` | Where the page comes from. For a page from the plugin package, write `{ kind: 'package', entry, documents }`. |

`entry` in `source` is the page the overlay opens; `documents` lists all pages that are allowed to load, and must include `entry`. Pages in the overlay can only navigate to pages in `documents`, and can only open those pages with `window.open`. So if the overlay has a separate settings window, such as `overlay/config.html` here, list it too.

`id`, `name` and `defaultSize` mean the same as for ordinary overlays. The way users add, move and lock the overlay is also the same as for ordinary overlays; see [Overlays](./overlays.md).

### Ending an encounter

Many overlays have an "end encounter" button that calls `OverlayPluginApi.endEncounter()`, or sends `RequestEnd` through ACTWebSocket. When LookingGrass receives such a request, it hands the `encounterId` of the fight the page is currently showing to the background. The background handles it with `producer.onEnd` and passes it on to combat statistics:

```ts
await producer.onEnd(async (encounterId) => {
  const value = (await context.services.request(service, 'endEncounter', { encounterId })) as {
    result: 'ended' | 'alreadyEnded' | 'staleEncounter' | 'notFound'
  }
  return value.result
})
```

The handler must return one of the following results: `ended` (it has ended), `alreadyEnded` (the fight had already ended before), `staleEncounter` (the page isn't showing the current fight) or `notFound` (the fight can't be found). If the page hasn't shown any fight yet, LookingGrass returns `notFound` directly without calling the background.

## Running and checking

Build the background as `entry.mjs`, then register the `plugin.json` in the plugin directory in the developer tools and start it. The overlay appears in the "视图" (Views) section of the development plugin's details, and you can open it by clicking "预览" (Preview); see [Development and Debugging](./debugging.md).

Note that a development instance can only use services provided by other development instances under the same development profile name, and can't see the installed combat statistics plugin (see [Services Between Plugins](./services.md#using-services-during-development)). So during development, register combat statistics as a development instance under the same development profile name too, and start it first.

## What the page receives

The compatibility layer converts the state published by the background into OverlayPlugin events and hands them to the page. The state type `OverlayState` is defined in `@ffcafe/mojito-plugin-sdk/overlayplugin`, and its fields correspond to the events the page receives as follows:

| Field in `OverlayState` | Event a `modern` page receives | Description |
| --- | --- | --- |
| `combatData` | `CombatData` | Combat data in ACT format, including `Encounter`, `Combatant` and `isActive`. All values are strings, as in ACT. |
| `primaryPlayer` | `ChangePrimaryPlayer` | The current player's `charID` and `charName`. |
| `zone` | `ChangeZone` | The current zone's `zoneID` and `zoneName`. |
| `inCombat` | `InCombat` | The in-game combat state, that is, `inGameCombat`. |
| (whether the overlay is locked) | `OverlayStateUpdate` | Sent when the user locks or unlocks the overlay, that is, `isLocked`. |

When a page subscribes to other events, LookingGrass returns `unsupported_event`.

A `legacy-dom` page receives the `onOverlayDataUpdate` event (with `combatData` as its content) and the `onOverlayStateUpdate` event (with `isLocked` as its content). An `actws` page receives two kinds of broadcast messages, `SendCharName` and `CombatData`.

When a piece of data hasn't changed, the compatibility layer doesn't send the corresponding event again. When a field is `null` (for example, when there has been no fight yet), the page doesn't receive the corresponding event either. `availability` in `OverlayState` says whether each field is available and why it isn't; it is used only by the background and LookingGrass, and isn't handed to the page.

## The page's runtime environment

The runtime environment of a compatible page differs from that of an ordinary plugin page:

- The page can use inline scripts and styles.
- The page can load files from the plugin package, and resources from the websites listed in the manifest's `networkOrigins`. All other network requests are blocked.
- The page has its own browser storage, such as `localStorage`. Storage is separated by the overlay's `entry`, and multiple instances of the same overlay share one storage. It is kept permanently: settings the page saved are still there after LookingGrass restarts, and it is cleared when the user clears the plugin's data. A settings window opened from the overlay shares the same storage as the overlay, so settings saved in the settings window can also be read by the overlay.
- A page can't use `connectView()`, and can't use LookingGrass's base styles. The page and the background communicate only through the state described above and the commands described below.

## Other features LookingGrass provides

Besides combat data, a `modern` page can also use the following features through `OverlayPluginApi.callHandler`. Most of them are implemented by the plugin's background: LookingGrass converts the page's call into a command that starts with `channel`, and hands it to the handler the background registered with `context.views.onCommand`.

### Reading the combatant list

When the page calls `getCombatants`, LookingGrass passes the fields of the call, other than `call` and `rseq`, to the background's `${channel}/combatants` command, which in this example is `combat/combatants`. The background should return the result in OverlayPlugin's format, for example `{ combatants: [{ ID: 16, Name: '…', Job: 21, Level: 100 }] }`. If the background hasn't registered this command, the page receives `{ error: "unsupported_call" }`.

### Game icons

`getGameIcon` is an extra call LookingGrass provides, which lets a page show in-game icons, such as job icons:

```js
OverlayPluginApi.callHandler(JSON.stringify({ call: 'getGameIcon', type: 'job', id: 21 }), (result) => {
  const url = JSON.parse(result) // the icon's address, null, or { error }
})
```

LookingGrass passes `{ type, id }` to the background's `${channel}/icons` command, and the background decides which types to support. The official overlay plugins use `type: 'job'` with the ClassJob row number for job icons, and `action` and `status` for ability and status icons. The background can read icons with the `data.read` permission and return the address obtained from `context.data.image`, or `null` if it can't be found. The following example supports only job icons:

```ts
await context.views.onCommand('combat/icons', async (input) => {
  const { type, id } = input as { type: string; id: number }
  if (type !== 'job' || !Number.isSafeInteger(id) || id < 1) return { error: 'invalid_argument' }
  // Job icons are in the 062000 directory, and the file name is 62100 plus the ClassJob row number
  const iconId = 62100 + id
  const path = `ui/icon/062000/${String(iconId).padStart(6, '0')}`
  return (await context.data.image(`${path}_hr1.tex`)) ?? context.data.image(`${path}.tex`)
})
```

This code needs the `data.read` permission declared in the manifest. For how to read game images, see [Game Data](./game-data.md).

`legacy-dom` pages in the plugin package can also call `getGameIcon`, and it is the only feature they can use through `callHandler`.

### Calling the plugin's own commands (Plugin API 2.4)

Since Plugin API 2.4, a `modern` page can call any command registered by the plugin it belongs to. When a page calls `callHandler`, and the call name isn't one of those LookingGrass handles itself (`subscribe`, `unsubscribe`, `getLanguage`, `endEncounter`, `getCombatants`, `getGameIcon` and `makeScreenshot`), and it isn't empty and contains no `/`, LookingGrass forwards it to the background's `${channel}/<call name>` command, and all fields other than `call` and `rseq` are passed to the background as parameters.

For example, to let a page read a piece of text aloud, the page calls:

```js
OverlayPluginApi.callHandler(JSON.stringify({ call: 'say', text: 'Use mitigation' }), (result) => {})
```

The background registers a `combat/say` command to handle it (the `tts.say` permission must also be declared):

```ts
import type { Value } from '@ffcafe/mojito-plugin-sdk'

await context.views.onCommand('combat/say', (input): Value => {
  const { text } = input as { text?: unknown }
  if (typeof text !== 'string') return { error: 'invalid_argument' }
  void context.tts.say(text).catch(() => {})
  return {}
})
```

The background's return value is converted into a JSON string and handed to the page's callback. If the background hasn't registered the command, the callback receives `{ error: "unsupported_call" }`; if the command fails, the callback receives `{ error: "unavailable" }`. When you use this feature, set `apiVersion` to `^2.4.0`.

### Screenshots

The main page of a `modern` overlay can provide a screenshot button, and call this from the button:

```js
OverlayPluginApi.callHandler(JSON.stringify({ call: 'makeScreenshot' }), (result) => {})
```

LookingGrass copies the currently visible area of the overlay to the system clipboard, with the image keeping a transparent background, and other fields in the call are ignored. On success, the callback receives `{ status: 'copied' }`; on failure, it receives a JSON string containing the error message. Only the overlay itself can be captured, and other windows opened from the overlay can't use this feature.

### Calling through WebSocket

All the calls above use `callHandler` as the example. If a `modern` page connects to a WebSocket through `OVERLAY_WS`, it can send the same JSON messages over the WebSocket, and the reply carries the `rseq` from the request, as in OverlayPlugin.

## Attaching custom data (Plugin API 2.3)

Sometimes the background wants to hand information other than combat data to the page, such as display options read from the plugin's settings. Since Plugin API 2.3, you can attach arbitrary JSON data in the `custom` field of `OverlayState`:

```ts
await producer.publish({ ...state, custom: { theme: 'compact', showPets: false } })
```

The page listens for the `mojitoOverlayCustomData` event on `document` and reads the data from `event.detail`:

```js
document.addEventListener('mojitoOverlayCustomData', (event) => {
  applyOptions(event.detail)
})
```

Like the rest of the state, `custom` is merged and sent the way `overlayProducer` does, and is subject to the same message size limit. Only pages in the plugin package can receive it; pages loaded from the web (see below) don't receive it. When you use this feature, set `apiVersion` to `^2.3.0`.

## Pages loaded from the web

Some overlays don't offer files to download and can only be opened by URL. A plugin that has declared the `ui.overlayplugin.remote` permission can write `source` as `{ kind: 'remote', profileId }` to load such a page.

The addresses of these pages are saved by the user in LookingGrass: in "高级 · 远程统计页面" (Advanced · Remote statistics pages) on the "悬浮窗" (Overlays) page, the user adds a page for the plugin and fills in "名称" (Name), "网页地址" (Web address) and "页面协议" (Page protocol). The plugin refers to one of its own pages by `profileId`, and the `protocol` at registration must match the page protocol the user chose. When the user saves or deletes these pages, the plugin they belong to is disabled and needs to be enabled again.

Only pages that belong to the same website (origin) as the address the user filled in can use the compatibility interfaces. Pages loaded from the web don't receive `custom` data either.

## Common problems

| Symptom | Cause and fix |
| --- | --- |
| The plugin can't be enabled, and a message says a dependency isn't installed or isn't enabled | Combat statistics isn't installed or isn't enabled. Enable combat statistics first. |
| The overlay stays blank | After opening the preview window, click "打开 DevTools" (Open DevTools) on the same row and check the console. A common cause is a wrong `protocol`, or the page referencing resources outside the plugin package that aren't in `networkOrigins`. |
| The settings window doesn't open | The settings window's page isn't listed in `documents`. |
| The name shown isn't the player's real name | The plugin didn't declare `identity.read`, or the user denied this permission. |
| `unsupported_protocol` is received when calling the plugin's command | The page's `protocol` isn't `modern`. Only `modern` pages can call the plugin's commands and take screenshots. |
| `unsupported_call` is received when calling the plugin's command | The background hasn't registered the matching `${channel}/<call name>` command, or the command's name doesn't match `channel`. |

## Summary

- An overlay page written for ACT can be put into the plugin package as it is and registered as an overlay with `compatibility`.
- Choose `protocol` according to the interface the page uses: `modern`, `legacy-dom` or `actws`.
- The background uses the combat statistics service and publishes the state to `channel` with `overlayProducer`.
- The page's `getCombatants`, `getGameIcon` and other calls are converted into commands that start with `channel`, and are implemented by the background.
