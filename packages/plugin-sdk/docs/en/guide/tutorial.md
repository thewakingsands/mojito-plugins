# Tutorial: Combat timer

In this tutorial, we'll start from an empty directory and write a complete plugin: a combat timer. When the player enters combat, it starts counting; when the fight ends, it stops and shows how long the fight lasted. The timer is shown in a page in LookingGrass's sidebar, and can also be shown as an overlay on top of the game. Users can also adjust its behavior on the plugin's settings page.

While building this plugin, you'll use several of the most common features of plugin development:

- Following session changes and subscribing to the player's game state;
- Timing with the game's clock;
- Publishing the background's state to pages and overlays;
- Saving settings with `context.config`;
- Building the plugin with Vite and debugging it with the development server.

Each step shows the code to change and explains why it is written that way. The final complete code is in [Complete code](#complete-code) at the end of this page.

::: tip Before you start
Please complete the [Quick start](./quick-start.md) first. This tutorial reuses the methods it covers for opening the developer tools and for registering and starting a plugin.

You also need to install [Node.js](https://nodejs.org/). The tool that packages plugins requires Node.js 24 or later, so we suggest installing that right away. Verifying the timing feature requires entering combat, so in later steps you'll also need to start the game.
:::

## Step 1: Create the project

We'll write the plugin in TypeScript and use Vite to build the background and the pages together into the `dist` directory. When we're done, the project looks like this:

```text
combat-timer/
├─ package.json
├─ plugin.json
├─ tsconfig.json
├─ vite.config.ts
├─ main.html          sidebar page
├─ overlay.html       overlay
├─ settings.html      settings page
└─ src/
   ├─ shared.ts       types shared by the background and the pages
   ├─ worker.ts       background
   ├─ timer.ts        script shared by the sidebar page and the overlay
   └─ settings.ts     script of the settings page
```

In this step we only create the project itself. The pages are added one by one in later steps.

### Install dependencies

Create a new directory, such as `D:\combat-timer`, open a terminal in it, and run:

```sh
npm init -y
npm pkg set type=module
npm install --save-dev vite typescript @ffcafe/mojito-plugin-sdk
npm pkg set scripts.dev=vite "scripts.build=vite build" "scripts.typecheck=tsc --noEmit"
```

`@ffcafe/mojito-plugin-sdk` is LookingGrass's plugin SDK. It provides the definitions of types such as `PluginContext`, and the `connectView()` used in pages. Merely importing the SDK doesn't start a plugin or connect to LookingGrass: the `context` the background uses is passed in by LookingGrass when it starts the plugin.

The last command adds three scripts: `npm run dev` starts the development server, `npm run build` builds the plugin, and `npm run typecheck` checks types.

### `plugin.json`

Create the manifest in the project's root directory:

```json
{
  "schemaVersion": 1,
  "id": "example.combat-timer",
  "name": "Combat timer",
  "version": "0.1.0",
  "apiVersion": "^1.0.0",
  "category": "feature",
  "entry": { "kind": "worker", "path": "entry.mjs" },
  "capabilities": ["session.read", "game.read", "ui.register"],
  "networkOrigins": []
}
```

Compared with the manifest in the Quick start, a few things deserve attention:

- `entry.path` must be the **built** file name `entry.mjs`. We'll register the `dist` directory with LookingGrass, and LookingGrass reads the built files in it, while the source `src/worker.ts` doesn't appear in `dist`.
- `capabilities` declares all the permissions this plugin needs: reading the session requires `session.read`, reading the player's combat state requires `game.read`, and registering pages and overlays requires `ui.register`. They are all ordinary permissions, which are granted together when the user installs the plugin. `context.config`, which is used to save settings, needs no permission.
- `category` is still `"feature"`. The plugin adds an overlay later, but people install it mainly for the timer in the sidebar. `category` follows the main use; see [Category](../reference/manifest.md#category).

### `tsconfig.json`

```json
{
  "compilerOptions": {
    "target": "es2022",
    "module": "esnext",
    "moduleResolution": "bundler",
    "lib": ["es2022", "dom"],
    "strict": true,
    "noEmit": true,
    "skipLibCheck": true
  },
  "include": ["src"]
}
```

The build is done by Vite, and TypeScript only checks types, so `noEmit` is set here. Only with `moduleResolution` set to `bundler` can TypeScript find subpaths such as `@ffcafe/mojito-plugin-sdk/view`. `vite.config.ts` is read by Vite itself and doesn't need to be included in the checked files.

### `vite.config.ts`

```ts
import { copyFile } from 'node:fs/promises'
import { defineConfig } from 'vite'

const hmr = false

export default defineConfig(({ command }) => ({
  // The build output uses relative paths; the development server's path matches the mount path entered when registering a development source
  base: command === 'serve' ? '/combat-timer/' : './',
  // LookingGrass replaces this placeholder with the page's nonce so that scripts on the development server can run
  html: { cspNonce: '__MOJITO_DEV_NONCE__' },
  server: {
    host: '127.0.0.1',
    port: 5173,
    strictPort: true,
    hmr,
    ws: hmr ? { host: '127.0.0.1', protocol: 'ws', clientPort: 5173 } : false,
  },
  build: {
    rolldownOptions: {
      // Keep the background's activate export
      preserveEntrySignatures: 'strict',
      input: {
        entry: 'src/worker.ts',
      },
      output: { entryFileNames: (chunk) => (chunk.name === 'entry' ? 'entry.mjs' : 'assets/[name]-[hash].js') },
    },
  },
  plugins: [
    {
      name: 'mojito-dev-pages',
      apply: 'serve',
      // When HMR isn't used, remove the HMR client that Vite adds automatically
      transformIndexHtml: {
        order: 'post',
        handler: (html) => (hmr ? html : html.replace(/<script\b[^>]*\/@vite\/client"[^>]*><\/script>/g, '')),
      },
    },
    {
      name: 'mojito-manifest',
      apply: 'build',
      // Copy the manifest into the build output
      closeBundle: () => copyFile('plugin.json', 'dist/plugin.json'),
    },
  ],
}))
```

The parts of this configuration related to the build are:

- `input` lists the files to build. For now there's only the background `src/worker.ts`; when we add pages later, we'll add the corresponding HTML files here.
- `entryFileNames` names the background's build output `entry.mjs`, matching `entry.path` in the manifest; all other scripts go into the `assets` directory.
- `preserveEntrySignatures: 'strict'` makes the build output keep the `activate` export. When Vite builds a web page, it doesn't keep the entry file's exports by default; without this option, `entry.mjs` would have no `activate`, and the plugin couldn't start.
- `mojito-manifest` copies `plugin.json` into `dist` after the build finishes. That way, the `dist` directory itself is a complete plugin.

`base`, `html.cspNonce`, `server` and `mojito-dev-pages` are all for the development server, and we'll use them in [Step 8](#step-8-use-the-development-server).

## Step 2: Follow the session

The timer needs to know whether the player is in combat, which is part of the game's state. However, game state exists only while LookingGrass is connected to the game or is playing a replay. The connection between LookingGrass and a data source is called the **session**. When there's no connection, the session's state is `idle`; when connected to the game it is `live`; when playing a replay it is `replay`.

So before reading game state, the plugin needs to know the current session. Let's first write a background that only subscribes to the session. Create `src/worker.ts`:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  const session = context.session.subscribe((batch) => {
    for (const snapshot of batch.items) {
      context.log.info('Session changed', { state: snapshot.state, sessionId: snapshot.sessionId })
    }
  })
  await session.ready
}
```

This is basically the same as the plugin in the Quick start, only in TypeScript. The `PluginContext` type tells your editor which services `context` has, and the type of `snapshot` is inferred automatically, so you can look at each of its fields right in the editor.

Build the plugin:

```sh
npm run build
```

After the build finishes, the `dist` directory contains `entry.mjs` and `plugin.json`. On the "插件" (Plugins) page of the developer tools, register a source, set "plugin.json 的绝对路径" (Absolute path of plugin.json) to `D:\combat-timer\dist\plugin.json`, and start the plugin. Click "查看日志" (View logs) and you'll see an entry with the state `idle`.

After that, every time you change the code, you need to run `npm run build` again, and then click "停止" (Stop) and then "启动" (Start) in the development plugin's details. LookingGrass re-reads the `dist` directory every time it starts the plugin. [Step 8](#step-8-use-the-development-server) explains how to use the development server to skip the build step.

## Step 3: Read the combat state

Whether the player is in combat is represented by the `inCombat` field in the `player` topic. You might think that subscribing to it directly in `activate` is enough. But doing so has two problems:

- If LookingGrass isn't connected to the game yet, the subscription fails with the error code `unavailable`. `await subscription.ready` throws this error, and the plugin fails to start.
- When the session ends or changes, for example the game was restarted, the character was changed, or a replay's clock was reset, LookingGrass ends the game state subscriptions it established earlier. The subscriptions are not restored automatically.

So the right approach is to subscribe separately for each session: subscribe when a session starts, cancel the old subscription when the session changes, and subscribe again for the new session. For a detailed explanation of this approach, see [Reading the session and game state](./game-state.md). Change `src/worker.ts` to the following:

```ts
import type { Field, PluginContext, Subscription } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  function onInCombat(field: Field<boolean> | undefined) {
    if (field?.state === 'ok') context.log.info(field.value ? 'In combat' : 'Not in combat')
    else context.log.info('Combat state unknown')
  }

  // The identifier of the current session, and the player subscription established for this session
  let sessionKey: string | null = null
  let player: Subscription | null = null

  function watchPlayer() {
    const subscription = context.game.subscribe(
      'player',
      (batch) => {
        for (const sample of batch.items) onInCombat(sample.value.inCombat)
      },
      { fields: ['inCombat'] },
    )
    player = subscription
    let established = false
    subscription.ready.then(
      () => {
        established = true
      },
      () => {},
    )
    void subscription.closed.then(() => {
      // The plugin is stopping, or the subscription was replaced by the session handling code, so there is nothing to do
      if (context.signal.aborted || player !== subscription) return
      player = null
      onInCombat(undefined)
      // The session didn't change but the subscription ended: subscribe again
      if (established) watchPlayer()
    })
  }

  const session = context.session.subscribe((batch) => {
    for (const snapshot of batch.items) {
      const key =
        snapshot.state === 'idle'
          ? null
          : `${snapshot.sessionId}/${snapshot.characterGeneration}/${snapshot.clock.generation}`
      if (key === sessionKey) continue
      sessionKey = key
      const previous = player
      player = null
      previous?.dispose()
      onInCombat(undefined)
      if (key !== null) watchPlayer()
    }
  })
  await session.ready
}
```

Let's read this code from the bottom up.

**Detecting a session change.** Three values in the session data change when "earlier data is no longer valid": `sessionId` changes when LookingGrass connects to a new data source, `characterGeneration` changes when the character changes, and `clock.generation` changes when a replay's clock is reset. We join them into a `key`, and whenever the `key` changes, we need to subscribe again. When other information in the session changes, the session subscription also delivers new data, but the `key` stays the same and we simply skip it. When there is no connection, the `key` is `null` and we don't establish a subscription.

**Subscribing to `player`.** `watchPlayer` subscribes to the `player` topic, and uses `fields` to ask for just the `inCombat` field. Every item the callback receives is a `Sample`: the data itself is in `sample.value`, and where the data came from is in `sample.meta`. There is no `await subscription.ready` here, because we don't want one failed subscription to make the whole `activate` fail.

**Handling the end of a subscription.** No matter why a subscription ends, including our own call to `dispose()`, `closed` completes. So the callback first compares `player !== subscription` to determine whether this subscription has already been replaced. In a few cases, LookingGrass also ends a subscription without the session changing, for example when the module that parses packets restarts. Then we subscribe once more. But we do this only if the subscription was established successfully at some point (`established` is `true`); otherwise, if the subscription failed immediately every time, the code would retry forever.

**Handling unknown values.** The type of `inCombat` is `Field<boolean>`. Its `value` can be trusted only when its `state` is `ok`; it can also be `unknown` or `unavailable`, for example right after LookingGrass connects to the game and hasn't received the relevant packets yet. Don't treat an unknown value as `false`: if the player is actually in combat, showing unknown as "Not in combat" is wrong information. When the session changes or a subscription ends, we also call `onInCombat(undefined)` to treat the state as unknown.

Build and restart the plugin, then start the game, and "Combat state unknown" appears in the log. Attack an enemy and "In combat" appears; after you leave combat, "Not in combat" appears. Until LookingGrass receives the relevant data, the combat state stays unknown.

## Step 4: Time with the game clock

Now we know when the player enters and leaves combat, and next we need to calculate how long the fight has lasted.

You might want to time with `Date.now()`, but plugins don't only run while connected to the game. When playing a replay, time comes from the clock in the recording: a replay can be paused, sped up or slowed down, none of which has anything to do with the computer's system time. So use `context.clock`:

- `context.clock.now()` returns the current game time in milliseconds. When connected to the game, it comes from LookingGrass's clock; when playing a replay, it comes from the recording and pauses, speeds up or slows down along with the replay. When the clock is unavailable, it returns `null`.
- `context.clock.state()` also returns the clock's generation, `generation`. If the time in a recording jumps back by a large amount, LookingGrass resets the clock, the generation changes with it, and all previously recorded times become invalid. See [Sessions, characters and clock](./sessions.md#the-clock) for details.

### Define the state

The background needs to publish the timing result to the pages. Both the pages and the background need to know the shape of this data, so we put its type in a shared file. Create `src/shared.ts`:

```ts
/** The state the background publishes to pages through the timer channel */
export type TimerState =
  | { status: 'unknown' }
  | { status: 'idle'; lastMs: number | null }
  | { status: 'combat'; elapsedMs: number }
