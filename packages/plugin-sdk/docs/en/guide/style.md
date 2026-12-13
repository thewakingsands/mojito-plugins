# Style guide

A plugin's sidebar feature page, home panel, settings page and overlays are all standalone web pages. LookingGrass's own styles and components don't apply to them, so if a plugin does nothing, its pages look like the browser defaults: black text on a white background, system fonts and system buttons. This chapter covers the styling tools LookingGrass provides for plugins and how to use them to make your pages look consistent with LookingGrass.

LookingGrass provides the following for plugins:

- **Style variables**: a set of `--mojito-*` CSS variables covering colors, font sizes, radii, control heights and spacing. LookingGrass adds them to every plugin page and overlay automatically, so the plugin doesn't need to write any code.
- **Base styles**: `/host/mojito-base.css`, which you can include when you want it. Once it's included, ordinary HTML elements such as buttons, inputs, switches and tables look the same as LookingGrass's own interface.
- **Fonts**: the Geist font bundled with LookingGrass. `--mojito-font-sans` and `--mojito-font-mono` already point to it, and Chinese text uses Microsoft YaHei.

LookingGrass doesn't provide a component library. A plugin can use any framework, such as React, Vue, plain DOM or canvas, as long as colors, font sizes, radii and sizes come from these variables.

## Why use style variables

LookingGrass has a light and a dark theme, and users can switch between them in the settings at any time. Suppose you hard-code the colors in your page:

```css
.card {
  color: #1f1f1f;
  background: #ffffff;
  border: 1px solid #e5e5e5;
}
```

In the light theme, this card looks fine. But once the user switches to the dark theme, the LookingGrass interface turns dark gray, and your card is still a white block that stands out badly.

Replacing the colors with variables solves the problem:

```css
.card {
  color: var(--mojito-fg);
  background: var(--mojito-bg);
  border: 1px solid var(--mojito-border);
}
```

When the theme changes, the values of these variables change immediately, and the card turns dark with them. You don't need to listen for any event. Likewise, when LookingGrass adjusts its colors or adds a theme later, plugins that use variables follow along automatically.

So on plugin pages, please use the `--mojito-*` variables for colors, font sizes, radii and control heights, and don't write concrete values directly.

## Using variables only

If you don't want to include the base styles, or the framework you use already has its own styles, you can use just the variables. Let's style a button in a toolbar.

First, decide the button's size. The default height of a control in LookingGrass is 30px, and clickable controls use an 8px radius. These correspond to `--mojito-control-height` and `--mojito-radius-control`:

```css
.toolbar button {
  height: var(--mojito-control-height);
  padding: 0 12px;
  border-radius: var(--mojito-radius-control);
}
```

Then add the font and colors. Text in controls uses `--mojito-text-sm` (13px), and the text color, background and border use `--mojito-fg`, `--mojito-bg` and `--mojito-border-strong` respectively:

```css
.toolbar {
  display: flex;
  gap: 8px;
}
.toolbar button {
  height: var(--mojito-control-height);
  padding: 0 12px;
  font: 500 var(--mojito-text-sm) var(--mojito-font-sans);
  color: var(--mojito-fg);
  background: var(--mojito-bg);
  border: 1px solid var(--mojito-border-strong);
  border-radius: var(--mojito-radius-control);
}
```

A button written this way matches LookingGrass's secondary button in both themes.

When using variables, please follow these conventions. They are the same ones LookingGrass's own interface follows:

- **Radius.** Clickable controls use an 8px radius (`--mojito-radius-control`), and containers use a 12px radius (`--mojito-radius-panel`). The pill shape is only for elements that mark an identity or a state, such as statuses, tags, switches and avatars. Don't make buttons pill-shaped.
- **Height.** The default control height is 30px (`--mojito-control-height`). Page title bars, toolbars and primary action buttons all use this height. Only forms whose labels sit above the controls use 34px (`--mojito-control-height-large`). Keep controls in the same row at the same height.
- **Primary button.** Put at most one primary button (`--mojito-primary`) in each area, so users can see at a glance what the main action is.
- **Status and numbers.** When showing a status, pair it with text instead of relying on color alone. Use tabular numbers for figures (`font-variant-numeric: tabular-nums`) so they don't jump sideways as they change. Don't make Chinese text smaller than 12px.

## Variable list

