# Overlays

An overlay is a small window displayed on top of the game, such as a live damage meter during combat or a countdown for a dungeon mechanic. Players can't easily switch windows while playing, so overlays let a plugin put the most important information right on the game screen.

An overlay page is the same kind of thing as the feature pages from the previous chapter: an HTML file in the plugin package that talks to the background through `connectView()`. The difference is that overlays are shown over the game, so there are a few extra things to keep in mind:

- Users can add several windows for the same kind of overlay, and decide the position, size and display behavior of each one separately.
- Overlays use a transparent background by default, and clicks on areas where nothing is drawn pass straight through to the game.
- The game screen underneath keeps changing, so text needs to stay readable on any background.

This chapter covers each of these in turn. Before reading it, please read [Pages](./pages.md) and [Page and background communication](./views.md).

If people install your plugin mainly to add an overlay, template or skin, write `"category": "overlay"` in `plugin.json`, and the plugin repository lists it under overlays. The plugin may still have backend logic or a settings page. A plugin that is mainly a feature such as statistics, logs or speech and also provides an overlay still writes `"category": "feature"`. A plugin picks only one; see [Category](../reference/manifest.md#category).

## Registering an overlay

The background registers an overlay with `context.ui.registerOverlay`. Like registering a feature page, it requires the `ui.register` permission and takes similar parameters, but it has no `placement` or `icon`, and you need to provide the overlay's default size, `defaultSize`:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  let count = 0
  context.views.set('counter', count)
  const timer = setInterval(() => context.views.set('counter', ++count), 1000)
  context.signal.addEventListener('abort', () => clearInterval(timer))

  await context.ui.registerOverlay({
    id: 'counter',
    name: 'Counter',
    entry: 'overlay.html',
    defaultSize: { width: 240, height: 120 },
  })
}
```

The width and height in `defaultSize` are in pixels, and both must be integers between 64 and 8192. It only determines how large a newly added overlay is; users can resize it freely afterwards.

The `id` follows the same rules as for feature pages, and shares the same set of IDs with them, so an overlay can't use the same ID as a feature page of the same plugin. The `name` is shown in the list on the “悬浮窗” (Overlays) page, and users rely on it to tell different overlays apart.

The overlay page `overlay.html` subscribes to `counter` and displays the count:

```html
<!-- overlay.html -->
<!doctype html>
<html lang="zh-CN">
<head>
  <meta charset="utf-8">
  <style>
    body {
      margin: 0;
      padding: 8px;
      color: #fff;
      font: 600 var(--mojito-text-xl) var(--mojito-font-sans);
      font-variant-numeric: tabular-nums;
      text-shadow: 0 1px 2px rgb(0 0 0 / 80%);
    }
  </style>
</head>
<body>
  <output>…</output>
  <script type="module" src="./src/overlay.ts" nonce="__MOJITO_DEV_NONCE__"></script>
