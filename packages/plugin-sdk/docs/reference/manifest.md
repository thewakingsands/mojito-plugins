# Manifest 字段

每个插件包的根目录中都必须有一个 `plugin.json`，也就是插件的 manifest。本页列出它的全部字段和校验规则。manifest 的作用和写法见[插件的结构](../guide/structure.md)。

透镜草解析 manifest 时忽略未知字段，但原样保留。缺少必填字段、权限重复或者路径无效的 manifest 仍会被拒绝。`@ffcafe/mojito-plugin-sdk/schema` 导出的 `manifest()` 函数执行的就是透镜草使用的这套检查，类型定义见 SDK 中的 `Manifest`。

## 字段一览

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `schemaVersion` | `1` | 是 | 固定为 `1`。 |
| `id` | `string` | 是 | 插件的唯一标识，规则见下文的[插件 ID](#插件-id)。 |
| `name` | `string` | 是 | 插件的名称，不能为空。 |
| `version` | `string` | 是 | 插件的版本号，使用规范的 SemVer 格式，例如 `1.2.0`。 |
| `apiVersion` | `string` | 是 | 插件兼容的 Plugin API 版本范围，使用 SemVer 范围的写法。请写 `^1.0.0`。 |
| `category` | `string` | 是 | 插件的主要用途，`"feature"` 或 `"overlay"`，见[主要用途](#category)。 |
| `entry` | `object` | 是 | 插件的后台入口，见[入口](#entry)。 |
| `requiresAdmin` | `boolean` | 否 | 只有原生插件可填 `true`。见[管理员权限](#requiresadmin)。 |
| `capabilities` | `string[]` | 是 | 插件需要的权限，可以是空数组，见[权限列表](./capabilities.md)。 |
| `networkOrigins` | `string[]` | 是 | 插件可以访问的网站，可以是空数组，见 [networkOrigins](#networkorigins)。 |
| `storage` | `object` | 否 | 插件申报的存储预算，见[存储预算](#storage)。 |
| `services` | `object` | 否 | 插件提供和使用的服务，见[服务](#services)。 |
| `tts` | `object` | 否 | 插件朗读文字时使用的语音频道，见[语音频道](#tts)。 |
| `author` | `string` | 否 | 作者。填写时不能为空。 |
| `description` | `string` | 否 | 插件的简介。填写时不能为空。 |
| `homepage` | `string` | 否 | 插件的主页。填写时不能为空。 |
| `license` | `string` | 否 | 插件的许可证。填写时不能为空。 |

## 插件 ID

`id` 写作 `<命名空间>.<插件名>` 或 `<作者>.<插件名>`，例如 `ffcafe.matcha`。它需要满足以下规则：

- 必须有且只有一个点，点两侧都不能为空。
- 点两侧只能使用小写字母、数字、短横线和下划线。
- 总长度不能超过 64 个字符。
- 点前面的部分不能是 Windows 的保留设备名，例如 `con`、`nul`、`com1` 或 `lpt1`。

透镜草按 ID 识别插件，修改了 ID 的插件会被当作另一个插件，所以发布以后请不要修改 ID，见[发布以后不要修改 ID](../guide/structure.md#发布以后不要修改-id)。

## `apiVersion`

SemVer 范围，请写 `^1.0.0`。只有当这个范围包含透镜草当前的 Plugin API 版本时，插件才能启动，否则启动失败，错误码为 `incompatible_version`。

## `category`

`category` 决定插件在仓库中的分类。只有展示战斗统计数据的悬浮窗模板和皮肤写 `overlay`，其余插件即使只提供悬浮窗也写 `feature`。

| 值 | 仓库中的分类 | 什么时候选 |
| --- | --- | --- |
| `"feature"` | 功能插件 | 统计数据的提供方、延迟显示、技能时间轴等功能插件。 |
| `"overlay"` | 悬浮窗 | 展示战斗统计数据的悬浮窗模板和皮肤，例如伤害统计皮肤。 |

每个插件只能选一类。例如战斗统计插件为皮肤提供数据，选 `"feature"`；使用这些数据的 Ember 皮肤选 `"overlay"`。透镜草不会根据入口、权限、服务或页面推断分类，也不会给缺少这个字段的插件设置默认值。

值必须与上表完全一致：缺少字段时校验报 `Missing field`；空字符串、大小写不同、带空格、`"all"`、数组、`null` 等其他值都会报 `Invalid category`。`all` 只是插件仓库里“全部”这个筛选项，不能写进 manifest。

这个字段与 `apiVersion` 分别检查，仍然写 `"apiVersion": "^1.0.0"`。没有这个字段的旧插件包无法通过校验，需要补上字段、提高 `version`、重新签名，再更新仓库条目，见[发布插件](../guide/publishing.md)。

## `entry`

后台为 Worker 时，`entry` 写作：

| 字段 | 值 |
| --- | --- |
| `kind` | `"worker"` |
| `path` | 入口文件在包中的路径，扩展名需要是 `.js` 或 `.mjs`。 |

后台为原生 DLL 时，`entry` 写作：

| 字段 | 值 |
| --- | --- |
| `kind` | `"native"` |
| `path` | DLL 在包中的路径，扩展名需要是 `.dll`。 |
| `os` | `"win32"` |
| `arch` | `"x64"` |
| `abiVersion` | `1` |

`entry` 不能包含表中以外的字段。原生插件的详细说明见[原生插件](../guide/native.md)。

## `requiresAdmin`

仅原生插件可以将这个顶层字段设为 `true`。透镜草安装或更新前会提醒用户：只要此版本仍处于已安装状态，即使插件已停用，应用每次启动也会请求管理员权限。用户取消 Windows 提权时，插件仍会启动；请自行在受限调用失败时降级或提示。

- 严格校验未知字段的旧宿主会拒绝包含 `requiresAdmin` 的本地包，并且无法加载任何清单含该字段的插件仓库（即使字段为 `false`）。
- 会保留未知字段、但尚未实现 `requiresAdmin` 的宿主可以照常列出和安装插件；它不会根据此字段请求提权或锁定设置。

插件需要管理员权限时只能通过这个字段，不要在插件中自行请求提权。透镜草连接以管理员身份运行的游戏时使用的临时提权进程只为连接游戏服务，插件不能使用它；即使游戏以管理员身份运行，宿主和插件也保持普通权限。

插件不需要此功能时，请省略该字段。

## `networkOrigins`

每一项都需要是规范的 `http:` 或 `https:` origin，例如 `https://api.example.com`：把它交给 `new URL()`，得到的 `origin` 应当与原来的写法完全相同。因此，origin 后面不能带有路径、查询参数或结尾的 `/`，不能带有用户名或密码，主机名需要使用小写，默认的端口也不能写出来。

页面可以从这些 origin 加载脚本，用 `fetch` 请求它们，并加载其中的图片、样式、字体和媒体。后台通过 `context.http.request` 发出的请求，地址以及每一次重定向后的地址也都必须在其中，否则请求失败，错误码为 `permission_denied`。详见[网络请求](../guide/network.md)。

## `storage`

| 字段 | 类型 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `totalBytes` | `number` | 67108864（64 MiB） | 插件全部存储的预算。 |
| `fileBytes` | `number` | 3145728（3 MiB） | 单个文件的预算。 |

`totalBytes` 和 `fileBytes` 都可以省略。填写时需要是整数，不能低于默认值，并且 `fileBytes` 不能超过 `totalBytes`。原生插件只能使用默认的单个文件预算。

这个预算由插件自己申报、自己遵守。透镜草会向用户显示它，但不会因为超出预算而拒绝写入。插件运行时，可以从 `context.limits` 的 `storage.pluginBytes` 和 `storage.fileBytes` 读到它。SDK 导出的 `defaultStorageLimits` 是默认值，`storageLimits(manifest)` 返回某个 manifest 实际生效的预算。详见[存储预算](../guide/storage.md#存储预算)。

## `services`

| 字段 | 每一项的字段 | 说明 |
| --- | --- | --- |
| `provides` | `name`、`version` | 插件提供的服务。`name` 只描述服务的用途，不包含插件 ID；`version` 是规范的 SemVer 版本号。 |
| `consumes` | `name`、`versionRange`、`optional` | 插件要使用的服务。`name` 写作完整的 `pluginId/name`；`versionRange` 是 SemVer 范围；`optional` 为 `true` 表示没有这项服务时插件也能工作。 |

`provides` 和 `consumes` 都可以省略，其中的每一项都不能包含表中以外的字段。服务名称只能使用小写字母和数字，中间可以用点、短横线或下划线分隔。

`optional` 为 `false` 的服务是插件运行的前提：提供者没有安装、没有启用，或者服务的版本不符合 `versionRange` 时，插件不会启动。透镜草启动时会先启动这些服务的提供者。插件启动时如果这项服务仍然不可用，启动失败，错误码为 `unavailable`。提供服务需要 `services.provide` 权限，使用服务需要 `services.consume` 权限。详见[必需的服务和可选的服务](../guide/services.md#必需的服务和可选的服务)。

## `tts`

```json
{ "tts": { "channels": [{ "id": "alarm", "name": "警报" }] } }
```

`tts.channels` 中的每一项包含 `id` 和 `name`，`name` 不能为空。频道 ID 的写法与服务名称相同，并且不能重复。

只要插件声明了 `tts.say` 权限，就会自动拥有一个 `default` 频道，它默认显示的名称为“默认”。在 `channels` 中列出 `default`，只会改变它显示的名称。SDK 导出的 `ttsChannels(manifest)` 返回插件实际拥有的全部频道。详见[声音](../guide/sound.md)。

## 包内路径

manifest 中引用的路径，以及插件包中所有文件的路径，都需要满足以下要求：

- 使用 `/` 分隔，相对于包的根目录，总长度不能超过 240 个字符。
- 不能包含 `\`、`:`、`<`、`>`、`"`、`|`、`?`、`*` 或控制字符。
- 用 `/` 分开的每一部分都不能为空，也不能是 `.` 或 `..`；每一部分都不能以点或空格结尾，也不能是 Windows 的保留设备名。
- 同一个包中不能有仅大小写不同的路径，因为它们在 Windows 上会相互冲突。

## 完整示例

```json
{
  "schemaVersion": 1,
  "id": "example.raid-helper",
  "name": "副本助手",
  "version": "1.0.0",
  "apiVersion": "^1.0.0",
  "category": "feature",
  "entry": { "kind": "worker", "path": "entry.mjs" },
  "capabilities": ["game.read", "events.read", "ui.register", "tts.say", "services.consume"],
  "networkOrigins": ["https://api.example.com"],
  "storage": { "totalBytes": 67108864 },
  "services": {
    "consumes": [{ "name": "ffcafe.combat-statistics/overlay", "versionRange": "^1.0.0", "optional": true }]
  },
  "tts": { "channels": [{ "id": "alarm", "name": "警报" }] },
  "author": "Example",
  "description": "在副本中朗读机制提示。",
  "license": "MIT"
}
```
