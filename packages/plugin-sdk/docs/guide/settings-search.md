# 设置搜索

透镜草的“设置”页顶部有一个搜索框，按下 Ctrl K 打开的命令面板也能搜索设置。用户想修改某项设置时，往往不记得它在哪一页，直接搜索它的名字是最快的方法。

插件的设置页是插件自己的网页，透镜草并不知道页面中有哪些设置项，所以默认情况下，这些设置项是搜索不到的。设置搜索让插件把设置项的名称和说明告诉透镜草，用户搜索时就能找到它们，选中后直接跳转到插件设置页中的对应位置。

本章假设你已经知道怎样注册页面，以及页面怎样与后台通信。如果还不熟悉，请先阅读[页面](./pages.md)和[页面与后台通信](./views.md)。

## 用户看到什么

在动手之前，我们先看看用户会怎样使用这项功能：

- 在“设置”页的搜索框（提示文字为“搜索设置，支持拼音”）中输入文字时，透镜草自己的设置和插件提交的设置项会一起出现在结果中。插件的设置项按插件分组，每一项的右侧有一个“前往”按钮。
- 在 Ctrl K 命令面板中，插件的设置项出现在“插件设置”一组中，每一项下方显示插件的名称和设置项的说明。

搜索时，透镜草会匹配设置项的标题、说明和插件的名称，也支持拼音和拼音首字母。所以，用户搜索插件的名称，就能列出这个插件提交的所有设置项。插件的设置项没有“已修改”的状态，所以打开“只看已修改”时，它们不会出现在结果中。

用户点击“前往”，或者在命令面板中选中某一项以后，透镜草会打开插件的设置页，并告诉页面用户选中了哪一项。页面需要自己滚动到这一项，并把它突出显示出来。

## 前提：设置页

设置项属于插件的设置页，所以插件需要先注册一个设置页，也就是 `placement` 为 `settings` 的页面：

```ts
await context.ui.registerFeature({ id: 'settings', name: '设置', entry: 'settings.html', placement: 'settings' })
```

只有插件的设置页可用时，它提交的设置项才会出现在搜索结果中。如果插件先提交了设置项、之后才注册设置页，这些设置项会等到设置页注册以后再出现。

开发实例提交的设置项不会出现在设置搜索中，这与开发实例的页面只出现在开发者工具中是一样的。插件正式安装以后，才能在透镜草中搜索到它的设置项。

## 提交设置项

后台用 `context.ui.setPreferenceItems` 提交设置项，这需要 `ui.register` 权限：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  await context.ui.registerFeature({ id: 'settings', name: '设置', entry: 'settings.html', placement: 'settings' })
  await context.ui.setPreferenceItems([
    { id: 'scope', title: '统计范围', description: '悬浮窗和记录中计入哪些人。' },
    { id: 'hide-out-of-combat', title: '战斗外隐藏悬浮窗', description: '脱离战斗 10 秒后淡出。' },
    { id: 'split', title: '分段间隔', description: '' },
  ])
}
```

每个设置项有三个字段：

| 字段 | 说明 |
| --- | --- |
| `id` | 设置项的 ID。用户选中这一项时，页面会收到它，并据此找到对应的设置。它只能使用小写字母和数字，中间可以用点、短横线或下划线分隔，例如 `combat.split-time`。同一次提交中的 `id` 不能重复。 |
| `title` | 设置项的标题，也就是用户在搜索结果中看到的名称。它不能为空。请使用与设置页中完全相同的文字，这样用户跳转过去以后，能立即认出这一项。 |
| `description` | 设置项的说明，会显示在标题下方，也会参与搜索。没有说明时，请传入空字符串。 |

如果参数不符合这些要求，调用会失败，错误码为 `invalid_argument`，之前提交的设置项保持不变。

设置项只在这次激活中有效。插件停止以后，它的设置项会从搜索结果中消失；下次启动时，需要重新提交。所以，请在 `activate` 中提交它们。

### 更新设置项

每次调用 `setPreferenceItems`，都会用新的列表替换之前提交的全部设置项，不会与之前的设置项合并。传入空数组，就会清空所有设置项。

所以，如果设置页的内容会变化，例如用户打开“高级选项”以后，页面会多出几项设置，只需要每次都提交完整的列表：

```ts
import type { PreferenceItem } from '@ffcafe/mojito-plugin-sdk'

