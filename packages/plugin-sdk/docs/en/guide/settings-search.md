# Settings search

At the top of LookingGrass's "设置" (Settings) page there is a search box, and the command palette opened with Ctrl K can search settings too. When users want to change a setting, they often don't remember which page it is on, and searching for its name is the fastest way.

A plugin's settings page is the plugin's own web page, and LookingGrass doesn't know which settings the page contains, so by default these settings can't be found by search. Settings search lets a plugin tell LookingGrass the names and descriptions of its settings, so users can find them when searching, and jump straight to the matching position in the plugin's settings page after selecting one.

This chapter assumes you already know how to register a page and how a page communicates with the background. If you're not familiar with these yet, read [Pages](./pages.md) and [Page and Background Communication](./views.md) first.

## What users see

Before getting started, let's look at how users will use this feature:

- When they type in the search box on the "设置" (Settings) page (the placeholder text is “搜索设置，支持拼音” (Search settings, pinyin supported)), LookingGrass's own settings and the setting items submitted by plugins appear together in the results. Plugin settings are grouped by plugin, and each item has a "前往" (Go) button on its right.
- In the Ctrl K command palette, plugin settings appear in the "插件设置" (Plugin settings) group, and below each item the plugin's name and the setting's description are shown.

When searching, LookingGrass matches the setting's title, its description and the plugin's name, and also supports pinyin and pinyin initials. So when a user searches for a plugin's name, all the settings that plugin submitted are listed. A plugin's settings have no "modified" state, so they don't appear in the results when "只看已修改" (Show modified only) is on.

When the user clicks "前往" (Go), or selects an item in the command palette, LookingGrass opens the plugin's settings page and tells the page which item the user selected. The page has to scroll to that item itself and highlight it.

## Prerequisite: A settings page

Setting items belong to the plugin's settings page, so the plugin first needs to register a settings page, that is, a page whose `placement` is `settings`:

```ts
await context.ui.registerFeature({ id: 'settings', name: 'Settings', entry: 'settings.html', placement: 'settings' })
```

The setting items a plugin submits appear in search results only when its settings page is available. If a plugin submits setting items first and registers the settings page later, the items appear once the settings page is registered.

Setting items submitted by a development instance don't appear in settings search, just as pages of a development instance appear only in the developer tools. Only after the plugin is formally installed can its settings be found by searching in LookingGrass.

## Submitting setting items

The background submits setting items with `context.ui.setPreferenceItems`, which requires the `ui.register` permission:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  await context.ui.registerFeature({ id: 'settings', name: 'Settings', entry: 'settings.html', placement: 'settings' })
  await context.ui.setPreferenceItems([
    { id: 'scope', title: 'Statistics scope', description: 'Who is counted in the overlay and in records.' },
    { id: 'hide-out-of-combat', title: 'Hide overlay out of combat', description: 'Fades out 10 seconds after leaving combat.' },
    { id: 'split', title: 'Segment interval', description: '' },
  ])
}
```

Each setting item has three fields:

| Field | Description |
| --- | --- |
| `id` | The setting item's ID. When the user selects this item, the page receives it and uses it to find the matching setting. It may only use lowercase letters and digits, optionally separated by dots, hyphens or underscores, such as `combat.split-time`. `id` values within one submission must be unique. |
| `title` | The setting's title, which is the name users see in the search results. It can't be empty. Use exactly the same text as in the settings page, so users recognize the item right away after jumping there. |
| `description` | The setting's description. It is shown below the title and is also searched. If there is no description, pass an empty string. |

If the parameters don't meet these requirements, the call fails with the error code `invalid_argument`, and the previously submitted setting items stay unchanged.

Setting items are valid only for the current activation. After the plugin stops, its setting items disappear from search results, and they must be submitted again at the next start. So submit them in `activate`.

### Updating setting items

Each call to `setPreferenceItems` replaces all previously submitted setting items with the new list, and doesn't merge with the earlier ones. Passing an empty array clears all setting items.

So if the content of the settings page changes, for example when the page gains a few settings after the user opens "高级选项" (Advanced options), just submit the complete list every time:

```ts
import type { PreferenceItem } from '@ffcafe/mojito-plugin-sdk'

