# 服务 API

插件的后台通过 `activate(context)` 得到 `PluginContext`，并通过它使用透镜草提供的全部功能。本页按服务列出 `context` 的每一个属性和方法。`context` 的生命周期见[激活与清理](../guide/activation.md)，方法中用到的数据类型见[数据类型](./data.md)。

## 通用约定

- **`options.signal`**：除非另有说明，每个方法的最后一个参数 `options` 都可以带有 `signal`（类型为 `SubscribeOptions`）。`signal` 中止时，进行中的调用失败，错误码为 `cancelled`；订阅则会结束。插件通过 `context` 发起的调用，在激活结束时都会自动取消。
- **参数错误**：参数不符合要求时，调用失败，错误码为 `invalid_argument`。
- **权限**：每个服务的小节开头注明了需要的权限。缺少普通权限时，错误码为 `permission_denied`；缺少敏感权限时，错误码为 `unavailable`。完整的对应关系见[权限列表](./capabilities.md)。
- **激活结束以后**：再调用 `context` 中返回 Promise 的方法、建立订阅或者调用 `views.set`，都会失败，错误码为 `plugin_stopped`。在清理函数中建立新的订阅也会这样失败。
- **版本**：本页注明了 Plugin API 2.0 之后新增的方法和选项从哪个版本开始提供，没有注明的在所有 2.x 版本中都可以使用。用到新增的功能时，请相应地提高 manifest 中 `apiVersion` 的下限。

各个错误码的含义见[错误码](./errors.md)。

## 激活的属性

