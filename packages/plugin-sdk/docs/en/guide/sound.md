# Sound

Many plugins need to alert the player at the right moment, for example when a mechanic is about to happen in a duty, or when an ability becomes ready. Players rarely have time to read text on the screen during combat, so sound is often the most effective way to alert them. This chapter covers the two ways a plugin can make sound: playing audio from the plugin package, and reading text aloud. Finally, we'll look at how a plugin can provide new voices to LookingGrass.

## Playing audio

If you want to play a short alert sound, the simplest approach is to put the audio file in the plugin package and call `context.audio.play`. This requires the `audio.play` permission:

```ts
await context.audio.play({ path: 'sounds/ding.ogg' })
```

`path` is the path of the audio file inside the plugin package. It follows the same rules as paths in the manifest; see [Plugin Structure](./structure.md). The audio file can be in any format Chromium can decode, such as MP3, WAV or Ogg. If the file doesn't exist, the call fails with the error code `not_found`.

The Promise returned by `play` resolves when playback finishes. You can use `volume` to adjust the volume of this one playback. The value ranges from 0 to 1 and defaults to 1:

```ts
await context.audio.play({ path: 'sounds/ding.ogg' }, { volume: 0.5 })
```

The audio starts playing immediately. It doesn't wait for any speech in progress, and it isn't affected by the user's voice settings.

## Reading text aloud

A fixed alert sound can only tell the player that "something happened". To tell them what exactly happened, such as "get ready to stack", you need to read text aloud. This requires the `tts.say` permission:

```ts
await context.tts.say('Get ready to stack')
```

The plugin only provides the text. Which voice reads it, and what happens when a new line arrives while the previous one is still being read, are decided by the user in LookingGrass's settings. This way, users can pick one voice for all plugins, and announcements from different plugins are queued or interrupted by the same set of rules. The Promise returned by `say` resolves when the speech finishes.

### Voice channels

Announcements from the same plugin can differ in importance. For example, a duty alert plugin may announce ordinary hints as well as alarms that require an immediate dodge. Users may want alarms to use a more noticeable voice, or want alarms to interrupt the ordinary hint that is playing.

For this, a plugin can declare several voice channels in `tts.channels` in the manifest:

```json
{
  "capabilities": ["tts.say"],
  "tts": {
    "channels": [
      { "id": "default", "name": "Hints" },
      { "id": "alarm", "name": "Alarms" }
    ]
  }
}
```

Each channel has an `id` and a `name` that is shown to the user. A channel ID may only use lowercase letters and digits, optionally separated by dots, hyphens or underscores, and must be unique within a plugin.

As soon as a plugin declares the `tts.say` permission, it automatically gets a channel with the ID `default` and the name "Default". Listing `default` in `tts.channels` only changes the name it is displayed with.

When reading text, use `channel` to choose a channel. If you don't specify one, the `default` channel is used:

```ts
await context.tts.say('Get ready to stack')
await context.tts.say('Watch out, dodge', { channel: 'alarm' })
```

If the channel you specify isn't declared in the manifest, the call fails with the error code `invalid_argument`.

### How users configure it

Knowing what users can do in the settings helps you decide how to split your channels. In the "TTS" category of LookingGrass's settings, users can choose the following:

- **Configuration mode**: With "一键配置" (One-click setup), all plugins and all channels use the same voice. In "专业模式" (Professional mode), users can configure each channel separately.
- **Voice**: The voice used for announcements. In professional mode, it is the default voice for every channel.
- **Playback mode**: How a new announcement plays when the previous one hasn't finished. "排队" (Queue) plays them one after another in the order they arrive. "重叠" (Overlap) plays voices provided by plugins at the same time, while system voices are still played one after another. "打断" (Interrupt) means a new announcement interrupts the one being played; it can only be chosen in professional mode.
- **Channels**: Shown only in professional mode. Users can choose a voice for each channel of each plugin, or let it "跟随默认音色" (Follow the default voice). When the playback mode is "打断" (Interrupt), they can also set a priority (high, medium, low) for each channel, and an announcement with a lower priority won't interrupt one with a higher priority.

