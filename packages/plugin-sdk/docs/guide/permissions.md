# 权限

插件可以读取游戏数据、访问网络、在游戏画面上显示内容，而用户安装的插件往往来自素不相识的作者。为了让用户放心地安装插件，透镜草要求每个插件事先声明自己要做哪些事情，用户安装时可以看到这些声明，并拒绝其中最敏感的几项。插件运行时，透镜草也会确保它只能做自己声明过、并且用户允许的事情。

这些声明称为**权限**（capability）。本章介绍怎样声明权限，用户会看到什么，以及怎样让插件在缺少某项权限时仍然能正常工作。

## 声明权限

插件用到的每一项权限，都需要写在 manifest 的 `capabilities` 中。例如，一个读取会话、注册页面、并且会把战斗记录上传到网站的插件，manifest 中这样写：

```json
{
  "capabilities": ["session.read", "ui.register", "http.request"],
  "networkOrigins": ["https://api.example.com"]
}
```

每个方法需要哪项权限，在介绍它的章节中都会说明，完整的对照见[服务 API](../reference/context.md)。

如果插件调用了需要某项权限的方法，却没有在 `capabilities` 中声明这项权限，会发生什么呢？这取决于权限的类型。

## 普通权限和敏感权限

权限分为普通权限和敏感权限。

**普通权限**用于读取游戏的一般状态、注册页面、播放声音等常见的功能。它们会随插件的安装一并授予，用户不能单独拒绝其中的某一项。如果插件使用了没有声明的普通权限，调用会失败，错误码为 `permission_denied`。这是一个编程错误，请在 manifest 中补上这项权限。

**敏感权限**涉及玩家的隐私和安全：读取玩家的真实身份、原始数据包和游戏内存，在后台发起网络请求，以及使用麦克风。用户可以逐项拒绝这些权限，也可以在插件运行时撤回。

下表列出了常用的权限，完整的列表和说明见[权限列表](../reference/capabilities.md)。

| 权限 | 类型 | 用途 |
| --- | --- | --- |
| `session.read` | 普通 | 读取会话的状态和变化。 |
| `game.read` | 普通 | 读取玩家、实体、小队、区域等游戏状态。 |
| `events.read` | 普通 | 订阅解析后的游戏事件。 |
| `data.read` | 普通 | 读取游戏的表格数据、图标和地图。 |
| `ui.register` | 普通 | 注册页面和悬浮窗。 |
| `identity.read` | 敏感 | 读取玩家的真实身份。 |
| `packets.read` | 敏感 | 订阅原始数据包。 |
| `memory.read` | 敏感 | 读取游戏内存。 |
| `http.request` | 敏感 | 在后台发起 HTTP 请求。 |
| `microphone.record` | 敏感 | 在页面中录音。 |

## 用户看到什么

用户安装插件时，透镜草会显示“安装插件”的确认界面，其中的“权限”一节列出插件声明的所有权限：

- 敏感权限单独放在“敏感权限”分组中，每项权限一行，带有一个开关，并说明打开它以后插件可以做什么。例如，`identity.read` 的说明是“插件将可以获取可追踪的游戏角色身份；关闭后将向插件提供模糊化的角色名和身份”。`http.request` 还会列出 `networkOrigins` 中的每个地址。
- 普通权限折叠在“其他权限”中，用户可以展开查看，但没有开关。

敏感权限的开关有以下默认值：

- **安装新插件时**，所有敏感权限默认都是打开的。
- **更新插件时**，用户之前关闭的权限仍然保持关闭；新版本新增的敏感权限默认打开。

安装以后，用户随时可以在“插件”页的插件详情中，通过“权限”一节修改这些开关，插件正在运行时也可以修改。

::: tip 开发实例的权限
在开发者工具中登记的开发实例，敏感权限默认全部关闭。如果你的插件需要敏感权限，请先在开发插件详情的“权限”一节中打开相应的开关，再启动插件。插件运行时不能修改这些开关。详见[开发与调试](./debugging.md)。
:::

原生插件不受权限管理的限制，自动拥有全部权限，不需要声明，见[原生插件](./native.md)。

## 缺少敏感权限时会发生什么