```

The timer has three states: not knowing whether the player is in combat (`unknown`), not in combat (`idle`) and in combat (`combat`). When not in combat, `lastMs` is the duration of the previous fight; when in combat, `elapsedMs` is the time that has elapsed. By making unknown a state of its own, the page can honestly show "Unknown".

### Record the start time

In `src/worker.ts`, replace the `onInCombat` from Step 3 with the following code:

```ts
import type { Field, PluginContext, Subscription } from '@ffcafe/mojito-plugin-sdk'
import type { TimerState } from './shared'

export async function activate(context: PluginContext) {
  // The game time when this fight started, and the clock's generation at that moment; null when not in combat
  let combat: { startedAt: number; generation: number } | null = null
  // The duration of the previous fight
  let lastMs: number | null = null
  let state: TimerState = { status: 'unknown' }

  function publish(next: TimerState) {
    state = next
    context.views.set('timer', next)
  }

  /** How long this fight has lasted; returns null when the clock is unavailable or has been reset */
  function elapsed(): number | null {
    if (!combat) return null
    const clock = context.clock.state()
    if (clock.now === null || clock.generation !== combat.generation) return null
    return Math.max(0, clock.now - combat.startedAt)
  }

  function onInCombat(field: Field<boolean> | undefined) {
    if (field?.state !== 'ok') {
      // We don't know whether the player is in combat, so we can't keep timing
      combat = null
      publish({ status: 'unknown' })
    } else if (field.value) {
      if (combat) return
      const clock = context.clock.state()
      if (clock.now === null) {
        publish({ status: 'unknown' })
        return
      }
      combat = { startedAt: clock.now, generation: clock.generation }
      publish({ status: 'combat', elapsedMs: 0 })
    } else {
      if (combat) {
        const ms = elapsed()
        combat = null
        if (ms === null) {
          publish({ status: 'unknown' })
          return
        }
        lastMs = ms
      }
      publish({ status: 'idle', lastMs })
    }
  }

  publish(state)

  // sessionKey, player, watchPlayer and the session subscription from Step 3 stay unchanged
  // …
}
```

`onInCombat` now updates the timing according to changes in `inCombat`:

- The first time `inCombat` becomes `true`, it records the current game time and the clock's generation. If `true` is received again afterwards, it's still the same fight, and there's nothing to do.
- When `inCombat` becomes `false`, it calculates the duration of this fight and saves it as `lastMs`.
- When `inCombat` is unknown, it abandons the current timing.

When calculating the duration, `elapsed` first confirms that the clock's generation hasn't changed. If a replay's clock was reset during the fight, the previously recorded start time no longer means anything, so we change the state to unknown to avoid showing a wrong duration.

`publish` uses `context.views.set` to publish the latest state to the `timer` channel. A channel is a name the background and pages use to exchange data, and the page will subscribe to it in the next step. At the very start of `activate`, we publish an initial state once, so that when a page opens, it can always read a value.

::: tip When the plugin starts during combat
If the player is already in combat when the plugin starts, the plugin can't know when the fight began. This timer starts counting from the moment the plugin learns that the player is in combat.
:::

### Update on a timer

While a fight is in progress, the elapsed time needs to be updated continuously. After the session subscription, add a timer:

```ts
  await session.ready

  // During combat, update the elapsed time every 250 milliseconds according to the game clock
  const timer = setInterval(() => {
    if (!combat) return
    const ms = elapsed()
    if (ms === null) {
      combat = null
      publish({ status: 'unknown' })
    } else {
      publish({ status: 'combat', elapsedMs: ms })
    }
  }, 250)
  context.signal.addEventListener('abort', () => clearInterval(timer))