</body>
</html>
```

`src/overlay.ts` is the same as the script of the feature page in the previous chapter: it calls `connectView()`, subscribes to `counter`, and writes the received value into the `<output>`. The `nonce` attribute on the `<script>` is needed when you use the Vite dev server; see [Development and debugging](./debugging.md#using-the-dev-server) for the reason. This page sets no background at all, so on the game screen only the white digits are visible. Later in this chapter we explain why the example uses white text with a shadow.

## Overlay instances

`registerOverlay` registers one **kind** of overlay, and doesn't open any window on screen by itself. Each overlay window on screen is called an **instance** of that kind of overlay.

- After a user installs a plugin for the first time and the plugin starts successfully, LookingGrass automatically adds one instance for each kind of overlay the plugin has registered at that point.
- Users can click “添加悬浮窗” (Add overlay) on LookingGrass's “悬浮窗” page to add more instances of any kind of overlay, and can choose “删除此悬浮窗” (Delete this overlay) from each instance's “更多操作” (More actions) menu.
- When a plugin is updated, LookingGrass doesn't add instances automatically. If the new version adds a kind of overlay, the user has to add it on the “悬浮窗” page.

Because only the overlays registered at first install get an instance automatically, register all your overlays in `activate`, rather than waiting until some condition is met.

Each instance is an independent window and loads its own copy of the page. For example, if a user adds two “Counter” instances, there are two windows on screen, each running its own copy of `overlay.html`. They subscribe to the same channel, so they show the same count.

### The lifecycle of an instance

The lifecycle of an overlay page differs from that of a feature page:

- As long as the plugin is running and has registered this kind of overlay, each instance's page stays alive.
- When the user hides an overlay, or it is temporarily hidden by a condition such as “仅在战斗中显示” (Show only in combat), the page isn't destroyed and keeps running.
- When the plugin stops, the windows of all instances are closed. After the plugin starts again and registers the overlay again, LookingGrass reopens these windows and reloads the pages.
- When the plugin unregisters a kind of overlay, the windows of all its instances are closed, but the instances themselves stay in the list on the “悬浮窗” page, and are reopened when the plugin registers this kind of overlay again.

So, as with feature pages, keep any state you need to preserve in the background.

### Telling instances apart

Sometimes users want different instances of the same overlay to show different content. For example, one instance shows statistics for the whole fight, and another shows only the last 15 seconds. In that case, the page can use `view.identity.instanceId` to tell which instance it is. LookingGrass generates the instance ID when the instance is added, and it never changes afterwards, even across LookingGrass restarts, so you can use it to save the settings of each instance.

When a page calls a command, the background `handler` receives the caller's identity, which includes `instanceId`. The background can use it to save settings for each instance separately:

```ts
import { pluginError } from '@ffcafe/mojito-plugin-sdk/errors'

await context.views.onCommand('get-mode', async (_value, view) => {
  return (await context.config.get(`mode:${view.instanceId}`)) ?? 'total'
})
await context.views.onCommand('set-mode', async (value, view) => {
  if (value !== 'total' && value !== 'recent') throw pluginError('invalid_argument', 'Unknown display mode')
  await context.config.set(`mode:${view.instanceId}`, value)
  return value
})
```

The overlay page reads its own setting when it loads, and switches it when the user clicks a button:

```ts
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'