The variable contract is currently at version 1, which you can read from `--mojito-contract`. Within a version, variables are only added, never removed or renamed. If a rename is really needed, the old name is kept as an alias until the next version, and this page will say so.

| Variable | Light / dark | Purpose |
| --- | --- | --- |
| `--mojito-font-sans` | Geist, Microsoft YaHei for Chinese | Body text. |
| `--mojito-font-mono` | Geist Mono | Code, IDs, and numbers that need to line up. |
| `--mojito-text-xs` `-sm` `-base` `-lg` `-xl` | 12 / 13 / 14 / 16 / 20px | Captions, controls, body text, headings and large numbers, in that order. |
| `--mojito-radius-small` `-control` `-panel` | 4 / 8 / 12px | Small marks, clickable controls and containers, in that order. |
| `--mojito-control-height` `-large` | 30 / 34px | Control height. |
| `--mojito-space-page` `-section` `-group` | 20 / 24 / 12px | Page padding, spacing between sections and spacing within a group, in that order. |
| `--mojito-ease` | | The easing curve for transitions, used with a duration of about 150ms. |
| `--mojito-bg` | White / dark gray | Page background, matching the LookingGrass frame. |
| `--mojito-bg-subtle` | | Background of secondary areas, such as table headers, code blocks and unselected segments. |
| `--mojito-bg-muted` | | The track of a progress bar and the fill of a disabled state. |
| `--mojito-bg-hover` | Translucent | Background of rows and buttons on hover. |
| `--mojito-border` `-strong` | | Dividers and input borders. |
| `--mojito-fg` `-secondary` `-tertiary` | | Body text, caption text, and placeholders and secondary information, in that order. |
| `--mojito-accent` | Green / lime | Links, and selected icons and text. |
| `--mojito-focus` | | Focus ring. |
| `--mojito-primary` `-hover` `-fg` | Lime | Background, hover background and text color of the primary button. |
| `--mojito-ok-bg` `-fg` | | A normal state. |
| `--mojito-warn` `-bg` `-fg` | | A state that needs attention. |
| `--mojito-danger` `-bg` `-fg` | | A failed state and dangerous actions. |
| `--mojito-tank-bg` `-fg`, and `healer`, `dps` | | The tank, healer and DPS roles. |
| `--mojito-chart-grid` `-axis` | | Chart grid lines and axes. |
| `--mojito-shadow-raised` `-popover` | | The shadow of a selected item, and the shadow of a plugin's own popovers. |
| `--mojito-shadow-popover-edge` | | The highlight line on the top edge of a popover. Use it together with `-popover`: `box-shadow: var(--mojito-shadow-popover-edge), var(--mojito-shadow-popover)`. |
| `--mojito-shadow-control` `-primary` `-card` | | The light and dark edge lines of buttons and dropdowns, the edge of the primary button, and the subtle shadow of panels, in that order. |
| `--mojito-border-heavy` | | The border of checkboxes, and the border of inputs on hover. |
| `--mojito-bg-strong` `-selected` `-chip` | | The fill of a switch on hover and when disabled, the background of a selected item, and the background of a neutral tag, in that order. |
| `--mojito-thumb` `--mojito-shadow-thumb` | | The thumb of a switch and its shadow. |
| `--mojito-scrim` | | The overlay that dims the page behind a dialog. |

Use variables ending in `-bg` and `-fg` in pairs. In the dark theme, `-bg` is translucent and has to sit on top of `--mojito-bg` to show the right color. For example, a "needs attention" notice should be written like this:

```css
.notice {
  color: var(--mojito-warn-fg);
  background: var(--mojito-warn-bg);
}
```

## Including the base styles

With variables only, you have to style every button, input and table yourself. If you'd like ordinary HTML elements to get the LookingGrass look directly, include the base styles in your page:

```html
<link rel="stylesheet" href="/host/mojito-base.css" vite-ignore>
```

Once included, a `button` in the page is a LookingGrass secondary button, an `input` is a LookingGrass input, and a `table` gets LookingGrass's header and row height. You only write HTML and pick styles with a few attributes and class names. The following sections cover each kind of control.

### Why the address starts with `/`

A plugin page's address looks like `mojito-plugin://runtime/plugin/…`, so `/host/mojito-base.css`, which starts with `/`, points to `mojito-plugin://runtime/host/mojito-base.css`. This file is provided by LookingGrass and isn't part of your plugin package.

