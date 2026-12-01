# Page API

A plugin's pages (feature pages and overlays) can't use `PluginContext`. They communicate with their own backend through `@ffcafe/mojito-plugin-sdk/view`. This page lists all the page-side APIs. For how pages and the backend work together, see [Page and backend communication](../guide/views.md). For the backend-side methods, see the [Service API](./context.md#views).

## `connectView()`

`connectView(): Promise<ViewBridge>` connects to this plugin's backend and returns a `ViewBridge`.

- Calling it several times in the same page returns the same object.
- If it can't establish a connection with LookingGrass within 10 seconds, it fails with the error code `timeout`.
- When the page is destroyed (`pagehide`), the connection closes automatically, and the page's subscriptions end with it.

## `ViewBridge`

| Member | Description |
| --- | --- |
| `identity` | The current page's identity, of type `ViewIdentity`. See below. |
| `snapshot(channel, options?): Promise<Value>` | Reads the current value of a channel. If the backend has never published this channel, it returns `null`. |
| `subscribe(channel, listener, options?): Subscription` | Subscribes to a channel, and `listener` receives a `Batch<Value>`. When the subscription is created, if the backend has already published this channel, the first batch has `initial: true` and holds the current value. Otherwise the first batch is an empty initial batch. After that, it receives every new value the backend sends. |
| `command(channel, value, options?): Promise<Value>` | Calls a command the backend registered with `views.onCommand` and returns the command's return value. |
| `on(name, listener): () => void` | Receives events LookingGrass sends to this page, and returns a function that stops receiving them. |

`options` can carry a `signal`. When it's aborted, the call fails or the subscription ends with the error code `cancelled`. For the structure of `Subscription` and `Batch`, see [Data types](./data.md#subscription).

### Values received by `subscribe`

The backend's `views.set` sends at most once every 200 milliseconds. If the same channel changes several times in that time, only the last value is sent, so the page doesn't necessarily receive every intermediate value. If LookingGrass rejects a value the backend published, it keeps using the previously accepted value, and the page still sees that value.

### `command` errors

| Situation | Error code |
| --- | --- |
| The backend hasn't registered this command | `not_found` |
| The command's handler threw a `PluginError` | The same as the error thrown |
| The command's handler threw any other error | `internal` |
| The command was unregistered while it was running | `unavailable` |
| The channel is empty or contains control characters | `invalid_argument` |

For how to handle a failing command, see [When a command fails](../guide/views.md#when-a-command-fails).

### How `on` behaves

- Each call is an independent registration, even if you pass the same function.
- Each listener runs in its own microtask, so a listener that throws an error doesn't stop the others from receiving the event.
- If an event arrives when there are no listeners yet, the SDK keeps only the latest one of each event kind and hands it to the first listener registered.

## Page events

`ViewEvents` lists the events LookingGrass sends to pages:

| Event name | Value type | Description |
| --- | --- | --- |
| `navigate-to-preference-item` | `{ id: string; keyword: string }` | The user picked one of the plugin's settings items in settings search or the command palette. It's sent only to the settings page. `id` is the item ID submitted with `setPreferenceItems`. `keyword` is the text the user typed in the search box, with leading and trailing whitespace removed, and it may be pinyin or initials. The page can simply ignore an `id` it doesn't recognize. |

For how to use settings search, see [Settings search](../guide/settings-search.md).

## `ViewIdentity`

`view.identity` and the second argument that backend command handlers receive are both a `ViewIdentity`:

| Field | Type | Description |
| --- | --- | --- |
| `viewId` | `string` | This page's ID. Every page load gets a new ID. |
| `kind` | `'feature' \| 'overlay'` | Whether the page is a feature page or an overlay. |
| `definitionId` | `string` | The `id` used when this page was registered. |
| `instanceId` | `string \| null` | The ID of the overlay instance. `null` for a feature page. |
| `placement` | `'sidebar' \| 'home' \| 'settings' \| null` | Where the feature page is shown. `sidebar` if not specified. `null` for an overlay. |

## Page lifecycle

- The LookingGrass window shows only one plugin page at a time. When the user leaves a page, it's destroyed. When it's opened again, LookingGrass loads a new page, and `viewId` changes with it.
- When the plugin stops, is disabled or is updated, its pages are closed.
- When an overlay is hidden, its page isn't destroyed and keeps running.

For details, see [Page lifecycle](../guide/pages.md#the-lifecycle-of-a-page) and [Overlays](../guide/overlays.md).
