# Service API

A plugin's backend gets a `PluginContext` from `activate(context)` and uses all the features LookingGrass provides through it. This page lists every property and method of `context`, service by service. For the lifecycle of `context`, see [Activation and cleanup](../guide/activation.md). For the data types the methods use, see [Data types](./data.md).

## General conventions

- **`options.signal`**: unless noted otherwise, the last parameter of every method, `options`, can carry a `signal` (of type `SubscribeOptions`). When the `signal` is aborted, a call in progress fails with the error code `cancelled`, and a subscription ends. Calls a plugin makes through `context` are all cancelled automatically when the activation ends.
- **Argument errors**: when the arguments don't meet the requirements, the call fails with the error code `invalid_argument`.
- **Permissions**: the start of each service's section notes the permissions it needs. A missing ordinary permission gives the error code `permission_denied`, and a missing sensitive permission gives `unavailable`. For the complete mapping, see the [permission list](./capabilities.md).
- **After activation ends**: calling a Promise-returning method on `context`, creating a subscription, or calling `views.set` all fail with the error code `plugin_stopped`. Creating a new subscription in a cleanup function fails the same way.
- **Versions**: this page notes the version from which the methods and options added after Plugin API 2.0 are available. Anything without a note is available in all 2.x versions. When you use a newly added feature, raise the lower bound of `apiVersion` in the manifest accordingly.

For the meaning of each error code, see [Error codes](./errors.md).

## Activation properties