Because the file isn't in your project, add the `vite-ignore` attribute. Vite then keeps the address as it is: it doesn't process it at build time, and it doesn't prepend the mount path on the dev server, so pages on the dev server can use the base styles as well.

### Overriding the base styles

All rules of the base styles are written in a CSS layer named `mojito` (`@layer mojito`). By the rules of CSS layers, styles that aren't in any layer always take precedence over styles in a layer. So any style the plugin writes outside this layer takes precedence over the base styles, however simple the selector is and wherever it's written.

For example, the base styles give `body` a padding of `--mojito-space-page`. If your page doesn't need the padding, just override it:

```css
body {
  padding: 0;
}
```

You don't need to raise selector specificity or use `!important` to override the base styles. Don't declare a layer named `mojito` in your own styles. If you do, your rules get mixed in with the base styles and their precedence changes.

### The base look of a page

Once the base styles are included, `body` uses `--mojito-bg` as its background, sets the text color and font, and gets a padding of `--mojito-space-page`. Headings, paragraphs, links, `small`, dividers, `code`, `kbd`, the focus ring, selected text and scrollbars are styled as well.

## Buttons

A `button` is a secondary button by default, with a very faint light and dark line on its edge, and it sinks slightly when pressed. Use `data-variant` to change the button's style, and `data-size="large"` to use the 34px height:

```html
<button data-variant="primary">Save</button>
<button>Cancel</button>
<button data-variant="ghost">Restore defaults</button>
<button data-variant="danger">Clear records</button>
```

| Markup | Look | Suited for |
| --- | --- | --- |
| No `data-variant` | Secondary button | Most actions. |
| `data-variant="primary"` | Lime primary button | The single most important action in an area. A disabled primary button turns gray. |
| `data-variant="ghost"` | A button with no border or background | Secondary actions that don't need emphasis. |
| `data-variant="danger"` | A button that signals danger | Actions that can't be undone, such as deleting or clearing. |

### Icon buttons

Set `data-icon` to display a button as a square icon button. An icon button has no text, so describe its purpose with `aria-label`:

```html
<button data-icon data-variant="ghost" aria-label="Refresh"><svg class="lucide">…</svg></button>
```