const view = await connectView()
let mode = await view.command('get-mode', null)
document.querySelector('button')!.addEventListener('click', async () => {
  mode = await view.command('set-mode', mode === 'total' ? 'recent' : 'total')
})
```

For how to use `config`, see [Configuration and storage](./storage.md).

## Options controlled by the user

On LookingGrass's “悬浮窗” page, users can set the following options for each instance separately:

| Option | Effect |
| --- | --- |
| “显示” (Show) | Whether to show this overlay. |
| “锁定” (Lock) | When locked, the overlay can't be dragged. |
| “鼠标穿透” (Click-through) | The whole window ignores the mouse, and all clicks pass through to the game. |

The “更多操作” menu has these options as well:

| Option | Effect |
| --- | --- |
| “仅在游戏窗口处于前台时显示” (Show only when the game window is in the foreground) | Hides automatically when you switch to another program. This option is shown only when LookingGrass can tell which window is in the foreground. |
| “仅在战斗中显示” (Show only in combat) | Hides automatically when not in combat. |
| “过场动画时隐藏” (Hide during cutscenes) | Hides automatically while the game plays a cutscene. |
| “显示拖动条” (Show drag bar) | Shows a drag bar at the top of the overlay. The bar is hidden when the overlay is locked, click-through, or being edited. |
| “透明背景” (Transparent background) | Whether to use a transparent background. |

A newly added instance is shown by default, isn't locked, uses a transparent background, and is hidden during cutscenes. Overlays are always shown on top of other windows. Users can click “编辑悬浮窗” (Edit overlays) and drag an overlay on the game screen to move it, or drag its corners to resize it. They can also select an instance in the list and type in its position and size directly.

All of these options are controlled by the user, and a plugin can't read or change them through the API. So an overlay page doesn't need to implement things like “hide outside combat” itself; if you really need to, first check that the options LookingGrass provides can't meet your needs. Also, users can resize an overlay at any time, so make the page layout respond to the window size, and don't assume the window is always the size of `defaultSize`.

## Transparent backgrounds and clicks

Overlays use a transparent background by default. When the background is transparent and click-through isn't enabled, only the places where content is drawn respond to clicks. These include:

- controls, and elements with `cursor: pointer`;
- elements with a background color or background image, and borders;
- text and images;
- opaque pixels on a canvas.

Clicks anywhere else pass straight through to the game. This way, the transparent parts of an overlay don't block what the player does in the game.

So add a background only to the parts that need interaction or a backdrop. If you set a background color on `body`, the whole window blocks clicks to the game.

If the user turns on “鼠标穿透”, the whole overlay stops responding to the mouse, and buttons in the page can't be clicked. So buttons in an overlay are only suitable for rarely used actions, and the most important information should be visible without any clicking.

## Styling overlays

### Variables and base styles

LookingGrass also adds the `--mojito-*` variables to overlay pages, so overlays can use the same fonts, font sizes, corner radii and colors. However, the variables change with LookingGrass's light and dark themes, while the game screen doesn't. So an overlay's colors shouldn't depend on the theme: don't fill the whole window with `--mojito-bg`. Fonts, font sizes, corner radii, role colors and status colors can be used as usual.

An overlay can also include the base stylesheet `/host/mojito-base.css`, so that its buttons, tables and other elements look consistent with LookingGrass. But the base stylesheet sets a background color on `html` and `body` and 20px of padding on `body`, which usually doesn't suit an overlay. If you include the base stylesheet, set the background back to transparent and adjust the padding as needed:

```css
html,
body {
  background: transparent;
}
body {
  padding: 8px;
}
```

### Staying readable on the game screen

The game screen under an overlay keeps changing; it might be a bright snowfield or a dark dungeon. To keep text readable on any background:

- Use white text with a shadow, as in the example above, or put a semi-transparent backdrop under the text.
- Don't use font sizes below 12px.
- Use tabular numerals (`font-variant-numeric: tabular-nums`) for numbers, so they don't jump sideways as they change.

For more style requirements, see the [style guide](./style.md#overlays).

## Previewing overlays during development

When you run a plugin in “开发者工具” (Developer tools), its overlays don't appear on the “悬浮窗” page or on the game screen. Instead, find the overlay in the “视图” (Views) section of the development plugin's details and click “预览” (Preview). LookingGrass opens a normal window of the same size as `defaultSize` and loads the overlay page in it.

The preview window differs in a few ways, so keep these in mind when testing:

- The preview window is a normal window: its background is opaque, and it isn't always shown on top of other windows.
- Every time you open a preview, `view.identity.instanceId` is a new value, so settings saved per instance don't carry over to the next preview.

With developer mode turned on, overlays of formally installed plugins can also be debugged from the “悬浮窗” page by choosing “打开 DevTools” (Open DevTools) in the “更多操作” menu. See [Development and debugging](./debugging.md) for details.

## OverlayPlugin-compatible overlays

Overlays written for ACT and OverlayPlugin can also run as LookingGrass plugins. Their registration method and data format are different; see [OverlayPlugin-compatible overlays](./overlayplugin.md) for details. LookingGrass doesn't provide `--mojito-*` variables to these overlays.

## Summary

- Register a kind of overlay with `context.ui.registerOverlay` and provide `defaultSize`. Register all your overlays in `activate`.
- Each overlay on screen is an instance. LookingGrass adds instances automatically at first install, and users can add more. Each instance runs its own copy of the page, and you can tell them apart with `view.identity.instanceId`.
- Options such as show, lock and click-through are controlled by the user.
- On a transparent background, only the places where content is drawn respond to clicks. Add a background only where you need one, and keep text readable on the game screen.