插件没有声明某项敏感权限，或者用户拒绝了它，调用的结果都和这项功能暂时不可用时一样：调用失败，错误码为 `unavailable`；订阅可以建立，但不会收到数据；或者得到一份替代的数据。具体是哪一种，取决于权限：

| 权限 | 缺少这项权限时 |
| --- | --- |
| `identity.read` | 插件看到的玩家 ID 是只在当前会话中使用的替身 ID，名字显示为种族和职业的简称。插件也无法获得 content ID 和聊天内容（`gameLog` 事件）。用替身 ID 设置的筛选条件仍然有效。 |
| `packets.read` | 原始数据包的订阅可以建立，但不会收到数据。 |
| `memory.read` | 调用失败，错误码为 `unavailable`，并附带原因。 |
| `http.request` | 调用失败，错误码为 `unavailable`，并附带原因。 |
| `microphone.record` | 页面调用 `getUserMedia({ audio: true })` 时，浏览器会拒绝录音，错误为 `NotAllowedError`。 |

替身身份会影响玩家的 ID、名字，以及部分事件中的参数。替身 ID 只在当前会话中有效，请不要把它当作玩家的身份长期保存。

## 为缺少权限而设计

用户关闭敏感权限是很正常的事情，所以请把敏感权限对应的功能设计成**可选的**：缺少这项权限时，只有这部分功能不可用，插件的其他功能照常工作，并且告诉用户发生了什么。

下面以一个会上传战斗记录的插件为例。上传需要 `http.request`，而统计本身不需要。我们希望用户关闭网络请求以后，插件仍然在本地统计，只是不再上传，并在页面上说明原因。

### 读取权限的状态

`context.capabilities.get()` 返回一个对象，其中有插件声明的每项权限的当前状态：

- `{ state: 'available' }`：可以使用。
- `{ state: 'denied' }`：用户拒绝了这项权限。
- `{ state: 'unavailable', reason }`：透镜草现在无法提供这项功能，`reason` 说明了原因。

插件没有声明的权限不会出现在这个对象中。

在上传之前，先检查 `http.request` 是否可用：

```ts
import type { Capability, PluginContext } from '@ffcafe/mojito-plugin-sdk'

function uploadState(context: PluginContext): Capability | undefined {
  return context.capabilities.get()['http.request']
}
```

用户随时可能修改选择，所以请在**每次需要时**读取状态，不要在 `activate` 中读取一次就保存下来。

### 仍然处理调用失败

检查通过以后，用户仍然可能在请求完成之前撤回权限，这时请求会失败，错误码为 `unavailable`。所以，检查只能帮你提前跳过注定失败的调用，并不能代替错误处理：

```ts
import { PluginError } from '@ffcafe/mojito-plugin-sdk'

async function upload(context: PluginContext, report: Uint8Array): Promise<boolean> {
  if (uploadState(context)?.state !== 'available') return false
  try {
    await context.http.request('https://api.example.com/reports', { method: 'POST', body: report, timeoutMs: 10_000 })
    return true
  } catch (error) {
    // 检查之后、请求完成之前，用户可能撤回了权限
    if (error instanceof PluginError && error.code === 'unavailable') return false
    throw error
  }
}
```

`upload` 返回 `false` 时，插件把记录留在本地即可，统计功能不受影响。

### 在权限变化时更新页面

最后，我们希望页面能告诉用户为什么没有上传，并且在用户打开开关以后，提示立即消失。

用户修改权限时，透镜草会向订阅了会话的插件发送一份新的会话快照，快照的 `capabilities` 中就是最新的权限状态。所以，只要订阅会话（需要 `session.read`），就能在权限变化时得到通知：

```ts
function describe(capability: Capability | undefined): string | null {
  switch (capability?.state) {
    case 'available':
      return null
    case 'denied':
      return '上传已关闭。你可以在插件详情的“权限”中允许“网络请求”。'
    case 'unavailable':
      return `暂时无法上传：${capability.reason}`
    default:
      return '插件没有声明网络请求权限。'
  }
}

export async function activate(context: PluginContext) {
  const subscription = context.session.subscribe((batch) => {
    for (const session of batch.items) {
      context.views.set('upload', { notice: describe(session.capabilities['http.request']) })
    }
  })
  await subscription.ready
}
```

