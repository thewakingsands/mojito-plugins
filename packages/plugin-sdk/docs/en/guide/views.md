# Page and background communication

The previous chapter introduced pages: a page can't use `context`, and it is destroyed as soon as the user leaves. So a plugin's data and state live in the background, and a page needs a way to read them from the background and to notify the background when the user does something.

LookingGrass gives pages and the background two ways to communicate:

- **Channels**: the background publishes the latest value of some state on a channel, and the page subscribes to that channel and gets the new value whenever it changes. Data flows from the background to the page.
- **Commands**: the background registers a command, and the page calls it and gets the command's return value. This is how a page asks the background to do something.

This chapter ties the two together with an example: first a counter that adds one every second, then a note list, and finally a page that can add notes.

## Step 1: publish a value

Let's look at the background first. The background publishes a value with `context.views.set(channel, value)`, where `channel` is a name you choose for this piece of state:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  let count = 0
  context.views.set('counter', count)

  const timer = setInterval(() => {
    count++
    context.views.set('counter', count)
  }, 1000)
  context.signal.addEventListener('abort', () => clearInterval(timer))

  await context.ui.registerFeature({ id: 'main', name: 'Counter', entry: 'main.html' })
}
```

Every second, the background adds one to the count and publishes the new value on `counter`. `views.set` needs no declared permission and needs no waiting: it only hands the value to the SDK, which takes care of sending it.

Now the page. The page first calls `connectView()` to connect to its own background, and then subscribes to the same channel:

```ts
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'

const output = document.querySelector('output')!

const view = await connectView()
const subscription = view.subscribe('counter', (batch) => {
  for (const count of batch.items) {
    output.textContent = String(count)
  }
})
await subscription.ready
```

The page's HTML only needs one `<output>` element. When you open the page, you see the number go up by one every second. If you leave the page and come back, the number keeps counting from the background's current value and doesn't go back to zero, because the count is kept in the background.

### What a subscription receives

The callback of a subscription receives one **batch** at a time, and `batch.items` holds the values published during that time, in the order they were published. As with subscribing to game data, wait for `subscription.ready` to complete before relying on the data you receive.

The first batch after a subscription is established has `initial: true`:

- If the background has already published this channel, the first batch holds its current value. So a page can show the latest state of the background as soon as it opens, without waiting for the next change.
- If the background has never published this channel, the first batch is empty, and `items` holds no values.

After that, every time the background publishes a new value, the page receives it in a new batch.

### Why a page doesn't receive every value

What `views.set` publishes is the **latest value** of a piece of state. It doesn't guarantee the page receives every intermediate value. The SDK sends at most once every 200 milliseconds. If the same channel changes several times in that time, only the last value is sent.

It is designed this way because the background may update the state on every game event, which can happen dozens of times per second. A page only needs to show the latest state, and sending every change to the page would only waste resources.

So use a channel as the “current state”, and publish the complete state every time. If the page needs to know every single thing that happened, such as every skill hit, collect them into a list in the background, and publish the whole list as the state.

## Step 2: publish a list

Next, let's replace the counter with a note list. The background keeps the notes in an array and publishes the whole array on `notes`:

```ts
let notes: string[] = ['Remember to bring food']
context.views.set('notes', notes)

function addNote(text: string) {
  // Create a new array, and don't modify the array already handed to set
  notes = [...notes, text]
  context.views.set('notes', notes)
}
```

Note how `addNote` is written: it creates a new array instead of modifying the original one with `push`. This matters. The SDK doesn't copy the value when `set` is called, and only reads it when it actually sends, which can happen 200 milliseconds later. If you modify the object you handed to `set` during that time, the page receives what it looks like at the moment of sending, which may be data that is only half modified. So **don't modify a value after you've handed it to `set`**. Here is the wrong way:

```ts
// Wrong: this modifies the array already handed to set
notes.push(text)
context.views.set('notes', notes)
```

The page subscribes to `notes` and shows the list. Each value is a complete list, so the page only needs to show the last value in the batch:

```ts
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'

const list = document.querySelector('ul')!

const view = await connectView()
const subscription = view.subscribe('notes', (batch) => {
  const notes = batch.items.at(-1) as string[] | undefined
  if (notes === undefined) return
  list.replaceChildren(
    ...notes.map((text) => {
      const item = document.createElement('li')
      item.textContent = text
      return item
    }),
  )
})
await subscription.ready
```

The type of the values the page receives is `Value`. The SDK doesn't know what structure it has, so `as` is used here to state the type. If you want more type safety, you can define the channel names and value types in a file shared by the background and the page.

## Step 3: call a command from the page

For now the page can only show notes. To let users add notes in the page, we need commands.

The background registers a command with `context.views.onCommand(name, handler)`. When a page calls this command, LookingGrass calls `handler`, passes it the argument sent by the page, and hands the return value of `handler` back to the page:

```ts
import { pluginError } from '@ffcafe/mojito-plugin-sdk/errors'

