# 简介

## 透镜草插件是什么？

透镜草（LookingGrass）是一款最终幻想 XIV 工具。它负责连接游戏、解析战斗数据，而伤害统计、副本提示、悬浮窗这些用户真正看到和用到的功能，全部由插件提供。

一个插件可以：

- 读取游戏的状态，例如玩家是否在战斗中、当前的目标、小队成员和所在的区域；
- 订阅游戏中发生的事件，例如技能命中、状态的附加和消失；
- 在透镜草的侧栏、首页或设置中添加页面，或者在游戏画面上显示悬浮窗；
- 读取游戏的表格数据、图标和地图；
- 朗读文字、播放提示音；
- 为其他插件提供服务，或者使用其他插件的服务。

插件用 JavaScript 或 TypeScript 编写，页面就是普通的网页。你不需要了解游戏的数据包格式，也不需要修改透镜草本身。

::: tip 阅读本文档需要的知识
本文档假设你已经熟悉 JavaScript，包括 `Promise` 和 `async`/`await`，并且写过简单的网页。如果你还不熟悉，建议先阅读 [MDN 的 JavaScript 指南](https://developer.mozilla.org/zh-CN/docs/Web/JavaScript/Guide)。TypeScript 不是必需的，但我们推荐使用它，因为 SDK 提供了完整的类型定义，编辑器可以随时提示每个方法的参数和返回值。
:::

## 一个例子

在详细介绍各个概念之前，我们先看一个完整的小插件。它在透镜草的侧栏中添加一个页面，显示玩家当前是否在战斗中。

一个插件由三部分组成。第一部分是 `plugin.json`，它告诉透镜草插件叫什么、入口在哪里、需要哪些权限：

```json
{
  "schemaVersion": 1,
  "id": "example.combat-state",
  "name": "战斗状态",
  "version": "0.1.0",
  "apiVersion": "^2.0.0",
  "entry": { "kind": "worker", "path": "entry.mjs" },
  "capabilities": ["session.read", "game.read", "ui.register"],
  "networkOrigins": []
}
```

第二部分是插件的**后台**。透镜草启动插件时，会调用后台导出的 `activate` 函数，并传入一个 `context` 对象。插件通过 `context` 使用透镜草提供的所有功能：

```ts
// src/worker.ts
import type { PluginContext, Subscription } from '@ffcafe/mojito-plugin-sdk'

export async function activate(context: PluginContext) {
  // 在侧栏中添加一个页面
  await context.ui.registerFeature({ id: 'main', name: '战斗状态', entry: 'main.html' })

  let current = ''
  let player: Subscription | null = null
  // 订阅会话：连接或断开游戏、更换角色时，都会收到新的会话状态
  context.session.subscribe((batch) => {
    for (const session of batch.items) {
      const key = `${session.sessionId}/${session.characterGeneration}/${session.clock.generation}`
      if (key === current) continue
      current = key
      // 会话变了，之前的订阅随之失效，把它取消，并把状态重置为未知
      player?.dispose()
      player = null
      context.views.set('combat', null)
      // 连接着游戏或回放时，订阅玩家的战斗状态，每次变化时把最新的值发布给页面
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

第三部分是插件的**页面**。页面通过 `connectView()` 连接到自己的后台，订阅后台发布的值，并把它显示出来：

```ts
// src/main.ts
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'

const output = document.querySelector('output')!
const view = await connectView()
view.subscribe('combat', (batch) => {
  for (const inCombat of batch.items) {
    output.textContent = inCombat === null ? '未知' : inCombat ? '战斗中' : '未在战斗'
  }
})
```

这个例子已经展示了插件开发中最核心的几件事：

- **manifest 声明了权限。** 读取游戏状态需要 `game.read`，读取会话需要 `session.read`，添加页面需要 `ui.register`。插件只能使用自己声明过的权限，用户安装插件时也会看到这些权限。
- **后台负责处理数据。** 订阅、计算、保存都在后台完成。后台只要插件在运行就一直存在，而页面在用户离开时就会被销毁。
- **页面只负责显示。** 页面不能直接读取游戏数据，它从后台接收整理好的结果，需要时再向后台发送命令。
- **游戏数据跟随会话。** 只有连接着游戏或者回放时，插件才能读取游戏状态；连接断开或者更换角色以后，之前的订阅也就结束了。所以，例子先订阅会话，每当会话变化，就重新订阅玩家的状态。
- **数据可能是未知的。** 刚连接上游戏时，透镜草还不知道玩家是否在战斗中。所以 `inCombat` 带有一个 `state`，只有它为 `ok` 时，值才是可信的。例子中把未知的情况显示为“未知”，以免把它误显示为“未在战斗”。

接下来的章节会逐一详细介绍这些概念。

## 插件是怎样运行的

了解插件从启动到显示数据的整个过程，有助于理解后面的章节：

1. 用户启动透镜草时，透镜草会读取每个已启用插件的 `plugin.json`，确认插件兼容当前的 Plugin API 版本。
2. 透镜草为每个插件创建一个独立的运行环境（浏览器的 Web Worker），在其中加载后台的入口文件，并调用 `activate(context)`。不同插件的后台互相隔离，一个插件出错不会影响其他插件。
3. 后台在 `activate` 中注册页面和悬浮窗，并订阅会话。`activate` 完成以后，插件的状态就变为“运行中”。
4. 连接上游戏以后，后台订阅需要的游戏数据。游戏中发生变化时，透镜草把新的数据分批送给订阅了它的插件。后台处理这些数据，并把需要显示的结果发布给页面。
5. 用户打开插件的页面时，透镜草加载页面的 HTML 文件。页面连接到后台，读取当前的状态，并在状态变化时更新显示。
6. 插件被停用、更新，或者透镜草退出时，透镜草会通知后台停止。后台可以在这时保存数据，然后透镜草会结束这个插件的运行环境。

从第 2 步到第 6 步，称为插件的一次**激活**。插件每次启动，都是一次新的激活。

## 后台、页面和 manifest

你已经在例子中见过插件的三个组成部分，这里再简单总结一下它们的分工：

| 组成部分 | 是什么 | 负责什么 |
| --- | --- | --- |
| manifest | 插件包根目录中的 `plugin.json` | 声明插件的 ID、名称、版本、入口文件，以及需要的权限。 |
| 后台 | 一个导出 `activate` 函数的 JavaScript 模块 | 读取和订阅数据，保存配置，注册页面，处理页面发来的命令。 |
| 页面 | 插件包中的 HTML 文件 | 显示后台整理好的数据，接收用户的操作。 |

插件可以只有后台，没有页面。例如，一个只负责朗读副本提示的插件，就不需要任何页面。

如果插件需要使用浏览器环境以外的能力，后台也可以用 Windows 原生 DLL 编写，详见[原生插件](./guide/native.md)。不过，绝大多数插件都不需要这样做。

## 怎样阅读本文档

如果你是第一次开发透镜草插件，建议按以下顺序阅读：

1. 跟着[快速开始](./guide/quick-start.md)，在五分钟内运行你的第一个插件。
2. 阅读“基础”部分的各个章节。它们按顺序介绍了开发插件时一定会用到的概念，每一章都建立在前一章的基础上。
3. 需要某项具体的功能时，再阅读“深入”部分的相关章节，例如网络请求、语音或者兼容 OverlayPlugin 的悬浮窗。
4. 插件完成以后，阅读“分发”部分，打包并发布你的插件。

“参考”部分列出了每个字段、权限、错误码和方法的准确定义，适合在写代码时查阅。

## Plugin API 的版本

本文档对应 Plugin API **2.6**。

透镜草提供给插件的 API 有自己的版本号，称为 Plugin API 版本，它与透镜草本身的版本号无关。插件在 manifest 的 `apiVersion` 中声明自己兼容的版本范围，例如 `"^2.0.0"` 表示兼容 2.0 及以后的所有 2.x 版本。只有当这个范围包含透镜草当前的 Plugin API 版本时，插件才能启动。

Plugin API 2.0 之后新增的功能，文档会注明从哪个版本开始提供。如果你的插件用到了这些功能，请相应地提高 `apiVersion` 的下限。例如，使用了 2.6 新增的 `targetEnmity` 时，请写成 `"^2.6.0"`，这样，旧版本的透镜草会在启动插件之前明确提示版本不兼容，插件也就不会在运行时出错。
