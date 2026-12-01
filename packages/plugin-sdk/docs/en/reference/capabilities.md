# Permission list

Every permission (capability) a plugin uses has to be written in `capabilities` in the manifest. Native plugins are the exception: they have every permission automatically, see [Native plugins](../guide/native.md). This page lists all the permissions and the methods each one covers. For the concept of permissions, how they are granted, and how to handle permission changes, see [Permissions](../guide/permissions.md).

The read-only arrays `ordinaryCapabilities` and `sensitiveCapabilities`, exported by the SDK, list all ordinary permissions and all sensitive permissions respectively. If the manifest contains a name outside them, LookingGrass rejects the manifest and suggests rebuilding the plugin against the current Plugin API.

## Ordinary permissions

Ordinary permissions are granted together when the plugin is installed. If a plugin calls a method that needs an ordinary permission it hasn't declared, the call fails with the error code `permission_denied`.

| Name | Name shown in the install screen | Purpose | Methods covered |
| --- | --- | --- | --- |
| `session.read` | “读取会话状态” (Read session state) | Read the session's state and changes. | `session.get`, `session.subscribe`; also needed when `observations.subscribe` sets `initial: true`. |
| `game.read` | “读取游戏状态” (Read game state) | Read structured game state such as the player, entities, target, party and zone. | `game.getPlayer`, `game.getCombatants`, `game.subscribe`; also needed when `observations.subscribe` selects `memory` or sets `initial: true`. |
| `events.read` | “读取战斗事件” (Read combat events) | Subscribe to parsed game events. | `events.subscribe`; also needed when `observations.subscribe` selects `events`. |
| `data.read` | “读取游戏资料” (Read game data) | Read the game's table data, names, resources, icons and maps. | All methods of `data`, and the image addresses that start with `/client/` in pages. |
| `ui.register` | “注册功能页面与悬浮窗” (Register feature pages and overlays) | Register feature pages, home panels, settings pages, overlays and settings search entries. | `ui.registerFeature`, `ui.registerOverlay`, `ui.setPreferenceItems`. |
| `ui.overlayplugin` | “使用 OverlayPlugin 兼容页面” (Use OverlayPlugin-compatible pages) | Register OverlayPlugin-compatible overlays. | `ui.registerOverlay` with `compatibility`, which also needs `ui.register`. |
| `ui.overlayplugin.remote` | “加载远程悬浮窗” (Load remote overlays) | Load OverlayPlugin overlays hosted online. The page address is saved by the user in LookingGrass, and the plugin refers to its own pages there by profile ID. | `ui.registerOverlay` with `compatibility.source.kind` set to `remote`, which also needs `ui.register` and `ui.overlayplugin`. |
| `audio.play` | “播放音效” (Play sound effects) | Play audio from the plugin package. | `audio.play`. |
| `tts.say` | “语音播报” (Voice announcements) | Read text aloud on the plugin's voice channels. | `tts.say`. |
| `tts.provide` | “提供 TTS 音色” (Provide TTS voices) | Provide voices for LookingGrass's voice announcements. | `tts.provide`, `VoiceProvider.update`. |
| `services.provide` | “向插件提供服务” (Provide services to plugins) | Provide services to other plugins. | `services.provide`, `services.publish`. |
| `services.consume` | “使用其他插件的服务” (Use other plugins' services) | Use the services declared in `services.consumes` in the manifest. | `services.connect`, `services.request`, `services.subscribe`. |

Even with an ordinary permission granted, a plugin may still be unable to read data, for example because the game isn't connected or there's no game data. In that case the error code is `unavailable`.

## Sensitive permissions

Sensitive permissions are listed one by one in the install screen, together with their purpose. Users can deny any of them, and can change their choice later in the plugin details.

| Name | Name shown in the install screen | With the permission, the plugin can | When not declared or denied |
| --- | --- | --- | --- |
| `identity.read` | “读取角色身份” (Read character identity) | Read the player's real identity. | The player IDs the plugin sees are stand-in IDs used only in the current session, and names are shown as short forms of race and job. The plugin also can't get the content ID or chat content (`gameLog` events). Filters set with stand-in IDs still work. |
| `packets.read` | “读取原始数据包” (Read raw packets) | Subscribe to the unparsed raw packets (IPC packets) between the game client and server. | A `packets.subscribe` subscription can be created, but receives no data. When `observations.subscribe` selects `packets`, the subscription fails with the error code `unavailable`. |
| `memory.read` | “读取游戏内存” (Read game memory) | Resolve memory signatures, and read and observe game memory. | Calls to `memory` methods fail with the error code `unavailable`, together with a reason. |
| `http.request` | “网络请求” (Network requests) | Make HTTP requests through LookingGrass from the backend. | `http.request` calls fail with the error code `unavailable`, together with a reason. |
| `microphone.record` | “使用麦克风” (Use the microphone) | Record audio in a page through `getUserMedia({ audio: true })`. | The browser refuses to record, with the error `NotAllowedError`. |

When a sensitive permission is missing, the plugin sees the same thing as when LookingGrass can't provide the feature. LookingGrass doesn't tell the plugin "permission denied". The stand-in identity affects the player's ID and name, and parameters in some events. Stand-in IDs are valid only in the current session, so don't store one as a player's identity for the long term.

### Granting and revoking

- When a new plugin is installed, all sensitive permissions are on by default.
- When a plugin is updated, permissions the user denied earlier stay denied, and sensitive permissions newly added by the new version are on by default.
- If the user revokes a sensitive permission while the plugin is running, the plugin isn't restarted. Ongoing calls and subscriptions that depend on that permission end with the error code `unavailable`. Raw packet subscriptions don't end, but no longer receive data. After `identity.read` is revoked, later data uses the stand-in identity, and ordered observation subscriptions that depend on it end with the error code `unavailable`. Subscriptions that have already ended don't resume automatically after the permission is granted again.
- A development instance gets its declared ordinary permissions directly, while sensitive permissions are all off by default and have to be turned on in the “权限” (Permissions) section of the development plugin's details. A running plugin can't change these switches.

## Permission states

`context.capabilities.get()` and `capabilities` in the session snapshot both return the current state of each declared permission, of type `Capability`:

| `state` | Meaning |
| --- | --- |
| `available` | Can be used. |
| `denied` | The user denied this sensitive permission. |
| `unavailable` | LookingGrass can't provide this feature right now. `reason` explains why, for example that process memory can't be read. |

After the user changes their choice, the result of `context.capabilities.get()` is updated accordingly.

## Features that need no permission

The following features don't need a declared permission:

- `context.config`, `context.storage`, `context.log` and `context.notifications`;
- `context.clock`;
- `context.views`, and `connectView()` in pages;
- `context.host.openExternal`: before every open, LookingGrass shows the plugin ID and the full address, and opens it only after the user confirms;
- `context.host.openWriteFile`: LookingGrass opens the system save dialog every time, and the user chooses where to save;
- `context.capabilities.get()`.

Pages can also load data and resources directly from the websites in `networkOrigins`, read files through the browser's file picker, and save files by downloading.

## Permissions when using services

A plugin that provides a service responds to requests with its own permissions. A plugin that uses a service only needs to declare `services.consume` and list the services it wants to use in `services.consumes` in the manifest. The install screen tells the user which other plugins' services this plugin will use, and no further authorization is needed each time the service is used afterwards.