页面订阅 `upload` 这个 channel，在 `notice` 不为 `null` 时显示它，页面的写法见[页面与后台通信](./views.md)。

注意 `describe` 对 `denied` 和 `unavailable` 给出了不同的提示：`denied` 表示用户主动关闭了这项权限，告诉用户在哪里打开就可以了；`unavailable` 则是透镜草暂时无法提供，用户在设置中也改变不了什么。

## 插件运行时撤回权限

用户在插件运行时关闭某项敏感权限时，插件会继续运行，不会重新启动，只是这项权限对应的功能变得不可用：

- 正在进行的、依赖这项权限的操作会立即结束，错误码为 `unavailable`。例如，正在等待响应的 HTTP 请求会失败，观察游戏内存的订阅会结束。
- 原始数据包的订阅不会结束，但从这时起不再收到数据。
- 关闭 `identity.read` 以后，之后收到的数据中，玩家的 ID 和名字会换成替身身份。同一个玩家的 ID 会在这时发生变化，所以，如果插件按玩家 ID 缓存了数据，请在权限变化时清空这些缓存。依赖 `identity.read` 的[有序观测](./observations.md)订阅则会结束，错误码为 `unavailable`。
- `context.capabilities.get()` 和会话快照中的 `capabilities` 会更新为新的状态。

用户重新打开权限以后，新的调用就可以正常使用它了。已经结束的订阅不会自动恢复，需要插件重新订阅。

## 不需要权限的功能

以下功能不需要声明任何权限：

- 使用 `context.host.openExternal(url)` 打开外部链接。每次打开之前，透镜草都会显示插件的 ID 和完整的地址，用户确认以后才会打开。
- 使用 `context.host.openWriteFile()` 保存文件。透镜草每次都会打开系统的保存对话框，由用户选择保存的位置。
- 插件自己的配置、存储、日志和通知，透镜草的时钟，以及页面与后台之间的通信。

在页面中，还可以通过浏览器的文件选择框读取文件，或者通过下载的方式保存文件。页面从 `networkOrigins` 中的网站加载数据和资源，也不需要另外申请权限，详见[网络请求](./network.md)。

## 使用服务时的权限

插件可以通过[服务](./services.md)使用其他插件的功能。提供服务的插件，会用它**自己的**权限来响应请求，所以使用服务的插件不需要拥有对方的权限。例如，一个插件可以通过战斗统计插件的服务读取统计结果，而不需要自己声明 `events.read`。

为了让用户知道插件之间的这种联系，安装插件时，安装界面会列出这个插件将使用哪些其他插件的服务。只要插件声明了 `services.consume` 权限，并在 manifest 的 `services.consumes` 中列出了要使用的服务，之后每次使用服务时都不需要再次授权。

## 常见错误

- **只在启动时检查一次权限。** 用户随时可能修改选择，请在需要时调用 `context.capabilities.get()`，或者从会话快照中读取最新的状态。
- **把缺少敏感权限当作错误。** 用户关闭敏感权限是正常的选择。请让对应的功能安静地停用，并在页面上说明情况，不要让插件启动失败，也不要反复弹出通知。
- **用 `permission_denied` 判断用户是否拒绝了权限。** `permission_denied` 只表示插件没有声明某项普通权限。用户拒绝敏感权限时，插件收到的是 `unavailable`。
- **长期保存替身 ID。** 没有 `identity.read` 时，玩家 ID 只在当前会话中有效，下次会话中同一个玩家的 ID 可能不同。

::: tip 从 Plugin API 1.x 升级
Plugin API 2 将所有权限合并到了 `capabilities` 一个数组中，语音权限改名为 `tts.say`，服务名称改为 `pluginId/name` 的写法。从 1.x 升级时，请按照当前的 manifest 格式修改并重新构建插件。
:::

## 小结

- 插件用到的每一项权限都要写在 `capabilities` 中。
- 普通权限随安装一并授予，没有声明就使用会得到 `permission_denied`。
- 敏感权限由用户逐项决定，可以随时撤回。缺少它们时，插件看到的是 `unavailable`、没有数据的订阅或者替代的数据。
- 请把敏感权限对应的功能设计成可选的：需要时检查 `context.capabilities.get()`，仍然处理 `unavailable`，并通过会话订阅在权限变化时更新页面。