So split channels by the standard of "users may want to treat these differently". For example, separate ordinary hints from urgent alarms. You don't need a separate channel for every single announcement.

### When reading fails

`say` can fail for the following reasons:

| Error code | Reason |
| --- | --- |
| `cancelled` | The speech was aborted, for example because a new announcement interrupted it, the announcement being played has a higher priority, or the plugin cancelled it through `signal`. |
| `unavailable` | No voice is available at the moment, for example because no speech voice is installed in Windows. |
| `invalid_argument` | The text is empty, or the channel isn't declared in the manifest. |

Being interrupted and having no voice are both normal situations caused by the user's settings, and a plugin usually doesn't need to handle them.

### Don't wait for speech in a callback

`say` doesn't return until the speech finishes, and a sentence can take several seconds. If you `await` it in a subscription callback, the SDK has to wait until the speech finishes before it hands the next batch of data to the plugin, so the plugin's reaction to what happens afterwards is delayed too.

So in a subscription callback, let the speech run in the background and only handle its errors:

```ts
import { PluginError, type PluginContext } from '@ffcafe/mojito-plugin-sdk'

function sayLater(context: PluginContext, text: string) {
  void context.tts.say(text, { channel: 'alarm' }).catch((error) => {
    // Interrupted by a new announcement, or no voice available: the plugin doesn't need to handle these
    if (error instanceof PluginError && (error.code === 'cancelled' || error.code === 'unavailable')) return
    context.log.warn('Announcement failed', { error: String(error) })
  })
}
```

