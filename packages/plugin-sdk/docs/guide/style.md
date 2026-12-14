# 样式指引

插件的侧栏功能页、首页面板、设置页和悬浮窗都是独立的网页。透镜草自己的样式和组件不会作用到这些网页上，所以，如果插件什么都不做，它的页面看起来就是浏览器默认的样子：白底黑字、系统字体、系统的按钮。本章介绍透镜草为插件准备的样式工具，以及怎样用它们让插件的页面看起来与透镜草一致。

透镜草为插件准备了以下内容：

- **样式变量**：一组 `--mojito-*` CSS 变量，包含颜色、字号、圆角、控件高度和间距。透镜草会自动把它们加到每个插件页面和悬浮窗中，插件不需要写任何代码。
- **基础样式**：`/host/mojito-base.css`，可以按需引入。引入以后，按钮、输入框、开关、表格等普通的 HTML 元素就会与透镜草的界面看起来一样。
- **字体**：透镜草自带的 Geist 字体。`--mojito-font-sans` 和 `--mojito-font-mono` 已经指向它，中文则使用微软雅黑。

透镜草不提供组件库。插件可以使用任何框架，例如 React、Vue、原生 DOM 或者画布，只要颜色、字号、圆角和尺寸都取自这些变量即可。

## 为什么要使用样式变量

透镜草有浅色和深色两种主题，用户可以在设置中随时切换。假设你在页面中写死了颜色：

```css
.card {
  color: #1f1f1f;
  background: #ffffff;
  border: 1px solid #e5e5e5;
}
```

在浅色主题下，这张卡片看起来没有问题。但用户切换到深色主题以后，透镜草的界面变成了深灰色，你的卡片仍然是一块白色，非常显眼。

把颜色换成变量以后，问题就解决了：

```css
.card {
  color: var(--mojito-fg);
  background: var(--mojito-bg);
  border: 1px solid var(--mojito-border);
}
```

切换主题时，这些变量的值会立即随之变化，卡片也会跟着变成深色，你不需要监听任何事件。同样，透镜草以后调整界面的配色或者增加主题时，使用变量的插件也会自动随之变化。

所以，在插件页面中，颜色、字号、圆角和控件高度都请使用 `--mojito-*` 变量，不要直接写具体的值。

## 只使用变量

如果你不想引入基础样式，或者使用的框架已经有自己的样式，也可以只使用变量。下面我们为一个工具栏中的按钮写样式。

先确定按钮的尺寸。透镜草中控件的默认高度为 30px，可以点击的控件使用 8px 圆角，它们分别对应 `--mojito-control-height` 和 `--mojito-radius-control`：

```css
.toolbar button {
  height: var(--mojito-control-height);
  padding: 0 12px;
  border-radius: var(--mojito-radius-control);
}
```

然后加上字体和颜色。控件中的文字使用 `--mojito-text-sm`（13px），文字的颜色、底色和边框分别使用 `--mojito-fg`、`--mojito-bg` 和 `--mojito-border-strong`：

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

这样写出来的按钮，在两种主题下都与透镜草的次要按钮一致。

在使用变量时，请遵守以下几条约定，它们也是透镜草自己的界面所遵守的：

- **圆角。** 可以点击的控件使用 8px 圆角（`--mojito-radius-control`），容器使用 12px 圆角（`--mojito-radius-panel`）。胶囊形状只用于状态、标签、开关和头像这类用来标明身份或状态的元素，请不要把按钮做成胶囊形状。
- **高度。** 控件的默认高度为 30px（`--mojito-control-height`）。页面的标题栏、工具栏和主要操作按钮都使用这个高度；只有标签写在控件上方的表单，才使用 34px（`--mojito-control-height-large`）。同一行中的控件请保持相同的高度。
- **主按钮。** 每个区域最多只放一个主按钮（`--mojito-primary`），用户一眼就能看出这里最主要的操作是什么。
- **状态和数字。** 表示状态时请配上文字，不要只用颜色区分。数字请使用等宽数字（`font-variant-numeric: tabular-nums`），这样数字变化时不会左右跳动。中文文字不要小于 12px。

## 变量列表

变量的约定版本目前为 1，可以从 `--mojito-contract` 读取。在同一个版本中，变量只会增加，不会被删除或改名。如果确实需要改名，旧的名称会作为别名保留到下一个版本，本页也会注明。

