# 声音

很多插件需要在合适的时候提醒玩家，例如副本中的机制即将到来，或者某个技能已经可以使用。玩家在战斗中很少有余力看屏幕上的文字，所以声音往往是最有效的提醒方式。本章介绍插件发出声音的两种方式：播放插件包中的音频，以及朗读文字。最后，我们还会介绍插件怎样为透镜草提供新的声音。

## 播放音频

如果你想播放一段提示音，最简单的做法是把音频文件放进插件包中，然后调用 `context.audio.play`。这需要声明 `audio.play` 权限：

```ts
await context.audio.play({ path: 'sounds/ding.ogg' })
```

`path` 是音频文件在插件包中的路径，写法与 manifest 中的路径相同，详见[插件的结构](./structure.md)。音频文件可以是 Chromium 能够解码的任何格式，例如 MP3、WAV 或 Ogg。文件不存在时，调用会失败，错误码为 `not_found`。

`play` 返回的 Promise 会在播放完成以后完成。你可以用 `volume` 调整这一次播放的音量，取值范围是 0 到 1，默认为 1：

```ts
await context.audio.play({ path: 'sounds/ding.ogg' }, { volume: 0.5 })
```

音频会立即开始播放，不会等待正在进行的朗读，也不受用户的语音设置影响。

## 朗读文字

播放固定的提示音，只能告诉玩家“有事情发生了”。如果要告诉玩家具体发生了什么，例如“准备分摊”，就需要朗读文字。这需要声明 `tts.say` 权限：

```ts
await context.tts.say('准备分摊')
```

插件只需要提供文字。用什么声音朗读、上一句还没有读完时新的一句怎样处理，都由用户在透镜草的设置中决定。这样，用户可以为所有插件统一选择声音，不同插件的播报也会按照同一套规则排队或者打断。`say` 返回的 Promise 会在朗读完成以后完成。

### 语音频道

同一个插件的播报，重要程度可能不同。例如，一个副本提示插件既会播报普通的提示，也会播报需要立即躲避的警报。用户可能希望警报使用另一个更醒目的声音，或者让警报打断正在播放的普通提示。

为此，插件可以在 manifest 的 `tts.channels` 中声明多个语音频道：

```json
{
  "capabilities": ["tts.say"],
  "tts": {
    "channels": [
      { "id": "default", "name": "提示" },
      { "id": "alarm", "name": "警报" }
    ]
  }
}
```

每个频道有一个 `id` 和一个显示给用户的 `name`。频道 ID 只能使用小写字母和数字，中间可以用点、短横线或下划线分隔，同一个插件中不能重复。

只要插件声明了 `tts.say` 权限，就会自动拥有一个 ID 为 `default` 的频道，它的名称为“默认”。在 `tts.channels` 中列出 `default`，只会改变它显示的名称。

朗读时，用 `channel` 指定使用哪个频道。不指定时，使用 `default` 频道：

```ts
await context.tts.say('准备分摊')
await context.tts.say('注意躲避', { channel: 'alarm' })
```

如果指定的频道没有在 manifest 中声明，调用会失败，错误码为 `invalid_argument`。

### 用户怎样设置

了解用户能在设置中做什么，有助于你决定怎样划分频道。用户可以在透镜草设置的“TTS”分类中，选择以下几项：

- **配置方式**：“一键配置”时，所有插件、所有频道都使用同一个音色；“专业模式”下，用户可以为每个频道分别设置。
- **音色**：播报使用的声音。专业模式下，它是各个频道的默认音色。
- **播放方式**：上一条还没有播完时，新的播报怎样播放。“排队”表示按到达的顺序依次播放；“重叠”表示插件提供的音色同时播放，系统音色仍然依次播放；“打断”表示新的播报打断正在播放的播报，只在专业模式下可以选择。
- **频道**：只在专业模式下显示。用户可以为每个插件的每个频道选择音色，也可以让它“跟随默认音色”；播放方式为“打断”时，还可以为每个频道设置优先级（高、中、低），优先级低的播报不会打断优先级高的播报。

