# SDK entry points

The SDK's package name is `@ffcafe/mojito-plugin-sdk`. Install it as a devDependency during development:

```sh
npm install --save-dev @ffcafe/mojito-plugin-sdk
```

A plugin's backend gets its `context` from `activate(context)`, and its pages connect to the backend through `connectView()`. Merely importing the SDK doesn't start the plugin or open a connection to LookingGrass. This page lists the SDK's import paths and what each one exports. For setting up a project, see [Quick start](../guide/quick-start.md). For writing unit tests, see [Unit testing](../guide/testing.md).

## Import paths

| Import path | Where it's used | What it exports |
| --- | --- | --- |
| `@ffcafe/mojito-plugin-sdk` | Backend | All the types, `PluginError`, the lists of permission names, `iterateBatches`, the manifest-related functions and the `limits`-related functions. See below. |
| `@ffcafe/mojito-plugin-sdk/view` | Pages | `connectView` and `ViewBridge`. See the [Page API](./view.md). |
| `@ffcafe/mojito-plugin-sdk/schema` | Build tools, tests | Functions that check manifests, version numbers and paths inside the package, and LookingGrass's current Plugin API version. |
| `@ffcafe/mojito-plugin-sdk/errors` | Backend, tests | `PluginError`, and functions for creating and checking errors. |
| `@ffcafe/mojito-plugin-sdk/overlayplugin` | Backend | The types and functions used by OverlayPlugin-compatible overlays. See [OverlayPlugin-compatible overlays](../guide/overlayplugin.md). |
| `@ffcafe/mojito-plugin-sdk/testing` | Tests | `createTestContext`. See below. |

The entry points `client`, `connection`, `messages`, `protocol` and `transport` are used by LookingGrass to establish connections and carry messages. Plugins don't need to use them directly.

## `@ffcafe/mojito-plugin-sdk`