| 变量 | 浅色 / 深色 | 用途 |
| --- | --- | --- |
| `--mojito-font-sans` | Geist，中文使用微软雅黑 | 正文。 |
| `--mojito-font-mono` | Geist Mono | 代码、ID，以及需要对齐的数字。 |
| `--mojito-text-xs` `-sm` `-base` `-lg` `-xl` | 12 / 13 / 14 / 16 / 20px | 依次用于说明文字、控件、正文、标题和大号数字。 |
| `--mojito-radius-small` `-control` `-panel` | 4 / 8 / 12px | 依次用于小标记、可以点击的控件和容器。 |
| `--mojito-control-height` `-large` | 30 / 34px | 控件的高度。 |
| `--mojito-space-page` `-section` `-group` | 20 / 24 / 12px | 依次用于页面的内边距、区块之间的间距和组内的间距。 |
| `--mojito-ease` | | 过渡动画的曲线，配合 150ms 左右的时长使用。 |
| `--mojito-bg` | 白色 / 深灰色 | 页面的底色，与透镜草的外框一致。 |
| `--mojito-bg-subtle` | | 次级区域的底色，例如表头、代码块和未选中的分段。 |
| `--mojito-bg-muted` | | 进度条的轨道和停用状态的填充。 |
| `--mojito-bg-hover` | 半透明 | 行和按钮在悬停时的底色。 |
| `--mojito-border` `-strong` | | 分隔线和输入框的边框。 |
| `--mojito-fg` `-secondary` `-tertiary` | | 依次用于正文、说明文字，以及占位符和次要信息。 |
| `--mojito-accent` | 绿色 / 青柠色 | 链接，以及选中的图标和文字。 |
| `--mojito-focus` | | 焦点框。 |
| `--mojito-primary` `-hover` `-fg` | 青柠色 | 主按钮的底色、悬停时的底色和文字颜色。 |
| `--mojito-ok-bg` `-fg` | | 表示正常的状态。 |
| `--mojito-warn` `-bg` `-fg` | | 表示需要注意的状态。 |
| `--mojito-danger` `-bg` `-fg` | | 表示失败的状态和危险的操作。 |
| `--mojito-tank-bg` `-fg`，以及 `healer`、`dps` | | 防护、治疗和输出职能。 |
| `--mojito-chart-grid` `-axis` | | 图表的网格线和坐标轴。 |
| `--mojito-shadow-raised` `-popover` | | 选中项的投影，以及插件自己的弹出层的投影。 |
| `--mojito-shadow-popover-edge` | | 弹出层顶边的亮线，请与 `-popover` 一起使用：`box-shadow: var(--mojito-shadow-popover-edge), var(--mojito-shadow-popover)`。 |
| `--mojito-shadow-control` `-primary` `-card` | | 依次用于按钮和下拉框边缘的亮线与暗线、主按钮的边缘，以及面板的轻微投影。 |
| `--mojito-border-heavy` | | 复选框的边框，以及输入框悬停时的边框。 |
| `--mojito-bg-strong` `-selected` `-chip` | | 依次用于开关悬停和不可用时的填充、选中项的底色，以及中性标签的底色。 |
| `--mojito-thumb` `--mojito-shadow-thumb` | | 开关的滑块和滑块的投影。 |
| `--mojito-scrim` | | 对话框后方用于压暗页面的遮罩。 |

以 `-bg` 和 `-fg` 结尾的变量请成对使用。在深色主题下，`-bg` 是半透明的，需要放在 `--mojito-bg` 的上面，才能显示出正确的颜色。例如，一个表示“需要注意”的提示块应当这样写：

```css
.notice {
  color: var(--mojito-warn-fg);
  background: var(--mojito-warn-bg);
}
```

## 引入基础样式

只使用变量时，每个按钮、输入框和表格都需要你自己写样式。如果你希望普通的 HTML 元素直接拥有透镜草的外观，可以在页面中引入基础样式：

```html
<link rel="stylesheet" href="/host/mojito-base.css" vite-ignore>
```

引入以后，页面中的 `button` 就是透镜草的次要按钮，`input` 就是透镜草的输入框，`table` 也有了透镜草的表头和行高。你只需要写 HTML，再用少量的属性和类名选择样式。后面的几节会逐一介绍各类控件的写法。

### 地址为什么以 `/` 开头

插件页面的地址形如 `mojito-plugin://runtime/plugin/…`，所以以 `/` 开头的 `/host/mojito-base.css` 会指向 `mojito-plugin://runtime/host/mojito-base.css`。这个文件由透镜草提供，不在你的插件包中。

