# 错误码

透镜草的 API 调用失败时，返回的 Promise 会以 `PluginError` 拒绝；订阅失败或结束时，错误出现在 `subscription.closed` 的结果中。本页列出全部错误码。各种错误在实际开发中怎样处理，见[激活与清理](../guide/activation.md)、[权限](../guide/permissions.md)和[订阅与批次](../guide/subscriptions.md)。

## `PluginError`

`PluginError` 继承自 `Error`，从 `@ffcafe/mojito-plugin-sdk` 导入。

| 属性 | 类型 | 说明 |
| --- | --- | --- |
| `code` | `ApiError['code']` | 错误码，见下表。 |
| `message` | `string` | 错误的说明。有些错误会在这里附带原因，例如缺少敏感权限时的说明；没有附带原因时，它与 `code` 相同。 |
| `retryable` | `boolean` | 稍后重试是否可能成功。透镜草目前产生的错误中，它都为 `false`。 |
| `name` | `string` | 固定为 `PluginError`。 |

`toJSON()` 返回只包含 `code`、`message` 和 `retryable` 的普通对象，类型为 `ApiError`。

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

## 错误码一览

| `code` | 含义 | 常见的情况 |
| --- | --- | --- |
| `invalid_argument` | 参数不符合要求。请修正调用的方式。 | 参数的字段、类型或取值不合法；在同一次激活中重复注册同一个 ID 的页面或悬浮窗、同一个命令、同一个服务；注册第二个首页面板或设置页；第二次调用 `tts.provide`；`memory.resolve` 找到多个地址但没有设置 `all`；为不支持的事件类型设置了 `actionIds`、`statusIds` 或 `actorIds`；传递了无法复制的值。 |
| `permission_denied` | 插件缺少一项普通权限，或者访问了没有声明的对象。 | 使用了 manifest 中没有声明的普通权限；`http.request` 的地址或重定向后的地址不在 `networkOrigins` 中；提供或使用的服务没有在 manifest 的 `services` 中声明。 |
| `unavailable` | 透镜草现在无法提供这项数据或功能，之后可能会恢复。 | 没有连接游戏，也没有播放回放；没有打开游戏数据；缺少某项敏感权限，或者用户撤回了它；在回放中读取内存；时钟还不可用时调用 `clock.sleep`；所需的服务没有运行；没有可用的声音；网络请求失败；文件无法打开或写入。 |
| `not_found` | 请求的对象不存在。 | `storage.read` 或 `storage.delete` 的文件不存在；注册页面时 `entry` 或 `icon` 指向的文件不在包中；页面调用了后台没有注册的命令；`memory.resolve` 没有找到任何地址；启动时入口文件不存在。 |
| `stale_session` | 调用期间会话、角色或游戏数据发生了变化，这次的结果已经过期。丢弃结果即可。 | 查询游戏状态或读取游戏数据时会话或游戏数据发生了变化；`memory.read` 带有旧的 `sessionId` 或 `characterGeneration`；等待中的 `clock.sleep` 遇到了数据来源的切换；数据来源开始或结束、角色发生变化时，游戏状态、事件和数据包的订阅结束，有序观测在角色变化时结束；回放的时钟重置时，游戏状态的订阅结束。 |
| `cancelled` | 操作已被取消。 | 传入的 `signal` 被中止；朗读被中止，或者被新的朗读替换；`FileWriter` 关闭以后又调用了 `write`。 |
| `timeout` | 操作超过了时间限制。 | `http.request` 超过了指定的 `timeoutMs`；`connectView()` 在 10 秒内没能与透镜草建立连接。 |
| `quota_exceeded` | 数据量或者同时进行的操作超过了限制。 | `data.rowIds` 返回的行 ID 超过 `transport.collectionItems`；`data.resource` 的资源超过 64 MiB（原生插件为 3 MiB）；透镜草正在为插件显示打开链接或保存文件的对话框时，又调用了 `host.openExternal` 或 `host.openWriteFile`。 |
| `overflow` | 订阅积压的数据超过上限，订阅已经结束。 | 订阅的回调处理得太慢，积压的数据超过了 `queue.pluginItems`。 |
| `source_incomplete` | 数据来源出现了缺口，或者没有正常结束，按顺序观测的记录无法再保持完整。 | 有序观测的数据来源出现缺口，或者没有正常结束；数据来源变得不完整时，事件和数据包的订阅结束；回放的时钟重置时，事件订阅结束。 |
| `incompatible_version` | 版本不兼容。 | manifest 的 `apiVersion` 不包含透镜草当前的 Plugin API 版本，插件无法启动；服务提供者的版本不符合 `services.consumes` 中声明的范围。 |
| `plugin_stopped` | 插件已经停止，或者正在停止。请结束手头的工作。 | 激活结束以后继续通过 `context` 调用方法；在清理函数中建立新的订阅。 |
| `clock_reset` | 回放的时钟发生了重置，之前按时间安排的等待和得到的结果都已失效。 | 回放的时间倒退超过 `clock.replayBackwardResetMs`（默认 1 秒）时，等待中的 `clock.sleep` 失败，有序观测结束。重新播放回放会开始一个新的会话，不属于这种情况。 |
| `internal` | 透镜草或插件内部出现了错误。 | 透镜草内部出错；订阅的回调抛出了错误；页面命令或服务的处理函数抛出了 `PluginError` 以外的错误。 |

各个方法可能出现的错误，见[服务 API](./context.md) 和[页面 API](./view.md)。

## 订阅结束的原因

订阅结束时，`subscription.closed` 会得到 `{ reason, error? }`。`reason` 是以下值之一：

| `reason` | 含义 | 是否带有 `error` |
| --- | --- | --- |
| `completed` | 订阅正常结束，例如有序观测在 `finish()` 之后收尾完成，或者它的数据来源正常结束（例如回放播放完毕）。 | 否 |
| `cancelled` | 插件调用了 `dispose()`，或者中止了订阅时传入的 `signal`。 | 通常没有。如果调用 `subscribe` 时 `signal` 就已经中止，会带有错误码为 `cancelled` 的 `error`。 |
| `listener_error` | 订阅的回调抛出了错误，或者返回的 Promise 被拒绝。 | 是，错误码为 `internal`。 |
| 上表中的错误码 | 订阅因为这个错误而结束，例如 `overflow`、`stale_session` 或 `unavailable`。订阅没能建立时，`reason` 也是错误码，同时 `ready` 会以同样的错误拒绝。 | 是 |

Subscription 的完整说明见[数据类型](./data.md#subscription)。