For how to use icons, see [Icons](#icons) below.

### Buttons that can be pressed

A button with `aria-pressed` can stay pressed or released. Examples are a switch like "Show character names", or the individual jobs in a job selector. When `aria-pressed="true"`, the button is lime, and with `"false"` its text is slightly lighter than an ordinary button's:

```html
<button aria-pressed="true">Show character names</button>
```

On click, the plugin has to toggle the value of `aria-pressed` itself:

```ts
const toggle = document.querySelector<HTMLButtonElement>('#show-names')!
toggle.addEventListener('click', () => {
  const pressed = toggle.getAttribute('aria-pressed') !== 'true'
  toggle.setAttribute('aria-pressed', String(pressed))
})
```

### Operations in progress

`<span class="mojito-spinner"></span>` is the LookingGrass loading icon, in the same color as the text. While a button's operation is in progress, add `aria-busy="true"` and `disabled` to the button, and a loading icon appears before its text. A primary button stays lime during this time:

```ts
async function saveWithFeedback(button: HTMLButtonElement, save: () => Promise<void>) {
  button.setAttribute('aria-busy', 'true')
  button.disabled = true
  try {
    await save()
  } finally {
    button.removeAttribute('aria-busy')
    button.disabled = false
  }
}
```

### Buttons the plugin draws itself

Some buttons are drawn by the plugin itself, such as rows in a list or markers on a timeline. They are also `button` elements, so they get the button styles too. If they don't need the edge lines, write `box-shadow: none`. If you don't want them to move when pressed, write `transform: none`.

## Inputs and selects

`input`, `select` and `textarea` are 30px high. When the pointer hovers over them, the border gets darker. When they have focus, they show an accent-colored border and a light halo.

```html
<label for="name">Character name</label>
<input id="name" type="text" placeholder="Enter a character name">

<label for="scope">Statistics scope</label>
<select id="scope">
  <option>Party</option>
  <option>Alliance</option>
</select>
```

`select` uses LookingGrass's up and down arrows. The expanded list also matches LookingGrass's select: it appears in a rounded popover, the selected item has a check mark before it, the hovered option is highlighted, and the system dropdown menu is no longer used. This is done with Chromium's customizable `select` (`appearance: base-select`), so an `option` can also contain elements such as icons. An `optgroup` is shown as a light group heading. A list box with `multiple`, or with a `size` greater than 1, keeps the browser's original look.

Other input types are styled as well:

- A `type="search"` input has a magnifier icon in front, and its clear button uses LookingGrass's cross.
- `type="number"` uses tabular numbers and doesn't show the system's up and down arrows, but you can still change the value with the arrow keys.
- Date and time inputs use LookingGrass's calendar and clock icons, and the part being edited is shown in the selected-text color. The calendar that opens, however, is provided by the system and can't be restyled.
- The button in `type="file"` is shown as a secondary button.
- `type="color"` is shown as a swatch as tall as an input.

## Checkboxes, switches and progress bars

Checkboxes and radio buttons are lime when selected. Add `role="switch"` to a checkbox and it's displayed as a switch:

```html
<label><input type="checkbox" checked> Show healing</label>
<label><input type="checkbox" role="switch"> Hide the overlay outside combat</label>
```

The difference between a checkbox and a switch is what users expect of them. A switch suits a setting that takes effect as soon as it's changed, while a checkbox suits an option that only takes effect after clicking "Save".

Sliders, `progress` and `meter` use LookingGrass's colors. A `progress` without a `value` means the progress is unknown, and shows a short segment sliding back and forth. If the system has reduced motion turned on, it shows a full bar that fades in and out instead:

```html
<progress value="40" max="100"></progress>
<progress></progress>
```

## Settings pages: panels and settings rows

The settings page is one of the most common pages for a plugin. The base styles provide two class names for building the same layout as LookingGrass's settings:

- `.mojito-panel` is a container with a border and a 12px radius, used to wrap a group of settings.
- `.mojito-field` is one row of settings, with the label and description on the left and the control on the right. Dividers are added automatically between adjacent settings.

```html
<form class="mojito-panel">
  <div class="mojito-field">
    <div><label for="scope">Statistics scope</label><small>Who is counted in overlays and records.</small></div>
    <select id="scope"><option>Party</option><option>Alliance</option></select>
  </div>
  <div class="mojito-field">
    <div><label for="hide">Hide the overlay outside combat</label><small>Fades out 10 seconds after leaving combat.</small></div>
    <input id="hide" type="checkbox">
  </div>
</form>
<button data-variant="primary">Save</button>
```

The first child of `.mojito-field` is the label and description, in which `small` is shown as the description text below the label. The last child is the control.

Clicking the label or description on the left does not operate the control; only clicking the control itself does. The label still needs `for` to point at the control, which gives the control its name.

A setting with a single switch can instead wrap the whole row in `<label class="mojito-field">`. Clicking anywhere on the row flips the switch, and the row is tinted on hover and press, the same as the switch rows in LookingGrass's own settings. The wrapping `label` already gives the switch its name, so no `for` is needed; write the title in a `span` or similar, and do not nest another `label` inside. When the switch is disabled, the row does not react to clicks and has no tint.

```html
<form class="mojito-panel">
  <label class="mojito-field">
    <div><span>Hide the overlay outside combat</span><small>Fades out 10 seconds after leaving combat.</small></div>
    <input type="checkbox" role="switch">
  </label>
</form>
```

A panel can also have a title row. `.mojito-panel > header` is the panel's title row, and the last element in it is shown on the right, which you can use for action buttons:

```html
<section class="mojito-panel">
  <header>
    <h3>Notifications</h3>
    <button data-variant="ghost">Reset all</button>
  </header>
  <div class="mojito-field">…</div>
</section>
```

`label`, `fieldset` and `legend` are styled as well.

### Collapsible sections

`details` and `summary` are displayed as a collapsible section identical to LookingGrass's “高级” (Advanced) settings. It animates as it expands and collapses, and the arrow rotates with it:

```html
<details>
  <summary>Advanced</summary>
  <div class="mojito-field">…</div>
</details>
```

If the plugin controls the collapsed content itself, you can put `<span class="mojito-chevron">` in a button with `aria-expanded`. This arrow also rotates with the value of `aria-expanded`.

## Tables

A `table` has header styles, a row height of 36px, highlighted rows on hover, and tabular numbers. For number columns, add `data-align="end"` to `th` and `td` to right-align them:

```html
<table>
  <thead>
    <tr>
      <th>Character</th>
      <th data-align="end" aria-sort="descending"><button>Damage</button></th>
      <th data-align="end" aria-sort="none"><button>DPS</button></th>
    </tr>
  </thead>
  <tbody>
    <tr><td>Warrior of Light</td><td data-align="end">1,204,880</td><td data-align="end">10,040</td></tr>
  </tbody>
</table>
```

A sortable header is written as `<th aria-sort="…"><button>…</button></th>`. For the column currently used for sorting, write `ascending` or `descending`, and the header shows an arrow for the direction. For the other sortable columns, write `none`, and the sort mark only appears on hover. In right-aligned columns, the arrow appears on the left of the label so that the label still lines up with the numbers.

The base styles only handle display. The plugin has to handle sorting itself: when a header is clicked, reorder the table rows and update the `aria-sort` of each column.

## Lists, description lists and empty states

### Lists

In `<ul class="mojito-list">`, each `li` is a row. Rows are separated by dividers, and the whole list has a border and rounded corners. Inside a `.mojito-panel`, the list no longer shows its own border. In a row, `strong` is the title and `small` is the description below it:

```html
<ul class="mojito-list">
  <li aria-current="true"><strong>Titan (Extreme)</strong><small>2 min 31 s · Cleared</small></li>
  <li><strong>Titan (Extreme)</strong><small>4 min 02 s · Wipe</small></li>
</ul>
```

A row with `aria-selected="true"` or `aria-current` is shown as selected. If a row contains only one link or button, the row is highlighted when the pointer hovers over it.

### Description lists

`<dl>` lays labels and values out in two columns. The label column is 96px wide and uses light text. When needed, you can wrap each `dt` and `dd` pair in a `<div>`:

```html
<dl>
  <dt>Zone</dt><dd>The Lower Decks, Limsa Lominsa</dd>
  <dt>Duration</dt><dd>2 min 31 s</dd>
</dl>
```

If you want the label above and the value below, flowing into multiple columns depending on the width, add `.mojito-facts` to the `<dl>` and write each pair as `<div><dt>…</dt><dd>…</dd></div>`:

```html
<dl class="mojito-facts">
  <div><dt>Total damage</dt><dd>1,204,880</dd></div>
  <div><dt>DPS</dt><dd>10,040</dd></div>
</dl>
```

### Empty states

When a page has nothing to show, use `.mojito-empty` to explain why instead of leaving a blank area. It's centered and uses light text. Write the title in an `h3`, then the description in a `p`, and finally put the buttons in a `div`:

```html
<div class="mojito-empty">
  <h3>No combat records yet</h3>
  <p>Records will appear here after you enter combat.</p>
  <div><button>Import records</button></div>
</div>
```

## Tags, badges and hints

### Status tags

`.mojito-chip` is a tag that shows a status or a role. Set its type with `data-tone="ok|warn|danger|tank|healer|dps"`:

```html
<span class="mojito-chip" data-tone="ok">Connected</span>
<span class="mojito-chip" data-tone="warn">Waiting for the game</span>
<span class="mojito-chip" data-tone="healer">Healer</span>
```

A status tag has a mark in front: ○ for neutral, ● for normal, △ for needs attention, and × for failure. This way, users who can't tell the colors apart can still read the status from the mark. Use `data-mark="check|cross|dash|dot|ring|triangle|none"` to switch to another mark, for example a check mark for a kill, so you don't need to write symbols such as ✓ or ✕ in the tag's text. Role tags have no mark.

### Badges

`.mojito-badge` is a tag one size smaller than a status tag, for things like "Recommended" or "2 updates available". It has no mark, and you can set its type with `data-tone="ok|warn|danger"`. To show a status, use `.mojito-chip`.

### Caption text and callouts

`.mojito-secondary` is caption text. `.mojito-callout` is a block of hint text, and you can set its type with `data-tone="warn|danger"`:

```html
<p class="mojito-secondary">The change takes effect the next time you enter an instance.</p>
<div class="mojito-callout" data-tone="warn">Not connected to the game. The data may be incomplete.</div>
```

## Switching views

The base styles provide two ways to switch, and they serve different purposes:

- `.mojito-segmented` is a few options side by side, used to switch views within the same page or to choose a value for a setting. It can contain buttons with `aria-pressed`, or `label` elements that contain radio buttons. The selected item is lime.
- `.mojito-tabs` is a set of tabs for switching between several pages. It contains buttons or links, and the current one has `aria-selected="true"` or `aria-current="page"`.

```html
<div class="mojito-segmented">
  <label><input type="radio" name="range" checked> This fight</label>
  <label><input type="radio" name="range"> All</label>
</div>

<nav class="mojito-tabs">
  <a href="./overview.html" aria-current="page">Overview</a>
  <a href="./timeline.html">Timeline</a>
</nav>
```

If you're only switching views within the same page, use `.mojito-segmented`.

## Popovers, menus and hints

### Popovers

Add the `popover` attribute to an element, then add `popovertarget` pointing to it on a button, and clicking the button opens the popover:

```html
<button popovertarget="jobs">Jobs</button>
<div id="jobs" popover>
  <button aria-pressed="true">Paladin</button>
  <button aria-pressed="false">Warrior</button>
</div>
```

The popover appears below the button and is left-aligned with it. If there isn't enough room below, it moves above automatically, and if there isn't enough room on the right, it becomes right-aligned. Pressing Esc or clicking elsewhere closes it. Its look is the same as LookingGrass's popovers. All of this comes from built-in browser features (the `popover` attribute and CSS anchor positioning), so no extra scripts or third-party libraries are needed.

If you open a popover from a script, pass in the button that opens it. Otherwise the popover doesn't know which button to align with:

```ts
const button = document.querySelector<HTMLButtonElement>('#jobs-button')!
const popover = document.querySelector<HTMLElement>('#jobs')!
popover.showPopover({ source: button })
```

### Menus

Put buttons with `role="menuitem"` inside `<div popover role="menu">`, and you get a menu identical to LookingGrass's “更多操作” (More actions):

```html
<button data-icon data-variant="ghost" popovertarget="more" aria-label="More actions"><svg class="lucide">…</svg></button>
<div id="more" popover role="menu">
  <button role="menuitem">Export records<kbd>Ctrl E</kbd></button>
  <button role="menuitemcheckbox" aria-checked="true">Show pets</button>
  <hr>
  <button role="menuitem" data-variant="danger">Delete record</button>
</div>
```

Icons in menu items are 16px and light-colored. A `small` or `kbd` at the end is shown on the right, which you can use for shortcuts. Add `data-variant="danger"` to dangerous actions, put them at the end of the menu, and separate them from the rest with an `<hr>`. `role="menuitemcheckbox"` with `aria-checked` makes a toggle item, and a check mark appears in front of it when it's selected. An `h3` can be used as a group heading. Keyboard behavior, such as moving with the arrow keys and closing the menu after a selection, has to be handled by the plugin.

### Hints

Write a `<span popover="hint">`, then add an `interestfor` attribute pointing to it on an element. When the pointer rests on the element or keyboard focus moves to it, a hint with a dark background and light text appears directly below the element:

```html
<button data-icon data-variant="ghost" interestfor="tip" aria-label="Help"><svg class="lucide">…</svg></button>
<span id="tip" popover="hint">Damage after splitting by the buffs received</span>
```

A `small` inside a hint is shown as lighter secondary text. If the position of the hint has to be decided by the plugin, for example a curve readout that follows the pointer, use `role="tooltip"`, which looks the same as the one above.

## Dialogs

A `dialog` fades in and out when it opens and closes, and the backdrop behind it appears and disappears gradually. Write confirmation dialogs with LookingGrass's structure: put the title and a one-line description in `<header>`, and the action buttons in `<footer>`. The buttons are right-aligned, with the main action last. All of this can also go inside a `<form method="dialog">`:

```html
<dialog id="confirm-clear">
  <form method="dialog">
    <header>
      <h2>Clear combat records</h2>
      <p>All saved records will be deleted. This can't be undone.</p>
    </header>
    <footer>
      <button value="cancel">Cancel</button>
      <button value="clear" data-variant="danger">Clear</button>
    </footer>
  </form>
</dialog>
```

Open the dialog with `showModal()`, and only then does the backdrop appear behind the page. Clicking a button in a `<form method="dialog">` closes the dialog and writes the button's `value` to `returnValue`:

```ts
const dialog = document.querySelector<HTMLDialogElement>('#confirm-clear')!
dialog.addEventListener('close', () => {
  if (dialog.returnValue === 'clear') clearRecords()
})
dialog.showModal()
```

## Text

`code`, `pre`, `kbd` (keys), `mark`, `blockquote` and lists are all styled, so you can just write ordinary HTML.

## Class name overview

The base styles provide the following class names:

- `.mojito-panel`: a container with a border and a 12px radius.
- `.mojito-panel > header`: the panel's title row. The last element in it is shown on the right, which you can use for action buttons.
- `.mojito-field`: one row of settings, with the label and description on the left and the control on the right. Dividers are added automatically between adjacent settings.
- `.mojito-chip`: a tag that shows a status or a role. Set its type with `data-tone="ok|warn|danger|tank|healer|dps"` and change its mark with `data-mark`.
- `.mojito-badge`: a tag one size smaller than a status tag, with no mark. Set its type with `data-tone="ok|warn|danger"`.
- `.mojito-secondary`: caption text.
- `.mojito-callout`: a block of hint text. Set its type with `data-tone="warn|danger"`.
- `.mojito-segmented`: a few options side by side, used to switch views within the same page or to choose a value for a setting.
- `.mojito-tabs`: tabs for switching between several pages.
- `.mojito-empty`: the explanation shown when there is no content.
- `.mojito-list`: a list with dividers, a border and rounded corners.
- `.mojito-facts`: used on `<dl>`, with labels above values, flowing into multiple columns depending on the width.
- `.mojito-chevron`: an arrow placed in a button with `aria-expanded`, which rotates as the section expands and collapses.
- `.mojito-spinner`: the loading icon.

## Kinds of pages

A plugin's pages are shown inside the LookingGrass window. LookingGrass displays the parts around the page, and the plugin is responsible for what's inside it. For how to register these pages, see [Pages](./pages.md).

| Page | What LookingGrass shows | What the plugin needs to do |
| --- | --- | --- |
| Sidebar feature page | The page has no frame. Above the page is the LookingGrass page header, which shows the page name, and also the plugin name if the page name differs from it. On the right of the header there is a button: “插件设置” (Plugin settings) if the plugin has a settings page, otherwise “插件详情” (Plugin details). | Use `--mojito-bg` as the background and `--mojito-space-page` as the padding. The page has a fixed height, so scroll inside the page when there's a lot of content. The header already shows the title, so don't write it again in the page. Start directly with the toolbar or the content. |
| Home panel | The frame has a border and a 12px radius, with a title strip on top that shows the plugin name and “首页面板” (Home panel). | Same as the sidebar feature page. The panel has limited height, so put the most important numbers at the top, and scroll inside the panel when there's a lot of content. |
| Plugin settings page | The frame has a border and a 12px radius. Above the frame it shows the plugin's icon, name, source, version and status, along with the “打开功能页面” (Open feature page, when the plugin has a sidebar feature page) and “插件详情” buttons. | Same as the sidebar feature page. Wrap each group of settings in a `.mojito-panel`, with each setting in one `.mojito-field` row. Put the save button at the bottom, and only one primary button on the whole page. |

Because the frame, title and radius are all displayed by LookingGrass, the page doesn't need to draw its own frame, radius or shadow. Once the base styles are included, the background and padding are already set.

While a page is loading, has failed to load, or its plugin has been disabled, LookingGrass shows the corresponding state in place of the page, and the plugin doesn't need to handle it. However, the page should show its background as soon as possible and not stay blank for long. When LookingGrass opens one of its own popovers, it temporarily replaces the plugin page with a screenshot. This is normal.

## Overlays

An overlay is shown on top of the game screen, and its styling differs from pages in the LookingGrass window in a few ways. For how to register an overlay, see [Overlays](./overlays.md).

- **Colors shouldn't depend on the theme.** Overlays also have the `--mojito-*` variables, and they also change with the light and dark themes, but the game screen doesn't change with them. So don't fill the whole window with `--mojito-bg`. Fonts, font sizes, radii, role colors and status colors can be used as usual.
- **The background should be transparent.** The base styles set a background and padding on the page. If an overlay references the base styles, you usually need to set the background of `html` and `body` back to transparent:

  ```css
  html,
  body {
    background: transparent;
  }
  ```

- **Only drawn content responds to clicks.** Overlays use a transparent background by default. When the background is transparent and mouse pass-through isn't turned on, only the places where something is drawn respond to clicks. That includes controls, elements with `cursor: pointer`, elements with a background color or image, borders, text, images, and opaque pixels on a canvas. A click anywhere else goes straight to the game. So add backgrounds only to the parts that are interactive or that need a backing.
- **Text must be clearly readable.** Text on an overlay has to be readable on all kinds of game scenes. You can use white text with a shadow, or add a translucent backing. Don't use a font size below 12px, and use tabular numbers for figures.

OverlayPlugin-compatible overlays are pages written by third parties, and LookingGrass doesn't provide these variables for them. See [OverlayPlugin-compatible overlays](./overlayplugin.md) for details.

## Icons

Please use the same [Lucide](https://lucide.dev) icons as LookingGrass. React projects can use `lucide-react`, other projects can use `lucide`, or you can copy the SVG directly. Keep the stroke width at the default of 2 and use `currentColor` for the color, so the icon follows the text color.

The base styles set Lucide icons (`svg.lucide`) in buttons to 14px, and those in large buttons to 16px. Don't use characters such as ←, ▶ and ✕, or emoji, in place of icons. Their size and position differ from font to font.

## Reading colors in JavaScript

CSS variables can only be used directly in CSS. If you draw on a canvas, or use a chart library that takes color values, you need to read the variable values in JavaScript. The variables are defined on the root element, so you can read them with `getComputedStyle`:

```ts
const token = (name: string) =>
  getComputedStyle(document.documentElement).getPropertyValue(`--mojito-${name}`).trim()

const canvas = document.querySelector('canvas')!
const ctx = canvas.getContext('2d')!

function draw() {
  ctx.clearRect(0, 0, canvas.width, canvas.height)
  ctx.strokeStyle = token('chart-grid')
  ctx.strokeRect(0.5, 0.5, canvas.width - 1, canvas.height - 1)
  ctx.fillStyle = token('fg')
  ctx.font = `${token('text-xs')} ${token('font-sans')}`
  ctx.fillText('DPS', 8, 16)
}
draw()
```

Content on a canvas doesn't change with the theme automatically, so you need to redraw it when the theme changes. LookingGrass currently has only the light and dark themes, so a change in `prefers-color-scheme` means the theme has changed. The `prefers-color-scheme` in the page stays in sync with the theme the user chose in the LookingGrass settings:

```ts
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', draw)
```

## What is and isn't guaranteed

When LookingGrass updates, a plugin's pages don't need to change with it. To make this possible, LookingGrass guarantees the following. In contract version 1, none of these will be removed or renamed:

- The names and purposes of the `--mojito-*` variables, and `--mojito-contract`.
- The address of `/host/mojito-base.css`; the fact that its rules are all in the `mojito` layer and the plugin's styles always take precedence over it; and its class names (`.mojito-panel`, `.mojito-field`, `.mojito-chip`, `.mojito-secondary`, `.mojito-callout`, `.mojito-segmented`, `.mojito-tabs`, `.mojito-empty`, `.mojito-facts`, `.mojito-chevron`, `.mojito-badge`, `.mojito-list`, `.mojito-spinner`); the styles for the `data-variant`, `data-size`, `data-tone`, `data-icon` and `data-align` attributes; the styles for `role="switch"`, `role="tooltip"`, `role="menu"` and the menu item roles, `aria-pressed`, `aria-sort`, `aria-busy` and `popover`; and the styles for `header` and `footer` in `dialog`.
- The font address `/host/fonts/`.

The following may change, so don't depend on them:

- Concrete color values, which change with the theme and with LookingGrass updates.
- The variables and class names used by LookingGrass's own interface. Plugin pages can't read them either.
- The exact dimensions of the frame LookingGrass displays around a page, such as the height of the title strip.

## Checklist

When a page is finished, you can go through this checklist:

- [ ] The page has no hard-coded color values. All colors come from `--mojito-*` variables.
- [ ] You've checked it in both the light and dark themes.
- [ ] The page has no frame, radius or shadow of its own, and no large heading that repeats the page title.
- [ ] Clickable controls use an 8px radius and containers use a 12px radius. The pill shape is only for statuses, tags, switches and avatars.
- [ ] Controls in the same row have the same height, and each area has at most one primary button.
- [ ] Statuses come with text, Chinese text is no smaller than 12px, and figures use tabular numbers.
- [ ] When there's a lot of content, the page scrolls inside itself and doesn't show two layers of scrollbars.
- [ ] Overlays don't fill their whole background, and a click on a transparent area goes through to the game.

## Example

For a complete example, see [plugin-views](https://github.com/thewakingsands/mojito-plugins/tree/main/examples/plugin-views), which includes a settings page, a home panel and an overlay with a transparent background.