因为这个文件不在你的项目中，所以请加上 `vite-ignore` 属性。这样，Vite 会保留这个地址原样，不会在构建时处理它，也不会在开发服务器上为它加上挂载路径，开发服务器上的页面也就能正常使用基础样式。

### 覆盖基础样式

基础样式的所有规则都写在一个名为 `mojito` 的 CSS 层（`@layer mojito`）中。按照 CSS 层的规则，不在任何层中的样式总是优先于层中的样式。所以，插件自己写的样式只要不在这个层中，无论选择器多么简单、写在哪里，都会优先于基础样式。

例如，基础样式为 `body` 设置了 `--mojito-space-page` 的内边距。如果你的页面不需要内边距，直接覆盖即可：

```css
body {
  padding: 0;
}
```

你不需要为了覆盖基础样式而提高选择器的优先级，也不需要使用 `!important`。请不要在自己的样式中再声明名为 `mojito` 的层，否则你的规则会与基础样式混在一起，优先级也会随之改变。

### 页面的基础外观

引入基础样式以后，`body` 以 `--mojito-bg` 为底色，并设置了文字的颜色和字体，以及 `--mojito-space-page` 的内边距。标题、段落、链接、`small`、分隔线、`code`、`kbd`、焦点框、选中的文字和滚动条也都有相应的样式。

## 按钮

`button` 默认是次要按钮，边缘有很淡的亮线和暗线，按下时会略微下沉。用 `data-variant` 可以改变按钮的样式，用 `data-size="large"` 可以使用 34px 的高度：

```html
<button data-variant="primary">保存</button>
<button>取消</button>
<button data-variant="ghost">还原默认值</button>
<button data-variant="danger">清除记录</button>
```

| 写法 | 外观 | 适合 |
| --- | --- | --- |
| 不写 `data-variant` | 次要按钮 | 大多数操作。 |
| `data-variant="primary"` | 青柠色的主按钮 | 区域中最主要的一个操作。不可用的主按钮会变成灰色。 |
| `data-variant="ghost"` | 没有边框和底色的按钮 | 次要的、不需要强调的操作。 |
| `data-variant="danger"` | 表示危险的按钮 | 删除、清除这类无法撤销的操作。 |

### 图标按钮

设置 `data-icon` 可以把按钮显示为方形的图标按钮。图标按钮没有文字，请用 `aria-label` 写明它的用途：

```html
<button data-icon data-variant="ghost" aria-label="刷新"><svg class="lucide">…</svg></button>
```