| Property | Type | Description |
| --- | --- | --- |
| `identity` | `Readonly<PluginIdentity>` | The plugin's ID `id`, version `version`, the ID of this activation `activationId`, the backend type `mode` (`worker` or `native`), and the runtime environment `environment`. The environment is `development` for a development instance and `production` for a normally installed plugin. |
| `limits` | `Limits` | The limits for this activation. Read-only. See below. |
| `signal` | `AbortSignal` | Aborted when this activation ends. |
| `capabilities` | `{ get(): Record<string, Capability> }` | `get()` returns the current state of each declared permission. See [Permission states](./capabilities.md#permission-states). The result is updated after the user changes their choice. Needs no permission. |

### `limits`

The structure of `context.limits` is `{ schemaVersion: 1, revision: string, values }`. The names of the entries in `values` are listed by `limitNames`, exported by the SDK, and a new minor version may add new names. Go by the values in `context.limits.values`. The defaults in the table below are for reference only.

| Name | Default | Meaning |
| --- | --- | --- |
| `transport.messageBytes` | 4194304 (4 MiB) | The maximum number of bytes in a single message. |
| `transport.maxDepth` | 32 | The maximum nesting depth of a passed value. |
| `transport.collectionItems` | 65536 | The maximum number of items in a single array or object. |
| `queue.pluginItems` | 32768 | The maximum number of subscription items waiting for the plugin to process. When exceeded, the subscription ends with the error code `overflow`. |
| `queue.pluginBytes` | 16777216 (16 MiB) | The number of bytes reserved for subscription data waiting for the plugin to process. LookingGrass doesn't currently end subscriptions because of it. |
| `batch.items` | 256 | The maximum number of items in one batch. |
| `batch.bytes` | 1048576 (1 MiB) | The number of bytes reserved for one batch. LookingGrass currently splits batches by item count only. |
| `batch.waitMs` | 16 | The maximum number of milliseconds LookingGrass waits after new data arrives, in order to merge it into one batch. |
| `game.watchMinMs`, `game.watchMaxMs`, `game.watchDefaultMs` | 100, 60000, 250 | The range and default of `intervalMs` of `game.subscribe`. |
| `memory.watchMinMs`, `memory.watchMaxMs`, `memory.watchDefaultMs` | 10, 60000, 100 | The range and default of `intervalMs` of `memory.watch`. |
| `storage.fileBytes`, `storage.pluginBytes` | 3145728, 33554432 | The per-file budget and the total budget declared in the manifest. The defaults when not declared. |
| `clock.replayBackwardResetMs` | 1000 | When replay time goes backward by more than this many milliseconds, LookingGrass treats it as a clock reset. |

## `session`

Reads the session's state. Needs `session.read`. For usage, see [Reading session and game state](../guide/game-state.md) and [Sessions, characters and the clock](../guide/sessions.md).

| Method | Description |
| --- | --- |
| `get(options?): Promise<SessionSnapshot>` | Returns the current session snapshot. When the game isn't connected, the snapshot's `state` is `idle`, which is also a normal result. |
| `subscribe(listener, options?): Subscription` | Subscribes to session snapshots, and `listener` receives a `Batch<SessionSnapshot>`. The first batch has `initial: true` and holds the current snapshot. After that, a new snapshot arrives every time the session changes. Several changes in a short time may be merged into one. You can subscribe even when the game isn't connected. |

## `game`

Queries and subscribes to structured game state. Needs `game.read`. For usage, see [Reading session and game state](../guide/game-state.md). For the structure of each topic, see [Data types](./data.md#game-state).

| Method | Description |
| --- | --- |
| `getPlayer({ fields }, options?): Promise<Sample<PlayerState>>` | Reads the player's own state. `fields` lists the `PlayerField`s you need, and the result contains only those fields. |
| `getCombatants({ ids?, fields, limit? }, options?): Promise<Sample<{ entities, missingIds }>>` | Reads several entities. `fields` lists the `CombatantField`s you need. When `ids` is given, only those entities are read, and IDs that weren't found go in `missingIds`. When `ids` is omitted, all known entities are returned in ascending ID order. `limit` is the maximum number of entities to return, and has to be an integer no smaller than 1. |
| `subscribe(topic, listener, options?): Subscription` | Subscribes to a topic: `player`, `target`, `targetEnmity`, `entities`, `party` or `zone`. `listener` receives a `Batch<Sample<GameTopics[topic]>>`, and the first batch has `initial: true` and holds the current state. |

Options of `game.subscribe`:

| Option | Description |
| --- | --- |
| `fields` | The fields you need. Applies only to the `player` and `entities` topics. When omitted, all fields of the topic are included. |
| `ids` | The entity IDs you need. Applies only to the `entities` topic. |
| `intervalMs` | The read interval (in milliseconds). It has to be an integer, its range is determined by `game.watchMinMs` and `game.watchMaxMs` in `limits`, and the default is `game.watchDefaultMs`. |

Notes:

- When the game isn't connected and no replay is playing, all `game` methods fail with the error code `unavailable`.
- If the session changes during a call, the query fails with the error code `stale_session`. When a data source starts or ends, the player's character changes, or a replay is reset, existing subscriptions end, also with the error code `stale_session`.
- A subscription may merge several changes in a short time into one. When you need every change, use `events`.
- The `targetEnmity` topic is available from Plugin API 2.6.

## `events`

Subscribes to parsed game events. Needs `events.read`. For usage, see [Game events](../guide/events.md). For the event types, see [Data types](./data.md#game-events).

| Method | Description |
| --- | --- |
| `subscribe(type, listener, options?): Subscription` | Subscribes to one or several kinds of event. `type` is the name of an event type, or an array of distinct names. `listener` receives a `Batch<Sample<GameEvent<T>>>`. Events within the same subscription are delivered in the order they happened. |

Options:

| Option | Description |
| --- | --- |
| `actorIds` | Receive only events related to these actors. Can't be used with `zoneChanged`, `mapEffect`, `systemLogMessage`, `gameLog` and `cutsceneChanged`. |
| `actionIds` | Receive only events related to these actions. Can be used only with `castStarted`, `castCancelled` and `actionEffect`. |
| `statusIds` | Receive only events related to these statuses. Can be used only with `statusesReplaced`, `statusChanged`, `statusSlotsChanged` and `overTimeTick`. |

Notes:

- If any one of the subscribed event types doesn't support a filter you set, the subscription fails with the error code `invalid_argument`.
- When there's no data source, or LookingGrass can't parse the current data, the subscription fails with the error code `unavailable`.
- After the subscription is created, the first batch is a batch with an empty `items` and `initial` set to `true`.
- When a data source starts or ends or the player's character changes, the subscription ends with the error code `stale_session`. When a replay is reset or the data source is no longer complete, it ends with the error code `source_incomplete`.
- From Plugin API 2.5, when a data gap is detected, the batch carries `gapBefore: true`.

## `packets`

Subscribes to raw IPC packets. Needs the sensitive permission `packets.read`. For usage, see [Game events](../guide/events.md#raw-packets). For the structure of `Packet`, see [Data types](./data.md#raw-packets).

| Method | Description |
| --- | --- |
| `subscribe('ipc', listener, options?): Subscription` | Subscribes to packets, and `listener` receives a `Batch<Sample<Packet>>`. |

Options:

| Option | Description |
| --- | --- |
| `directions` | `recv` (server to client) and `send` (sent by the client). Only `recv` by default. |
| `channels` | `zone`, `chat` or `lobby`. Only `zone` by default. |
| `opcodes` | Receive only packets with these opcodes. Each item is an integer from 0 to 65535. |
| `types` | Receive only packets that LookingGrass identifies as these types. |

Notes:

- When `packets.read` isn't declared or the user denied it, the subscription can still be created, but it receives no data.
- If you choose a channel other than `zone`, or choose `send` during a replay, the subscription fails with the error code `unavailable`. The same applies when there's no data source.
- After the subscription is created, the first batch is an empty initial batch. When a data source starts or ends or the character changes, the subscription ends with the error code `stale_session`. When the data source is no longer complete, it ends with the error code `source_incomplete`.
- From Plugin API 2.5, when a data gap is detected, the batch carries `gapBefore: true`.

## `memory`

Resolves memory signatures, and reads and observes game memory. Needs the sensitive permission `memory.read`. It can be used only while connected to a running game. During a replay or when the game isn't connected, calls fail with the error code `unavailable`.

| Method | Description |
| --- | --- |
| `resolve(signature, options?): Promise<Sample<{ addresses, build }>>` | Resolves a memory signature and returns the addresses found and the game's version. When nothing is found, the error code is `not_found`. When several addresses are found but `options.all: true` isn't set, the error code is `invalid_argument`. |
| `read(selection, options?): Promise<Record<string, Sample<MemoryResult>>>` | Reads each memory range in `selection.ranges` and returns the results by each range's `key`. If one range fails to read, its result is `{ error }`, and the other ranges aren't affected. |
| `watch(selection, listener, options?): Subscription` | Reads repeatedly at the interval of `options.intervalMs`, and `listener` receives a `Batch<Sample<MemoryResult & { key }>>`. The range of the interval is determined by `memory.watchMinMs` and `memory.watchMaxMs` in `limits`, and the default is `memory.watchDefaultMs`. |

Related types:

| Type | Structure |
| --- | --- |
| `MemorySignature` | `{ kind: 'builtin', name }` uses a signature built into LookingGrass. `{ kind: 'pattern', pattern, protection, alignment }` uses your own signature. `pattern` is uppercase hexadecimal bytes separated by spaces, with unknown bytes written as `??`. `protection` is `executable`, `readable` or `writable`. `alignment` is a power of 2. |
| `MemorySelection` | `{ sessionId, characterGeneration, ranges }`. `sessionId` and `characterGeneration` have to match the current session, otherwise the error code is `stale_session`. Each item in `ranges` is `{ key, address, length }`, and `key` can't be duplicated. |
| `MemoryResult` | `{ data: Uint8Array }` or `{ error: ApiError }`. |

When the session or character changes, calls in progress fail and subscriptions being observed end, both with the error code `stale_session`.

## `observations`

Puts selected packets, events and memory changes into one subscription, in the order they have in the data source. Available from Plugin API 2.2. For usage, see [Ordered observations](../guide/observations.md). For the structure of `Observation`, see [Data types](./data.md#ordered-observations).

| Method | Description |
| --- | --- |
| `subscribe(selection, listener, options?): ObservationSubscription` | Subscribes according to `selection`, and `listener` receives a `Batch<Sample<Observation>>`. Besides the members of `Subscription`, the returned object also has `finish()`. |
| `finish(): Promise<void>` | Stops receiving new data and waits until every batch already received has been acknowledged, and then the subscription ends with `completed`. If the subscription ended with an error, it rejects with that error. If the subscription was cancelled, it rejects with `cancelled`. |

Fields of `selection`:

| Field | Description | Permission needed |
| --- | --- | --- |
| `packets` | The packet filters, the same as the options of `packets.subscribe` (excluding `signal`). Values in each array can't be duplicated. | `packets.read` |
| `events` | `{ types, filters? }`. `types` is an array of event types, and `filters` is the same as the filter options of `events.subscribe`. | `events.read` |
| `memory` | A non-empty array of distinct values from `combatant`, `party`, `zone` and `player`. | `game.read` |
| `initial` | When `true`, the current state is delivered first, ending with `snapshotEnd`. | `game.read` and `session.read` |

At least one of `packets`, `events` and `memory` must be selected. If the plugin has `identity.read` and selects `events`, `memory` or `initial`, the subscription also depends on that permission, and when the user revokes it, the subscription ends with the error code `unavailable`.

When the game isn't connected and no replay is playing, the subscription can still be created, and it starts receiving data from the next data source. When the data source ends normally (for example, a replay finishes playing), the subscription ends with `completed`.

A subscription ends early in these cases: the data source has a gap or is no longer complete (`source_incomplete`); a replay is rewound (`clock_reset`); LookingGrass connects to a new data source (`stale_session`); the user revokes a needed permission (`unavailable`); the backlog exceeds the limit (`overflow`).

## `data`

Reads the game's table data, names, resources, icons and maps. Needs `data.read`. For usage, see [Game data](../guide/game-data.md).

All methods fail with the error code `unavailable` when no game data is open, and fail with `stale_session` if the game data is switched during the call. `language` can be `ja`, `en`, `de`, `fr`, `chs`, `cht`, `ko` or `tc`. For tables that don't vary by language, write `none`.

| Method | Description | Version |
| --- | --- | --- |
| `rowIds(sheet, language, options?): Promise<number[]>` | Returns, in ascending order, the row IDs that actually exist in the table. When the count exceeds `transport.collectionItems` in `limits`, the error code is `quota_exceeded`. | |
| `rows(sheet, ids, language, options?): Promise<DataRow[]>` | Reads the specified rows and returns each row's subrows and cells. When `options.columns` is set, cells are returned in the order of the requested EXDSchema column names, and for now this is supported only for `Map` tables with a recognized column layout. When omitted, all cells are returned in the original order declared in the client's EXH file. | `columns` from 2.1 |
| `name(kind, id, language, options?): Promise<string>` | Returns the name of an action (`action`), status (`status`), place name (`placeName`), zone (`territoryType`) or map (`map`). | |
| `icon(id, options?): Promise<GameIcon \| null>` | Returns an icon's PNG data: `{ mime: 'image/png', width, height, data }`. `id` is an integer from 0 to 999999. Returns `null` if the icon doesn't exist. | |
| `image(path, options?): Promise<string \| null>` | Returns a local URL for an image in the game, or `null` if the resource doesn't exist. | |
| `map(id, options?): Promise<string \| null>` | Returns a local URL for a map image, or `null` if the map doesn't exist. | |
| `resource(path, options?): Promise<Uint8Array \| null>` | Returns the raw bytes of a game resource, or `null` if the resource doesn't exist. When the resource exceeds 32 MiB (3 MiB for native plugins), the error code is `quota_exceeded`. | |
| `version(options?): Promise<string \| null>` | Returns the content of `ffxivgame.ver` in the game directory, or `null` if the file doesn't exist or is empty. It's read again on every call. | |

The URLs returned by `image` and `map` are valid only in this activation, and only as long as the game data isn't switched. The structure of `DataRow` is `{ rowId, subrows: { subrowId, cells }[] }`, and each cell `Cell` is `{ type, value }`, where `type` is `string`, `number`, `boolean` or `bigint`.

## `ui`

Registers pages, overlays and settings search entries. Needs `ui.register`. For usage, see [Pages](../guide/pages.md), [Overlays](../guide/overlays.md) and [Settings search](../guide/settings-search.md).

| Method | Description | Version |
| --- | --- | --- |
| `registerFeature(definition, options?): Promise<Disposer>` | Registers a feature page, home panel or settings page, and returns a function that unregisters it. | |
| `registerOverlay(definition, options?): Promise<Disposer>` | Registers a kind of overlay and returns a function that unregisters it. | |
| `setPreferenceItems(items): Promise<void>` | Replaces all the settings search entries submitted earlier with `items`. Passing an empty array clears them all. It has no `options` parameter. | |

Fields of `FeatureDefinition`:

| Field | Description |
| --- | --- |
| `id` | The page's ID. It can use only lowercase letters and digits, optionally separated by dots, hyphens or underscores. |
| `name` | The page's name. It can't be empty. |
| `entry` | The path of the page's HTML file in the package. |
| `placement` | `sidebar` (the default, a feature page in the sidebar, any number), `home` (the home panel, one per plugin) or `settings` (the settings page, one per plugin). |
| `icon` | The path in the package of the icon shown in the sidebar. It can be SVG, PNG, JPG, WebP, GIF or ICO, and the file can't exceed 64 KB. An icon whose format or size doesn't meet the requirements is ignored. |

The fields of `OverlayDefinition` are `id`, `name`, `defaultSize` and `entry`. `defaultSize` is `{ width, height }`, both of which have to be integers from 64 to 8192. When registering an OverlayPlugin-compatible overlay, use `compatibility` instead of `entry`. This needs the `ui.overlayplugin` permission. See [OverlayPlugin-compatible overlays](../guide/overlayplugin.md) for details.

The fields of `PreferenceItem` are `id`, `title` and `description`. `id` is written the same way as a page ID and can't be duplicated within one submission. `title` can't be empty. `description` can be an empty string.

Registration fails in these cases:

- Within the same activation, the ID is the same as an already registered feature page or overlay (feature pages and overlays share one set of IDs), with the error code `invalid_argument`.
- A second home panel or settings page is registered, with the error code `invalid_argument`. After you cancel the earlier registration, you can register again.
- The file that `entry` or `icon` points to isn't in the package, with the error code `not_found`.
- When the arguments of `setPreferenceItems` don't meet the requirements, the error code is `invalid_argument`, and the entries submitted earlier stay unchanged.

Settings search entries are valid only in this activation, and appear in search results only when the plugin has registered a settings page.

## `views`

Publishes state to this plugin's pages and receives commands from pages. Needs no permission. For usage, see [Page and backend communication](../guide/views.md). For the page-side methods, see the [Page API](./view.md).

| Method | Description |
| --- | --- |
| `set(channel, value): void` | Saves the latest value of a channel. Values set several times in a short time are merged and sent at most once every 200 milliseconds, so the value you pass in can't be modified afterwards. When LookingGrass rejects a value, the SDK writes a warning log, and the next call to `set` or `flush` throws this error. It has no `options` parameter. |
| `flush(options?): Promise<void>` | Sends all values that haven't been sent yet right away, and resolves after LookingGrass has processed them. |
| `onCommand(channel, handler, options?): Promise<Disposer>` | Registers a command pages can call. `handler(value, view)` receives the value the page passed and the page's `ViewIdentity`, and its return value becomes the result of the page's `command`. Only one command can be registered per channel, and registering twice gives the error code `invalid_argument`. |

A channel name can't be empty or contain control characters. When a page calls a command that isn't registered, the call fails on the page side with the error code `not_found`.

## `audio`

Plays audio from the plugin package. Needs `audio.play`. For usage, see [Sound](../guide/sound.md).

| Method | Description |
| --- | --- |
| `play({ path }, options?): Promise<void>` | Plays the audio at `path` in the package right away, at the same time as any speech in progress. `options.volume` is a volume between 0 and 1, 1 by default. When the file isn't in the package, the error code is `not_found`. |

## `tts`

Reads text aloud, or provides voices to LookingGrass. Available from Plugin API 2.0. For usage, see [Sound](../guide/sound.md).

| Method | Description | Permission |
| --- | --- | --- |
| `say(text, options?): Promise<void>` | Reads `text` aloud on the channel given by `options.channel`, or on the `default` channel when omitted. Which voice is used and how it's played is chosen by the user for that channel. It returns after the speech finishes. When the channel isn't declared in the manifest, the error code is `invalid_argument`. When the speech is aborted or replaced by a new one, the error code is `cancelled`. When no voice is available, the error code is `unavailable`. | `tts.say` |
| `provide(voices, synthesize, options?): Promise<VoiceProvider>` | Provides a set of voices to the user. When the voice the user chose needs to read something, LookingGrass calls `synthesize({ voice, text }, { signal })`, which has to return encoded audio that Chromium can play, such as MP3, WAV or Ogg/Opus. Each plugin can register only once, and a second call gives the error code `invalid_argument`. Aborting `options.signal` unregisters it. | `tts.provide` |

`voices` is a non-empty array of `Voice`, each being `{ id, name, online }`. `id` can't be duplicated within the plugin and has to stay the same across versions, because the user's choice is saved by it. `online: true` means the text is sent to a network service when this voice reads it. For `online` voices, LookingGrass caches the synthesized results and splits the text at the names of current party members, so `synthesize` may receive only part of a sentence. Text that's already cached isn't synthesized again.

Methods of `VoiceProvider`: `update(voices)` replaces the provided voices (calling it after unregistering gives the error code `unavailable`), and `dispose()` unregisters.

## `host`

Opens links in the browser and saves files to a location the user chooses. Both operations are confirmed by the user and need no declared permission.

| Method | Description | Version |
| --- | --- | --- |
| `openExternal(url, options?): Promise<'opened' \| 'cancelled'>` | Shows the plugin's name and the full address, and opens it in the browser after the user confirms. `url` has to be an `http:` or `https:` address and can't contain a user name or password. | |
| `openWriteFile({ extensions? }, options?): Promise<FileWriter \| null>` | Opens the system save dialog. `extensions` are the allowed extensions, which can contain only letters and digits. Returns `null` if the user cancels. When the file can't be opened, the error code is `unavailable`. | 2.2 |

A `FileWriter` is valid only in this activation, and LookingGrass closes it when the plugin stops:

| Member | Description |
| --- | --- |
| `name` | The file name the user chose, without the directory. |
| `write(bytes, options?): Promise<void>` | Appends a chunk of data to the end of the file, and resolves when that chunk has been written to the file. Multiple calls are written in order. Calling it after closing gives the error code `cancelled`. When writing fails, the error code is `unavailable`. |
| `close(): Promise<void>` | Closes the file after earlier writes have finished, and resolves after the file is closed. |

For usage, see [Network requests](../guide/network.md#opening-links-in-the-browser) (`openExternal`) and [Ordered observations](../guide/observations.md#saving-to-a-file-the-user-chooses) (`openWriteFile`).

## `http`

Makes HTTP requests from the backend. Needs the sensitive permission `http.request`. For usage, see [Network requests](../guide/network.md).

| Method | Description |
| --- | --- |
| `request(url, options?): Promise<{ status, headers, body, url }>` | Makes a request and returns the status code, response headers, response body (`Uint8Array`) and the final URL. |

Options:

| Option | Description |
| --- | --- |
| `method` | `GET` (the default), `HEAD`, `POST`, `PUT`, `PATCH` or `DELETE`. |
| `headers` | Request headers. You can't set `host`, `connection`, `transfer-encoding`, `upgrade`, `te`, `trailer` or headers that start with `proxy-`. |
| `body` | The request body, a `string` or `Uint8Array`. |
| `credentials` | `omit` (the default) or `include`. With `include`, LookingGrass stores and sends cookies separately for the plugin, and you can no longer set the `cookie` request header by hand. |
| `timeoutMs` | The timeout in milliseconds. The request has a timeout only if this is set, and the error code on timeout is `timeout`. |

Notes:

- The request's address and the address after each redirect must be in `networkOrigins` in the manifest, otherwise the error code is `permission_denied`.
- Requests use the system's proxy settings. Requests such as `POST` don't follow a 301 or 302 redirect and return that response directly. When redirected to another origin, all request headers except `accept`, `accept-language`, `content-type` and `content-length` are removed.
- The returned `headers` don't include `set-cookie`.
- When there's a network error or too many redirects, the error code is `unavailable`.

## `config`

Reads and writes the plugin's own configuration by key. Needs no permission. For usage, see [Configuration and storage](../guide/storage.md).

| Method | Description |
| --- | --- |
| `get(key, options?): Promise<Json>` | Reads one configuration entry, and returns `null` if it doesn't exist. |
| `set(key, value, options?): Promise<void>` | Writes one configuration entry. `value` has to be `Json` and can't contain bigint or binary data. |

`key` can't be empty or contain control characters.

## `storage`

Reads and writes the plugin's own files. Needs no permission. For usage, see [Configuration and storage](../guide/storage.md).

| Method | Description |
| --- | --- |
| `read(path, options?): Promise<Uint8Array>` | Reads a file. When the file doesn't exist, the error code is `not_found`. |
| `write(path, bytes, options?): Promise<void>` | Writes a file, creating the directories it needs automatically. The file is replaced as a whole, so a read never sees half-written content. |
| `delete(path, options?): Promise<void>` | Deletes a file. When the file doesn't exist, the error code is `not_found`. |
| `list(path, options?): Promise<string[]>` | Lists all files under a directory (including files in subdirectories), returning paths relative to the storage root, in lexicographic order. When `path` is an empty string, all files are listed. When the directory doesn't exist, it returns an empty array. |

`path` has to follow the rules for [paths inside the package](./manifest.md#paths-inside-the-package). The storage budget declared in the manifest doesn't limit writes.

## `log`

Writes the plugin's log. Needs no permission. These methods have no return value and no `options` parameter. For how to view logs, see [Development and debugging](../guide/debugging.md).

| Method | Description |
| --- | --- |
| `debug(message, fields?)`, `info(message, fields?)`, `warn(message, fields?)`, `error(message, fields?)` | Write a log entry at the matching level. `fields` is additional `Json` data. |

## `notifications`

Adds notifications to LookingGrass's notification list. Needs no permission. For usage, see [Pages](../guide/pages.md#notifications).

| Method | Description |
| --- | --- |
| `send({ title, detail? }, options?): Promise<void>` | Adds a notification. `title` can't be empty, and `detail` is an empty string when omitted. Notifications are kept until LookingGrass exits, and LookingGrass keeps at most the latest 50. |

## `clock`

Uses the clock of the current game or replay. Needs no permission. When connected to the game, time comes from LookingGrass's clock. When playing a replay, time comes from the clock in the recording, which pauses with the replay and speeds up or slows down with the replay's speed. For usage, see [Sessions, characters and the clock](../guide/sessions.md).

| Method | Description |
| --- | --- |
| `now(): number \| null` | Returns the current time (Unix milliseconds), or `null` when the clock isn't available yet. |
| `state(): ClockState` | Returns the clock's full state. See [Clock state](./data.md#clock-state). |
| `sleep(ms, options?): Promise<void>` | Waits for `ms` milliseconds by this clock. When the clock isn't available yet, the error code is `unavailable`. When a replay is rewound, the error code is `clock_reset`. When the data source switches, the error code is `stale_session`. |
| `setTimeout(callback, ms): Disposer` | Calls `callback` after `ms` milliseconds by this clock, and returns a function that cancels it. When the wait fails for the reasons above, `callback` isn't called and no error is thrown. |

## `services`

Provides services to other plugins, or uses other plugins' services. For usage, see [Services between plugins](../guide/services.md).

| Method | Description | Permission |
| --- | --- | --- |
| `provide({ name, version }, handler, options?): Promise<Disposer>` | Registers a service and returns a function that unregisters it. `name` and `version` have to match one item of `services.provides` in the manifest exactly, otherwise the error code is `permission_denied`. Registering a service with the same name twice gives the error code `invalid_argument`. | `services.provide` |
| `publish(name, event, payload, options?): Promise<void>` | Publishes `payload` to the plugins subscribed to this service's `event`. `name` is the name used in `provide`, without the plugin ID. When this service isn't running, the error code is `unavailable`. | `services.provide` |
| `connect(service, versionRange, options?): Promise<ServiceProvider \| null>` | Looks up a service and returns `{ service, version }`. Returns `null` when the service's provider isn't running, or its version doesn't match `versionRange` or the range declared in `services.consumes`. | `services.consume` |
| `request(service, method, payload, options?): Promise<Value>` | Calls a method of a service and returns the provider's result. | `services.consume` |
| `subscribe({ service, event }, listener, options?): Subscription` | Subscribes to one kind of event of a service, and `listener` receives a `Batch<Value>`. When the service stops, the subscription ends with the error code `unavailable`. | `services.consume` |

Notes:

- The `service` in `connect`, `request` and `subscribe` is written as the full `pluginId/name` and has to be declared in `services.consumes` in the manifest, otherwise the error code is `permission_denied`.
- `request` and `subscribe` fail with the error code `unavailable` when the provider isn't running, and fail with `incompatible_version` when the provider's version doesn't match the range declared in `services.consumes`.
- The provider's `handler(request, context)` receives `{ method, payload }`, and `{ signal, consumerId }`. `consumerId` is the caller's plugin ID, and `signal` is aborted when the call is cancelled. The provider responds to requests with its own permissions. A `PluginError` thrown by `handler` is passed to the caller unchanged, and any other error becomes `internal`.
- The names of `method` and `event` can't be empty or contain control characters.
