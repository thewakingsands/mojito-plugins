# 教程：战斗计时器

在这个教程中，我们会从一个空目录开始，写一个完整的插件：战斗计时器。玩家进入战斗时，它开始计时；战斗结束时，它停下来，并显示这场战斗持续了多久。计时器显示在透镜草侧栏的一个页面中，也可以作为悬浮窗显示在游戏画面上。用户还可以在插件的设置页中调整它的行为。

完成这个插件的过程中，你会用到插件开发中最常用的几项功能：

- 跟随会话的变化，订阅玩家的游戏状态；
- 用游戏的时钟计时；
- 把后台的状态发布给页面和悬浮窗；
- 用 `context.config` 保存设置；
- 用 Vite 构建插件，并用开发服务器调试。

每一步都会给出需要修改的代码，并解释为什么这样写。最终的完整代码见本页最后的[完整代码](#完整代码)。

::: tip 准备工作
请先完成[快速开始](./quick-start.md)。本教程会沿用其中打开开发者工具、登记和启动插件的方法。

你还需要安装 [Node.js](https://nodejs.org/)。打包插件的工具需要 Node.js 24 或更新的版本，所以建议直接安装它。验证计时功能时需要进入战斗，所以在后面的步骤中，你还需要启动游戏。
:::

## 第 1 步：创建项目

我们用 TypeScript 编写插件，并用 Vite 把后台和页面一起构建到 `dist` 目录中。完成以后，项目的结构如下：

```text
combat-timer/
├─ package.json
├─ plugin.json
├─ tsconfig.json
├─ vite.config.ts
├─ main.html          侧栏页面
├─ overlay.html       悬浮窗
├─ settings.html      设置页
└─ src/
   ├─ shared.ts       后台和页面共用的类型
   ├─ worker.ts       后台
   ├─ timer.ts        侧栏页面和悬浮窗共用的脚本
   └─ settings.ts     设置页的脚本
```

这一步我们只创建项目本身，页面会在后面的步骤中逐个添加。

### 安装依赖

新建一个目录，例如 `D:\combat-timer`，在其中打开终端，运行：

```sh
npm init -y
npm pkg set type=module
npm install --save-dev vite typescript @ffcafe/mojito-plugin-sdk
npm pkg set scripts.dev=vite "scripts.build=vite build" "scripts.typecheck=tsc --noEmit"
```

`@ffcafe/mojito-plugin-sdk` 是透镜草的插件 SDK，它提供了 `PluginContext` 等类型的定义，以及页面中使用的 `connectView()`。仅仅导入 SDK 并不会启动插件，也不会与透镜草建立连接：后台使用的 `context` 是透镜草在启动插件时传入的。

最后一行命令添加了三个脚本：`npm run dev` 启动开发服务器，`npm run build` 构建插件，`npm run typecheck` 检查类型。

### `plugin.json`

在项目的根目录中创建 manifest：

```json
{
  "schemaVersion": 1,
  "id": "example.combat-timer",
  "name": "战斗计时器",
  "version": "0.1.0",
  "apiVersion": "^1.0.0",
  "category": "feature",
  "entry": { "kind": "worker", "path": "entry.mjs" },
  "capabilities": ["session.read", "game.read", "ui.register"],
  "networkOrigins": []
}
```

与快速开始中的 manifest 相比，有几处需要注意：

- `entry.path` 需要写**构建后**的文件名 `entry.mjs`。我们会把 `dist` 目录登记到透镜草中，透镜草读取的是其中构建好的文件，而源码 `src/worker.ts` 不会出现在 `dist` 中。
- `capabilities` 中声明了这个插件需要的全部权限：读取会话需要 `session.read`，读取玩家的战斗状态需要 `game.read`，注册页面和悬浮窗需要 `ui.register`。它们都是普通权限，用户安装插件时就会一并授予。保存设置使用的 `context.config` 不需要权限。
- `category` 仍然写 `"feature"`。这个插件后面会添加悬浮窗，但用户安装它主要是为了侧栏中的计时功能。`category` 按主要用途选择，见[主要用途](../reference/manifest.md#category)。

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

构建由 Vite 完成，TypeScript 只负责检查类型，所以这里设置了 `noEmit`。`moduleResolution` 设为 `bundler` 以后，TypeScript 才能找到 `@ffcafe/mojito-plugin-sdk/view` 这样的子路径。`vite.config.ts` 由 Vite 自己读取，不需要包含在检查的范围内。

### `vite.config.ts`

```ts
import { copyFile } from 'node:fs/promises'
import { defineConfig } from 'vite'

const hmr = false

export default defineConfig(({ command }) => ({
  // 构建结果使用相对路径；开发服务器的路径和登记开发来源时填写的挂载路径一致
  base: command === 'serve' ? '/combat-timer/' : './',
  // 透镜草把这个占位符换成页面的 nonce，开发服务器上的脚本才能运行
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
      // 保留后台的 activate 导出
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
      // 不使用 HMR 时，去掉 Vite 自动加入的 HMR 客户端
      transformIndexHtml: {
        order: 'post',
        handler: (html) => (hmr ? html : html.replace(/<script\b[^>]*\/@vite\/client"[^>]*><\/script>/g, '')),
      },
    },
    {
      name: 'mojito-manifest',
      apply: 'build',
      // 把 manifest 复制进构建结果
      closeBundle: () => copyFile('plugin.json', 'dist/plugin.json'),
    },
  ],
}))
```

这份配置中与构建有关的部分是：

- `input` 列出要构建的文件。现在只有后台 `src/worker.ts`，后面添加页面时，我们会在这里加上相应的 HTML 文件。
- `entryFileNames` 把后台的构建结果命名为 `entry.mjs`，与 manifest 中的 `entry.path` 一致；其他脚本都放在 `assets` 目录中。
- `preserveEntrySignatures: 'strict'` 让构建结果保留 `activate` 导出。Vite 构建网页时，默认不会保留入口文件的导出；没有这一项，`entry.mjs` 中就没有 `activate`，插件也就无法启动。
- `mojito-manifest` 在构建完成后把 `plugin.json` 复制到 `dist` 中。这样，`dist` 目录本身就是一个完整的插件。

`base`、`html.cspNonce`、`server` 和 `mojito-dev-pages` 都是为开发服务器准备的，我们会在[第 8 步](#第-8-步-使用开发服务器)中用到它们。

## 第 2 步：跟随会话

计时器需要知道玩家是否在战斗中，这属于游戏的状态。不过，游戏的状态只在透镜草连接着游戏、或者正在播放回放时才存在。透镜草与数据来源之间的连接称为**会话**。没有连接时，会话的状态为 `idle`；连接着游戏时为 `live`；播放回放时为 `replay`。

所以，在读取游戏状态之前，插件需要先知道当前的会话。我们先写一个只订阅会话的后台。创建 `src/worker.ts`：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  const session = context.session.subscribe((batch) => {
    for (const snapshot of batch.items) {
      context.log.info('会话变化', { state: snapshot.state, sessionId: snapshot.sessionId })
    }
  })
  await session.ready
}
```

这与快速开始中的插件基本相同，只是改用了 TypeScript。`PluginContext` 类型让编辑器知道 `context` 上有哪些服务，`snapshot` 的类型也会被自动推断出来，你可以在编辑器中直接查看它的每个字段。

构建插件：

```sh
npm run build
```

构建完成后，`dist` 目录中会有 `entry.mjs` 和 `plugin.json`。在开发者工具的“插件”页中登记来源，将“plugin.json 的绝对路径”填为 `D:\combat-timer\dist\plugin.json`，然后启动插件。点击“查看日志”，你会看到一条状态为 `idle` 的日志。

之后每次修改代码，都需要重新运行 `npm run build`，然后在开发插件详情中点击“停止”，再点击“启动”。透镜草每次启动插件，都会重新读取 `dist` 目录。[第 8 步](#第-8-步-使用开发服务器)会介绍怎样用开发服务器省去构建的步骤。

## 第 3 步：读取战斗状态

玩家是否在战斗中，由 `player` 主题中的 `inCombat` 字段表示。你可能会想到，在 `activate` 中直接订阅它就可以了。但这样做有两个问题：

- 如果透镜草还没有连接游戏，订阅会失败，错误码为 `unavailable`。`await subscription.ready` 会抛出这个错误，插件也就启动失败了。
- 会话结束或者发生变化时，例如重新启动了游戏、更换了角色，或者回放的时钟重置了，透镜草会结束之前建立的游戏状态订阅。订阅不会自动恢复。

所以，正确的做法是为每个会话单独订阅：会话开始时订阅，会话变化时取消旧的订阅，再为新的会话重新订阅。这个做法的详细说明见[读取会话与游戏状态](./game-state.md)。把 `src/worker.ts` 改成下面这样：

```ts
import type { Field, PluginContext, Subscription } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  function onInCombat(field: Field<boolean> | undefined) {
    if (field?.state === 'ok') context.log.info(field.value ? '战斗中' : '未在战斗')
    else context.log.info('战斗状态未知')
  }

  // 当前会话的标识，以及为这个会话建立的 player 订阅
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
      // 插件正在停止，或者订阅是被会话的处理代码换掉的，不需要做任何事
      if (context.signal.aborted || player !== subscription) return
      player = null
      onInCombat(undefined)
      // 会话没有变化，订阅却结束了：重新订阅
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

我们从下往上看这段代码。

**判断会话是否变化。** 会话的数据中有三个值会在“之前的数据不再有效”时变化：`sessionId` 在透镜草连接新的数据来源时变化，`characterGeneration` 在更换角色时变化，`clock.generation` 在回放的时钟重置时变化。我们把它们拼成一个 `key`，只要 `key` 变了，就说明需要重新订阅。会话中的其他信息变化时，会话订阅也会送来新的数据，这时 `key` 不变，我们直接跳过。没有连接时，`key` 为 `null`，我们不建立订阅。

**订阅 `player`。** `watchPlayer` 订阅 `player` 主题，并用 `fields` 指定只需要 `inCombat` 一个字段。回调收到的每一项都是一个 `Sample`：数据本身在 `sample.value` 中，数据的出处在 `sample.meta` 中。这里不需要 `await subscription.ready`，因为我们不希望一次订阅失败让整个 `activate` 失败。

**处理订阅的结束。** 无论订阅因为什么原因结束，包括我们自己调用了 `dispose()`，`closed` 都会完成。所以回调中先比较 `player !== subscription`，判断这个订阅是否已经被换掉了。在少数情况下，会话没有变化，透镜草也会结束订阅，例如解析数据包的模块重新开始工作时。这时我们重新订阅一次。不过，只有当这个订阅曾经成功建立过（`established` 为 `true`）时才这样做，否则，如果订阅每次都立即失败，代码就会无限地重试下去。

**处理未知的值。** `inCombat` 的类型是 `Field<boolean>`。只有它的 `state` 为 `ok` 时，`value` 才是可信的；它也可能为 `unknown` 或 `unavailable`，例如透镜草刚连接游戏、还没有收到相关的数据包时。请不要把未知的值当作 `false`：如果玩家其实在战斗中，把未知显示为“未在战斗”就是错误的信息。会话变化、订阅结束时，我们也调用 `onInCombat(undefined)`，把状态当作未知处理。

构建并重新启动插件，然后启动游戏，日志中会出现“战斗状态未知”。攻击一个敌人，就会出现“战斗中”；离开战斗以后，会出现“未在战斗”。在透镜草收到相关的数据之前，战斗状态会一直是未知的。

## 第 4 步：用游戏时钟计时

现在我们知道玩家什么时候进入和离开战斗了，接下来要计算战斗进行了多久。

你可能会想用 `Date.now()` 计时，但插件不只在连接游戏时运行。播放回放时，时间来自录制文件中的时钟：回放可以暂停，也可以加速或者减速，这些都与电脑的系统时间无关。所以，请使用 `context.clock`：

- `context.clock.now()` 返回当前的游戏时间，单位为毫秒。连接游戏时，它来自透镜草的时钟；播放回放时，它来自录制文件，并随回放暂停、加速或者减速。时钟不可用时，它返回 `null`。
- `context.clock.state()` 还会返回时钟的代数 `generation`。如果录制文件中的时间大幅跳回，透镜草会重置时钟，代数随之变化，之前记录的时间就都失效了。详见[会话、角色与时钟](./sessions.md#时钟)。

### 定义状态

后台需要把计时的结果发布给页面。页面和后台都需要知道这份数据的结构，所以我们把它的类型放在一个共用的文件中。创建 `src/shared.ts`：

```ts
/** 后台通过 timer channel 发布给页面的状态 */
export type TimerState =
  | { status: 'unknown' }
  | { status: 'idle'; lastMs: number | null }
  | { status: 'combat'; elapsedMs: number }
```

计时器有三种状态：不知道是否在战斗中（`unknown`）、未在战斗（`idle`）和战斗中（`combat`）。未在战斗时，`lastMs` 是上一场战斗的时长；战斗中时，`elapsedMs` 是已经经过的时间。把未知单独作为一种状态，页面就能如实地显示“未知”。

### 记录开始的时间

在 `src/worker.ts` 中，用下面的代码替换第 3 步中的 `onInCombat`：

```ts
import type { Field, PluginContext, Subscription } from '@ffcafe/mojito-plugin-sdk'
import type { TimerState } from './shared'

export async function activate(context: PluginContext) {
  // 这场战斗开始时的游戏时间，以及当时时钟的代数；不在战斗中时为 null
  let combat: { startedAt: number; generation: number } | null = null
  // 上一场战斗的时长
  let lastMs: number | null = null
  let state: TimerState = { status: 'unknown' }

  function publish(next: TimerState) {
    state = next
    context.views.set('timer', next)
  }

  /** 这场战斗已经进行了多久；时钟不可用或者已经重置时，返回 null */
  function elapsed(): number | null {
    if (!combat) return null
    const clock = context.clock.state()
    if (clock.now === null || clock.generation !== combat.generation) return null
    return Math.max(0, clock.now - combat.startedAt)
  }

  function onInCombat(field: Field<boolean> | undefined) {
    if (field?.state !== 'ok') {
      // 不知道玩家是否在战斗中，也就无法继续计时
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

  // 第 3 步中的 sessionKey、player、watchPlayer 和会话订阅保持不变
  // …
}
```

`onInCombat` 现在会根据 `inCombat` 的变化更新计时：

- `inCombat` 第一次变为 `true` 时，记下当前的游戏时间和时钟的代数。之后再收到 `true`，说明还是同一场战斗，什么都不用做。
- `inCombat` 变为 `false` 时，算出这场战斗的时长，保存为 `lastMs`。
- `inCombat` 未知时，放弃当前的计时。

计算时长时，`elapsed` 会先确认时钟的代数没有变化。如果回放的时钟在战斗中重置了，之前记下的开始时间就不再有意义，这时我们把状态改为未知，避免显示一个错误的时长。

`publish` 用 `context.views.set` 把最新的状态发布到 `timer` 这个 channel 中。channel 是后台与页面交换数据时使用的名称，页面会在下一步订阅它。在 `activate` 一开始，我们就发布了一次初始状态，这样页面打开时，总能读到一个值。

::: tip 插件在战斗中启动时
如果插件启动时玩家已经在战斗中，插件无法知道这场战斗是什么时候开始的。这个计时器会从插件得知玩家在战斗中的那一刻开始计时。
:::

### 定时更新

战斗进行时，经过的时间需要不断更新。在会话订阅的后面，添加一个定时器：

```ts
  await session.ready

  // 战斗中，每 250 毫秒按游戏时钟更新一次经过的时间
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

这里用普通的 `setInterval` 决定**什么时候**更新，用 `context.clock` 计算**经过了多久**。即使定时器的触发时间不够准确，或者回放暂停了，算出的时长也总是以游戏时钟为准。间隔选择 250 毫秒，是为了让页面上的秒数不会跳过某一秒。

你不需要担心 `views.set` 调用得太频繁：SDK 最多每 200 毫秒向透镜草发送一次，同一个 channel 在这段时间内变化了几次，只会发送最后一次的值。我们每次发布的都是一个完整的新对象，所以页面无论收到哪一个，都能显示正确的结果。

插件停止时，`context.signal` 会中止，我们在这时清除定时器。

构建并重新启动插件。现在还没有页面，所以你暂时看不到计时的结果，下一步我们就来添加页面。

## 第 5 步：显示计时的页面

页面是插件包中的普通 HTML 文件。页面不能使用 `context`，它通过 `connectView()` 连接到自己的后台，订阅后台发布的 channel。

### 编写页面

在项目的根目录中创建 `main.html`：

```html
<!doctype html>
<html lang="zh-CN">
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
  <h1>战斗计时器</h1>
  <p id="status" class="mojito-secondary">连接中…</p>
  <output id="time">--:--</output>
  <script type="module" src="./src/timer.ts" nonce="__MOJITO_DEV_NONCE__"></script>
</body>
</html>
```

- `/host/mojito-base.css` 是透镜草提供的基础样式。引入它以后，页面的背景、文字、标题等元素就会与透镜草的界面一致，并随透镜草的浅色或深色主题变化。`vite-ignore` 让 Vite 保留这个地址原样，不在开发服务器上为它加上挂载路径。
- `--mojito-font-mono` 是透镜草提供的样式变量之一，指向透镜草自带的等宽字体。`font-variant-numeric: tabular-nums` 让每个数字的宽度相同，计时时数字就不会左右晃动。
- `<script>` 上的 `nonce` 是为开发服务器准备的，构建时保留它即可。

然后创建页面的脚本 `src/timer.ts`：

```ts
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'
import type { TimerState } from './shared'

const status = document.querySelector('#status')!
const time = document.querySelector('#time')!

/** 把毫秒显示为“分:秒”，例如 125000 显示为 2:05 */
function format(ms: number): string {
  const seconds = Math.floor(ms / 1000)
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`
}

function render(state: TimerState) {
  if (state.status === 'combat') {
    status.textContent = '战斗中'
    time.textContent = format(state.elapsedMs)
  } else if (state.status === 'idle') {
    status.textContent = state.lastMs === null ? '未在战斗' : '上一场战斗'
    time.textContent = format(state.lastMs ?? 0)
  } else {
    status.textContent = '未知'
    time.textContent = '--:--'
  }
}

const view = await connectView()
view.subscribe('timer', (batch) => {
  for (const item of batch.items) render(item as TimerState)
})
```

`connectView()` 连接到这个页面所属插件的后台，`view.subscribe('timer', …)` 订阅后台在第 4 步中发布的 channel。订阅建立时，如果后台已经发布过这个 channel，页面会先收到当前的值，之后每次变化时再收到新的值。

页面收到的值类型为 `Value`，SDK 无法知道它的具体结构，所以这里用 `as TimerState` 告诉 TypeScript 它的类型。我们在 `src/shared.ts` 中定义了这个类型，后台和页面使用的是同一个定义。

页面只负责显示，计时完全由后台完成。这样分工有两个原因：页面不能使用 `context`，也就无法读取游戏时钟；另外，用户离开页面时，页面会被销毁，返回时再重新加载，页面中的变量都不会保留下来。

### 注册页面

在 `src/worker.ts` 中，`activate` 的最后注册这个页面：

```ts
  await context.ui.registerFeature({ id: 'main', name: '战斗计时器', entry: 'main.html' })
```

`registerFeature` 默认把页面添加到透镜草的侧栏中。`entry` 是页面在插件包中的路径。注册需要 `ui.register` 权限，我们已经在第 1 步中声明了它。

最后，把页面加入 `vite.config.ts` 的 `input`：

```ts
      input: {
        entry: 'src/worker.ts',
        main: 'main.html',
      },
```

### 预览页面

构建并重新启动插件。开发插件详情的“视图”一节中会出现“战斗计时器”，点击“预览”，就能在单独的窗口中打开这个页面。启动游戏并进入战斗，页面上的时间就会开始增加。

开发实例的页面只会出现在开发者工具中，不会出现在侧栏中。插件正式安装以后，页面才会出现在侧栏中。如果页面没有显示出来，可以在预览窗口打开时点击“打开 DevTools”，在 console 中查看错误。

## 第 6 步：添加悬浮窗

在副本中战斗时，用户通常希望不切换窗口，直接在游戏画面上看到计时。悬浮窗就是显示在游戏画面上方的独立窗口。

悬浮窗的页面与侧栏页面一样，使用 `connectView()` 读取数据，所以我们可以直接复用 `src/timer.ts`，只需要为它写一个新的 HTML 文件。创建 `overlay.html`：

```html
<!doctype html>
<html lang="zh-CN">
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
  <p id="status">连接中…</p>
  <output id="time">--:--</output>
  <script type="module" src="./src/timer.ts" nonce="__MOJITO_DEV_NONCE__"></script>
</body>
</html>
```

这个页面有意没有引入 `/host/mojito-base.css`。基础样式会为页面设置背景色和内边距，而悬浮窗通常需要透明的背景，让玩家透过它看到游戏画面。`--mojito-*` 变量不需要引入任何文件，透镜草会自动把它们加到每个插件页面和悬浮窗中，所以这里仍然可以使用它们。

文字的颜色是一个例外。悬浮窗的后面是游戏画面，所以文字使用固定的白色，并加上阴影，这样在各种场景中都能看清。它不随透镜草的浅色或深色主题变化。

接下来，在 `src/worker.ts` 中注册悬浮窗。请把它放在注册侧栏页面的代码后面：

```ts
  await context.ui.registerOverlay({
    id: 'timer',
    name: '战斗计时器',
    entry: 'overlay.html',
    defaultSize: { width: 240, height: 120 },
  })
```

`registerOverlay` 的参数与 `registerFeature` 类似，但还需要提供悬浮窗默认的尺寸。宽度和高度都需要是 64 到 8192 之间的整数。另外，功能页和悬浮窗共用同一组 ID，所以悬浮窗的 `id` 不能与侧栏页面的 `main` 相同。

然后把它加入 `vite.config.ts` 的 `input`：

```ts
      input: {
        entry: 'src/worker.ts',
        main: 'main.html',
        overlay: 'overlay.html',
      },
```

构建并重新启动插件，“视图”一节中会多出一个类型为“悬浮窗”的“战斗计时器”，同样可以点击“预览”打开它。

用户第一次安装插件时，插件启动以后，透镜草会为插件已经注册的每种悬浮窗自动添加一个实例。新添加的实例默认背景透明。用户可以在透镜草的“悬浮窗”页中添加更多的实例，并为每个实例分别设置是否显示、是否锁定等选项。

## 第 7 步：添加设置页

最后，我们为计时器添加一项设置：战斗结束后，是否保留上一场战斗的时长。有的用户希望战斗结束后还能看到这场打了多久，有的用户则希望计时器回到零。

页面不能直接读写设置，设置由后台通过 `context.config` 读取和保存。页面需要修改设置时，向后台发送一个**命令**，由后台保存，再把新的设置发布出来。

### 在后台读取和保存设置

先在 `src/shared.ts` 中加上设置的类型：

```ts
/** 插件的设置，保存在 config 的 options 中 */
export type Options = { keepLast: boolean }
```

然后修改 `src/worker.ts`。在 `activate` 的开头读取保存的设置：

```ts
import type { Field, PluginContext, Subscription, Value } from '@ffcafe/mojito-plugin-sdk'
import type { Options, TimerState } from './shared'

const defaultOptions: Options = { keepLast: true }

function isOptions(value: Value): value is Options {
  return typeof value === 'object' && value !== null && 'keepLast' in value && typeof value.keepLast === 'boolean'
}

export async function activate(context: PluginContext) {
  // 读取保存的设置；还没有保存过时，get 返回 null
  const saved = await context.config.get('options')
  let options = isOptions(saved) ? saved : defaultOptions
  context.views.set('options', options)

  // …
}
```

`context.config` 按 key 保存 JSON 格式的数据。透镜草会为每个插件分别保存配置，插件重新启动或者更新以后，配置仍然保留。读取一个还没有保存过的 key 时，`get` 返回 `null`，这时我们使用默认的设置。

读取到的数据也可能是旧版本的插件保存的，结构与现在不同。所以，我们用 `isOptions` 检查它的结构，不符合时同样使用默认的设置。读取以后，把设置发布到 `options` 这个 channel 中，设置页会订阅它。

接下来，让“未在战斗”的状态遵守这项设置。添加一个 `publishIdle` 函数，并让 `onInCombat` 使用它：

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

最后，在注册页面之前，注册一个修改设置的命令：

```ts
  await context.views.onCommand('setOptions', async (value) => {
    if (!isOptions(value)) throw new Error('设置的格式不正确')
    options = { keepLast: value.keepLast }
    await context.config.set('options', options)
    context.views.set('options', options)
    if (state.status === 'idle') publishIdle()
    await context.views.flush()
    return null
  })
```

页面调用 `setOptions` 命令时，这个处理函数会：

1. 检查页面传来的值。如果格式不对，就抛出错误，页面中的调用也会随之失败。
2. 用 `context.config.set` 保存新的设置。
3. 发布新的设置，并在未在战斗时，立即按新的设置更新计时器。
4. 调用 `context.views.flush()`，等待这些新的值发送出去。这样，命令返回时，页面就已经收到了新的状态。

### 编写设置页

创建 `settings.html`：

```html
<!doctype html>
<html lang="zh-CN">
<head>
  <meta charset="utf-8">
  <link rel="stylesheet" href="/host/mojito-base.css" vite-ignore>
</head>
<body>
  <form class="mojito-panel">
    <div class="mojito-field">
      <div>
        <label for="keep-last">战斗结束后保留时长</label>
        <small>关闭以后，战斗结束时计时器会归零。</small>
      </div>
      <input id="keep-last" type="checkbox" role="switch" disabled>
    </div>
  </form>
  <script type="module" src="./src/settings.ts" nonce="__MOJITO_DEV_NONCE__"></script>
</body>
</html>
```

这里用到了基础样式提供的类名：`.mojito-panel` 是带边框和圆角的容器，`.mojito-field` 是一行设置，左边是标签和说明，右边是控件。`role="switch"` 让复选框显示为开关，适合修改后立即生效的设置。开关一开始是禁用的，等读取到当前的设置以后再启用。

然后创建 `src/settings.ts`：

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
    // 保存失败，开关恢复原来的状态
    keepLast.checked = !options.keepLast
  } finally {
    keepLast.disabled = false
  }
})
```

设置页订阅 `options`，用收到的值设置开关的状态。用户切换开关时，页面调用 `view.command('setOptions', …)`，并在命令完成之前禁用开关，避免用户在保存的过程中再次切换。如果命令失败了，开关会恢复原来的状态，与实际保存的设置保持一致。

### 注册设置页

在 `src/worker.ts` 中，注册悬浮窗的代码后面，注册设置页：

```ts
  await context.ui.registerFeature({
    id: 'settings',
    name: '战斗计时器设置',
    entry: 'settings.html',
    placement: 'settings',
  })
```

`placement: 'settings'` 表示这是插件的设置页。插件正式安装以后，它会显示在透镜草的设置中。每个插件只能注册一个设置页。

再把它加入 `vite.config.ts` 的 `input`：

```ts
      input: {
        entry: 'src/worker.ts',
        main: 'main.html',
        overlay: 'overlay.html',
        settings: 'settings.html',
      },
```

构建并重新启动插件，在“视图”一节中预览设置页，并同时打开侧栏页面。战斗结束后，关闭“战斗结束后保留时长”，侧栏页面上的时间会立即归零。停止并重新启动插件以后，设置仍然保留。

## 第 8 步：使用开发服务器

到目前为止，每次修改代码都需要重新构建。改用 Vite 的开发服务器以后，透镜草会直接从开发服务器读取后台和页面，就不需要构建了。

先启动开发服务器：

```sh
npm run dev
```

然后，在开发者工具中停止之前登记的开发插件，或者点击“移除来源”把它移除，再登记一个新的来源：

| 字段 | 填写的内容 |
| --- | --- |
| 开发配置名称 | 例如 `dev`。 |
| 开发服务器来源（可选） | `http://127.0.0.1:5173`，与 `vite.config.ts` 中的 `server` 一致。 |
| plugin.json 的绝对路径 | 项目根目录中的 `plugin.json`，即 `D:\combat-timer\plugin.json`。请不要填写 `dist` 中的那一份。 |
| 挂载路径（可选） | `/combat-timer/`，与 `vite.config.ts` 中开发时的 `base` 一致。 |
| Worker 入口（可选） | `src/worker.ts`，即后台的源码文件。 |

这几个字段的关系是：透镜草从“开发服务器来源”加上“挂载路径”的位置读取文件，所以挂载路径必须与 Vite 的 `base` 相同。后台改为从 Worker 入口指向的源码加载，Vite 会在读取时把 TypeScript 转换为 JavaScript。

开发服务器上的页面没有经过构建，Vite 会在页面中加入自己的脚本。透镜草对插件页面中能运行的脚本有严格的限制，所以 `vite.config.ts` 中做了两件事：用 `html.cspNonce` 给 Vite 加入的脚本带上 `__MOJITO_DEV_NONCE__`，透镜草会把这个占位符换成页面的 nonce，这些脚本才能运行；在不使用 HMR 时，用 `mojito-dev-pages` 去掉 Vite 自动加入的 HMR 客户端。我们在 HTML 中给脚本写上同一个 `nonce`，也是为了这个原因。

使用开发服务器时，修改代码以后：

- **页面**：离开页面再返回，就会加载新的代码；悬浮窗需要关闭后重新打开。
- **后台**：在开发插件详情中点击“停止”，再点击“启动”。

### 页面热更新

如果希望修改页面以后自动更新，可以启用 Vite 的 HMR：把 `vite.config.ts` 中的 `hmr` 改为 `true`，重新启动开发服务器，并在登记来源时勾选“页面热更新（HMR）”。

页面是通过透镜草自己的协议加载的，Vite 无法根据页面的地址找到开发服务器，所以配置中用 `ws` 写明了 WebSocket 连接的地址和端口。登记时，确认框会显示页面将要连接的 WebSocket 地址，在这个例子中是 `ws://127.0.0.1:5173/combat-timer/`。

HMR 只会更新页面。修改后台的代码以后，仍然需要停止并重新启动插件。更多的细节见[开发与调试](./debugging.md)。

## 第 9 步：打包

插件完成以后，需要把它打包成 `.lgpkg` 文件，才能交给用户安装。打包之前，请先构建：

```sh
npm run build
```

然后用透镜草的打包工具签名并打包 `dist` 目录。第一次发布时，需要先生成私钥：

```sh
npx @ffcafe/mojito-package keygen
npx @ffcafe/mojito-package pack ./dist
```

私钥用来证明插件的每一次更新都来自同一个发布者，请务必备份好它。另外，插件发布以后就不能再修改 ID，所以发布之前，请把 `plugin.json` 中的 `example.combat-timer` 换成你自己的 ID。

打包的完整步骤见[打包与签名](./packaging.md)，把插件交给用户安装的方法见[发布与更新](./publishing.md)。

## 完整代码

`plugin.json`、`tsconfig.json`、`main.html`、`overlay.html`、`settings.html`、`src/timer.ts` 和 `src/settings.ts` 的完整内容，已经在前面的步骤中给出。下面是经过多次修改的三个文件的最终版本。

### `src/shared.ts`

```ts
/** 后台通过 timer channel 发布给页面的状态 */
export type TimerState =
  | { status: 'unknown' }
  | { status: 'idle'; lastMs: number | null }
  | { status: 'combat'; elapsedMs: number }

/** 插件的设置，保存在 config 的 options 中 */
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
  // 读取保存的设置；还没有保存过时，get 返回 null
  const saved = await context.config.get('options')
  let options = isOptions(saved) ? saved : defaultOptions
  context.views.set('options', options)

  // 这场战斗开始时的游戏时间，以及当时时钟的代数；不在战斗中时为 null
  let combat: { startedAt: number; generation: number } | null = null
  // 上一场战斗的时长
  let lastMs: number | null = null
  let state: TimerState = { status: 'unknown' }

  function publish(next: TimerState) {
    state = next
    context.views.set('timer', next)
  }

  function publishIdle() {
    publish({ status: 'idle', lastMs: options.keepLast ? lastMs : null })
  }

  /** 这场战斗已经进行了多久；时钟不可用或者已经重置时，返回 null */
  function elapsed(): number | null {
    if (!combat) return null
    const clock = context.clock.state()
    if (clock.now === null || clock.generation !== combat.generation) return null
    return Math.max(0, clock.now - combat.startedAt)
  }

  function onInCombat(field: Field<boolean> | undefined) {
    if (field?.state !== 'ok') {
      // 不知道玩家是否在战斗中，也就无法继续计时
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

  // 当前会话的标识，以及为这个会话建立的 player 订阅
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
      // 插件正在停止，或者订阅是被会话的处理代码换掉的，不需要做任何事
      if (context.signal.aborted || player !== subscription) return
      player = null
      onInCombat(undefined)
      // 会话没有变化，订阅却结束了：重新订阅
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

  // 战斗中，每 250 毫秒按游戏时钟更新一次经过的时间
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
    if (!isOptions(value)) throw new Error('设置的格式不正确')
    options = { keepLast: value.keepLast }
    await context.config.set('options', options)
    context.views.set('options', options)
    if (state.status === 'idle') publishIdle()
    await context.views.flush()
    return null
  })

  await context.ui.registerFeature({ id: 'main', name: '战斗计时器', entry: 'main.html' })
  await context.ui.registerOverlay({
    id: 'timer',
    name: '战斗计时器',
    entry: 'overlay.html',
    defaultSize: { width: 240, height: 120 },
  })
  await context.ui.registerFeature({
    id: 'settings',
    name: '战斗计时器设置',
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
  // 构建结果使用相对路径；开发服务器的路径和登记开发来源时填写的挂载路径一致
  base: command === 'serve' ? '/combat-timer/' : './',
  // 透镜草把这个占位符换成页面的 nonce，开发服务器上的脚本才能运行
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
      // 保留后台的 activate 导出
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
      // 不使用 HMR 时，去掉 Vite 自动加入的 HMR 客户端
      transformIndexHtml: {
        order: 'post',
        handler: (html) => (hmr ? html : html.replace(/<script\b[^>]*\/@vite\/client"[^>]*><\/script>/g, '')),
      },
    },
    {
      name: 'mojito-manifest',
      apply: 'build',
      // 把 manifest 复制进构建结果
      closeBundle: () => copyFile('plugin.json', 'dist/plugin.json'),
    },
  ],
}))
```

## 下一步

你已经完成了一个完整的插件。教程中的每个话题，在后面的章节中都有更详细的介绍：

- [读取会话与游戏状态](./game-state.md)和[订阅与批次](./subscriptions.md)：游戏状态中还有哪些数据，订阅在什么情况下会结束。
- [会话、角色与时钟](./sessions.md)：会话、角色和时钟的变化，以及怎样判断数据是否属于当前的会话。
- [页面](./pages.md)、[页面与后台通信](./views.md)和[悬浮窗](./overlays.md)：页面可以放在哪里，以及后台与页面之间通信的更多细节。
- [配置与存储](./storage.md)：保存更大的数据或者文件。
- [开发与调试](./debugging.md)：开发服务器、日志和常见问题的排查方法。
- [样式指引](./style.md)：基础样式提供的所有控件和样式变量。