```

Here an ordinary `setInterval` decides **when** to update, and `context.clock` calculates **how much time has passed**. Even if the timer doesn't fire precisely, or the replay is paused, the calculated duration always follows the game clock. The interval is 250 milliseconds so that the seconds shown on the page don't skip a second.

You don't need to worry about calling `views.set` too often: the SDK sends to LookingGrass at most once every 200 milliseconds, and if the same channel changed several times in that period, only the last value is sent. Each time we publish a complete new object, so whichever one the page receives, it can display the correct result.

When the plugin stops, `context.signal` aborts, and we clear the timer then.

Build and restart the plugin. There's no page yet, so you can't see the timing result for now. We'll add the page in the next step.

## Step 5: A page that shows the timer

A page is an ordinary HTML file in the plugin package. A page can't use `context`; it connects to its own background through `connectView()` and subscribes to the channels the background publishes.

### Write the page

Create `main.html` in the project's root directory:

```html
<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <link rel="stylesheet" href="/host/mojito-base.css" vite-ignore>
  <style>
    #time {
      display: block;
      font: 600 48px/1.2 var(--mojito-font-mono);
      font-variant-numeric: tabular-nums;
    }
  </style>
</head>
<body>
  <h1>Combat timer</h1>
  <p id="status" class="mojito-secondary">Connecting…</p>
  <output id="time">--:--</output>
  <script type="module" src="./src/timer.ts" nonce="__MOJITO_DEV_NONCE__"></script>