In an event callback, just call it directly. Like other event subscriptions, this code should go in the `startSession` described in [Reading Sessions and Game State](./game-state.md#game-state-exists-only-in-a-session):

```ts
context.events.subscribe('castStarted', (batch) => {
  for (const { value } of batch.items) {
    // Assume 12345 is an ability that requires stacking
    if (value.data.actionId === 12345) sayLater(context, 'Get ready to stack')
  }
})
```

If an announcement becomes outdated before it is spoken, for example because the mechanic has already ended, you can cancel it through `signal`:

```ts
const controller = new AbortController()
void context.tts.say('Starting in ten seconds', { signal: controller.signal }).catch(() => {})
// When the announcement is no longer needed
controller.abort()
```

## Providing voices

Besides using LookingGrass's voices, a plugin can also **provide** voices to LookingGrass. For example, a plugin can connect an online speech synthesis service to LookingGrass. Voices provided by plugins appear in the "音色" (Voice) list in the settings, grouped by plugin name. Users can choose them just like system voices, and announcements from all plugins can use them.

Providing voices requires the `tts.provide` permission. When you call `context.tts.provide`, the plugin supplies a set of voices and a synthesis function:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  const pitches: Record<string, number> = { low: 440, high: 880 }
  await context.tts.provide(
    [
      { id: 'low', name: 'Low alert tone', online: false },
      { id: 'high', name: 'High alert tone', online: false },
    ],
    async ({ voice, text }) => {
      const pitch = pitches[voice]
      if (!pitch) throw new Error(`No voice ${voice}`)
      // synthesizeTone is a function implemented by the plugin itself; it returns WAV audio
      return synthesizeTone(text, pitch)
    },
  )
}
```

Each voice has three fields:

- `id` is unique within the plugin. The user's choice is saved by this ID, so keep it unchanged across plugin versions.
- `name` is the name shown to the user.
- `online` indicates whether the text is sent to a network service when it is read; see below.

When a voice the user chose needs to read something, LookingGrass calls the synthesis function with the voice ID `voice` and the text to read `text`. The synthesis function must return encoded audio data, in MP3, WAV, Ogg/Opus, or any other format Chromium can play. LookingGrass plays it according to the user's settings.

For a complete example, see [examples/tts-provider](https://github.com/thewakingsands/mojito-plugins/tree/main/examples/tts-provider) in the repository. It uses alert tones of two pitches in place of real speech synthesis.

### When synthesis fails

If the synthesis function throws an error or returns empty data, the speech fails. The plugin that called `say` receives an `unavailable` error, and the error message contains the name of the plugin that provides the voice.

Synthesis can be aborted, for example when the announcement is interrupted. The second parameter of the synthesis function contains a `signal`. Pass it to long-running operations so that they end as soon as it is aborted.

### Online voices

If synthesis needs to send the text to a network service, set the voice's `online` to `true`. The settings mark such a voice as "在线" (Online), so users know their text will be sent out.

For online voices, LookingGrass does two things to reduce network requests:

- **It caches synthesized results.** Text that has been synthesized before uses the cache the next time it is read, and the synthesis function isn't called again. Users can view and clear the cache in "语音缓存" (Voice cache) in the settings.
- **It splits text at party members' names.** LookingGrass splits the text at the names of the current party members, synthesizes the parts separately, and then plays them in order. This way, in "Somebody, get ready to stack", the "get ready to stack" part can still use the cache after the name changes to another person.

So the synthesis function of an online voice may receive only part of a sentence. Below is a synthesis function that calls a network service. It also requires the `http.request` permission and the service's address declared in `networkOrigins`; see [Network Requests](./network.md):

```ts
const provider = await context.tts.provide(
  [{ id: 'cloud', name: 'Cloud voice', online: true }],
  async ({ voice, text }, { signal }) => {
    const response = await context.http.request('https://tts.example.com/v1/speech', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ voice, text }),
      timeoutMs: 15_000,
      signal,
    })
    if (response.status !== 200) throw new Error(`The synthesis service returned ${response.status}`)
    return response.body
  },
)
```

### Updating and cancelling

`tts.provide` returns a `VoiceProvider`:

- `update(voices)` replaces the voices provided earlier with a new list, for example when the plugin has fetched the latest voice list from a network service.
- `dispose()` stops providing voices.

Each plugin can register `tts.provide` only once. Calling it again before `dispose()` fails with the error code `invalid_argument`. If you passed a `signal` when calling `provide`, aborting that `signal` also cancels the provision. When the plugin stops, LookingGrass automatically cancels the voices it provided.

While the plugin that provides a voice isn't running, the voice the user chose can't be used. In that case, LookingGrass reads with the default voice instead; if the default voice also comes from a plugin that isn't running, it falls back to the system default voice. The settings mark such a voice as "不可用" (Unavailable).

## Recording

A plugin's page can record audio through the browser's `navigator.mediaDevices.getUserMedia({ audio: true })`. This requires the sensitive permission `microphone.record`. Without this permission, the browser rejects the recording with a `NotAllowedError`. Pages can't use the camera. See [Permissions](./permissions.md) for details.

## Common mistakes

- **Using `await` on speech in a subscription callback.** This slows down the plugin's reaction to later events. Let the speech run in the background.
- **Creating a separate channel for every announcement.** Channels exist so users can configure things differently, and too many channels make the settings hard to use.
- **Deciding which voice to use and how to play it yourself.** The user decides these. If the plugin needs a fixed alert sound, use `audio.play`.
- **Changing a published voice ID.** The user's earlier choices would stop working.
- **Not setting `online: true` on an online voice.** The settings then won't mark it as "在线" (Online), and users won't know their text is sent over the network.

## Summary

- `audio.play` plays audio from the plugin package. You can adjust the volume, and it isn't affected by voice settings.
- `tts.say` reads text aloud, with the voice and playback mode decided by the user. A plugin can declare several channels in the manifest so users can configure them separately.
- `say` returns only after the speech finishes, so don't wait for it in a subscription callback.
- `tts.provide` provides voices to LookingGrass. Synthesized results of online voices are cached, and the text is split at party members' names.
