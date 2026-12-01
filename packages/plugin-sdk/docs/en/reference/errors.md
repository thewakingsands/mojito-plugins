# Error codes

When a LookingGrass API call fails, the returned Promise rejects with a `PluginError`. When a subscription fails or ends, the error appears in the result of `subscription.closed`. This page lists all the error codes. For how to handle the various errors in practice, see [Activation and cleanup](../guide/activation.md), [Permissions](../guide/permissions.md) and [Subscriptions and batches](../guide/subscriptions.md).

## `PluginError`

`PluginError` extends `Error` and is imported from `@ffcafe/mojito-plugin-sdk`.

| Property | Type | Description |
| --- | --- | --- |
| `code` | `ApiError['code']` | The error code. See the table below. |
| `message` | `string` | A description of the error. Some errors include a reason here, for example the explanation when a sensitive permission is missing. When no reason is included, it's the same as `code`. |
| `retryable` | `boolean` | Whether retrying later might succeed. For all errors LookingGrass currently produces, it's `false`. |
| `name` | `string` | Always `PluginError`. |

`toJSON()` returns a plain object that contains only `code`, `message` and `retryable`, of type `ApiError`.

```ts
import { PluginError, type PluginContext } from '@ffcafe/mojito-plugin-sdk'

async function readSaved(context: PluginContext) {
  try {
    return await context.storage.read('saved.json')
  } catch (error) {
    if (error instanceof PluginError && error.code === 'not_found') return null
    throw error
  }
}
```

## Error codes at a glance

| `code` | Meaning | Common situations |
| --- | --- | --- |
| `invalid_argument` | The arguments don't meet the requirements. Fix the way you make the call. | A field, type or value of the arguments is invalid; the same page or overlay ID, the same command or the same service is registered twice in one activation; a second home panel or settings page is registered; `tts.provide` is called a second time; `memory.resolve` finds multiple addresses but `all` isn't set; `actionIds`, `statusIds` or `actorIds` is set for an event type that doesn't support it; a value that can't be copied is passed. |
| `permission_denied` | The plugin lacks an ordinary permission, or accessed something it didn't declare. | An ordinary permission that isn't declared in the manifest is used; the address of an `http.request`, or the address after a redirect, isn't in `networkOrigins`; a service that is provided or used isn't declared in `services` in the manifest. |
| `unavailable` | LookingGrass can't provide this data or feature right now. It may recover later. | The game isn't connected and no replay is playing; no game data is open; a sensitive permission is missing or the user revoked it; memory is read during a replay; `clock.sleep` is called while the clock isn't available yet; a required service isn't running; no voice is available; a network request fails; a file can't be opened or written. |
| `not_found` | The requested object doesn't exist. | The file for `storage.read` or `storage.delete` doesn't exist; the file that `entry` or `icon` points to isn't in the package when registering a page; a page calls a command the backend hasn't registered; `memory.resolve` finds no address; the entry file doesn't exist at startup. |
| `stale_session` | The session, character or game data changed during the call, so this result is out of date. Just discard it. | The session or game data changed while querying game state or reading game data; `memory.read` carries an old `sessionId` or `characterGeneration`; a pending `clock.sleep` meets a switch of the data source; when a data source starts or ends or the character changes, subscriptions to game state, events and packets end, and ordered observations end when the character changes; when the replay clock resets, subscriptions to game state end. |
| `cancelled` | The operation was cancelled. | The `signal` passed in is aborted; a speech is aborted or replaced by a new one; `write` is called on a `FileWriter` after it was closed. |
| `timeout` | The operation exceeded its time limit. | `http.request` exceeds the specified `timeoutMs`; `connectView()` can't establish a connection with LookingGrass within 10 seconds. |
| `quota_exceeded` | The amount of data or the number of concurrent operations exceeded a limit. | The row IDs returned by `data.rowIds` exceed `transport.collectionItems`; a `data.resource` resource exceeds 32 MiB (3 MiB for native plugins); `host.openExternal` or `host.openWriteFile` is called while LookingGrass is already showing a dialog for opening a link or saving a file for the plugin. |
| `overflow` | The data backed up in a subscription exceeded the limit, and the subscription has ended. | A subscription's callback handles data too slowly, and the backlog exceeds `queue.pluginItems`. |
| `source_incomplete` | The data source has a gap or didn't end normally, so the records of an ordered observation can no longer be kept complete. | An ordered observation's data source has a gap or doesn't end normally; when the data source becomes incomplete, event and packet subscriptions end; when the replay clock resets, event subscriptions end. |
| `incompatible_version` | The versions aren't compatible. | The manifest's `apiVersion` doesn't include LookingGrass's current Plugin API version, so the plugin can't start; a service provider's version doesn't match the range declared in `services.consumes`. |
| `plugin_stopped` | The plugin has stopped or is stopping. Wrap up the work at hand. | A method is called through `context` after activation has ended; a new subscription is created in a cleanup function. |
| `clock_reset` | The replay clock was reset, so earlier time-scheduled waits and the results obtained are no longer valid. | When replay time goes backward by more than `clock.replayBackwardResetMs` (1 second by default), a pending `clock.sleep` fails and ordered observations end. Playing a replay again starts a new session and doesn't count as this case. |
| `internal` | An error occurred inside LookingGrass or the plugin. | An internal LookingGrass error; a subscription's callback throws an error; a page command or service handler throws an error other than `PluginError`. |

For the errors each method may produce, see the [Service API](./context.md) and the [Page API](./view.md).

## Why a subscription ended

When a subscription ends, `subscription.closed` resolves to `{ reason, error? }`. `reason` is one of these values:

| `reason` | Meaning | Includes `error` |
| --- | --- | --- |
| `completed` | The subscription ended normally, for example an ordered observation finished wrapping up after `finish()`, or its data source ended normally (such as a replay finishing playback). | No |
| `cancelled` | The plugin called `dispose()`, or aborted the `signal` passed when subscribing. | Usually not. If the `signal` was already aborted when `subscribe` was called, there is an `error` with the code `cancelled`. |
| `listener_error` | The subscription's callback threw an error, or the Promise it returned was rejected. | Yes, with the code `internal`. |
| An error code from the table above | The subscription ended because of this error, for example `overflow`, `stale_session` or `unavailable`. When the subscription couldn't be created, `reason` is also an error code, and `ready` rejects with the same error. | Yes |

For a full description of Subscription, see [Data types](./data.md#subscription).