图标的用法见下文的[图标](#图标)。

### 可以按下的按钮

带有 `aria-pressed` 的按钮可以保持按下或抬起的状态，例如“显示角色名”这样的开关，或者职业选择中的各个职业。`aria-pressed="true"` 时按钮为青柠色，`"false"` 时文字比普通按钮略浅：

```html
<button aria-pressed="true">显示角色名</button>
```

点击时，插件需要自己切换 `aria-pressed` 的值：

```ts
const toggle = document.querySelector<HTMLButtonElement>('#show-names')!
toggle.addEventListener('click', () => {
  const pressed = toggle.getAttribute('aria-pressed') !== 'true'
  toggle.setAttribute('aria-pressed', String(pressed))
})
```

### 正在进行的操作

`<span class="mojito-spinner"></span>` 是透镜草的加载图标，颜色与文字相同。按钮的操作正在进行时，请给按钮加上 `aria-busy="true"` 和 `disabled`，按钮的文字前就会出现加载图标；主按钮在这时仍然保持青柠色：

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

### 插件自己绘制的按钮

有些按钮由插件自己绘制，例如列表中的行，或者时间轴上的标记。它们也是 `button`，所以同样会带上按钮的样式。如果它们不需要边缘的线条，请写 `box-shadow: none`；如果不希望按下时移动，请写 `transform: none`。

## 输入框和选择框

`input`、`select` 和 `textarea` 的高度为 30px。指针悬停时，边框的颜色会加深；获得焦点时，会显示强调色的边框和一圈浅色的光晕。

```html
<label for="name">角色名</label>
<input id="name" type="text" placeholder="输入角色名">

<label for="scope">统计范围</label>
<select id="scope">
  <option>小队</option>
  <option>团队</option>
</select>
```

`select` 使用透镜草的上下箭头。展开后的列表也与透镜草的选择框相同：显示在圆角的弹出层中，选中项前有对勾，悬停的选项会高亮，不再使用系统的下拉菜单。这是通过 Chromium 的可定制 `select`（`appearance: base-select`）实现的，所以 `option` 中也可以放入图标等元素。`optgroup` 显示为浅色的分组标题。设置了 `multiple`、或者 `size` 大于 1 的列表框，保持浏览器原有的外观。

其他类型的输入框也有相应的样式：

- `type="search"` 的输入框前面有放大镜图标，清除按钮使用透镜草的叉号。
- `type="number"` 使用等宽数字，不显示系统的上下箭头，但仍然可以用方向键增减数值。
- 日期和时间输入框使用透镜草的日历和时钟图标，正在编辑的部分以选中文字的颜色显示。不过，点开后的日历由系统提供，无法修改它的样式。
- `type="file"` 中的按钮显示为次要按钮。
- `type="color"` 显示为一个与输入框同样高的色块。

## 复选框、开关和进度条

复选框和单选框选中时为青柠色。给复选框加上 `role="switch"`，它就会显示为开关：

```html
<label><input type="checkbox" checked> 显示治疗量</label>
<label><input type="checkbox" role="switch"> 战斗外隐藏悬浮窗</label>
```

复选框和开关的区别在于用户对它的预期：开关适合修改后立即生效的设置，而复选框适合需要再点击“保存”才生效的选项。

滑块、`progress` 和 `meter` 使用透镜草的颜色。没有 `value` 的 `progress` 表示进度未知，会显示一小段来回滑动的进度；如果系统开启了减少动态效果，则改为显示一条完整的、逐渐变淡的进度条：

```html
<progress value="40" max="100"></progress>
<progress></progress>
```

## 设置页：面板和设置行

设置页是插件最常见的页面之一。基础样式提供了两个类名，用来写出与透镜草设置相同的布局：

- `.mojito-panel` 是带有边框和 12px 圆角的容器，用来包住一组设置。
- `.mojito-field` 是一行设置，左边是标签和说明，右边是控件。相邻的设置之间会自动加上分隔线。

```html
<form class="mojito-panel">
  <div class="mojito-field">
    <div><label for="scope">统计范围</label><small>悬浮窗和记录中计入哪些人。</small></div>
    <select id="scope"><option>小队</option><option>团队</option></select>
  </div>
  <div class="mojito-field">
    <div><label for="hide">战斗外隐藏悬浮窗</label><small>脱离战斗 10 秒后淡出。</small></div>
    <input id="hide" type="checkbox">
  </div>
</form>
<button data-variant="primary">保存</button>
```

`.mojito-field` 的第一个子元素是标签和说明，其中的 `small` 显示为标签下方的说明文字；最后一个子元素是控件。

点击左侧的标签和说明不会操作控件，只有点击控件本身才会生效。标签仍然需要用 `for` 关联控件，用来提供控件的名称。

只有一个开关的设置项可以改用 `<label class="mojito-field">` 包住整行，点击这一行的任何位置都会切换开关，悬停和按下时整行会有底色，与透镜草设置中的开关行一致。包住开关的 `label` 已经提供了开关的名称，所以不需要再写 `for`；标题用 `span` 等元素，不要在里面再嵌套 `label`。开关被禁用时整行不会响应点击，也没有底色。

```html
<form class="mojito-panel">
  <label class="mojito-field">
    <div><span>战斗外隐藏悬浮窗</span><small>脱离战斗 10 秒后淡出。</small></div>
    <input type="checkbox" role="switch">
  </label>
</form>
```

面板也可以有标题行。`.mojito-panel > header` 是面板的标题行，其中的最后一个元素会靠右显示，可以用来放操作按钮：

```html
<section class="mojito-panel">
  <header>
    <h3>通知</h3>
    <button data-variant="ghost">全部还原</button>
  </header>
  <div class="mojito-field">…</div>
</section>
```

`label`、`fieldset` 和 `legend` 也都有相应的样式。

### 折叠区

`details` 和 `summary` 显示为与透镜草“高级”设置相同的折叠区，展开和收起时有动画，箭头也会随之旋转：

```html
<details>
  <summary>高级</summary>
  <div class="mojito-field">…</div>
</details>
```

如果折叠的内容由插件自己控制，可以把 `<span class="mojito-chevron">` 放在带有 `aria-expanded` 的按钮中，这个箭头同样会随 `aria-expanded` 的值旋转。

## 表格

`table` 有表头的样式，行高为 36px，悬停的行会高亮，数字使用等宽数字。数字列请在 `th` 和 `td` 上加上 `data-align="end"`，让它们靠右对齐：

```html
<table>
  <thead>
    <tr>
      <th>角色</th>
      <th data-align="end" aria-sort="descending"><button>伤害</button></th>
      <th data-align="end" aria-sort="none"><button>DPS</button></th>
    </tr>
  </thead>
  <tbody>
    <tr><td>光之战士</td><td data-align="end">1,204,880</td><td data-align="end">10,040</td></tr>
  </tbody>
</table>
```

可以排序的表头写作 `<th aria-sort="…"><button>…</button></th>`。当前用于排序的列写 `ascending` 或 `descending`，表头会显示表示方向的箭头；其他可以排序的列写 `none`，只在悬停时显示排序的记号。在靠右对齐的列中，箭头显示在标签的左侧，这样标签仍然能与数字对齐。

基础样式只负责显示，排序本身需要插件自己处理：点击表头时，重新排列表格的行，并更新各列的 `aria-sort`。

## 列表、描述列表和空状态

### 列表

`<ul class="mojito-list">` 中的每个 `li` 是一行。行与行之间有分隔线，整个列表带有边框和圆角；放在 `.mojito-panel` 中时，列表不再显示自己的边框。行中的 `strong` 是标题，`small` 是标题下方的说明：

```html
<ul class="mojito-list">
  <li aria-current="true"><strong>极泰坦歼灭战</strong><small>2 分 31 秒 · 已击杀</small></li>
  <li><strong>极泰坦歼灭战</strong><small>4 分 02 秒 · 全灭</small></li>
</ul>
```

带有 `aria-selected="true"` 或 `aria-current` 的行显示为选中。如果一行中只有一个链接或按钮，指针悬停时这一行会高亮。

### 描述列表

`<dl>` 把标签和值排成左右两列，标签一列宽 96px，使用浅色文字。需要时，可以把每组 `dt` 和 `dd` 放在一个 `<div>` 中：

```html
<dl>
  <dt>区域</dt><dd>利姆萨·罗敏萨下层甲板</dd>
  <dt>持续时间</dt><dd>2 分 31 秒</dd>
</dl>
```

如果希望标签在上、值在下，并根据宽度自动排成多列，请在 `<dl>` 上加上 `.mojito-facts`，每组写作 `<div><dt>…</dt><dd>…</dd></div>`：

```html
<dl class="mojito-facts">
  <div><dt>总伤害</dt><dd>1,204,880</dd></div>
  <div><dt>DPS</dt><dd>10,040</dd></div>
</dl>
```

### 空状态

页面没有内容可以显示时，请用 `.mojito-empty` 说明原因，不要留下一片空白。它居中显示，使用浅色文字。可以先用 `h3` 写标题，再用 `p` 写说明，最后用一个 `div` 放按钮：

```html
<div class="mojito-empty">
  <h3>还没有战斗记录</h3>
  <p>进入战斗以后，记录会显示在这里。</p>
  <div><button>导入记录</button></div>
</div>
```

## 标签、徽标和提示信息

### 状态标签

`.mojito-chip` 是表示状态或职能的标签，用 `data-tone="ok|warn|danger|tank|healer|dps"` 设置类型：

```html
<span class="mojito-chip" data-tone="ok">已连接</span>
<span class="mojito-chip" data-tone="warn">等待游戏</span>
<span class="mojito-chip" data-tone="healer">治疗</span>
```

状态标签前面带有记号：○ 表示中性，● 表示正常，△ 表示需要注意，× 表示失败。这样，即使用户分辨不出颜色，也能从记号看出状态。用 `data-mark="check|cross|dash|dot|ring|triangle|none"` 可以换成其他记号，例如用对勾表示击杀，所以标签的文字中不需要再写 ✓、✕ 之类的符号。职能标签没有记号。

### 徽标

`.mojito-badge` 是比状态标签小一号的标签，例如“推荐”或“2 个可更新”。它没有记号，可以用 `data-tone="ok|warn|danger"` 设置类型。表示状态时，请使用 `.mojito-chip`。

### 说明文字和提示信息

`.mojito-secondary` 是说明文字。`.mojito-callout` 是一段提示信息，可以通过 `data-tone="warn|danger"` 设置类型：

```html
<p class="mojito-secondary">修改将在下次进入副本时生效。</p>
<div class="mojito-callout" data-tone="warn">尚未连接到游戏，数据可能不完整。</div>
```

## 切换视图

基础样式提供了两种切换方式，它们的用途不同：

- `.mojito-segmented` 是几个并排的选项，用于在同一个页面中切换视图，或者为一项设置选择取值。其中可以放带有 `aria-pressed` 的按钮，也可以放包含单选框的 `label`。选中的一项为青柠色。
- `.mojito-tabs` 是用于在几个页面之间切换的标签页，其中放按钮或链接，当前的一项带有 `aria-selected="true"` 或 `aria-current="page"`。

```html
<div class="mojito-segmented">
  <label><input type="radio" name="range" checked> 本场</label>
  <label><input type="radio" name="range"> 全部</label>
</div>

<nav class="mojito-tabs">
  <a href="./overview.html" aria-current="page">概览</a>
  <a href="./timeline.html">时间轴</a>
</nav>
```

如果只是在同一个页面中切换视图，请使用 `.mojito-segmented`。

## 弹出层、菜单和提示

### 弹出层

给元素加上 `popover` 属性，再给按钮加上指向它的 `popovertarget`，点击按钮就会打开这个弹出层：

```html
<button popovertarget="jobs">职业</button>
<div id="jobs" popover>
  <button aria-pressed="true">骑士</button>
  <button aria-pressed="false">战士</button>
</div>
```

弹出层显示在按钮的下方，并与按钮左对齐；下方的空间不够时，会自动移到上方；右侧的空间不够时，会改为右对齐。按 Esc 或者点击其他地方，弹出层就会关闭。它的外观与透镜草的弹出层相同。这些都是浏览器自带的功能（`popover` 属性和 CSS 锚点定位），不需要额外的脚本或第三方库。

如果用脚本打开弹出层，请传入打开它的按钮，否则弹出层不知道要与哪个按钮对齐：

```ts
const button = document.querySelector<HTMLButtonElement>('#jobs-button')!
const popover = document.querySelector<HTMLElement>('#jobs')!
popover.showPopover({ source: button })
```

### 菜单

在 `<div popover role="menu">` 中放入 `role="menuitem"` 的按钮，就能得到一个与透镜草“更多操作”相同的菜单：

```html
<button data-icon data-variant="ghost" popovertarget="more" aria-label="更多操作"><svg class="lucide">…</svg></button>
<div id="more" popover role="menu">
  <button role="menuitem">导出记录<kbd>Ctrl E</kbd></button>
  <button role="menuitemcheckbox" aria-checked="true">显示宠物</button>
  <hr>
  <button role="menuitem" data-variant="danger">删除记录</button>
</div>
```

菜单项中的图标为 16px，使用浅色；写在最后的 `small` 或 `kbd` 会靠右显示，可以用来写快捷键。危险的操作请加上 `data-variant="danger"`，放在菜单的最后，并在它前面用 `<hr>` 隔开。`role="menuitemcheckbox"` 加上 `aria-checked` 可以表示一个开关项，选中时前面会显示对勾。`h3` 可以用作分组的标题。用方向键移动、选中后关闭菜单等键盘操作，需要插件自己处理。

### 提示

写一个 `<span popover="hint">`，再给元素加上指向它的 `interestfor` 属性，指针停留在元素上或者键盘聚焦到元素时，就会在元素的正下方显示一条深色底、浅色字的提示：

```html
<button data-icon data-variant="ghost" interestfor="tip" aria-label="说明"><svg class="lucide">…</svg></button>
<span id="tip" popover="hint">按受到的增益分摊后的伤害</span>
```

提示中的 `small` 会显示为浅色的次要文字。如果提示的位置需要由插件决定，例如随指针移动的曲线读数，请使用 `role="tooltip"`，它的外观与前者相同。

## 对话框

`dialog` 打开和关闭时会淡入淡出，后面的遮罩也会逐渐出现和消失。确认对话框请按照透镜草的结构编写：`<header>` 中放标题和一句说明，`<footer>` 中放操作按钮，按钮靠右排列，主要的操作放在最后。这些内容也可以都放在 `<form method="dialog">` 中：

```html
<dialog id="confirm-clear">
  <form method="dialog">
    <header>
      <h2>清除战斗记录</h2>
      <p>所有保存的记录都会被删除，删除后无法恢复。</p>
    </header>
    <footer>
      <button value="cancel">取消</button>
      <button value="clear" data-variant="danger">清除</button>
    </footer>
  </form>
</dialog>
```

用 `showModal()` 打开对话框，页面后面才会出现遮罩。在 `<form method="dialog">` 中点击按钮，对话框会关闭，并把按钮的 `value` 写入 `returnValue`：

```ts
const dialog = document.querySelector<HTMLDialogElement>('#confirm-clear')!
dialog.addEventListener('close', () => {
  if (dialog.returnValue === 'clear') clearRecords()
})
dialog.showModal()
```

## 文本

`code`、`pre`、`kbd`（按键）、`mark`、`blockquote` 和列表都有相应的样式，写普通的 HTML 即可。

## 类名一览

基础样式提供的类名如下：

- `.mojito-panel`：带有边框和 12px 圆角的容器。
- `.mojito-panel > header`：面板的标题行。其中的最后一个元素会靠右显示，可以用来放操作按钮。
- `.mojito-field`：一行设置，左边是标签和说明，右边是控件。相邻的设置之间会自动加上分隔线。
- `.mojito-chip`：表示状态或职能的标签，用 `data-tone="ok|warn|danger|tank|healer|dps"` 设置类型，用 `data-mark` 更换记号。
- `.mojito-badge`：比状态标签小一号的标签，没有记号，可以用 `data-tone="ok|warn|danger"` 设置类型。
- `.mojito-secondary`：说明文字。
- `.mojito-callout`：一段提示信息，可以通过 `data-tone="warn|danger"` 设置类型。
- `.mojito-segmented`：几个并排的选项，用于在同一个页面中切换视图，或者为一项设置选择取值。
- `.mojito-tabs`：用于在几个页面之间切换的标签页。
- `.mojito-empty`：没有内容时显示的说明。
- `.mojito-list`：带有分隔线、边框和圆角的列表。
- `.mojito-facts`：用于 `<dl>`，标签在上，值在下，并根据宽度自动排成多列。
- `.mojito-chevron`：放在带有 `aria-expanded` 的按钮中，随展开和收起旋转的箭头。
- `.mojito-spinner`：加载图标。

## 各类页面

插件的页面显示在透镜草的窗口中。页面周围的部分由透镜草显示，页面中的内容由插件负责。怎样注册这些页面，见[页面](./pages.md)。

| 页面 | 透镜草显示的内容 | 插件需要做的 |
| --- | --- | --- |
| 侧栏功能页 | 页面没有外框。页面上方是透镜草的页头，显示页面的名称；如果页面名称与插件名称不同，也会显示插件的名称。页头右侧有一个按钮：插件有设置页时为“插件设置”，否则为“插件详情”。 | 以 `--mojito-bg` 为底色，以 `--mojito-space-page` 为内边距。页面的高度是固定的，内容较多时请在页面内部滚动。页头已经显示了标题，页面中请不要再写一遍，直接从工具栏或内容开始。 |
| 首页面板 | 外框带有边框和 12px 圆角，上方有一条标题条，显示插件的名称和“首页面板”。 | 与侧栏功能页相同。面板的高度有限，请把最重要的数字放在最上面；内容较多时，请在面板内部滚动。 |
| 插件设置页 | 外框带有边框和 12px 圆角。外框上方显示插件的图标、名称、来源、版本和状态，以及“打开功能页面”（插件有侧栏功能页时）和“插件详情”按钮。 | 与侧栏功能页相同。请用 `.mojito-panel` 包住每一组设置，每项设置占一行 `.mojito-field`。保存按钮放在底部，整个页面只放一个主按钮。 |

因为外框、标题和圆角都由透镜草显示，所以页面自己不需要再画外框、圆角和阴影。引入基础样式以后，底色和内边距已经设置好了。

页面正在加载、加载失败或者插件已停用时，透镜草会在页面的位置显示相应的状态，插件不需要处理。不过，页面应当尽快显示出底色，不要长时间空白。透镜草打开自己的弹出层时，会暂时用一张截图代替插件页面，这是正常的现象。

## 悬浮窗

悬浮窗显示在游戏画面的上方，它的样式与透镜草窗口中的页面有几点不同。怎样注册悬浮窗，见[悬浮窗](./overlays.md)。

- **配色不应当依赖主题。** 悬浮窗中同样有 `--mojito-*` 变量，它们也会随浅色和深色主题变化，但游戏画面不会随之变化。所以，请不要用 `--mojito-bg` 铺满整个窗口；字体、字号、圆角、职能颜色和状态颜色则可以正常使用。
- **背景应当透明。** 基础样式会为页面设置底色和内边距。如果悬浮窗引用了基础样式，通常需要把 `html` 和 `body` 的背景改回透明：

  ```css
  html,
  body {
    background: transparent;
  }
  ```

- **只有画出内容的地方响应点击。** 悬浮窗默认使用透明背景。背景透明、并且没有开启鼠标穿透时，只有画出了内容的地方会响应点击，包括控件、`cursor: pointer` 的元素、有背景色或背景图片的元素、边框、文字、图片，以及画布上不透明的像素。点击其他地方时，点击会直接传给游戏。因此，请只为需要交互或者需要衬底的部分添加背景。
- **文字需要清晰可读。** 悬浮窗上的文字需要在各种游戏画面上都清晰可读。可以使用带阴影的白色文字，或者加上半透明的衬底；字号不要小于 12px，数字使用等宽数字。

兼容 OverlayPlugin 的悬浮窗是第三方编写的页面，透镜草不会为它们提供这些变量，详见[兼容 OverlayPlugin 的悬浮窗](./overlayplugin.md)。

## 图标

请使用与透镜草相同的 [Lucide](https://lucide.dev) 图标。React 项目可以使用 `lucide-react`，其他项目可以使用 `lucide`，也可以直接复制 SVG。线宽请保持默认的 2，颜色使用 `currentColor`，这样图标会跟随文字的颜色变化。

基础样式会把按钮中的 Lucide 图标（`svg.lucide`）设为 14px，大号按钮中的设为 16px。请不要用 ←、▶、✕ 这类字符或者 emoji 代替图标，它们在不同的字体中大小和位置都不一致。

## 在 JavaScript 中读取颜色

CSS 变量只能在 CSS 中直接使用。如果你在画布上绘图，或者使用需要传入颜色值的图表库，就需要在 JavaScript 中读取变量的值。变量定义在根元素上，可以用 `getComputedStyle` 读取：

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

画布上的内容不会随主题自动变化，所以在主题变化时需要重新绘制。透镜草目前只有浅色和深色两种主题，所以 `prefers-color-scheme` 变化就意味着主题变化了。页面中的 `prefers-color-scheme` 与用户在透镜草设置中选择的主题保持一致：

```ts
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', draw)
```

## 保证与不保证

透镜草更新时，插件的页面不需要随之修改。为此，透镜草对以下内容做出保证。在约定版本 1 中，以下内容不会被删除或者改名：

- `--mojito-*` 变量的名称和用途，以及 `--mojito-contract`。
- `/host/mojito-base.css` 的地址；它的规则都在 `mojito` 层中、插件的样式总是优先于它；以及其中的类名（`.mojito-panel`、`.mojito-field`、`.mojito-chip`、`.mojito-secondary`、`.mojito-callout`、`.mojito-segmented`、`.mojito-tabs`、`.mojito-empty`、`.mojito-facts`、`.mojito-chevron`、`.mojito-badge`、`.mojito-list`、`.mojito-spinner`）；`data-variant`、`data-size`、`data-tone`、`data-icon`、`data-align` 属性的样式；`role="switch"`、`role="tooltip"`、`role="menu"` 及菜单项的 `role`、`aria-pressed`、`aria-sort`、`aria-busy` 和 `popover` 的样式；以及 `dialog` 中 `header` 和 `footer` 的样式。
- 字体的地址 `/host/fonts/`。

以下内容可能会变化，请不要依赖它们：

- 具体的颜色值，它们会随主题和透镜草的更新而变化。
- 透镜草界面自己使用的变量和类名。插件页面也无法读取它们。
- 透镜草为页面显示的外框的具体尺寸，例如标题条的高度。

## 检查清单

页面完成以后，可以按照下面的清单检查一遍：

- [ ] 页面中没有写死的颜色值，所有颜色都来自 `--mojito-*` 变量。
- [ ] 在浅色和深色主题下都检查过一遍。
- [ ] 页面没有自己的外框、圆角和阴影，也没有重复页面标题的大标题。
- [ ] 可以点击的控件使用 8px 圆角，容器使用 12px 圆角；胶囊形状只用于状态、标签、开关和头像。
- [ ] 同一行中的控件高度一致；每个区域最多只有一个主按钮。
- [ ] 状态配有文字；中文文字不小于 12px；数字使用等宽数字。
- [ ] 内容较多时，页面在自己内部滚动，不会出现两层滚动条。
- [ ] 悬浮窗没有铺满背景，点击透明的区域时，点击会传给游戏。

## 示例

完整的示例见 [plugin-views](https://github.com/thewakingsands/mojito-plugins/tree/main/examples/plugin-views)，其中有设置页、首页面板和透明背景的悬浮窗。
