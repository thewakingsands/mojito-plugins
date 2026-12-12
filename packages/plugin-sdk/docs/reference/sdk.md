# SDK 入口

SDK 的包名为 `@ffcafe/mojito-plugin-sdk`，开发时安装为 devDependency：

```sh
npm install --save-dev @ffcafe/mojito-plugin-sdk
```

插件的后台通过 `activate(context)` 得到 `context`，页面通过 `connectView()` 连接后台。仅仅导入 SDK 并不会启动插件，也不会与透镜草建立连接。本页列出 SDK 的各个导入路径和它们导出的内容。项目的搭建见[快速开始](../guide/quick-start.md)，单元测试的写法见[单元测试](../guide/testing.md)。

## 导入路径

| 导入路径 | 用在哪里 | 导出的内容 |
| --- | --- | --- |
| `@ffcafe/mojito-plugin-sdk` | 后台 | 全部类型、`PluginError`、权限名称的列表、`iterateBatches`、manifest 相关的函数和 `limits` 相关的函数，见下文。 |
| `@ffcafe/mojito-plugin-sdk/view` | 页面 | `connectView` 和 `ViewBridge`，见[页面 API](./view.md)。 |
| `@ffcafe/mojito-plugin-sdk/schema` | 构建工具、测试 | 检查 manifest、版本号和包内路径的函数，以及透镜草当前的 Plugin API 版本。 |
| `@ffcafe/mojito-plugin-sdk/errors` | 后台、测试 | `PluginError`，以及创建和检查错误的函数。 |
| `@ffcafe/mojito-plugin-sdk/overlayplugin` | 后台 | 兼容 OverlayPlugin 的悬浮窗所用的类型和函数，见[兼容 OverlayPlugin 的悬浮窗](../guide/overlayplugin.md)。 |
| `@ffcafe/mojito-plugin-sdk/testing` | 测试 | `createTestContext`，见下文。 |

`client`、`connection`、`messages`、`protocol` 和 `transport` 这些入口供透镜草建立连接和传输消息使用，插件不需要直接使用它们。

## `@ffcafe/mojito-plugin-sdk`

