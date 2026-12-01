# Introduction

## What is a LookingGrass plugin?

LookingGrass is a tool for Final Fantasy XIV. It connects to the game and parses combat data, while the features users actually see and use, such as damage meters, dungeon hints and overlays, are all provided by plugins.

A plugin can:

- Read the state of the game, such as whether the player is in combat, the current target, party members and the current zone;
- Subscribe to events that happen in the game, such as skill hits and statuses being applied or removed;
- Add pages to LookingGrass's sidebar, home page or settings, or show overlays on top of the game;
- Read the game's table data, icons and maps;
- Speak text aloud and play alert sounds;
- Provide services to other plugins, or use the services of other plugins.

Plugins are written in JavaScript or TypeScript, and their pages are ordinary web pages. You don't need to know the game's packet format, and you don't need to modify LookingGrass itself.

::: tip What you need to know to read this documentation
This documentation assumes you are already familiar with JavaScript, including `Promise` and `async`/`await`, and that you have written simple web pages. If you aren't yet, we recommend reading [MDN's JavaScript Guide](https://developer.mozilla.org/en-US/docs/Web/JavaScript/Guide) first. TypeScript is not required, but we recommend it: the SDK ships complete type definitions, so your editor can show the parameters and return value of every method as you type.
:::

## An example

Before going through the concepts in detail, let's look at a complete small plugin. It adds a page to LookingGrass's sidebar that shows whether the player is currently in combat.

A plugin consists of three parts. The first is `plugin.json`, which tells LookingGrass the plugin's name, where its entry point is and which permissions it needs:

```json
{
  "schemaVersion": 1,
  "id": "example.combat-state",
  "name": "Combat state",
  "version": "0.1.0",
  "apiVersion": "^2.0.0",
  "entry": { "kind": "worker", "path": "entry.mjs" },
  "capabilities": ["session.read", "game.read", "ui.register"],
  "networkOrigins": []
}
```

The second part is the plugin's **background**. When LookingGrass starts the plugin, it calls the `activate` function exported by the background and passes in a `context` object. The plugin uses everything LookingGrass offers through `context`:

```ts
// src/worker.ts
import type { PluginContext, Subscription } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  // Add a page to the sidebar
  await context.ui.registerFeature({ id: 'main', name: 'Combat state', entry: 'main.html' })

  let current = ''
  let player: Subscription | null = null
  // Subscribe to the session: whenever the game connects or disconnects, or the character changes, we receive the new session state
  context.session.subscribe((batch) => {
    for (const session of batch.items) {
      const key = `${session.sessionId}/${session.characterGeneration}/${session.clock.generation}`
      if (key === current) continue
      current = key
      // The session changed, so earlier subscriptions are no longer valid: cancel it and reset the state to unknown
      player?.dispose()
      player = null
      context.views.set('combat', null)
      // While connected to the game or a replay, subscribe to the player's combat state and publish the latest value to the page on every change
      if (session.state !== 'idle') {
        player = context.game.subscribe('player', (batch) => {
          for (const sample of batch.items) {
            const inCombat = sample.value.inCombat
            context.views.set('combat', inCombat?.state === 'ok' ? inCombat.value : null)
          }
        }, { fields: ['inCombat'] })
      }
    }
  })
}
```

The third part is the plugin's **page**. The page connects to its own background with `connectView()`, subscribes to the values the background publishes and displays them:

```ts
// src/main.ts
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'

const output = document.querySelector('output')!
const view = await connectView()
view.subscribe('combat', (batch) => {
  for (const inCombat of batch.items) {
    output.textContent = inCombat === null ? 'Unknown' : inCombat ? 'In combat' : 'Not in combat'
  }
})
```

This example already shows the most important things about plugin development:

- **The manifest declares permissions.** Reading game state requires `game.read`, reading the session requires `session.read`, and adding a page requires `ui.register`. A plugin can only use the permissions it has declared, and users see these permissions when they install the plugin.
- **The background processes data.** Subscribing, computing and saving all happen in the background. The background exists for as long as the plugin is running, while a page is destroyed when the user leaves it.
- **The page only displays.** A page can't read game data directly. It receives the prepared results from the background and sends commands to the background when needed.
- **Game data follows the session.** A plugin can read game state only while LookingGrass is connected to the game or a replay. When the connection drops or the character changes, earlier subscriptions end. That is why the example subscribes to the session first, and subscribes to the player's state again whenever the session changes.
- **Data can be unknown.** Right after connecting to the game, LookingGrass doesn't yet know whether the player is in combat. So `inCombat` carries a `state`, and its value can be trusted only when the state is `ok`. The example shows the unknown case as "Unknown" so that it is not mistaken for "Not in combat".

The following chapters cover each of these concepts in detail.

## How a plugin runs

Understanding the whole process from a plugin starting to it showing data will help with the chapters that follow:

1. When the user starts LookingGrass, it reads the `plugin.json` of every enabled plugin and checks that the plugin is compatible with the current Plugin API version.
2. LookingGrass creates a separate runtime for each plugin (a browser Web Worker), loads the background's entry file in it and calls `activate(context)`. The backgrounds of different plugins are isolated from each other, so an error in one plugin doesn't affect the others.
3. In `activate`, the background registers pages and overlays and subscribes to the session. Once `activate` completes, the plugin's state becomes "running".
4. After connecting to the game, the background subscribes to the game data it needs. When something changes in the game, LookingGrass sends the new data in batches to the plugins subscribed to it. The background processes the data and publishes the results to be displayed to the page.
5. When the user opens a plugin's page, LookingGrass loads the page's HTML file. The page connects to the background, reads the current state and updates the display when the state changes.
6. When the plugin is disabled or updated, or when LookingGrass exits, LookingGrass tells the background to stop. The background can save its data at this point, and then LookingGrass ends the plugin's runtime.

Steps 2 to 6 are called one **activation** of the plugin. Every time a plugin starts, that is a new activation.

## Background, pages and manifest

You have already seen the plugin's three parts in the example. Here is a short summary of what each is responsible for:

| Part | What it is | What it does |
| --- | --- | --- |
| manifest | `plugin.json` in the root of the plugin package | Declares the plugin's ID, name, version, entry file and the permissions it needs. |
| Background | A JavaScript module that exports an `activate` function | Reads and subscribes to data, saves configuration, registers pages and handles commands sent by pages. |
| Page | An HTML file in the plugin package | Displays the data prepared by the background and receives user actions. |

A plugin can have only a background and no pages. For example, a plugin that only reads out dungeon hints doesn't need any pages.

If a plugin needs capabilities beyond the browser environment, the background can also be written as a native Windows DLL; see [Native plugins](./guide/native.md). Most plugins don't need to do this, though.

## How to read this documentation

If this is your first time developing a LookingGrass plugin, we suggest reading in this order:

1. Follow the [Quick start](./guide/quick-start.md) to run your first plugin in five minutes.
2. Read the chapters of the "Basics" section. They introduce, in order, the concepts you will always need when developing plugins, and each chapter builds on the previous one.
3. When you need a specific feature, read the relevant chapters of the "In depth" section, such as network requests, speech or OverlayPlugin-compatible overlays.
4. When your plugin is finished, read the "Distribution" section to package and publish it.

The "Reference" section lists the exact definition of every field, permission, error code and method, which makes it handy to look things up while writing code.

## Plugin API versions

This documentation corresponds to Plugin API **2.6**.

The API that LookingGrass provides to plugins has its own version number, called the Plugin API version, which is unrelated to LookingGrass's own version number. A plugin declares the range of versions it is compatible with in the `apiVersion` field of its manifest. For example, `"^2.0.0"` means compatible with 2.0 and all later 2.x versions. A plugin can start only when this range includes LookingGrass's current Plugin API version.

For features added after Plugin API 2.0, the documentation notes the version in which they became available. If your plugin uses them, raise the lower bound of `apiVersion` accordingly. For example, if you use `targetEnmity`, which was added in 2.6, write `"^2.6.0"`. Then older versions of LookingGrass will clearly report the version incompatibility before starting the plugin, and the plugin won't fail at runtime.