所以，请按照“用户可能想要区别对待”的标准划分频道。例如，把普通提示和紧急警报分开。不需要为每一条播报单独建一个频道。

### 朗读失败的情况

`say` 可能因为以下原因失败：

| 错误码 | 原因 |
| --- | --- |
| `cancelled` | 这次朗读被中止了，例如被新的播报打断、正在播放的播报优先级更高，或者插件通过 `signal` 取消了它。 |
| `unavailable` | 当前没有可用的音色，例如 Windows 中没有安装语音。 |
| `invalid_argument` | 文字为空，或者频道没有在 manifest 中声明。 |

被打断和没有音色，都是用户的设置造成的正常情况，插件通常不需要处理。

### 不要在回调中等待朗读

`say` 要等朗读完成才会返回，一句话可能需要好几秒。如果你在订阅的回调中 `await` 它，SDK 就要等到朗读完成以后，才会把下一批数据交给插件，插件对后面发生的事情的反应也会随之延迟。

所以，在订阅的回调中，请让朗读在后台进行，只处理它的错误：

```ts
import { PluginError, type PluginContext } from '@ffcafe/mojito-plugin-sdk'

function sayLater(context: PluginContext, text: string) {
  void context.tts.say(text, { channel: 'alarm' }).catch((error) => {
    // 被新的播报打断，或者当前没有可用的音色，都不需要插件处理
    if (error instanceof PluginError && (error.code === 'cancelled' || error.code === 'unavailable')) return
    context.log.warn('播报失败', { error: String(error) })
  })
}
```

