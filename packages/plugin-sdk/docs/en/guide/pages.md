# Pages

When a plugin needs to show something to the user, it uses pages. For example, a damage statistics plugin can show the details of each fight in a page in the sidebar, show a summary of the latest fight in a home panel, and let users choose the scope of the statistics in a settings page.

This chapter explains what a page is, how to register one, where pages appear in LookingGrass, and when pages are created and destroyed. How a page reads data from the background and sends commands to it is covered in the next chapter, [Page and background communication](./views.md). An overlay shown over the game screen is also a kind of page, with some characteristics of its own. See [Overlays](./overlays.md) for details.

## What a page is

A page is an HTML file in the plugin package. When LookingGrass opens a page, it loads it into a separate web environment, and the page's address looks like `mojito-plugin://runtime/plugin/main.html`. In this environment, a page can use the DOM, CSS, and browser APIs just like an ordinary web page, and it can use any front-end framework such as React or Vue.

A page is isolated from LookingGrass's own interface and from the pages of other plugins. A page can't use the background's `context`, and it can't read game data directly. It can only connect to its own plugin's background through `connectView()`, receive the data the background publishes, or call the commands the background registers. This way, work that needs permissions, such as reading game data and saving configuration, is all done in the background, and the page only has to display things.

To keep this isolation, LookingGrass puts some limits on what a page can load:

- Scripts can only come from files in the plugin package or from the sites listed in `networkOrigins` in the manifest. A page can't use inline scripts, that is, code written directly between `<script>` tags. Put scripts in separate files.
- Images, styles, fonts, and audio and video can come from the plugin package or from the sites in `networkOrigins`. Images and audio and video can also use `blob:` and `data:` addresses. Styles can also be written directly in the HTML.
- An `<iframe>` in a page can only load files from the plugin package. The script of a Web Worker can come from the plugin package or be a `blob:` address.
- A link in a page that points to another HTML file in the plugin package opens in the current position. A link that points to an `http:` or `https:` address opens in the browser after the user confirms, and the page itself stays unchanged.

For the full rules on how pages access the network, see [Network requests](./network.md).

## Registering a page

Showing a page takes two steps: first put the page's HTML file in the plugin package, and then register it in the background by calling `context.ui.registerFeature`.

Let's start with the simplest page:

```html
<!-- main.html -->
<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <link rel="stylesheet" href="/host/mojito-base.css">
</head>
<body>
  <p>Hello, LookingGrass!</p>
</body>
</html>
```

Registering a page needs the `ui.register` permission, so declare it first in `capabilities` in the manifest:

```json
{
  "capabilities": ["ui.register"]
}
```