| 属性 | 类型 | 说明 |
| --- | --- | --- |
| `identity` | `Readonly<PluginIdentity>` | 插件的 ID `id`、版本 `version`、这次激活的 ID `activationId`、后台的类型 `mode`（`worker` 或 `native`），以及运行环境 `environment`。开发实例的运行环境为 `development`，正式安装的插件为 `production`。 |
| `limits` | `Limits` | 这次激活的各项限制，只能读取，见下文。 |
| `signal` | `AbortSignal` | 在这次激活结束时中止。 |
| `capabilities` | `{ get(): Record<string, Capability> }` | `get()` 返回每项已声明权限的当前状态，见[权限的状态](./capabilities.md#权限的状态)。用户修改选择以后，结果会随之更新。不需要权限。 |

### `limits`

`context.limits` 的结构为 `{ schemaVersion: 1, revision: string, values }`。`values` 中各项的名称由 SDK 导出的 `limitNames` 列出，新的次版本可能增加新的名称。请以 `context.limits.values` 中的值为准，下表的默认值仅供参考。

| 名称 | 默认值 | 含义 |
| --- | --- | --- |
| `transport.messageBytes` | 4194304（4 MiB） | 单条消息的最大字节数。 |
| `transport.maxDepth` | 32 | 传递的值最多嵌套的层数。 |
| `transport.collectionItems` | 65536 | 单个数组或对象最多包含的项数。 |
| `queue.pluginItems` | 32768 | 等待插件处理的订阅数据最多的条数，超过时订阅结束，错误码为 `overflow`。 |
| `queue.pluginBytes` | 16777216（16 MiB） | 为等待插件处理的订阅数据预留的字节数。透镜草目前不会因为它而结束订阅。 |
| `batch.items` | 256 | 一个批次最多包含的条数。 |
| `batch.bytes` | 1048576（1 MiB） | 为一个批次预留的字节数。透镜草目前只按条数拆分批次。 |
| `batch.waitMs` | 16 | 新数据到达后，透镜草为了合并成一批而最多等待的毫秒数。 |
| `game.watchMinMs`、`game.watchMaxMs`、`game.watchDefaultMs` | 100、60000、250 | `game.subscribe` 的 `intervalMs` 的范围和默认值。 |
| `memory.watchMinMs`、`memory.watchMaxMs`、`memory.watchDefaultMs` | 10、60000、100 | `memory.watch` 的 `intervalMs` 的范围和默认值。 |
| `storage.fileBytes`、`storage.pluginBytes` | 3145728、33554432 | manifest 中申报的单个文件预算和总预算，未申报时为默认值。 |
| `clock.replayBackwardResetMs` | 1000 | 回放的时间倒退超过这个毫秒数时，透镜草把它当作一次时钟重置。 |

## `session`

读取会话的状态，需要 `session.read`。用法见[读取会话与游戏状态](../guide/game-state.md)和[会话、角色与时钟](../guide/sessions.md)。

| 方法 | 说明 |
| --- | --- |
| `get(options?): Promise<SessionSnapshot>` | 返回当前的会话快照。没有连接游戏时，快照的 `state` 为 `idle`，这也是一个正常的结果。 |
| `subscribe(listener, options?): Subscription` | 订阅会话快照，`listener` 收到 `Batch<SessionSnapshot>`。第一批带有 `initial: true`，内容是当前的快照；之后每次会话变化时，都会收到新的快照。短时间内的多次变化可能合并为一次。没有连接游戏时也可以订阅。 |

## `game`

查询和订阅结构化的游戏状态，需要 `game.read`。用法见[读取会话与游戏状态](../guide/game-state.md)，各个主题的结构见[数据类型](./data.md#游戏状态)。

| 方法 | 说明 |
| --- | --- |
| `getPlayer({ fields }, options?): Promise<Sample<PlayerState>>` | 读取玩家自己的状态。`fields` 列出需要的 `PlayerField`，结果中只包含这些字段。 |
| `getCombatants({ ids?, fields, limit? }, options?): Promise<Sample<{ entities, missingIds }>>` | 读取多个实体。`fields` 列出需要的 `CombatantField`。指定了 `ids` 时，只读取这些实体，没有找到的 ID 放在 `missingIds` 中；省略 `ids` 时，按 ID 从小到大返回所有已知的实体。`limit` 是返回的实体的最大数量，需要是不小于 1 的整数。 |
| `subscribe(topic, listener, options?): Subscription` | 订阅一个主题：`player`、`target`、`targetEnmity`、`entities`、`party` 或 `zone`。`listener` 收到 `Batch<Sample<GameTopics[topic]>>`，第一批带有 `initial: true`，内容是当前的状态。 |

`game.subscribe` 的选项：

| 选项 | 说明 |
| --- | --- |
| `fields` | 需要的字段，只适用于 `player` 和 `entities` 主题，省略时包含该主题的全部字段。 |
| `ids` | 需要的实体 ID，只适用于 `entities` 主题。 |
| `intervalMs` | 读取的间隔（毫秒），需要是整数，范围由 `limits` 中的 `game.watchMinMs` 和 `game.watchMaxMs` 决定，默认为 `game.watchDefaultMs`。 |

需要注意：

- 没有连接游戏、也没有播放回放时，`game` 的方法都会失败，错误码为 `unavailable`。
- 调用期间会话发生了变化时，查询失败，错误码为 `stale_session`。数据来源开始或结束、玩家的角色发生变化，或者回放被重置时，已经建立的订阅会结束，错误码同样为 `stale_session`。
- 订阅可能把短时间内的多次变化合并为一次。需要每一次变化时，请使用 `events`。
- `targetEnmity` 主题从 Plugin API 2.6 开始提供。

## `events`

订阅解析后的游戏事件，需要 `events.read`。用法见[游戏事件](../guide/events.md)，事件类型见[数据类型](./data.md#游戏事件)。

| 方法 | 说明 |
| --- | --- |
| `subscribe(type, listener, options?): Subscription` | 订阅一种或几种事件。`type` 是事件类型的名称，或者由不重复的名称组成的数组。`listener` 收到 `Batch<Sample<GameEvent<T>>>`。同一次订阅中的事件按发生的顺序送达。 |

选项：

| 选项 | 说明 |
| --- | --- |
| `actorIds` | 只接收与这些角色有关的事件。不能用于 `zoneChanged`、`mapEffect`、`systemLogMessage`、`gameLog` 和 `cutsceneChanged`。 |
| `actionIds` | 只接收与这些技能有关的事件，只能用于 `castStarted`、`castCancelled` 和 `actionEffect`。 |
| `statusIds` | 只接收与这些状态有关的事件，只能用于 `statusesReplaced`、`statusChanged`、`statusSlotsChanged` 和 `overTimeTick`。 |

需要注意：

- 订阅的事件类型中只要有一种不支持所设置的筛选条件，订阅就会失败，错误码为 `invalid_argument`。
- 没有数据来源，或者透镜草无法解析当前的数据时，订阅失败，错误码为 `unavailable`。
- 订阅建立以后，第一批是一个 `items` 为空、`initial` 为 `true` 的批次。
- 数据来源开始或结束、玩家的角色发生变化时，订阅结束，错误码为 `stale_session`；回放被重置，或者数据来源不再完整时，订阅结束，错误码为 `source_incomplete`。
- 从 Plugin API 2.5 起，检测到数据缺口时，批次上会带有 `gapBefore: true`。

## `packets`

订阅原始的 IPC 数据包，需要敏感权限 `packets.read`。用法见[游戏事件](../guide/events.md#原始数据包)，`Packet` 的结构见[数据类型](./data.md#原始数据包)。

| 方法 | 说明 |
| --- | --- |
| `subscribe('ipc', listener, options?): Subscription` | 订阅数据包，`listener` 收到 `Batch<Sample<Packet>>`。 |

选项：

| 选项 | 说明 |
| --- | --- |
| `directions` | `recv`（服务器发给客户端）和 `send`（客户端发出），默认只有 `recv`。 |
| `channels` | `zone`、`chat` 或 `lobby`，默认只有 `zone`。 |
| `opcodes` | 只接收这些 opcode 的数据包，每一项是 0 到 65535 之间的整数。 |
| `types` | 只接收透镜草识别为这些类型的数据包。 |

需要注意：

- 没有声明或者用户拒绝了 `packets.read` 时，订阅仍然可以建立，但不会收到数据。
- 选择了 `zone` 以外的频道，或者在回放中选择了 `send`，订阅失败，错误码为 `unavailable`。没有数据来源时也是如此。
- 订阅建立以后，第一批是一个空的初始批次。数据来源开始或结束、角色发生变化时，订阅结束，错误码为 `stale_session`；数据来源不再完整时，订阅结束，错误码为 `source_incomplete`。
- 从 Plugin API 2.5 起，检测到数据缺口时，批次上会带有 `gapBefore: true`。

## `memory`

解析内存特征码，读取和观察游戏内存，需要敏感权限 `memory.read`。只有连接着正在运行的游戏时才能使用；播放回放或者没有连接游戏时，调用失败，错误码为 `unavailable`。

| 方法 | 说明 |
| --- | --- |
| `resolve(signature, options?): Promise<Sample<{ addresses, build }>>` | 解析一个内存特征码，返回找到的地址和游戏的版本。没有找到时，错误码为 `not_found`；找到多个地址、但没有设置 `options.all: true` 时，错误码为 `invalid_argument`。 |
| `read(selection, options?): Promise<Record<string, Sample<MemoryResult>>>` | 读取 `selection.ranges` 中的每一段内存，按每段的 `key` 返回结果。某一段读取失败时，它的结果为 `{ error }`，其他段不受影响。 |
| `watch(selection, listener, options?): Subscription` | 按 `options.intervalMs` 的间隔反复读取，`listener` 收到 `Batch<Sample<MemoryResult & { key }>>`。间隔的范围由 `limits` 中的 `memory.watchMinMs` 和 `memory.watchMaxMs` 决定，默认为 `memory.watchDefaultMs`。 |

相关类型：

| 类型 | 结构 |
| --- | --- |
| `MemorySignature` | `{ kind: 'builtin', name }` 使用透镜草内置的特征码；`{ kind: 'pattern', pattern, protection, alignment }` 使用自己的特征码。`pattern` 是用空格分隔的大写十六进制字节，未知的字节写作 `??`；`protection` 为 `executable`、`readable` 或 `writable`；`alignment` 是 2 的幂。 |
| `MemorySelection` | `{ sessionId, characterGeneration, ranges }`。`sessionId` 和 `characterGeneration` 需要与当前的会话一致，否则错误码为 `stale_session`。`ranges` 中每一项为 `{ key, address, length }`，`key` 不能重复。 |
| `MemoryResult` | `{ data: Uint8Array }` 或 `{ error: ApiError }`。 |

会话或角色发生变化时，进行中的调用失败，正在观察的订阅结束，错误码都为 `stale_session`。

## `observations`

把选定的数据包、事件和内存变化，按照它们在数据来源中的顺序放进同一个订阅中，从 Plugin API 2.2 开始提供。用法见[有序观测](../guide/observations.md)，`Observation` 的结构见[数据类型](./data.md#有序观测)。

| 方法 | 说明 |
| --- | --- |
| `subscribe(selection, listener, options?): ObservationSubscription` | 按 `selection` 订阅，`listener` 收到 `Batch<Sample<Observation>>`。返回的对象除了 `Subscription` 的成员，还有 `finish()`。 |
| `finish(): Promise<void>` | 停止接收新的数据，并等待已经收到的每一批数据都被确认，然后订阅以 `completed` 结束。订阅因为错误结束时，它以这个错误拒绝；订阅被取消时，它以 `cancelled` 拒绝。 |

`selection` 的字段：

| 字段 | 说明 | 需要的权限 |
| --- | --- | --- |
| `packets` | 数据包的筛选条件，与 `packets.subscribe` 的选项相同（不含 `signal`），每个数组中的值不能重复。 | `packets.read` |
| `events` | `{ types, filters? }`，`types` 是事件类型的数组，`filters` 与 `events.subscribe` 的筛选选项相同。 | `events.read` |
| `memory` | 由 `combatant`、`party`、`zone`、`player` 组成的不重复的非空数组。 | `game.read` |
| `initial` | 为 `true` 时，先送出当前的状态，以 `snapshotEnd` 结束。 | `game.read` 和 `session.read` |

`packets`、`events`、`memory` 中至少要选择一项。如果插件已经获得了 `identity.read`，并且选择了 `events`、`memory` 或 `initial`，订阅也会依赖这项权限，用户撤回它时，订阅结束，错误码为 `unavailable`。

没有连接游戏、也没有播放回放时，订阅也能建立，它会从下一个数据来源开始接收数据。数据来源正常结束时（例如回放播放完毕），订阅以 `completed` 结束。

订阅会在以下情况下提前结束：数据来源出现了缺口或者不再完整（`source_incomplete`）；回放被倒退（`clock_reset`）；透镜草连接了新的数据来源（`stale_session`）；用户撤回了需要的权限（`unavailable`）；积压的数据超过了上限（`overflow`）。

## `data`

读取游戏的表格数据、名称、资源、图标和地图，需要 `data.read`。用法见[游戏数据](../guide/game-data.md)。

所有方法都在没有打开游戏数据时失败，错误码为 `unavailable`；在调用期间游戏数据发生切换时失败，错误码为 `stale_session`。`language` 可以是 `ja`、`en`、`de`、`fr`、`chs`、`cht`、`ko`、`tc`；不区分语言的表格请写 `none`。

| 方法 | 说明 | 版本 |
| --- | --- | --- |
| `rowIds(sheet, language, options?): Promise<number[]>` | 按从小到大的顺序，返回表格中实际存在的行 ID。数量超过 `limits` 中的 `transport.collectionItems` 时，错误码为 `quota_exceeded`。 | |
| `rows(sheet, ids, language, options?): Promise<DataRow[]>` | 读取指定的行，返回每一行的子行和单元格。设置了 `options.columns` 时，按请求的 EXDSchema 列名的顺序返回单元格，目前只支持已识别列布局的 `Map` 表格；省略时，按客户端 EXH 文件中声明的原始顺序返回所有的单元格。 | `columns` 从 2.1 开始 |
| `name(kind, id, language, options?): Promise<string>` | 返回技能（`action`）、状态（`status`）、地名（`placeName`）、区域（`territoryType`）或地图（`map`）的名称。 | |
| `icon(id, options?): Promise<GameIcon \| null>` | 返回图标的 PNG 数据：`{ mime: 'image/png', width, height, data }`。`id` 是 0 到 999999 之间的整数。图标不存在时返回 `null`。 | |
| `image(path, options?): Promise<string \| null>` | 返回游戏中一张图片的本地 URL，资源不存在时返回 `null`。 | |
| `map(id, options?): Promise<string \| null>` | 返回一张地图图片的本地 URL，地图不存在时返回 `null`。 | |
| `resource(path, options?): Promise<Uint8Array \| null>` | 返回游戏资源原始的字节，资源不存在时返回 `null`。资源超过 32 MiB 时（原生插件为 3 MiB），错误码为 `quota_exceeded`。 | |
| `version(options?): Promise<string \| null>` | 返回游戏目录中 `ffxivgame.ver` 的内容，文件不存在或者为空时返回 `null`。每次调用都会重新读取。 | |

`image` 和 `map` 返回的 URL 只在这次激活中、并且在游戏数据没有切换时有效。`DataRow` 的结构为 `{ rowId, subrows: { subrowId, cells }[] }`，每个单元格 `Cell` 为 `{ type, value }`，`type` 是 `string`、`number`、`boolean` 或 `bigint`。

## `ui`

注册页面、悬浮窗和设置搜索的条目，需要 `ui.register`。用法见[页面](../guide/pages.md)、[悬浮窗](../guide/overlays.md)和[设置搜索](../guide/settings-search.md)。

| 方法 | 说明 | 版本 |
| --- | --- | --- |
| `registerFeature(definition, options?): Promise<Disposer>` | 注册一个功能页、首页面板或设置页，返回取消注册的函数。 | |
| `registerOverlay(definition, options?): Promise<Disposer>` | 注册一种悬浮窗，返回取消注册的函数。 | |
| `setPreferenceItems(items): Promise<void>` | 用 `items` 替换之前提交的全部设置搜索条目，传入空数组则全部清空。没有 `options` 参数。 | |

`FeatureDefinition` 的字段：

| 字段 | 说明 |
| --- | --- |
| `id` | 页面的 ID，只能使用小写字母和数字，中间可以用点、短横线或下划线分隔。 |
| `name` | 页面的名称，不能为空。 |
| `entry` | 页面的 HTML 文件在包中的路径。 |
| `placement` | `sidebar`（默认，侧栏中的功能页，数量不限）、`home`（首页面板，每个插件一个）或 `settings`（设置页，每个插件一个）。 |
| `icon` | 侧栏中显示的图标在包中的路径，可以是 SVG、PNG、JPG、WebP、GIF 或 ICO 格式，文件不能超过 64 KB。格式或大小不符合要求的图标会被忽略。 |

`OverlayDefinition` 的字段为 `id`、`name`、`defaultSize` 和 `entry`。`defaultSize` 为 `{ width, height }`，都需要是 64 到 8192 之间的整数。注册兼容 OverlayPlugin 的悬浮窗时，用 `compatibility` 代替 `entry`，这需要 `ui.overlayplugin` 权限，详见[兼容 OverlayPlugin 的悬浮窗](../guide/overlayplugin.md)。

`PreferenceItem` 的字段为 `id`、`title` 和 `description`。`id` 的写法与页面的 ID 相同，同一次提交中不能重复；`title` 不能为空；`description` 可以是空字符串。

注册会在以下情况下失败：

- 在同一次激活中，ID 与已经注册的功能页或悬浮窗相同（功能页和悬浮窗共用同一组 ID），错误码为 `invalid_argument`。
- 注册了第二个首页面板或设置页，错误码为 `invalid_argument`。取消之前的注册以后，就可以重新注册。
- `entry` 或 `icon` 指向的文件不在包中，错误码为 `not_found`。
- `setPreferenceItems` 的参数不符合要求时，错误码为 `invalid_argument`，之前提交的条目保持不变。

设置搜索的条目只在这次激活中有效，并且只在插件注册了设置页时才会出现在搜索结果中。

## `views`

向本插件的页面发布状态，接收页面发来的命令。不需要权限。用法见[页面与后台通信](../guide/views.md)，页面一侧的方法见[页面 API](./view.md)。

| 方法 | 说明 |
| --- | --- |
| `set(channel, value): void` | 保存某个 channel 的最新值。短时间内多次设置的值会合并，最多每 200 毫秒发送一次，所以传入的值之后不能再修改。透镜草拒绝了某个值时，SDK 会写入一条警告日志，下一次调用 `set` 或 `flush` 会抛出这个错误。没有 `options` 参数。 |
| `flush(options?): Promise<void>` | 立即发送所有还没有发送的值，在透镜草处理完成以后完成。 |
| `onCommand(channel, handler, options?): Promise<Disposer>` | 注册一个页面可以调用的命令。`handler(value, view)` 收到页面传来的值和页面的 `ViewIdentity`，它的返回值会作为页面 `command` 的结果。同一个 channel 只能注册一个命令，重复注册时错误码为 `invalid_argument`。 |

channel 的名称不能为空，也不能包含控制字符。页面调用了没有注册的命令时，页面一侧的调用失败，错误码为 `not_found`。

## `audio`

播放插件包中的音频，需要 `audio.play`。用法见[声音](../guide/sound.md)。

| 方法 | 说明 |
| --- | --- |
| `play({ path }, options?): Promise<void>` | 立即播放包中 `path` 处的音频，与正在进行的朗读同时播放。`options.volume` 是 0 到 1 之间的音量，默认为 1。文件不在包中时，错误码为 `not_found`。 |

## `tts`

朗读文字，或者为透镜草提供声音，从 Plugin API 2.0 开始提供。用法见[声音](../guide/sound.md)。

| 方法 | 说明 | 权限 |
| --- | --- | --- |
| `say(text, options?): Promise<void>` | 在 `options.channel` 指定的频道中朗读 `text`，省略时使用 `default` 频道。使用哪个声音、怎样播放，由用户为这个频道选择。朗读完成后才返回。频道没有在 manifest 中声明时，错误码为 `invalid_argument`；朗读被中止或者被新的朗读替换时，错误码为 `cancelled`；没有可用的声音时，错误码为 `unavailable`。 | `tts.say` |
| `provide(voices, synthesize, options?): Promise<VoiceProvider>` | 向用户提供一组声音。用户选择的声音需要朗读时，透镜草调用 `synthesize({ voice, text }, { signal })`，它需要返回 Chromium 能够播放的编码音频，例如 MP3、WAV 或 Ogg/Opus。每个插件只能注册一次，第二次调用的错误码为 `invalid_argument`；中止 `options.signal` 会取消注册。 | `tts.provide` |

`voices` 是由 `Voice` 组成的非空数组，每一项为 `{ id, name, online }`。`id` 在插件中不能重复，并且需要在各个版本之间保持不变，因为用户的选择按它保存；`online: true` 表示用这个声音朗读时，文字会被发送到网络服务。对于 `online` 的声音，透镜草会缓存合成的结果，并在当前小队成员的名字处把文字切开，所以 `synthesize` 可能只收到一句话中的一部分；已经缓存过的文字不会再次请求合成。

`VoiceProvider` 的方法：`update(voices)` 替换提供的声音，取消注册以后调用的错误码为 `unavailable`；`dispose()` 取消注册。

## `host`

在浏览器中打开链接，以及把文件保存到用户选择的位置。这两项操作都由用户确认，不需要声明权限。

| 方法 | 说明 | 版本 |
| --- | --- | --- |
| `openExternal(url, options?): Promise<'opened' \| 'cancelled'>` | 显示插件的名称和完整的地址，用户确认后在浏览器中打开。`url` 需要是 `http:` 或 `https:` 地址，不能带有用户名或密码。 | |
| `openWriteFile({ extensions? }, options?): Promise<FileWriter \| null>` | 打开系统的保存对话框。`extensions` 是允许的扩展名，只能包含字母和数字。用户取消时返回 `null`。文件无法打开时，错误码为 `unavailable`。 | 2.2 |

`FileWriter` 只在这次激活中有效，插件停止时，透镜草会关闭它：

| 成员 | 说明 |
| --- | --- |
| `name` | 用户选择的文件名，不含目录。 |
| `write(bytes, options?): Promise<void>` | 把一块数据追加到文件末尾，完成时这块数据已经写入文件。多次调用按顺序写入。关闭以后再调用，错误码为 `cancelled`；写入失败时，错误码为 `unavailable`。 |
| `close(): Promise<void>` | 等之前的写入完成以后关闭文件，在文件关闭以后完成。 |

用法见[网络请求](../guide/network.md#在浏览器中打开链接)（`openExternal`）和[有序观测](../guide/observations.md#保存到用户选择的文件)（`openWriteFile`）。

## `http`

在后台发起 HTTP 请求，需要敏感权限 `http.request`。用法见[网络请求](../guide/network.md)。

| 方法 | 说明 |
| --- | --- |
| `request(url, options?): Promise<{ status, headers, body, url }>` | 发起请求，返回状态码、响应头、响应内容（`Uint8Array`）和最终的 URL。 |

选项：

| 选项 | 说明 |
| --- | --- |
| `method` | `GET`（默认）、`HEAD`、`POST`、`PUT`、`PATCH` 或 `DELETE`。 |
| `headers` | 请求头。不能设置 `host`、`connection`、`transfer-encoding`、`upgrade`、`te`、`trailer` 和以 `proxy-` 开头的请求头。 |
| `body` | 请求的内容，`string` 或 `Uint8Array`。 |
| `credentials` | `omit`（默认）或 `include`。为 `include` 时，透镜草为插件单独保存和发送 cookie，这时不能再手动设置 `cookie` 请求头。 |
| `timeoutMs` | 超时的毫秒数。只有设置了它，请求才有超时限制，超时的错误码为 `timeout`。 |

需要注意：

- 请求的地址以及每一次重定向后的地址都必须在 manifest 的 `networkOrigins` 中，否则错误码为 `permission_denied`。
- 请求使用系统的代理设置。`POST` 等请求遇到 301 或 302 时不会跟随重定向，直接返回这个响应。重定向到其他 origin 时，除 `accept`、`accept-language`、`content-type` 和 `content-length` 以外的请求头都会被去掉。
- 返回的 `headers` 中不包含 `set-cookie`。
- 网络错误或者重定向次数过多时，错误码为 `unavailable`。

## `config`

按 key 读写插件自己的配置，不需要权限。用法见[配置与存储](../guide/storage.md)。

| 方法 | 说明 |
| --- | --- |
| `get(key, options?): Promise<Json>` | 读取一项配置，不存在时返回 `null`。 |
| `set(key, value, options?): Promise<void>` | 写入一项配置。`value` 需要是 `Json`，不能包含 bigint 或二进制数据。 |

`key` 不能为空，也不能包含控制字符。

## `storage`

读写插件自己的文件，不需要权限。用法见[配置与存储](../guide/storage.md)。

| 方法 | 说明 |
| --- | --- |
| `read(path, options?): Promise<Uint8Array>` | 读取一个文件。文件不存在时，错误码为 `not_found`。 |
| `write(path, bytes, options?): Promise<void>` | 写入一个文件，需要的目录会自动创建。文件会被整体替换，读取时不会读到写了一半的内容。 |
| `delete(path, options?): Promise<void>` | 删除一个文件。文件不存在时，错误码为 `not_found`。 |
| `list(path, options?): Promise<string[]>` | 列出某个目录下的所有文件（包括子目录中的文件），返回相对于存储根目录的路径，按字典顺序排列。`path` 为空字符串时列出全部文件；目录不存在时返回空数组。 |

`path` 需要遵守[包内路径](./manifest.md#包内路径)的规则。manifest 中申报的存储预算不会限制写入。

## `log`

写入插件日志，不需要权限。这些方法没有返回值，也没有 `options` 参数。日志的查看方式见[开发与调试](../guide/debugging.md)。

| 方法 | 说明 |
| --- | --- |
| `debug(message, fields?)`、`info(message, fields?)`、`warn(message, fields?)`、`error(message, fields?)` | 以对应的级别写入一条日志。`fields` 是附加的 `Json` 数据。 |

## `notifications`

在透镜草的通知列表中添加通知，不需要权限。用法见[页面](../guide/pages.md#通知)。

| 方法 | 说明 |
| --- | --- |
| `send({ title, detail? }, options?): Promise<void>` | 添加一条通知。`title` 不能为空；`detail` 省略时为空字符串。通知会一直保留到透镜草退出，透镜草最多保留最近的 50 条。 |

## `clock`

使用当前游戏或回放的时钟，不需要权限。连接游戏时，时间来自透镜草的时钟；播放回放时，时间来自录制文件中的时钟，会随回放暂停，也会随回放的倍速加快或减慢。用法见[会话、角色与时钟](../guide/sessions.md)。

| 方法 | 说明 |
| --- | --- |
| `now(): number \| null` | 返回当前的时间（Unix 毫秒），时钟还不可用时返回 `null`。 |
| `state(): ClockState` | 返回时钟的完整状态，见[时钟状态](./data.md#时钟状态)。 |
| `sleep(ms, options?): Promise<void>` | 按这个时钟等待 `ms` 毫秒。时钟还不可用时，错误码为 `unavailable`；回放被倒退时，错误码为 `clock_reset`；数据来源切换时，错误码为 `stale_session`。 |
| `setTimeout(callback, ms): Disposer` | 按这个时钟在 `ms` 毫秒后调用 `callback`，返回取消的函数。等待因为上述原因失败时，`callback` 不会被调用，也不会抛出错误。 |

## `services`

为其他插件提供服务，或者使用其他插件的服务。用法见[插件之间的服务](../guide/services.md)。

| 方法 | 说明 | 权限 |
| --- | --- | --- |
| `provide({ name, version }, handler, options?): Promise<Disposer>` | 注册一项服务，返回取消注册的函数。`name` 和 `version` 需要与 manifest 中 `services.provides` 的某一项完全一致，否则错误码为 `permission_denied`；同名的服务重复注册时，错误码为 `invalid_argument`。 | `services.provide` |
| `publish(name, event, payload, options?): Promise<void>` | 向订阅了这项服务的 `event` 事件的插件发布 `payload`。`name` 是 `provide` 时使用的名称，不含插件 ID。这项服务没有在运行时，错误码为 `unavailable`。 | `services.provide` |
| `connect(service, versionRange, options?): Promise<ServiceProvider \| null>` | 查找一项服务，返回 `{ service, version }`。服务的提供者没有运行，或者版本不符合 `versionRange` 或 `services.consumes` 中声明的范围时，返回 `null`。 | `services.consume` |
| `request(service, method, payload, options?): Promise<Value>` | 调用服务的一个方法，返回提供者的处理结果。 | `services.consume` |
| `subscribe({ service, event }, listener, options?): Subscription` | 订阅服务的一种事件，`listener` 收到 `Batch<Value>`。服务停止时，订阅结束，错误码为 `unavailable`。 | `services.consume` |

需要注意：

- `connect`、`request` 和 `subscribe` 中的 `service` 写作完整的 `pluginId/name`，并且需要在 manifest 的 `services.consumes` 中声明，否则错误码为 `permission_denied`。
- `request` 和 `subscribe` 在提供者没有运行时失败，错误码为 `unavailable`；在提供者的版本不符合 `services.consumes` 中声明的范围时失败，错误码为 `incompatible_version`。
- 提供者的 `handler(request, context)` 收到 `{ method, payload }`，以及 `{ signal, consumerId }`。`consumerId` 是调用者的插件 ID，`signal` 在调用被取消时中止。提供者用它自己的权限响应请求。`handler` 抛出的 `PluginError` 会原样传给调用者，其他错误会变为 `internal`。
- `method` 和 `event` 的名称不能为空，也不能包含控制字符。