</body>
</html>
```

- `/host/mojito-base.css` is the base stylesheet provided by LookingGrass. Once you include it, the page's background, text, headings and other elements match LookingGrass's interface and follow its light or dark theme. `vite-ignore` makes Vite keep this address as it is, without adding the mount path to it on the development server.
- `--mojito-font-mono` is one of the style variables LookingGrass provides, and it points to the monospace font bundled with LookingGrass. `font-variant-numeric: tabular-nums` makes every digit the same width, so the digits don't wobble from side to side while timing.
- The `nonce` on `<script>` is for the development server; just keep it when building.

Then create the page's script `src/timer.ts`:

```ts
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'
import type { TimerState } from './shared'

const status = document.querySelector('#status')!
const time = document.querySelector('#time')!

/** Show milliseconds as "minutes:seconds", for example 125000 is shown as 2:05 */
function format(ms: number): string {
  const seconds = Math.floor(ms / 1000)
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`
}

function render(state: TimerState) {
  if (state.status === 'combat') {
    status.textContent = 'In combat'
    time.textContent = format(state.elapsedMs)
  } else if (state.status === 'idle') {
    status.textContent = state.lastMs === null ? 'Not in combat' : 'Last fight'
    time.textContent = format(state.lastMs ?? 0)
  } else {
    status.textContent = 'Unknown'
    time.textContent = '--:--'
  }
}

const view = await connectView()
view.subscribe('timer', (batch) => {
  for (const item of batch.items) render(item as TimerState)
})
```

`connectView()` connects to the background of the plugin this page belongs to, and `view.subscribe('timer', …)` subscribes to the channel the background published in Step 4. When the subscription is established, if the background has already published this channel, the page first receives the current value, and then receives a new value on each change.

The values the page receives have the type `Value`, and the SDK can't know their exact shape, so `as TimerState` here tells TypeScript the type. We defined this type in `src/shared.ts`, and the background and the page use the same definition.

The page is responsible only for displaying; the timing is done entirely by the background. There are two reasons for this split: a page can't use `context`, so it can't read the game clock; and when the user leaves the page, it is destroyed and loaded again when they come back, so none of the page's variables are kept.

### Register the page

In `src/worker.ts`, register this page at the end of `activate`:

```ts
  await context.ui.registerFeature({ id: 'main', name: 'Combat timer', entry: 'main.html' })
```

`registerFeature` adds the page to LookingGrass's sidebar by default. `entry` is the page's path in the plugin package. Registering requires the `ui.register` permission, which we declared in Step 1.

Finally, add the page to `input` in `vite.config.ts`:

```ts
      input: {
        entry: 'src/worker.ts',
        main: 'main.html',
      },
```

### Preview the page

Build and restart the plugin. "Combat timer" appears in the "视图" (Views) section of the development plugin's details. Click "预览" (Preview) to open this page in a separate window. Start the game and enter combat, and the time on the page starts increasing.

A development instance's pages appear only in the developer tools, not in the sidebar. The page appears in the sidebar only after the plugin is installed normally. If the page doesn't show up, click "打开 DevTools" (Open DevTools) while the preview window is open and look for errors in the console.

## Step 6: Add an overlay

When fighting in a dungeon, users usually want to see the timer right on the game screen without switching windows. An overlay is a separate window shown on top of the game.

The overlay's page, like the sidebar page, reads data with `connectView()`, so we can reuse `src/timer.ts` directly and only need to write a new HTML file for it. Create `overlay.html`:

```html
<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <style>
    body {
      margin: 0;
      padding: 8px 12px;
      color: #fff;
      font-family: var(--mojito-font-sans);
      text-shadow: 0 1px 3px rgb(0 0 0 / 80%);
    }
    #status {
      margin: 0;
      font-size: var(--mojito-text-xs);
    }
    #time {
      display: block;
      font: 600 40px/1.2 var(--mojito-font-mono);
      font-variant-numeric: tabular-nums;
    }
  </style>
</head>
<body>
  <p id="status">Connecting…</p>
  <output id="time">--:--</output>
  <script type="module" src="./src/timer.ts" nonce="__MOJITO_DEV_NONCE__"></script>
</body>
</html>
```

This page deliberately doesn't include `/host/mojito-base.css`. The base stylesheet sets a background color and padding for the page, while an overlay usually needs a transparent background so the player can see the game through it. The `--mojito-*` variables don't require including any file; LookingGrass adds them to every plugin page and overlay automatically, so you can still use them here.

The text color is an exception. Behind an overlay is the game screen, so the text uses a fixed white with a shadow, which keeps it readable in all kinds of scenes. It doesn't follow LookingGrass's light or dark theme.

Next, register the overlay in `src/worker.ts`. Put it after the code that registers the sidebar page:

```ts
  await context.ui.registerOverlay({
    id: 'timer',
    name: 'Combat timer',
    entry: 'overlay.html',
    defaultSize: { width: 240, height: 120 },
  })
```

The parameters of `registerOverlay` are similar to those of `registerFeature`, but you also need to provide the overlay's default size. Both width and height must be integers between 64 and 8192. Also, feature pages and overlays share the same set of IDs, so the overlay's `id` can't be the same as the sidebar page's `main`.

Then add it to `input` in `vite.config.ts`:

```ts
      input: {
        entry: 'src/worker.ts',
        main: 'main.html',
        overlay: 'overlay.html',
      },
```

Build and restart the plugin. The "视图" section now has an additional "Combat timer" of type "悬浮窗" (Overlay), which you can open the same way with "预览".

When a user installs a plugin for the first time, after the plugin starts, LookingGrass automatically adds one instance for each kind of overlay the plugin has registered. Newly added instances have a transparent background by default. Users can add more instances on LookingGrass's "悬浮窗" (Overlays) page and set options such as whether to show it and whether to lock it for each instance separately.

## Step 7: Add a settings page

Finally, let's add one setting to the timer: whether to keep the previous fight's duration after the fight ends. Some users want to still see how long a fight took after it ends, while others want the timer to go back to zero.

A page can't read or write settings directly. Settings are read and saved by the background through `context.config`. When a page needs to change a setting, it sends the background a **command**, and the background saves it and then publishes the new settings.

### Read and save settings in the background

First add the settings type to `src/shared.ts`:

```ts
/** The plugin's settings, stored in the config's options */
export type Options = { keepLast: boolean }
```

Then change `src/worker.ts`. At the start of `activate`, read the saved settings:

```ts
import type { Field, PluginContext, Subscription, Value } from '@ffcafe/mojito-plugin-sdk'
import type { Options, TimerState } from './shared'

const defaultOptions: Options = { keepLast: true }

function isOptions(value: Value): value is Options {
  return typeof value === 'object' && value !== null && 'keepLast' in value && typeof value.keepLast === 'boolean'
}

export async function activate(context: PluginContext) {
  // Read the saved settings; when nothing has been saved yet, get returns null
  const saved = await context.config.get('options')
  let options = isOptions(saved) ? saved : defaultOptions
  context.views.set('options', options)

  // …
}
```

`context.config` stores JSON data by key. LookingGrass stores configuration separately for each plugin, and it is kept after the plugin restarts or is updated. When reading a key that hasn't been saved yet, `get` returns `null`, and we use the default settings.

The data that is read may also have been saved by an older version of the plugin, with a different shape from the current one. So we check its shape with `isOptions` and also use the default settings if it doesn't match. After reading, we publish the settings to the `options` channel, which the settings page subscribes to.

Next, make the "not in combat" state follow this setting. Add a `publishIdle` function and have `onInCombat` use it:

```ts
  function publishIdle() {
    publish({ status: 'idle', lastMs: options.keepLast ? lastMs : null })
  }
```

```ts
    } else {
      if (combat) {
        // …
        lastMs = ms
      }
      publishIdle()
    }
```

Finally, before registering the pages, register a command that changes the settings:

```ts
  await context.views.onCommand('setOptions', async (value) => {
    if (!isOptions(value)) throw new Error('Invalid settings format')
    options = { keepLast: value.keepLast }
    await context.config.set('options', options)
    context.views.set('options', options)
    if (state.status === 'idle') publishIdle()
    await context.views.flush()
    return null
  })
```

When a page calls the `setOptions` command, this handler:

1. Checks the value the page sent. If the shape is wrong, it throws an error, and the call in the page fails as well.
2. Saves the new settings with `context.config.set`.
3. Publishes the new settings and, when not in combat, immediately updates the timer according to the new settings.
4. Calls `context.views.flush()` and waits for these new values to be sent out. That way, by the time the command returns, the page has already received the new state.

### Write the settings page

Create `settings.html`:

```html
<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <link rel="stylesheet" href="/host/mojito-base.css" vite-ignore>
</head>
<body>
  <form class="mojito-panel">
    <div class="mojito-field">
      <div>
        <label for="keep-last">Keep the duration after a fight ends</label>
        <small>When turned off, the timer resets to zero when a fight ends.</small>
      </div>
      <input id="keep-last" type="checkbox" role="switch" disabled>
    </div>
  </form>
  <script type="module" src="./src/settings.ts" nonce="__MOJITO_DEV_NONCE__"></script>
</body>
</html>
```

This uses class names provided by the base stylesheet: `.mojito-panel` is a container with a border and rounded corners, and `.mojito-field` is one row of settings, with the label and description on the left and the control on the right. `role="switch"` makes the checkbox display as a switch, which suits settings that take effect immediately after being changed. The switch is disabled at first, and is enabled once the current settings have been read.

Then create `src/settings.ts`:

```ts
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'
import type { Options } from './shared'

const keepLast = document.querySelector<HTMLInputElement>('#keep-last')!

const view = await connectView()
const subscription = view.subscribe('options', (batch) => {
  for (const item of batch.items) keepLast.checked = (item as Options).keepLast
})
await subscription.ready
keepLast.disabled = false

keepLast.addEventListener('change', async () => {
  const options: Options = { keepLast: keepLast.checked }
  keepLast.disabled = true
  try {
    await view.command('setOptions', options)
  } catch {
    // Saving failed; restore the switch to its previous state
    keepLast.checked = !options.keepLast
  } finally {
    keepLast.disabled = false
  }
})
```

The settings page subscribes to `options` and uses the received value to set the switch's state. When the user toggles the switch, the page calls `view.command('setOptions', …)` and disables the switch until the command completes, so the user can't toggle it again while saving. If the command fails, the switch is restored to its previous state, staying consistent with the settings that were actually saved.

### Register the settings page

In `src/worker.ts`, after the code that registers the overlay, register the settings page:

```ts
  await context.ui.registerFeature({
    id: 'settings',
    name: 'Combat timer settings',
    entry: 'settings.html',
    placement: 'settings',
  })
```

`placement: 'settings'` means this is the plugin's settings page. After the plugin is installed normally, it appears in LookingGrass's settings. Each plugin can register only one settings page.

Then add it to `input` in `vite.config.ts`:

```ts
      input: {
        entry: 'src/worker.ts',
        main: 'main.html',
        overlay: 'overlay.html',
        settings: 'settings.html',
      },
```

Build and restart the plugin, preview the settings page in the "视图" section, and open the sidebar page at the same time. After a fight ends, turn off "Keep the duration after a fight ends", and the time on the sidebar page resets to zero immediately. After you stop and restart the plugin, the setting is still kept.

## Step 8: Use the development server

So far, every code change has required a rebuild. With Vite's development server, LookingGrass reads the background and pages directly from the development server, and no build is needed.

First start the development server:

```sh
npm run dev
```

Then, in the developer tools, stop the development plugin you registered earlier or click "移除来源" (Remove source) to remove it, and register a new source:

| Field | What to enter |
| --- | --- |
| 开发配置名称 (Development profile name) | For example `dev`. |
| 开发服务器来源（可选） (Development server origin, optional) | `http://127.0.0.1:5173`, matching `server` in `vite.config.ts`. |
| plugin.json 的绝对路径 (Absolute path of plugin.json) | The `plugin.json` in the project's root directory, which is `D:\combat-timer\plugin.json`. Don't enter the one in `dist`. |
| 挂载路径（可选） (Mount path, optional) | `/combat-timer/`, matching the development `base` in `vite.config.ts`. |
| Worker 入口（可选） (Worker entry, optional) | `src/worker.ts`, the background's source file. |

The relationship between these fields is: LookingGrass reads files from the "开发服务器来源" plus the "挂载路径", so the mount path must be the same as Vite's `base`. The background is instead loaded from the source the Worker entry points to, and Vite converts TypeScript to JavaScript when reading it.

Pages on the development server haven't been built, and Vite adds its own scripts to them. LookingGrass strictly limits which scripts can run in plugin pages, so `vite.config.ts` does two things: it uses `html.cspNonce` to give the scripts Vite adds the `__MOJITO_DEV_NONCE__` placeholder, which LookingGrass replaces with the page's nonce so that those scripts can run; and when HMR isn't used, it uses `mojito-dev-pages` to remove the HMR client that Vite adds automatically. We write the same `nonce` on the scripts in the HTML for this reason too.

When using the development server, after changing code:

- **Pages**: leave the page and come back, and the new code is loaded; overlays need to be closed and reopened.
- **Background**: click "停止" and then "启动" in the development plugin's details.

### Page hot reload

If you want pages to update automatically after you change them, you can enable Vite's HMR: change `hmr` in `vite.config.ts` to `true`, restart the development server, and tick "页面热更新（HMR）" (Page hot reload (HMR)) when registering the source.

Pages are loaded through LookingGrass's own protocol, and Vite can't find the development server from a page's address, so the configuration states the WebSocket connection's address and port explicitly with `ws`. When registering, the confirmation dialog shows the WebSocket address the page will connect to, which in this example is `ws://127.0.0.1:5173/combat-timer/`.

HMR updates only pages. After changing the background's code, you still need to stop and restart the plugin. For more details, see [Development and debugging](./debugging.md).

## Step 9: Package

When the plugin is finished, it needs to be packaged into an `.lgpkg` file before you can give it to users to install. Build before packaging:

```sh
npm run build
```

Then use LookingGrass's packaging tool to sign and package the `dist` directory. For the first release, you need to generate a private key first:

```sh
npx @ffcafe/mojito-package keygen
npx @ffcafe/mojito-package pack ./dist
```

The private key is used to prove that every update of the plugin comes from the same publisher, so be sure to back it up. Also, a plugin's ID can't be changed after publishing, so before publishing, replace `example.combat-timer` in `plugin.json` with your own ID.

For the full packaging steps, see [Packaging and signing](./packaging.md); for how to give the plugin to users to install, see [Publishing and updates](./publishing.md).

## Complete code

The full contents of `plugin.json`, `tsconfig.json`, `main.html`, `overlay.html`, `settings.html`, `src/timer.ts` and `src/settings.ts` have already been given in the earlier steps. Below are the final versions of the three files that were changed many times.

### `src/shared.ts`

```ts
/** The state the background publishes to pages through the timer channel */
export type TimerState =
  | { status: 'unknown' }
  | { status: 'idle'; lastMs: number | null }
  | { status: 'combat'; elapsedMs: number }

/** The plugin's settings, stored in the config's options */
export type Options = { keepLast: boolean }
```

### `src/worker.ts`

```ts
import type { Field, PluginContext, Subscription, Value } from '@ffcafe/mojito-plugin-sdk'
import type { Options, TimerState } from './shared'

const defaultOptions: Options = { keepLast: true }

function isOptions(value: Value): value is Options {
  return typeof value === 'object' && value !== null && 'keepLast' in value && typeof value.keepLast === 'boolean'
}

export async function activate(context: PluginContext) {
  // Read the saved settings; when nothing has been saved yet, get returns null
  const saved = await context.config.get('options')
  let options = isOptions(saved) ? saved : defaultOptions
  context.views.set('options', options)

  // The game time when this fight started, and the clock's generation at that moment; null when not in combat
  let combat: { startedAt: number; generation: number } | null = null
  // The duration of the previous fight
  let lastMs: number | null = null
  let state: TimerState = { status: 'unknown' }

  function publish(next: TimerState) {
    state = next
    context.views.set('timer', next)
  }

  function publishIdle() {
    publish({ status: 'idle', lastMs: options.keepLast ? lastMs : null })
  }

  /** How long this fight has lasted; returns null when the clock is unavailable or has been reset */
  function elapsed(): number | null {
    if (!combat) return null
    const clock = context.clock.state()
    if (clock.now === null || clock.generation !== combat.generation) return null
    return Math.max(0, clock.now - combat.startedAt)
  }

  function onInCombat(field: Field<boolean> | undefined) {
    if (field?.state !== 'ok') {
      // We don't know whether the player is in combat, so we can't keep timing
      combat = null
      publish({ status: 'unknown' })
    } else if (field.value) {
      if (combat) return
      const clock = context.clock.state()
      if (clock.now === null) {
        publish({ status: 'unknown' })
        return
      }
      combat = { startedAt: clock.now, generation: clock.generation }
      publish({ status: 'combat', elapsedMs: 0 })
    } else {
      if (combat) {
        const ms = elapsed()
        combat = null
        if (ms === null) {
          publish({ status: 'unknown' })
          return
        }
        lastMs = ms
      }
      publishIdle()
    }
  }

  publish(state)

  // The identifier of the current session, and the player subscription established for this session
  let sessionKey: string | null = null
  let player: Subscription | null = null

  function watchPlayer() {
    const subscription = context.game.subscribe(
      'player',
      (batch) => {
        for (const sample of batch.items) onInCombat(sample.value.inCombat)
      },
      { fields: ['inCombat'] },
    )
    player = subscription
    let established = false
    subscription.ready.then(
      () => {
        established = true
      },
      () => {},
    )
    void subscription.closed.then(() => {
      // The plugin is stopping, or the subscription was replaced by the session handling code, so there is nothing to do
      if (context.signal.aborted || player !== subscription) return
      player = null
      onInCombat(undefined)
      // The session didn't change but the subscription ended: subscribe again
      if (established) watchPlayer()
    })
  }

  const session = context.session.subscribe((batch) => {
    for (const snapshot of batch.items) {
      const key =
        snapshot.state === 'idle'
          ? null
          : `${snapshot.sessionId}/${snapshot.characterGeneration}/${snapshot.clock.generation}`
      if (key === sessionKey) continue
      sessionKey = key
      const previous = player
      player = null
      previous?.dispose()
      onInCombat(undefined)
      if (key !== null) watchPlayer()
    }
  })
  await session.ready

  // During combat, update the elapsed time every 250 milliseconds according to the game clock
  const timer = setInterval(() => {
    if (!combat) return
    const ms = elapsed()
    if (ms === null) {
      combat = null
      publish({ status: 'unknown' })
    } else {
      publish({ status: 'combat', elapsedMs: ms })
    }
  }, 250)
  context.signal.addEventListener('abort', () => clearInterval(timer))

  await context.views.onCommand('setOptions', async (value) => {
    if (!isOptions(value)) throw new Error('Invalid settings format')
    options = { keepLast: value.keepLast }
    await context.config.set('options', options)
    context.views.set('options', options)
    if (state.status === 'idle') publishIdle()
    await context.views.flush()
    return null
  })

  await context.ui.registerFeature({ id: 'main', name: 'Combat timer', entry: 'main.html' })
  await context.ui.registerOverlay({
    id: 'timer',
    name: 'Combat timer',
    entry: 'overlay.html',
    defaultSize: { width: 240, height: 120 },
  })
  await context.ui.registerFeature({
    id: 'settings',
    name: 'Combat timer settings',
    entry: 'settings.html',
    placement: 'settings',
  })
}
```

### `vite.config.ts`

```ts
import { copyFile } from 'node:fs/promises'
import { defineConfig } from 'vite'

const hmr = false

export default defineConfig(({ command }) => ({
  // The build output uses relative paths; the development server's path matches the mount path entered when registering a development source
  base: command === 'serve' ? '/combat-timer/' : './',
  // LookingGrass replaces this placeholder with the page's nonce so that scripts on the development server can run
  html: { cspNonce: '__MOJITO_DEV_NONCE__' },
  server: {
    host: '127.0.0.1',
    port: 5173,
    strictPort: true,
    hmr,
    ws: hmr ? { host: '127.0.0.1', protocol: 'ws', clientPort: 5173 } : false,
  },
  build: {
    rolldownOptions: {
      // Keep the background's activate export
      preserveEntrySignatures: 'strict',
      input: {
        entry: 'src/worker.ts',
        main: 'main.html',
        overlay: 'overlay.html',
        settings: 'settings.html',
      },
      output: { entryFileNames: (chunk) => (chunk.name === 'entry' ? 'entry.mjs' : 'assets/[name]-[hash].js') },
    },
  },
  plugins: [
    {
      name: 'mojito-dev-pages',
      apply: 'serve',
      // When HMR isn't used, remove the HMR client that Vite adds automatically
      transformIndexHtml: {
        order: 'post',
        handler: (html) => (hmr ? html : html.replace(/<script\b[^>]*\/@vite\/client"[^>]*><\/script>/g, '')),
      },
    },
    {
      name: 'mojito-manifest',
      apply: 'build',
      // Copy the manifest into the build output
      closeBundle: () => copyFile('plugin.json', 'dist/plugin.json'),
    },
  ],
}))
```

## Next steps

You've completed a full plugin. Every topic in the tutorial is covered in more detail in the following chapters:

- [Reading the session and game state](./game-state.md) and [Subscriptions and batches](./subscriptions.md): what other data the game state has, and when subscriptions end.
- [Sessions, characters and clock](./sessions.md): changes to the session, character and clock, and how to tell whether data belongs to the current session.
- [Pages](./pages.md), [Page and background communication](./views.md) and [Overlays](./overlays.md): where pages can be placed, and more details on communication between the background and pages.
- [Configuration and storage](./storage.md): saving larger data or files.
- [Development and debugging](./debugging.md): the development server, logs and how to troubleshoot common problems.
- [Style guide](./style.md): all the controls and style variables the base stylesheet provides.
