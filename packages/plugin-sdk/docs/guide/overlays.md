# 悬浮窗

悬浮窗是显示在游戏画面上方的小窗口，例如战斗中实时显示的伤害统计，或者副本机制的倒计时。玩家在游戏中不方便切换窗口，悬浮窗让插件可以把最需要的信息直接放在游戏画面上。

悬浮窗的页面与上一章介绍的功能页一样，都是插件包中的 HTML 文件，也同样通过 `connectView()` 与后台通信。不同的是，悬浮窗显示在游戏画面上，有几件事需要特别考虑：

- 用户可以为同一种悬浮窗添加多个窗口，并分别决定每个窗口的位置、大小和显示方式。
- 悬浮窗默认使用透明背景，没有画出内容的地方，点击会直接传给游戏。
- 悬浮窗下面是不断变化的游戏画面，文字需要在各种背景上都清晰可读。

本章依次介绍这些内容。阅读本章之前，请先阅读[页面](./pages.md)和[页面与后台通信](./views.md)。

如果用户安装你的插件主要是为了添加悬浮窗、模板或皮肤，请在 `plugin.json` 中写 `"category": "overlay"`，插件仓库会把它列在“悬浮窗”中。插件也可以带有后台逻辑或设置页。反过来，以统计、日志、语音等功能为主、顺便提供悬浮窗的插件，仍然写 `"category": "feature"`。一个插件只能选一种，见[主要用途](../reference/manifest.md#category)。

## 注册悬浮窗

后台用 `context.ui.registerOverlay` 注册悬浮窗。它和注册功能页一样需要 `ui.register` 权限，参数也类似，但没有 `placement` 和 `icon`，并且需要提供悬浮窗默认的尺寸 `defaultSize`：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  let count = 0
  context.views.set('counter', count)
  const timer = setInterval(() => context.views.set('counter', ++count), 1000)
  context.signal.addEventListener('abort', () => clearInterval(timer))

  await context.ui.registerOverlay({
    id: 'counter',
    name: '计数器',
    entry: 'overlay.html',
    defaultSize: { width: 240, height: 120 },
  })
}
```

`defaultSize` 的宽度和高度单位为像素，都需要是 64 到 8192 之间的整数。它只决定新添加的悬浮窗有多大，用户之后可以随意调整。

`id` 的写法与功能页相同，并且与功能页共用同一组 ID，所以一个悬浮窗不能与同一个插件的功能页使用相同的 ID。`name` 会显示在“悬浮窗”页的列表中，用户靠它分辨不同的悬浮窗。

悬浮窗的页面 `overlay.html` 订阅 `counter`，把计数显示出来：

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

`src/overlay.ts` 与上一章功能页的脚本相同：调用 `connectView()`，订阅 `counter`，把收到的值写入 `<output>`。`<script>` 上的 `nonce` 属性是使用 Vite 开发服务器时需要的，原因见[开发与调试](./debugging.md#使用开发服务器)。这个页面没有设置任何背景，所以在游戏画面上，只有白色的数字是可见的。后文会解释这里为什么使用带阴影的白色文字。

## 悬浮窗的实例

`registerOverlay` 注册的是一**种**悬浮窗，它本身不会在屏幕上打开任何窗口。屏幕上的每一个悬浮窗窗口，称为这种悬浮窗的一个**实例**。

- 用户第一次安装插件、并且插件成功启动以后，透镜草会为插件当时已经注册的每一种悬浮窗，自动添加一个实例。
- 用户可以在透镜草的“悬浮窗”页中点击“添加悬浮窗”，为任意一种悬浮窗添加更多的实例；也可以在每个实例的“更多操作”菜单中选择“删除此悬浮窗”。
- 插件更新时，透镜草不会自动添加实例。如果新版本增加了一种悬浮窗，需要用户自己在“悬浮窗”页中添加。

因为只有首次安装时注册的悬浮窗才会自动添加实例，请在 `activate` 中注册所有的悬浮窗，不要等到某个条件满足以后再注册。

每个实例都是一个独立的窗口，加载自己的一份页面。例如，用户添加了两个“计数器”实例，屏幕上就会有两个窗口，各自运行一份 `overlay.html`。它们订阅同一个 channel，所以会显示同样的计数。

### 实例的生命周期

悬浮窗页面的生命周期与功能页有所不同：

- 只要插件在运行，并且注册了这种悬浮窗，每个实例的页面就会一直存在。
- 用户隐藏悬浮窗，或者悬浮窗因为“仅在战斗中显示”这类条件被暂时隐藏时，页面不会被销毁，仍然在运行。
- 插件停止时，所有实例的窗口都会关闭；插件重新启动并再次注册悬浮窗以后，透镜草会重新打开这些窗口，页面也会重新加载。
- 插件取消某种悬浮窗的注册时，这种悬浮窗所有实例的窗口都会关闭，但实例本身仍然保留在“悬浮窗”页的列表中，插件再次注册这种悬浮窗时就会重新打开。

所以，与功能页一样，需要保留的状态请放在后台。

### 区分不同的实例

有时，用户希望同一种悬浮窗的不同实例显示不同的内容。例如，一个实例显示整场战斗的统计，另一个只显示最近 15 秒的统计。这时，页面可以通过 `view.identity.instanceId` 区分自己是哪个实例。实例的 ID 由透镜草在添加实例时生成，之后一直保持不变，即使透镜草重新启动也是如此，所以可以用它保存每个实例自己的设置。

页面调用命令时，后台的 `handler` 会收到调用者的身份，其中就有 `instanceId`。后台可以据此为每个实例分别保存设置：

```ts
import { pluginError } from '@ffcafe/mojito-plugin-sdk/errors'