Then register the page in the background's `activate`:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  await context.ui.registerFeature({ id: 'main', name: 'Hello', entry: 'main.html' })
}
```

The argument of `registerFeature` is the definition of the page:

- `id` is the ID of the page, used to tell the pages inside a plugin apart. It can only use lowercase letters and digits, optionally separated by dots, hyphens, or underscores, for example `main` or `combat-log`.
- `name` is the name of the page. LookingGrass shows it in the sidebar and in the header above the page. The name can't be empty.
- `entry` is the path of the page's HTML file in the plugin package. The path is relative to the root of the package and uses `/` as the separator, for example `pages/main.html`.

After the plugin starts, “Hello” appears in the sidebar. LookingGrass loads `main.html` only when the user clicks it.

Like other registration operations, wait for `registerFeature` to complete with `await`. If registration fails, the error makes `activate` fail, so you see the reason right away in the Developer tools. `registerFeature` returns a cancel function. The plugin can call it while running to make the page disappear. See [Activation and cleanup](./activation.md#canceling-registrations-during-an-activation) for details. When the plugin stops, LookingGrass cancels all pages automatically, so you don't have to handle that yourself.

::: tip When running in the Developer tools
For a plugin running in the “开发者工具” (Developer tools), which is a development instance, pages don't appear in the sidebar, the home page, or the settings. Find the page in the “视图” (Views) section of the development plugin's details, click “预览” (Preview), and open it in a separate window. See [Development and debugging](./debugging.md) for details.
:::

## Where pages appear

The `placement` of `registerFeature` decides where the page appears. When it is omitted, the page appears in the sidebar:

| `placement` | Where it appears | How many a plugin can register |
| --- | --- | --- |
| `sidebar` (default) | A feature page in the sidebar | Unlimited |
| `home` | A panel on the home page | One |
| `settings` | This plugin's settings page in the settings | One |

For example, the following code registers a home panel and a settings page for a plugin:

```ts
await context.ui.registerFeature({ id: 'overview', name: 'Overview', entry: 'overview.html', placement: 'home' })
await context.ui.registerFeature({ id: 'settings', name: 'Settings', entry: 'settings.html', placement: 'settings' })
```

LookingGrass shows the parts around the page, and the plugin is responsible for what is inside the page. What LookingGrass shows differs by placement, as described below.

### Sidebar feature pages

A sidebar feature page is the place for the plugin's main content, such as a list of fight records, a timeline, or detailed statistics tables. A plugin can register any number of sidebar feature pages, and each takes one entry in the sidebar.

LookingGrass doesn't put a frame around a sidebar feature page. Above the page is LookingGrass's header, which shows the page's name. If the page's name differs from the plugin's name, the header also shows the plugin's name. On the right of the header there is a button: “插件设置” (Plugin settings) when the plugin has registered a settings page, and “插件详情” (Plugin details) otherwise.

Since the header already shows the title, don't write the title again in the page. Start directly with a toolbar or the content. The height of the page is fixed, so when there is a lot of content, make the page scroll inside itself.

A sidebar feature page can also use `icon` to specify an icon file in the plugin package to show in the sidebar:

```ts
await context.ui.registerFeature({ id: 'log', name: 'Combat log', entry: 'log.html', icon: 'icons/log.svg' })
```

The icon can be in SVG, PNG, JPG, WebP, GIF, or ICO format, and the file can't be larger than 64 KB. If the file `icon` points to doesn't exist, registration fails. If the file's format isn't in the list above or the file is larger than 64 KB, registration still succeeds, but the icon isn't shown in the sidebar.

### Home panels

A home panel is for showing one or two of the plugin's most important pieces of information, such as the damage of the current fight or the countdown to the next dungeon mechanic. Each plugin can register at most one home panel.

LookingGrass puts a frame with a border and 12px rounded corners around a home panel. Above the frame there is a title bar that shows the plugin's name and “首页面板” (Home panel). The height of a panel is limited, so put the most important numbers at the top. When there is a lot of content, make the panel scroll inside itself.

The home page shows only one panel at a time. Which panel is shown is chosen by the user in “设置 › 界面 › 首页显示” (Settings › Interface › Home page display):

- When “自动” (Automatic) is selected and there are available home panels, LookingGrass sorts them by plugin ID and then by page ID, and shows the first one. This is the default option.
- When “状态页” (Status page) is selected, the home page always shows LookingGrass's own status page.
- The user can also select a particular plugin's home panel directly.

So registering a home panel doesn't mean the user will definitely see it on the home page. Put the plugin's main features in sidebar feature pages.

### Settings pages

A settings page holds the plugin's settings. Each plugin can register at most one settings page, and it appears in LookingGrass's settings.

LookingGrass puts a frame with a border and 12px rounded corners around a settings page. Above the frame it shows the plugin's icon, name, source, version, and status, along with a “插件详情” button. When the plugin has sidebar feature pages, it also shows an “打开功能页面” (Open feature page) button.

In a settings page, wrap each group of settings in `.mojito-panel`, with each setting taking one `.mojito-field` row. Put the save button at the bottom, and use only one primary button in the whole page. For the exact way to write it, see [Style guide](./style.md).

Users can also find the settings of a plugin's settings page directly in LookingGrass's settings search and command palette. This requires the plugin to submit a list of its settings. See [Settings search](./settings-search.md) for details.

### While loading and on errors

While a page is loading, when it fails to load, or when the plugin has been disabled, LookingGrass shows the corresponding state in the page's place, and the plugin doesn't need to handle it. However, a page should show its background color as soon as possible and shouldn't stay blank for long.

When LookingGrass opens one of its own pop-ups, it temporarily replaces the plugin's page with a screenshot, and restores the page after the pop-up closes. This is normal, and the page doesn't need to do anything.

## When registration fails

The following cases make `registerFeature` fail:

| Case | Error code |
| --- | --- |
| `ui.register` isn't declared in the manifest | `permission_denied` |
| `id`, `name`, `entry`, `icon`, or `placement` doesn't meet the requirements, for example `id` contains uppercase letters, or `name` is empty | `invalid_argument` |
| In the same activation, `id` is the same as an already registered feature page or overlay | `invalid_argument` |
| A second home panel or settings page is registered | `invalid_argument` |
| The file `entry` or `icon` points to doesn't exist | `not_found` |

Two points are worth noting about the first few cases:

- Feature pages and overlays share the same set of IDs, so a feature page and an overlay also can't use the same ID.
- The limit on the number of home panels and settings pages only applies to registrations that are still active. After you call the cancel function to cancel a home panel registered earlier, you can register a new one.

## The lifecycle of a page

A page's lifecycle is very different from the background's. The background exists as long as the plugin is running, while a page exists only while the user has it open:

- LookingGrass loads a page's HTML file only when the user opens the page.
- LookingGrass's window shows only one plugin page at a time. When the user leaves a page, for example by switching to another page, the page is destroyed, and its variables, DOM, and timers are gone.
- When the user opens the page again, LookingGrass loads it again and you get a brand-new page.

So put state you need to keep in the background instead of in the page. For example, if a counter keeps its count in a variable in the page, the count goes back to zero when the user switches to another page and comes back. The right approach is for the background to keep the count and for the page to read the current value from the background each time it opens. The next chapter demonstrates this with a complete example.

Besides the user's actions, the following cases also end a page:

- When the plugin stops, is disabled, or is updated, its pages are closed, and LookingGrass shows the plugin's current state in the page's place. After the plugin stops, its sidebar feature pages stay in the sidebar and show the plugin's state, such as disabled or failed to start.
- When the page's process ends unexpectedly, LookingGrass shows “插件页面已关闭，可重新打开。” (The plugin page has been closed and can be reopened.)

### One page for several placements

A page can find out where it is shown through `view.identity.placement`. For a sidebar feature page, a home panel, and a settings page, the values are `sidebar`, `home`, and `settings`; in an overlay, the value is `null`. If you want several placements to share the same HTML file, you can adjust the page's layout based on it:

```ts
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'

