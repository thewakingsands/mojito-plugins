# 页面 API

插件的页面（功能页和悬浮窗）不能使用 `PluginContext`，需要通过 `@ffcafe/mojito-plugin-sdk/view` 与自己的后台通信。本页列出页面一侧的全部 API。页面与后台怎样配合，见[页面与后台通信](../guide/views.md)；后台一侧的方法见[服务 API](./context.md#views)。

## `connectView()`

`connectView(): Promise<ViewBridge>` 连接到本插件的后台，返回一个 `ViewBridge`。

- 在同一个页面中多次调用，得到的是同一个对象。
- 如果 10 秒内没能与透镜草建立连接，它会失败，错误码为 `timeout`。
- 页面被销毁（`pagehide`）时，连接会自动关闭，页面中的订阅也随之结束。

## `ViewBridge`

| 成员 | 说明 |
| --- | --- |
| `identity` | 当前页面的身份，类型为 `ViewIdentity`，见下文。 |
| `snapshot(channel, options?): Promise<Value>` | 读取某个 channel 当前的值。后台从来没有发布过这个 channel 时，返回 `null`。 |
| `subscribe(channel, listener, options?): Subscription` | 订阅某个 channel，`listener` 收到 `Batch<Value>`。订阅建立时，如果后台已经发布过这个 channel，第一批带有 `initial: true`，内容是当前的值；否则第一批是一个空的初始批次。之后每次后台发送新的值时，都会收到它。 |
| `command(channel, value, options?): Promise<Value>` | 调用后台用 `views.onCommand` 注册的命令，返回命令的返回值。 |
| `on(name, listener): () => void` | 接收透镜草发给这个页面的事件，返回一个停止接收的函数。 |

`options` 可以带有 `signal`，中止时调用失败或者订阅结束，错误码为 `cancelled`。`Subscription` 和 `Batch` 的结构见[数据类型](./data.md#subscription)。

### `subscribe` 收到的值

后台的 `views.set` 最多每 200 毫秒发送一次，同一个 channel 在这段时间内变化了几次，只会发送最后一次的值，所以页面不一定能收到每一个中间的值。透镜草拒绝了后台发布的某个值时，会继续使用之前接受的值，页面看到的也仍然是这个值。

### `command` 的错误

| 情况 | 错误码 |
| --- | --- |
| 后台没有注册这个命令 | `not_found` |
| 命令的处理函数抛出了 `PluginError` | 与抛出的错误相同 |
| 命令的处理函数抛出了其他错误 | `internal` |
| 命令在执行期间被取消了注册 | `unavailable` |
| channel 为空或者包含控制字符 | `invalid_argument` |

命令出错时怎样处理，见[命令出错时](../guide/views.md#命令出错时)。

### `on` 的行为

- 每次调用都是一次独立的注册，即使传入的是同一个函数。
- 每个监听函数在各自的微任务中运行，一个监听函数抛出错误，不会影响其他监听函数收到事件。
- 事件到达时如果还没有任何监听函数，SDK 会为每种事件只保留最近的一个，交给第一个注册的监听函数。

## 页面事件

`ViewEvents` 列出了透镜草发给页面的事件：

| 事件名 | 值的类型 | 说明 |
| --- | --- | --- |
| `navigate-to-preference-item` | `{ id: string; keyword: string }` | 用户在设置搜索或命令面板中选中了插件的某个设置项。只发给设置页。`id` 是 `setPreferenceItems` 提交的条目 ID；`keyword` 是用户在搜索框中输入的文字，去掉了首尾的空白，可能是拼音或者首字母。页面不认识的 `id` 可以直接忽略。 |

设置搜索的用法见[设置搜索](../guide/settings-search.md)。

## `ViewIdentity`

`view.identity` 和后台命令处理函数收到的第二个参数，都是 `ViewIdentity`：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `viewId` | `string` | 这个页面的 ID。页面每次加载都会得到一个新的 ID。 |
| `kind` | `'feature' \| 'overlay'` | 页面是功能页还是悬浮窗。 |
| `definitionId` | `string` | 注册这个页面时使用的 `id`。 |
| `instanceId` | `string \| null` | 悬浮窗实例的 ID；功能页为 `null`。 |
| `placement` | `'sidebar' \| 'home' \| 'settings' \| null` | 功能页显示的位置，未指定时为 `sidebar`；悬浮窗为 `null`。 |

## 页面的生命周期

- 透镜草的窗口中同一时间只显示一个插件页面。用户离开页面时，页面会被销毁；再次打开时，透镜草会重新加载一个新的页面，`viewId` 也随之改变。
- 插件停止、停用或者更新时，它的页面会被关闭。
- 悬浮窗被隐藏时，页面不会被销毁，仍然在运行。

详见[页面的生命周期](../guide/pages.md#页面的生命周期)和[悬浮窗](../guide/overlays.md)。