在事件的回调中，直接调用它即可。和其他事件订阅一样，这段代码应该放在[读取会话与游戏状态](./game-state.md#游戏状态只在会话中存在)介绍的 `startSession` 中：

```ts
context.events.subscribe('castStarted', (batch) => {
  for (const { value } of batch.items) {
    // 假设 12345 是一个需要分摊的技能
    if (value.data.actionId === 12345) sayLater(context, '准备分摊')
  }
})
```

如果一句播报在读出之前就已经过时了，例如机制已经结束，可以通过 `signal` 取消它：

```ts
const controller = new AbortController()
void context.tts.say('十秒后开始', { signal: controller.signal }).catch(() => {})
// 不再需要这句播报时
controller.abort()
```

## 提供声音

除了使用透镜草的声音，插件还可以为透镜草**提供**声音。例如，一个插件可以把在线的语音合成服务接入透镜草。插件提供的声音会出现在设置的“音色”列表中，按插件的名称分组，用户可以像选择系统音色一样选择它们，所有插件的播报都可以使用。

提供声音需要声明 `tts.provide` 权限。调用 `context.tts.provide` 时，插件提供一组声音，以及一个合成函数：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  const pitches: Record<string, number> = { low: 440, high: 880 }
  await context.tts.provide(
    [
      { id: 'low', name: '低音提示音', online: false },
      { id: 'high', name: '高音提示音', online: false },
    ],
    async ({ voice, text }) => {
      const pitch = pitches[voice]
      if (!pitch) throw new Error(`没有音色 ${voice}`)
      // synthesizeTone 是插件自己实现的函数，返回 WAV 格式的音频
      return synthesizeTone(text, pitch)
    },
  )
}
```

每个声音有三个字段：

- `id` 在插件内唯一。用户的选择是按这个 ID 保存的，所以请在插件的各个版本之间保持它不变。
- `name` 是显示给用户的名称。
- `online` 表示朗读时文字是否会被发送到网络服务，见下文。

当用户选择的声音需要朗读时，透镜草会调用合成函数，传入声音的 ID `voice` 和要朗读的文字 `text`。合成函数需要返回编码好的音频数据，格式可以是 MP3、WAV、Ogg/Opus，或者其他 Chromium 能够播放的格式。透镜草负责按照用户的设置播放它。

完整的示例见仓库中的 [examples/tts-provider](https://github.com/thewakingsands/mojito-plugins/tree/main/examples/tts-provider)，它用两种音高的提示音代替真正的语音合成。

### 合成失败

如果合成函数抛出了错误，或者返回了空的数据，这次朗读就会失败。调用 `say` 的插件会收到 `unavailable` 错误，错误信息中带有提供声音的插件的名称。

合成可能会被中止，例如这句播报被打断了。合成函数的第二个参数中有一个 `signal`，请把它传给耗时的操作，让它们在中止时尽快结束。

### 在线声音

如果合成需要把文字发送到网络服务，请把声音的 `online` 设为 `true`。设置中会把这样的声音标记为“在线”，让用户知道自己的文字会被发送出去。

对于在线的声音，透镜草会做两件事来减少网络请求：

- **缓存合成的结果。** 已经合成过的文字，下次朗读时直接使用缓存，不会再调用合成函数。用户可以在设置的“语音缓存”中查看和清空缓存。
- **按小队成员的名字拆分文字。** 透镜草会在当前小队成员的名字处把文字拆开，分成几段分别合成，再依次播放。这样，“某某某准备分摊”中的“准备分摊”这一段，换了一个人以后仍然可以使用缓存。

所以，在线声音的合成函数可能只收到一句话中的一部分。下面是一个调用网络服务的合成函数，它还需要 `http.request` 权限，以及在 `networkOrigins` 中声明服务的地址，详见[网络请求](./network.md)：

```ts
const provider = await context.tts.provide(
  [{ id: 'cloud', name: '云端音色', online: true }],
  async ({ voice, text }, { signal }) => {
    const response = await context.http.request('https://tts.example.com/v1/speech', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ voice, text }),
      timeoutMs: 15_000,
      signal,
    })
    if (response.status !== 200) throw new Error(`合成服务返回了 ${response.status}`)
    return response.body
  },
)
```

### 更新和取消

`tts.provide` 返回一个 `VoiceProvider`：

- `update(voices)` 用新的列表替换之前提供的声音，例如插件从网络服务中得到了最新的声音列表。
- `dispose()` 取消提供声音。

每个插件只能注册一次 `tts.provide`。在调用 `dispose()` 之前再次调用，会失败，错误码为 `invalid_argument`。如果在调用 `provide` 时传入了 `signal`，中止这个 `signal` 也会取消提供。插件停止时，透镜草会自动取消它提供的声音。

当提供声音的插件没有运行时，用户选择的这个声音就无法使用。这时，透镜草会改用默认的音色朗读；如果默认的音色也来自没有运行的插件，就改用系统默认音色。设置中会把这样的声音标记为“不可用”。

## 录音

插件的页面可以通过浏览器的 `navigator.mediaDevices.getUserMedia({ audio: true })` 录音，这需要声明敏感权限 `microphone.record`。没有这项权限时，浏览器会拒绝录音，错误为 `NotAllowedError`。页面不能使用摄像头。详见[权限](./permissions.md)。

## 常见错误

- **在订阅的回调中 `await` 朗读。** 这会让插件对后面的事件反应变慢。请让朗读在后台进行。
- **为每一条播报单独建一个频道。** 频道是给用户区别设置用的，太多的频道会让设置变得难以使用。
- **自己决定用哪个声音、怎样播放。** 这些都由用户决定。如果插件需要固定的提示音，请使用 `audio.play`。
- **修改已经发布的声音 ID。** 用户之前的选择会因此失效。
- **在线声音没有设置 `online: true`。** 这样设置中就不会把它标记为“在线”，用户也就不知道自己的文字会被发送到网络上。

## 小结

- `audio.play` 播放插件包中的音频，可以调整音量，不受语音设置影响。
- `tts.say` 朗读文字，声音和播放方式由用户决定。插件可以在 manifest 中声明多个频道，让用户分别设置。
- `say` 在朗读完成后才返回，在订阅的回调中请不要等待它。
- `tts.provide` 为透镜草提供声音。在线声音的合成结果会被缓存，文字会按小队成员的名字拆分。