async function updatePreferenceItems(advanced: boolean) {
  const items: PreferenceItem[] = [{ id: 'scope', title: 'Statistics scope', description: 'Who is counted in the overlay and in records.' }]
  if (advanced) items.push({ id: 'advanced.sample-rate', title: 'Sampling interval', description: 'The smaller the value, the smoother the curve.' })
  await context.ui.setPreferenceItems(items)
}
```

## Marking setting items in the page

The page receives only the setting item's `id`, and has to find the element that matches this `id` itself. The simplest approach is to use a `data-` attribute in the settings page's HTML to tie each setting to its `id`:

```html
<form>
  <div class="mojito-field" data-preference="scope">
    <div><label for="scope">Statistics scope</label><small>Who is counted in the overlay and in records.</small></div>
    <select id="scope"><option>Party</option><option>Alliance</option><option>All players</option></select>
  </div>
  <div class="mojito-field" data-preference="split">
    <div><label for="split">Segment interval</label><small>In seconds. 0 means the whole fight isn't split.</small></div>
    <input id="split" type="number" value="30">
  </div>
</form>
```

## Responding to the jump

After the user selects a setting item, LookingGrass sends a `navigate-to-preference-item` event to the settings page. The page receives it with `view.on`:

```ts
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'

const view = await connectView()

view.on('navigate-to-preference-item', ({ id }) => {
  const field = document.querySelector<HTMLElement>(`[data-preference="${CSS.escape(id)}"]`)
  // Ignore an unknown id, for example when the items have just been replaced
  if (!field) return
  for (const other of document.querySelectorAll<HTMLElement>('[data-highlighted]')) delete other.dataset.highlighted
  field.dataset.highlighted = ''
  field.scrollIntoView({ block: 'center' })
  field.querySelector<HTMLElement>('input, select')?.focus()
})
```

The listener does three things:

1. It finds the matching element by `id`. The `id` comes from the user's selection, so pass it through `CSS.escape` before putting it into a selector.
2. It scrolls the element to the middle of the page with `scrollIntoView`. A settings page is usually long, and the item the user selected may be far down the page.
3. It highlights the element and focuses the input inside it, so the user can see at a glance which item to change.

The highlight style is up to the page, for example:

```css
.mojito-field[data-highlighted] {
  background: var(--mojito-ok-bg);
}
```

`--mojito-ok-bg` is one of the color variables LookingGrass provides. If you use these variables, the highlight color follows LookingGrass's theme; see the [Style Guide](./style.md).

If the page can't find the `id`, simply ignore it. For example, the background may have just replaced the setting items with a new list, and the item the user selected happens to be one that was removed.

### When the event arrives

Each time the user selects a setting item, LookingGrass reopens the plugin's settings page, and after the page connects through `connectView()`, it sends a `navigate-to-preference-item` event once. This event is sent only to the settings page; sidebar pages, home panels and overlays never receive it.

So this event arrives right when the page has just connected, and the page may not have had time to call `view.on` yet. For this reason, the SDK holds on to events that no listener has received (only the latest one of each event type), and hands it to the first listener the page registers for that event type. Even so, we recommend registering the listener right after `connectView()`, and not waiting until the rest of the page (for example, setting values read from the background) has finished loading. Otherwise the page stays at the top for a while before jumping.

### Using the text the user typed

Besides `id`, the event content has a `keyword`, which is the text the user typed in the search box, with leading and trailing whitespace removed. What the user typed may be pinyin or pinyin initials, so it doesn't necessarily appear in the setting's title. Most pages only need `id`. If you want to tell the user where they jumped from, you can use it:

```ts
view.on('navigate-to-preference-item', ({ id, keyword }) => {
  console.log(id, keyword)
})
```

## Notes

- Keep the setting's title consistent with the text shown in the page. When you change the text in the page, don't forget to change the submitted title too.
- Submit only the settings users are likely to search for. On a page with just two or three settings, the user can see everything once it opens, so you may not need to submit setting items.
- A setting item's `id` is used only to locate it in the page. It doesn't need to match the config key, but keeping them the same reduces maintenance work.
- Setting items of development instances don't appear in search. To test the complete jump-from-search flow in LookingGrass, you need to [package](./packaging.md) and install the plugin first.
