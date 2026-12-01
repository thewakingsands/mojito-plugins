# 权限列表

插件用到的每一项权限（capability），都需要写在 manifest 的 `capabilities` 中。原生插件例外，它们自动拥有全部权限，见[原生插件](../guide/native.md)。本页列出全部权限，以及每项权限对应的方法。权限的概念、授予方式和处理权限变化的方法见[权限](../guide/permissions.md)。

SDK 导出的只读数组 `ordinaryCapabilities` 和 `sensitiveCapabilities` 分别列出了全部普通权限和全部敏感权限。manifest 中出现它们以外的名称时，透镜草会拒绝这个 manifest，并提示按当前的 Plugin API 重新构建插件。

## 普通权限

普通权限会在安装插件时一并授予。插件调用了需要某项普通权限、但没有声明它的方法时，调用失败，错误码为 `permission_denied`。

| 名称 | 安装界面显示的名称 | 用途 | 对应的方法 |
| --- | --- | --- | --- |
| `session.read` | “读取会话状态” | 读取会话的状态和变化。 | `session.get`、`session.subscribe`；`observations.subscribe` 设置了 `initial: true` 时也需要它。 |
| `game.read` | “读取游戏状态” | 读取玩家、实体、目标、小队、区域等结构化的游戏状态。 | `game.getPlayer`、`game.getCombatants`、`game.subscribe`；`observations.subscribe` 选择了 `memory` 或设置了 `initial: true` 时也需要它。 |
| `events.read` | “读取战斗事件” | 订阅解析后的游戏事件。 | `events.subscribe`；`observations.subscribe` 选择了 `events` 时也需要它。 |
| `data.read` | “读取游戏资料” | 读取游戏的表格数据、名称、资源、图标和地图。 | `data` 的全部方法，以及页面中 `/client/` 开头的图片地址。 |
| `ui.register` | “注册功能页面与悬浮窗” | 注册功能页、首页面板、设置页、悬浮窗和设置搜索的条目。 | `ui.registerFeature`、`ui.registerOverlay`、`ui.setPreferenceItems`。 |
| `ui.overlayplugin` | “使用 OverlayPlugin 兼容页面” | 注册兼容 OverlayPlugin 的悬浮窗。 | 带有 `compatibility` 的 `ui.registerOverlay`，同时还需要 `ui.register`。 |
| `ui.overlayplugin.remote` | “加载远程悬浮窗” | 加载托管在网上的 OverlayPlugin 悬浮窗。页面的地址由用户在透镜草中保存，插件通过 profile ID 引用其中属于自己的页面。 | `compatibility.source.kind` 为 `remote` 的 `ui.registerOverlay`，同时还需要 `ui.register` 和 `ui.overlayplugin`。 |
| `audio.play` | “播放音效” | 播放插件包中的音频。 | `audio.play`。 |
| `tts.say` | “语音播报” | 在插件的语音频道中朗读文字。 | `tts.say`。 |
| `tts.provide` | “提供 TTS 音色” | 为透镜草的语音播报提供声音。 | `tts.provide`、`VoiceProvider.update`。 |
| `services.provide` | “向插件提供服务” | 为其他插件提供服务。 | `services.provide`、`services.publish`。 |
| `services.consume` | “使用其他插件的服务” | 使用 manifest 的 `services.consumes` 中声明的服务。 | `services.connect`、`services.request`、`services.subscribe`。 |

即使已经获得了普通权限，插件也可能因为没有连接游戏、没有游戏数据等原因读不到数据，这时的错误码为 `unavailable`。

## 敏感权限

敏感权限会在安装界面中逐项列出，并说明它的用途。用户可以拒绝其中的任何一项，之后也可以在插件详情中修改。

| 名称 | 安装界面显示的名称 | 获得权限后，插件可以 | 没有声明或者被拒绝时 |
| --- | --- | --- | --- |
| `identity.read` | “读取角色身份” | 读取玩家的真实身份。 | 插件看到的玩家 ID 是只在当前会话中使用的替身 ID，名字会显示为种族和职业的简称。插件也无法获得 content ID 和聊天内容（`gameLog` 事件）。用替身 ID 设置的筛选条件仍然有效。 |
| `packets.read` | “读取原始数据包” | 订阅游戏客户端与服务器之间未经解析的原始数据包（IPC 数据包）。 | `packets.subscribe` 的订阅可以建立，但不会收到数据。`observations.subscribe` 选择了 `packets` 时，订阅失败，错误码为 `unavailable`。 |
| `memory.read` | “读取游戏内存” | 解析内存特征码，读取和观察游戏内存。 | `memory` 的方法调用失败，错误码为 `unavailable`，并附带原因。 |
| `http.request` | “网络请求” | 在后台通过透镜草发起 HTTP 请求。 | `http.request` 调用失败，错误码为 `unavailable`，并附带原因。 |
| `microphone.record` | “使用麦克风” | 在页面中通过 `getUserMedia({ audio: true })` 录音。 | 浏览器拒绝录音，错误为 `NotAllowedError`。 |

缺少敏感权限时，插件看到的情况与透镜草无法提供这项功能时一样，透镜草不会告诉插件“权限被拒绝”。替身身份会影响玩家的 ID、名字，以及部分事件中的参数。替身 ID 只在当前会话中有效，请不要把它当作玩家的身份长期保存。

### 授予与撤回

- 安装新插件时，敏感权限默认全部开启。
- 更新插件时，用户之前拒绝的权限仍然保持拒绝，新版本新增的敏感权限默认开启。
- 用户在插件运行时撤回某项敏感权限，插件不会重新启动。正在进行的、依赖这项权限的调用和订阅会结束，错误码为 `unavailable`；原始数据包的订阅不会结束，但不再收到数据；撤回 `identity.read` 以后，之后的数据改用替身身份，依赖它的有序观测订阅结束，错误码为 `unavailable`。已经结束的订阅不会在重新授权后自动恢复。
- 开发实例会直接获得声明的普通权限，敏感权限则默认全部关闭，需要在开发插件详情的“权限”一节中打开。插件运行时不能修改这些开关。

## 权限的状态

`context.capabilities.get()` 和会话快照中的 `capabilities` 都返回每项已声明权限的当前状态，类型为 `Capability`：

| `state` | 含义 |
| --- | --- |
| `available` | 可以使用。 |
| `denied` | 用户拒绝了这项敏感权限。 |
| `unavailable` | 透镜草现在无法提供这项功能，`reason` 中说明了原因，例如无法读取进程内存。 |

用户修改选择以后，`context.capabilities.get()` 的结果会随之更新。

## 不需要权限的功能

以下功能不需要声明权限：

- `context.config`、`context.storage`、`context.log` 和 `context.notifications`；
- `context.clock`；
- `context.views`，以及页面中的 `connectView()`；
- `context.host.openExternal`：每次打开前，透镜草都会显示插件 ID 和完整的地址，用户确认后才会打开；
- `context.host.openWriteFile`：透镜草每次都会打开系统的保存对话框，由用户选择保存的位置；
- `context.capabilities.get()`。

页面还可以直接从 `networkOrigins` 中的网站加载数据和资源，可以通过浏览器的文件选择框读取文件，也可以通过下载的方式保存文件。

## 使用服务时的权限

提供服务的插件，会用它自己的权限来响应请求。使用服务的插件只需要声明 `services.consume`，并在 manifest 的 `services.consumes` 中列出要使用的服务；安装界面会告诉用户这个插件将使用哪些其他插件的服务，之后每次使用服务时都不需要再次授权。