| 导出 | 说明 |
| --- | --- |
| 类型 | `PluginContext`、`Activate`、`Disposer`、各个服务的接口，以及[数据类型](./data.md)中列出的全部类型。 |
| `PluginError` | API 调用失败时抛出的错误类，见[错误码](./errors.md)。 |
| `ordinaryCapabilities`、`sensitiveCapabilities` | 普通权限和敏感权限的名称，都是只读数组，见[权限列表](./capabilities.md)。 |
| `iterateBatches(register)` | 把一个订阅转换为异步迭代器，见下文。 |
| `Manifest` | manifest 的类型，见 [Manifest 字段](./manifest.md)。 |
| `PluginCategory`、`pluginCategories` | manifest 中 `category` 的类型和全部取值 `['feature', 'overlay']`，见[主要用途](./manifest.md#category)。 |
| `defaultStorageLimits` | 默认的存储预算：`{ totalBytes: 67108864, fileBytes: 3145728 }`。 |
| `storageLimits(manifest)` | 返回某个 manifest 实际生效的存储预算。 |
| `ttsChannels(manifest)` | 返回插件的全部语音频道，也就是 manifest 中声明的频道；没有列出 `default` 时，`default` 排在第一位。 |
| `limitNames`、`LimitName`、`Limits` | `context.limits` 中各项限制的名称和类型，见[服务 API](./context.md#limits)。 |
| `limitsSnapshot(input)` | 检查并冻结一份 `Limits`，缺少任何一项限制时抛出错误。编写测试时可以用它构造 `limits`。 |

`activate` 的类型为 `Activate`：`(context: PluginContext) => void | Disposer | Promise<void | Disposer>`。

### `iterateBatches`

`iterateBatches<T>(register: (listener: BatchListener<T>) => Subscription): AsyncIterableIterator<Batch<T>>`

- `register` 接收 SDK 提供的 `listener`，返回用它建立的订阅，例如 `iterateBatches<SessionSnapshot>((listener) => context.session.subscribe(listener))`。
- 请在类型参数中写明数据的类型，否则在 `strict` 模式下，TypeScript 无法推断出 `batch.items` 的类型。
- 每次取下一批时，上一批数据就会被确认。
- 订阅因为错误结束时，迭代器以这个错误（`PluginError`）抛出；正常结束时，迭代结束。
- 提前退出 `for await` 循环时，订阅会被取消。
- 同一时间只能有一个等待中的 `next()`，否则错误码为 `invalid_argument`。

用法见[订阅与批次](../guide/subscriptions.md)。

## `@ffcafe/mojito-plugin-sdk/schema`

| 导出 | 说明 |
| --- | --- |
| `pluginApiVersion` | 透镜草当前实现的 Plugin API 版本，目前为 `'1.0.1'`。 |
| `supportsApiVersion(range)` | `range` 是否包含 `pluginApiVersion`。 |
| `manifest(input)` | 按透镜草的规则检查一个 manifest，不符合时抛出错误，符合时原样返回 `Manifest`，未知字段也会保留。 |
| `category(value)` | 检查 `category` 是否为 `'feature'` 或 `'overlay'`，不符合时抛出 `Invalid category` 错误。 |
| `id`、`version`、`range`、`resourcePath`、`networkOrigin`、`capability`、`localServiceName`、`serviceId`、`httpsUrl` | 分别检查插件 ID、版本号、版本范围、包内路径、`networkOrigins` 中的一项、权限名称、服务名称、完整的服务名称 `pluginId/name` 和 HTTPS 地址，不符合时抛出错误。 |
| `check`、`object`、`fields`、`text` | 编写检查函数时使用的辅助函数。 |

## `@ffcafe/mojito-plugin-sdk/errors`

| 导出 | 说明 |
| --- | --- |
| `PluginError` | 与根入口导出的 `PluginError` 相同。 |
| `pluginError(code, message?)` | 创建一个 `retryable` 为 `false` 的 `PluginError`，`message` 默认为 `code`。 |
| `apiError(input)` | 检查一个值是否为合法的 `ApiError`，是则返回它的副本，否则抛出 `TypeError`。 |

## `@ffcafe/mojito-plugin-sdk/overlayplugin`

| 导出 | 说明 |
| --- | --- |
| `OverlayCompatibility`、`OverlayProtocol`、`OverlayState`、`CombatData`、`Availability`、`EndEncounterResult` | 兼容悬浮窗的声明和状态的类型。 |
| `overlayProducer(views, channel)` | 返回 `{ publish(state), onEnd(handler) }`：`publish` 检查并发布一份 `OverlayState`，战斗切换时先发送上一场战斗的最后状态；`onEnd` 注册处理结束战斗（`endEncounter`）命令的函数，返回 `Promise<Disposer>`。 |
| `formatMetric(value, digits?)` | 把数值格式化为固定位数的小数字符串，`digits` 默认为 `2`；`value` 为 `null` 时返回 `undefined`。 |
| `overlayCompatibility`、`overlayProtocol`、`overlayState` | 检查对应的值，不符合时抛出错误。 |

## `@ffcafe/mojito-plugin-sdk/testing`

`createTestContext(hello, limits, methods?)` 创建一个不依赖透镜草的 `context`，用来测试插件后台的逻辑。测试中的 `context` 只会按照测试提供的方式响应。

| 参数 | 说明 |
| --- | --- |
| `hello` | `{ apiVersion, identity, capabilities, clock }`：Plugin API 版本、插件的身份（`PluginIdentity`）、各项权限的状态和时钟的状态（`ClockState`）。它的类型没有单独导出，可以写作 `Parameters<typeof createTestContext>[0]`。 |
| `limits` | 各项限制，类型为 `Limits`，可以用 `limitsSnapshot` 构造。 |
| `methods` | 可选。一个对象，键是请求的名称，值是处理函数 `(params, signal) => Value \| Promise<Value>`。请求的名称与 SDK 发出的请求相同，例如 `session.get`、`config.get` 和 `storage.write`。没有处理函数的请求会失败，错误码为 `unavailable`；处理函数抛出 `PluginError` 以外的错误时，错误码为 `internal`。 |

返回的对象：

| 成员 | 说明 |
| --- | --- |
| `context` | 测试用的 `PluginContext`。 |
| `requests` | 插件发出的每个请求，按顺序记录为 `{ method, params }`，其中也包括 `context.log` 写日志的 `log.write` 请求。 |
| `publish(topic, items, options?)` | 向某种订阅推送一批数据。`topic` 是订阅的类型，例如 `session`、`game`、`events`。`options` 可以设置 `initial`、`gapBefore`，以及用 `match(params)` 只推送给参数符合条件的订阅。上一批还没有处理完时调用，会抛出错误。 |
| `call(method, params, signal?)` | 模拟透镜草发给插件的请求，例如 `services.call`、`tts.synthesize` 和 `views.command`，返回插件的响应。 |
| `close()` | 关闭连接，`context.signal` 随之中止。 |

完整的写法见[单元测试](../guide/testing.md)。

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