const view = await connectView()
if (view.identity.placement === 'home') {
  // A home panel has limited space, so only show the most important content
  document.body.classList.add('compact')
}
```

For the rest of `connectView()` and `view.identity`, see [Page and background communication](./views.md).

## Styling pages

LookingGrass's styles and components don't apply to a plugin's pages. To make a plugin look consistent with LookingGrass, LookingGrass prepares two things for pages:

- A set of `--mojito-*` CSS variables, including colors, font sizes, corner radii, and control sizes. LookingGrass adds them to every plugin page automatically, and the values of the variables change when the user switches between the light and dark themes.
- The base stylesheet `/host/mojito-base.css`. After you include it in a page with `<link>`, ordinary HTML elements such as buttons, inputs, and tables look the same as in LookingGrass's interface.

The `main.html` above already includes the base stylesheet. The base stylesheet sets the background color and padding for `body`, so sidebar feature pages, home panels, and settings pages usually don't need to write these styles again. For a complete description of the variables and the base stylesheet, see [Style guide](./style.md). For the specific requirements of each kind of page, see [“Page types” in the style guide](./style.md#kinds-of-pages).

## Building pages with Vite

A page is an ordinary HTML file, and you can write and build it in any way you like. If a page uses TypeScript or a front-end framework, we recommend using Vite to build the background and the pages together into the `dist` directory. When building pages, keep these points in mind:

- The HTML file of each page is a build entry.
- A page's address looks like `mojito-plugin://runtime/plugin/main.html`, so addresses in the build output that refer to files inside the plugin package need to be relative paths (Vite's `base: './'`).
- Scripts need to be built into separate files, because pages can't use inline scripts. Vite does this by default.
- The `<link>` that references `/host/mojito-base.css` needs to be kept as it is, and must not be rewritten or bundled by Vite.

For the full Vite configuration, see the [Tutorial](./tutorial.md). If you don't want to rebuild every time you change a page, you can use Vite's dev server. See [Development and debugging](./debugging.md) for details.

## Notifications

Sometimes a plugin needs to tell the user that something has happened while the user doesn't have the plugin's page open. For example, a background-only recording plugin needs to tell the user that a record has been saved. You can use a notification for this:

```ts
await context.notifications.send({ title: 'Record saved', detail: 'The record of this fight has been written to fights/2026-11-30.json.' })
```

The notification appears under “通知” (Notifications) in LookingGrass's title bar, labeled with the plugin it comes from. `title` can't be empty. `detail` can be omitted, in which case it is an empty string.

Sending a notification needs no declared permission. Notifications are kept until LookingGrass exits, and LookingGrass keeps at most the 50 most recent ones. Notifications aren't shown as system notifications, and users have to open LookingGrass to see them, so don't use them to flag things that need the user's immediate attention.

## Summary

- A page is an HTML file in the plugin package that runs in a separate web environment. It can't use `context`, and can only communicate with its own background through `connectView()`.
- Register pages with `context.ui.registerFeature`, and use `placement` to choose whether they appear in the sidebar, on the home page, or in the settings. Each plugin gets one home panel and one settings page.
- A page is destroyed when the user leaves it, so keep state you need to retain in the background.
- Include `/host/mojito-base.css` and use the `--mojito-*` variables, and the page stays consistent with LookingGrass.