await context.views.onCommand('add-note', async (value) => {
  if (typeof value !== 'string' || value.trim() === '') {
    throw pluginError('invalid_argument', 'A note can\'t be empty')
  }
  addNote(value.trim())
  await context.views.flush() // When the command returns, the page has already received the new list
  return notes.length
})
```

A few things in this code are worth explaining:

- **Check the argument.** The argument comes from the page, its type is `Value`, and it can have any structure. Before using it, the background should check that it has the expected type and value.
- **`flush()` sends immediately.** As mentioned earlier, a value published by `set` can wait up to 200 milliseconds before it is sent. `await context.views.flush()` sends all the values that haven't been sent yet right away, and waits until LookingGrass has processed them. If you call it before the command returns, the page has already received the new list when it receives the command's return value.
- **The return value is handed to the page.** Here it returns the number of notes. If the command doesn't need to return anything, return `null`.

The page calls the command with `view.command(name, value)`. It returns a Promise that completes with the command's return value:

```ts
import { PluginError } from '@ffcafe/mojito-plugin-sdk'

const form = document.querySelector('form')!
const input = form.querySelector('input')!
const status = document.querySelector('output')!

form.addEventListener('submit', async (event) => {
  event.preventDefault()
  try {
    const count = await view.command('add-note', input.value)
    input.value = ''
    status.textContent = `${count} notes in total`
  } catch (error) {
    status.textContent = error instanceof PluginError ? error.message : 'Failed to add the note'
  }
})
```

When the user submits the form, the page hands the entered text to the background. The background adds the note to the list, publishes the new list, and returns the number of notes. The page receives the new list through the subscription, and gets the count from the return value of `command`.

Note that the page doesn't add the new note to the list itself. The new list is published by the background. This way the list always exists in only one place, the background, and other pages and overlays open at the same time see the same content.

### When a command fails

If `handler` throws an error, `view.command` in the page also fails and throws a `PluginError`:

- If `handler` throws a `PluginError`, such as the one created above with `pluginError('invalid_argument', ...)`, the page receives the same error code and message.
- If `handler` throws any other error, such as a plain `Error`, the page only receives the error code `internal` and can't see the original error message.

So if you want the page to show the reason for a failure to the user, create the error in the background with `pluginError`. The following cases also make `command` fail:

| Case | Error code |
| --- | --- |
| The background hasn't registered this command | `not_found` |
| The command was unregistered while it was running | `unavailable` |

When a command fails, the page has to handle it itself, for example by showing the error to the user as in the example above.

### Rules for registering commands

- A command name can only be registered once. If you register it again, `onCommand` fails with the error code `invalid_argument`. If you need to swap in a different `handler`, call the cancel function you got earlier first.
- Command names and channel names don't affect each other, and the same name can be both a channel and a command.
- Neither command names nor channel names can be empty or contain control characters.
- The second parameter of `handler` is the identity of the page that called the command, which is the `view.identity` described below. If several pages call the same command, the background can use it to tell them apart, for example to save settings for each overlay separately. See [Overlays](./overlays.md) for details.

## `connectView()`

All communication in a page starts with `connectView()`. Here is what you need to know about it:

- Calling `connectView()` several times in the same page gives you the same object. So you can call it separately in different modules of the page, and you don't need to save and pass it around yourself.
- If it can't connect to LookingGrass within 10 seconds, it fails with the error code `timeout`. Only pages loaded by LookingGrass can connect successfully, and opening the HTML file directly in a browser causes this.
- When the page is destroyed, the connection closes automatically, and all subscriptions in the page end with it.

If the connection fails, the page can't get any data, so it is best to tell the user:

```ts
try {
  const view = await connectView()
  // …
} catch (error) {
  document.body.textContent = 'Cannot connect to the plugin\'s background.'
}
```

### Reading the current value once

If a page only needs to read the current value of a channel once and doesn't need later changes, it can use `view.snapshot(channel)`:

```ts
const notes = await view.snapshot('notes')
```

If the background has never published this channel, `snapshot` returns `null`. Note that if the value the background published is itself `null`, the page can't tell the two cases apart. When you need to show something that follows state updates, use `subscribe`.

### The identity of a page

`view.identity` describes the identity of the current page:

| Property | Content |
| --- | --- |
| `kind` | The type of the page: `feature` for a feature page, `overlay` for an overlay. |
| `definitionId` | The `id` used when the page was registered. |
| `placement` | Where a feature page is shown: `sidebar`, `home`, or `settings`. `null` for an overlay. |
| `instanceId` | The ID of the overlay instance, see [Overlays](./overlays.md). `null` for a feature page. |
| `viewId` | The ID of this particular load of the page. Every time the page is reloaded, it gets a new `viewId`. |

### Events LookingGrass sends to pages

`view.on(name, listener)` receives events that LookingGrass sends to the page, and returns a function that stops receiving when you call it. Currently there is only one event, `navigate-to-preference-item`, and it is only sent to settings pages: when the user picks one of a plugin's settings in LookingGrass's settings search, LookingGrass opens the plugin's settings page and sends this event. For usage, see [Settings search](./settings-search.md).

A page may receive an event before it has registered a listener. In that case the SDK keeps the most recent event of each kind and hands it to the first listener registered, so you don't miss it.

## Which values can be passed

The values of channels, and the arguments and return values of commands, must be one of the following types, or arrays and plain objects made of them:

- `null`, booleans, and strings;
- finite numbers, which means no `NaN` or `Infinity`;
- `bigint`;
- `Uint8Array`, which is binary data.

`undefined`, `Date`, `Map`, `Set`, class instances, and functions can't be passed. Properties of objects whose value is `undefined` don't work either. Remove the property, or use `null` instead. Represent time as a number of milliseconds, such as the return value of `Date.now()`. When you use TypeScript, the editor usually points out these errors directly.

There is also a limit on the size of the data passed at one time. See `transport.messageBytes` in `context.limits` for the limit, which is currently 4 MiB.

### Passing binary data such as icons

Binary data can be passed directly as a `Uint8Array`. Take game icons as an example: the background reads the icon in a command and returns it to the page (reading icons needs the `data.read` permission):

```ts
await context.views.onCommand('icon', async (value) => {
  if (typeof value !== 'number') throw pluginError('invalid_argument', 'The icon ID must be a number')
  const icon = await context.data.icon(value)
  return icon ? { ...icon } : null
})
```

In the object that `data.icon` returns, `data` is the bytes of a PNG image and `mime` is `image/png`. After the page receives it, it creates a Blob URL from it and hands it to an `<img>` to display:

```ts
async function showIcon(img: HTMLImageElement, id: number) {
  const icon = (await view.command('icon', id)) as { mime: string; data: Uint8Array<ArrayBuffer> } | null
  if (!icon) return
  const url = URL.createObjectURL(new Blob([icon.data], { type: icon.mime }))
  img.addEventListener('load', () => URL.revokeObjectURL(url), { once: true })
  img.src = url
}
```

Once the image has loaded, the Blob URL can be released, and the image keeps being displayed. If you need to keep the Blob URL, for example to cache it and use it in several places, call `URL.revokeObjectURL` to release it when you no longer need it.

Binary data like icons is usually large, so fetch it through a command when the page needs it, and don't put it in a channel that is published often. Otherwise this data is sent again every time the state changes.

### When LookingGrass rejects a published value

If a value published with `views.set` can't be passed, for example because it contains `NaN` or exceeds the size limit, LookingGrass rejects it. Since `set` doesn't wait for the result of sending, this error isn't thrown when `set` is called. The SDK handles it like this:

- It writes a warning to the plugin log with the content `View update rejected` and the name of the channel;
- It throws the error on the next call to `set` or `flush`;
- LookingGrass keeps using the value this channel accepted before, and the page keeps seeing that earlier value.

So if you see this warning in the plugin log, check what value the corresponding channel is publishing.

## Common mistakes

- **Keeping state in the page.** A page can be destroyed at any time. Keep state in the background and let the page subscribe to it.
- **Modifying an object already handed to `set`.** Create a new object or array every time you update the state.
- **Using a channel to pass events.** A channel only guarantees that the page sees the latest value, and intermediate values may be merged away.
- **Modifying the displayed data in the page itself.** After a page calls a command, wait for the background to publish the new state. Don't modify it in the page yourself, so that the page and the background don't get out of sync.
- **Throwing a plain `Error` in a command.** The page only receives `internal`. Use `pluginError` to create an error with an error code and a message.

## Summary

- The background publishes the latest value of a state with `views.set`, and the page subscribes to it with `subscribe`. The first batch of a subscription is the current value.
- `set` sends at most once every 200 milliseconds, and only sends the latest value. Don't modify a value after handing it to `set`. When you need to send immediately, call `flush()`.
- The background registers commands with `views.onCommand`, and the page calls them with `command` and gets the return value. Check arguments in the background, and report errors with `pluginError`.
- Passed values can contain `bigint` and `Uint8Array`, but can't contain values such as `undefined` or `Date`.