async function updatePreferenceItems(advanced: boolean) {
  const items: PreferenceItem[] = [{ id: 'scope', title: '统计范围', description: '悬浮窗和记录中计入哪些人。' }]
  if (advanced) items.push({ id: 'advanced.sample-rate', title: '采样间隔', description: '数值越小，曲线越平滑。' })
  await context.ui.setPreferenceItems(items)
}
```

## 在页面中标记设置项

页面收到的只是设置项的 `id`，它需要自己找到这个 `id` 对应的元素。最简单的做法，是在设置页的 HTML 中，用一个 `data-` 属性把每一项设置和它的 `id` 对应起来：

```html
<form>
  <div class="mojito-field" data-preference="scope">
    <div><label for="scope">统计范围</label><small>悬浮窗和记录中计入哪些人。</small></div>
    <select id="scope"><option>小队</option><option>团队</option><option>所有玩家</option></select>
  </div>
  <div class="mojito-field" data-preference="split">
    <div><label for="split">分段间隔</label><small>单位为秒，0 表示整场不分段。</small></div>
    <input id="split" type="number" value="30">
  </div>
</form>
```

## 响应跳转

用户选中一个设置项以后，透镜草会向设置页发送一个 `navigate-to-preference-item` 事件。页面用 `view.on` 接收它：

```ts
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'

const view = await connectView()

view.on('navigate-to-preference-item', ({ id }) => {
  const field = document.querySelector<HTMLElement>(`[data-preference="${CSS.escape(id)}"]`)
  // 不认识的 id 直接忽略，例如条目刚刚被替换
  if (!field) return
  for (const other of document.querySelectorAll<HTMLElement>('[data-highlighted]')) delete other.dataset.highlighted
  field.dataset.highlighted = ''
  field.scrollIntoView({ block: 'center' })
  field.querySelector<HTMLElement>('input, select')?.focus()
})
```

监听函数做了三件事：

1. 用 `id` 找到对应的元素。`id` 来自用户的选择，所以用 `CSS.escape` 处理以后再放进选择器。
2. 用 `scrollIntoView` 把它滚动到页面中间。设置页通常很长，用户选中的那一项可能在页面下方很远的地方。
3. 把它突出显示，并让其中的输入框获得焦点，这样用户一眼就能看到要修改的是哪一项。

突出显示的样式由页面自己决定，例如：

```css
.mojito-field[data-highlighted] {
  background: var(--mojito-ok-bg);
}
```

`--mojito-ok-bg` 是透镜草提供的颜色变量之一，使用这些变量，突出显示的颜色就能随透镜草的主题变化，详见[样式指引](./style.md)。

如果页面找不到这个 `id`，请直接忽略它。例如，后台刚刚用新的列表替换了设置项，而用户选中的恰好是被删除的那一项。

### 事件什么时候到达

用户每次选中一个设置项，透镜草都会重新打开插件的设置页，等页面通过 `connectView()` 连接上以后，发送一次 `navigate-to-preference-item` 事件。这个事件只会发给设置页，侧栏页面、首页面板和悬浮窗都不会收到它。

所以，这个事件在页面刚刚连接上时就会到达，这时页面可能还没来得及调用 `view.on`。为此，SDK 会先保留没有监听函数接收的事件（每种事件只保留最近的一个），等页面第一次为这种事件注册监听函数时，再把它交给这个函数。即使如此，我们仍然建议在 `connectView()` 之后立即注册监听函数，不要等页面的其他内容（例如从后台读取的设置值）加载完成之后再注册，否则页面会在跳转之前停留在顶部一段时间。

### 使用用户输入的文字

事件的内容中，除了 `id`，还有一个 `keyword`，它是用户在搜索框中输入的文字，已经去掉了前后的空白。用户输入的可能是拼音或拼音首字母，所以它不一定出现在设置项的标题中。大多数页面只需要 `id`。如果你想在页面中提示用户是从哪里跳转过来的，可以使用它：

```ts
view.on('navigate-to-preference-item', ({ id, keyword }) => {
  console.log(id, keyword)
})
```

## 注意事项

- 设置项的标题请与页面中显示的文字保持一致。修改了页面中的文字以后，别忘了同时修改提交的标题。
- 只提交用户可能想搜索的设置。一个只有两三项设置的页面，用户打开以后就能看到全部内容，不一定需要提交设置项。
- 设置项的 `id` 只用于在页面中定位，它不需要与配置的 key 相同，但保持一致可以减少维护的工作量。
- 开发实例的设置项不会出现在搜索中。要在透镜草中测试从搜索跳转的完整过程，需要先[打包](./packaging.md)并安装插件。