| Export | Description |
| --- | --- |
| Types | `PluginContext`, `Activate`, `Disposer`, the interface of each service, and all the types listed in [Data types](./data.md). |
| `PluginError` | The error class thrown when an API call fails. See [Error codes](./errors.md). |
| `ordinaryCapabilities`, `sensitiveCapabilities` | The names of ordinary and sensitive permissions, both read-only arrays. See the [permission list](./capabilities.md). |
| `iterateBatches(register)` | Turns a subscription into an async iterator. See below. |
| `Manifest` | The type of the manifest. See [Manifest fields](./manifest.md). |
| `PluginCategory`, `pluginCategories` | The type of the manifest's `category` and all its values, `['feature', 'overlay']`. See [Category](./manifest.md#category). |
| `defaultStorageLimits` | The default storage budget: `{ totalBytes: 67108864, fileBytes: 3145728 }`. |
| `storageLimits(manifest)` | Returns the storage budget that actually applies to a given manifest. |
| `ttsChannels(manifest)` | Returns all of the plugin's voice channels, that is, the channels declared in the manifest. If `default` isn't listed, it comes first. |
| `limitNames`, `LimitName`, `Limits` | The names and types of the limits in `context.limits`. See the [Service API](./context.md#limits). |
| `limitsSnapshot(input)` | Checks and freezes a `Limits`, and throws an error if any limit is missing. You can use it to build `limits` when writing tests. |

The type of `activate` is `Activate`: `(context: PluginContext) => void | Disposer | Promise<void | Disposer>`.

### `iterateBatches`

`iterateBatches<T>(register: (listener: BatchListener<T>) => Subscription): AsyncIterableIterator<Batch<T>>`

- `register` receives a `listener` provided by the SDK and returns the subscription created with it, for example `iterateBatches<SessionSnapshot>((listener) => context.session.subscribe(listener))`.
- Specify the data type in the type parameter. Otherwise, in `strict` mode, TypeScript can't infer the type of `batch.items`.
- Each time you fetch the next batch, the previous batch is acknowledged.
- When the subscription ends with an error, the iterator throws that error (a `PluginError`). When it ends normally, the iteration ends.
- If you exit the `for await` loop early, the subscription is cancelled.
- Only one `next()` can be pending at a time. Otherwise the error code is `invalid_argument`.

For usage, see [Subscriptions and batches](../guide/subscriptions.md).

## `@ffcafe/mojito-plugin-sdk/schema`

| Export | Description |
| --- | --- |
| `pluginApiVersion` | The Plugin API version LookingGrass currently implements, which is `'1.0.1'` for now. |
| `supportsApiVersion(range)` | Whether `range` includes `pluginApiVersion`. |
| `manifest(input)` | Checks a manifest by LookingGrass's rules. It throws an error if the manifest doesn't comply, and returns it unchanged as a `Manifest` if it does, unknown fields included. |
| `category(value)` | Checks that `category` is `'feature'` or `'overlay'`, and throws an `Invalid category` error otherwise. |
| `id`, `version`, `range`, `resourcePath`, `networkOrigin`, `capability`, `localServiceName`, `serviceId`, `httpsUrl` | Check, respectively, a plugin ID, a version number, a version range, a path inside the package, one item of `networkOrigins`, a permission name, a service name, a full service name `pluginId/name` and an HTTPS address. They throw an error if the value doesn't comply. |
| `check`, `object`, `fields`, `text` | Helper functions for writing check functions. |

## `@ffcafe/mojito-plugin-sdk/errors`

| Export | Description |
| --- | --- |
| `PluginError` | The same as the `PluginError` exported from the root entry. |
| `pluginError(code, message?)` | Creates a `PluginError` with `retryable` set to `false`. `message` defaults to `code`. |
| `apiError(input)` | Checks whether a value is a valid `ApiError`. If so, it returns a copy of it. Otherwise it throws a `TypeError`. |

## `@ffcafe/mojito-plugin-sdk/overlayplugin`

| Export | Description |
| --- | --- |
| `OverlayCompatibility`, `OverlayProtocol`, `OverlayState`, `CombatData`, `Availability`, `EndEncounterResult` | Types for the declaration and state of compatible overlays. |
| `overlayProducer(views, channel)` | Returns `{ publish(state), onEnd(handler) }`. `publish` checks and publishes an `OverlayState`, and when the encounter changes it first sends the last state of the previous encounter. `onEnd` registers the function that handles the end-encounter (`endEncounter`) command, and returns a `Promise<Disposer>`. |
| `formatMetric(value, digits?)` | Formats a number as a decimal string with a fixed number of digits. `digits` defaults to `2`. When `value` is `null`, it returns `undefined`. |
| `overlayCompatibility`, `overlayProtocol`, `overlayState` | Check the corresponding value and throw an error if it doesn't comply. |

## `@ffcafe/mojito-plugin-sdk/testing`

`createTestContext(hello, limits, methods?)` creates a `context` that doesn't depend on LookingGrass, for testing the logic of a plugin's backend. The `context` in a test only responds in the ways the test provides.

| Parameter | Description |
| --- | --- |
| `hello` | `{ apiVersion, identity, capabilities, clock }`: the Plugin API version, the plugin's identity (`PluginIdentity`), the state of each permission and the clock's state (`ClockState`). Its type isn't exported separately, and you can write it as `Parameters<typeof createTestContext>[0]`. |
| `limits` | The limits, of type `Limits`. You can build it with `limitsSnapshot`. |
| `methods` | Optional. An object whose keys are request names and whose values are handler functions `(params, signal) => Value \| Promise<Value>`. Request names are the same as the requests the SDK sends, for example `session.get`, `config.get` and `storage.write`. A request with no handler fails with the error code `unavailable`. When a handler throws an error other than `PluginError`, the error code is `internal`. |

The returned object:

| Member | Description |
| --- | --- |
| `context` | The `PluginContext` for testing. |
| `requests` | Every request the plugin made, recorded in order as `{ method, params }`. This includes the `log.write` requests from `context.log` writing logs. |
| `publish(topic, items, options?)` | Pushes a batch of data to a kind of subscription. `topic` is the subscription type, for example `session`, `game` or `events`. `options` can set `initial` and `gapBefore`, and use `match(params)` to push only to subscriptions whose parameters meet a condition. Calling it while the previous batch hasn't been handled yet throws an error. |
| `call(method, params, signal?)` | Simulates a request LookingGrass sends to the plugin, such as `services.call`, `tts.synthesize` and `views.command`, and returns the plugin's response. |
| `close()` | Closes the connection, and `context.signal` is aborted with it. |

For the full way to write tests, see [Unit testing](../guide/testing.md).

```ts
import { limitNames, limitsSnapshot } from '@ffcafe/mojito-plugin-sdk'
import { createTestContext } from '@ffcafe/mojito-plugin-sdk/testing'

const limits = limitsSnapshot({
  schemaVersion: 1,
  revision: 'test',
  values: Object.fromEntries(limitNames.map((name) => [name, 65536])),
})

const fixture = createTestContext(
  {
    apiVersion: '1.0.0',
    identity: { id: 'example.test', version: '1.0.0', activationId: 'test', mode: 'worker', environment: 'development' },
    capabilities: {},
    clock: { now: null, base: null, source: null, generation: 0, paused: false },
  },
  limits,
  { 'config.get': () => ({ showNames: true }) },
)

const settings = await fixture.context.config.get('settings')
fixture.close()
```