await context.views.onCommand('get-mode', async (_value, view) => {
  return (await context.config.get(`mode:${view.instanceId}`)) ?? 'total'
})
await context.views.onCommand('set-mode', async (value, view) => {
  if (value !== 'total' && value !== 'recent') throw pluginError('invalid_argument', '未知的显示方式')
  await context.config.set(`mode:${view.instanceId}`, value)
  return value
})
```

悬浮窗的页面在加载时读取自己的设置，用户点击按钮时切换它：

```ts
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'

const view = await connectView()
let mode = await view.command('get-mode', null)
document.querySelector('button')!.addEventListener('click', async () => {
  mode = await view.command('set-mode', mode === 'total' ? 'recent' : 'total')
})
```

`config` 的用法见[配置与存储](./storage.md)。

## 用户控制的选项

在透镜草的“悬浮窗”页中，用户可以为每个实例分别设置以下选项：

| 选项 | 作用 |
| --- | --- |
| “显示” | 是否显示这个悬浮窗。 |
| “锁定” | 锁定以后，悬浮窗不能被拖动。 |
| “鼠标穿透” | 整个窗口都不响应鼠标，所有的点击都会传给游戏。 |

“更多操作”菜单中还有以下选项：

| 选项 | 作用 |
| --- | --- |
| “仅在游戏窗口处于前台时显示” | 切换到其他程序时自动隐藏。透镜草能够判断前台窗口时，才会显示这个选项。 |
| “仅在战斗中显示” | 不在战斗中时自动隐藏。 |
| “过场动画时隐藏” | 游戏播放过场动画时自动隐藏。 |
| “显示拖动条” | 在悬浮窗顶部显示一条拖动条。锁定、鼠标穿透或者编辑时，拖动条会隐藏。 |
| “透明背景” | 是否使用透明背景。 |

新添加的实例默认会显示出来，不锁定，使用透明背景，并且在过场动画时隐藏。悬浮窗总是显示在其他窗口的上方。用户可以点击“编辑悬浮窗”，在游戏画面上拖动悬浮窗来移动位置，或者拖动边角来调整大小；也可以在列表中选中某个实例，直接输入它的位置和大小。

这些选项都由用户控制，插件无法通过 API 读取或修改它们。所以，悬浮窗的页面不需要自己实现“战斗外隐藏”这类功能；如果确实需要，请先确认透镜草提供的选项不能满足需求。另外，用户随时可能调整悬浮窗的大小，所以请让页面的布局随窗口的大小变化，不要假设窗口一定是 `defaultSize` 的尺寸。

## 透明背景与点击

悬浮窗默认使用透明背景。在背景透明、并且没有开启鼠标穿透时，只有画出了内容的地方才会响应点击，包括：

- 控件，以及设置了 `cursor: pointer` 的元素；
- 有背景色或者背景图片的元素，以及边框；
- 文字和图片；
- 画布上不透明的像素。

点击其他地方时，点击会直接传给游戏。这样，悬浮窗中透明的部分不会挡住玩家在游戏中的操作。

所以，请只为需要交互、或者需要衬底的部分添加背景。如果给 `body` 设置了背景色，整个窗口都会挡住游戏的点击。

如果用户开启了“鼠标穿透”，整个悬浮窗都不会响应鼠标，页面中的按钮也无法点击。所以，悬浮窗中的按钮只适合放不常用的操作，最重要的信息请让用户不点击也能看到。

## 悬浮窗的样式

### 变量与基础样式

透镜草同样会把 `--mojito-*` 变量加到悬浮窗的页面中，所以悬浮窗也可以使用这些字体、字号、圆角和颜色。不过，变量会随透镜草的浅色和深色主题变化，而游戏画面不会随之变化。所以，悬浮窗的配色不应当依赖主题：请不要用 `--mojito-bg` 铺满整个窗口。字体、字号、圆角、职能颜色和状态颜色则可以正常使用。

悬浮窗也可以引入基础样式 `/host/mojito-base.css`，让其中的按钮、表格等元素与透镜草保持一致。但基础样式会为 `html` 和 `body` 设置背景色，并为 `body` 设置 20px 的内边距，这对悬浮窗通常并不合适。如果引入了基础样式，请把背景改回透明，并按需要调整内边距：

```css
html,
body {
  background: transparent;
}
body {
  padding: 8px;
}
```

### 在游戏画面上保持可读

悬浮窗下面的游戏画面一直在变化，可能是明亮的雪地，也可能是黑暗的副本。为了让文字在任何背景上都清晰可读：

- 可以使用带阴影的白色文字，就像前面的例子那样；也可以在文字下面加一块半透明的衬底。
- 字号不要小于 12px。
- 数字使用等宽数字（`font-variant-numeric: tabular-nums`），这样数字变化时不会左右跳动。

更多的样式要求见[样式指引](./style.md#悬浮窗)。

## 在开发时预览悬浮窗

在开发者工具中运行插件时，悬浮窗不会出现在“悬浮窗”页中，也不会显示在游戏画面上。请在开发插件详情的“视图”一节中找到悬浮窗，点击“预览”。透镜草会打开一个与 `defaultSize` 同样大小的普通窗口，在其中加载悬浮窗的页面。

预览窗口有以下几点不同，测试时请留意：

- 预览窗口是一个普通的窗口，背景不透明，也不会总是显示在其他窗口的上方。
- 每次打开预览，`view.identity.instanceId` 都是一个新的值，所以按实例保存的设置不会保留到下一次预览。

开启了开发者模式以后，正式安装的插件的悬浮窗，也可以在“悬浮窗”页中通过“更多操作”菜单的“打开 DevTools”进行调试。详见[开发与调试](./debugging.md)。

## 兼容 OverlayPlugin 的悬浮窗

为 ACT 和 OverlayPlugin 编写的悬浮窗，也可以作为透镜草的插件运行。这类悬浮窗的注册方式和数据格式都不同，详见[兼容 OverlayPlugin 的悬浮窗](./overlayplugin.md)。透镜草不会为这类悬浮窗提供 `--mojito-*` 变量。

## 小结

- 用 `context.ui.registerOverlay` 注册一种悬浮窗，并提供 `defaultSize`。请在 `activate` 中注册所有的悬浮窗。
- 屏幕上的每个悬浮窗是一个实例。首次安装时，透镜草会自动添加实例，用户也可以添加更多。每个实例运行自己的一份页面，可以用 `view.identity.instanceId` 区分。
- 悬浮窗的显示、锁定、鼠标穿透等选项由用户控制。
- 透明背景上，只有画出内容的地方会响应点击。请只为需要的部分添加背景，并让文字在游戏画面上清晰可读。
