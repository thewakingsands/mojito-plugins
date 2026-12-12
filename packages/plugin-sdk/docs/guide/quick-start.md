# 快速开始

本页会带你从一个空目录开始，写一个最简单的插件，并在透镜草中运行它。整个过程大约需要五分钟。你只需要一台安装了透镜草的 Windows 电脑，不需要安装 Node.js 或其他构建工具，也不需要启动游戏。

这个插件只做一件事：每当透镜草与游戏的连接状态发生变化，它就写入一条日志。

## 创建插件

新建一个目录，例如 `D:\hello-lookinggrass`，然后在其中创建两个文件。

### `plugin.json`

第一个文件是 `plugin.json`，也就是插件的 manifest。透镜草通过它知道插件叫什么、入口文件在哪里、需要哪些权限：

```json
{
  "schemaVersion": 1,
  "id": "example.hello-lookinggrass",
  "name": "Hello LookingGrass",
  "version": "0.1.0",
  "apiVersion": "^1.0.0",
  "category": "feature",
  "entry": { "kind": "worker", "path": "entry.mjs" },
  "capabilities": ["session.read"],
  "networkOrigins": []
}
```

其中比较重要的几个字段是：

- `id` 是插件的唯一标识，写作 `<命名空间>.<插件名>`。插件发布以后，就不能再修改它。
- `apiVersion` 是插件兼容的 Plugin API 版本范围，写 `^1.0.0` 即可。
- `category` 是插件的主要用途，必须填写，只能是 `"feature"`（功能插件）或 `"overlay"`（悬浮窗）。这个插件不显示悬浮窗，所以写 `"feature"`。
- `entry` 指向插件的后台文件。`"kind": "worker"` 表示后台是一个 JavaScript 模块，透镜草会在一个独立的 Web Worker 中运行它。
- `capabilities` 列出插件需要的权限。这个插件只读取会话的状态，所以只申请了 `session.read`。
- `networkOrigins` 列出插件可以访问的网站。这个插件不访问网络，所以写一个空数组。

每个字段的完整说明见 [Manifest 字段](../reference/manifest.md)。

### `entry.mjs`

第二个文件是 `entry.mjs`，也就是插件的后台：

```js
export async function activate(context) {
  const subscription = context.session.subscribe((batch) => {
    for (const session of batch.items) {
      context.log.info('会话状态变化', { state: session.state })
    }
  })
  await subscription.ready
}
```

透镜草启动插件时，会调用这个文件导出的 `activate` 函数，并传入一个 `context` 对象。插件使用的所有功能，例如读取数据、写入日志，都通过 `context` 提供。

这段代码做了这些事情：

1. `context.session.subscribe` 订阅了**会话**。会话指透镜草与数据来源之间的连接，数据来源可以是正在运行的游戏，也可以是一段录制的回放。会话的 `state` 为 `idle`（没有连接）、`live`（连接着游戏）或 `replay`（正在播放回放）。
2. 每当会话发生变化，回调就会收到一个批次（batch），其中的 `items` 是这段时间内的会话数据。订阅建立以后，插件会先收到一次当前的状态，所以即使游戏没有运行，你也会立刻收到一条 `idle`。
3. `context.log.info` 写入一条日志，第二个参数是附加的字段。
4. `await subscription.ready` 等待订阅建立。如果订阅失败，`activate` 也会随之失败，你可以在开发者工具中看到失败的原因。

这个文件是普通的 JavaScript 模块，透镜草可以直接加载它，所以不需要任何构建步骤。插件停止时，透镜草会自动取消这次订阅，所以这里也不需要写清理的代码。

## 打开开发者工具

开发插件需要使用透镜草的开发者工具，它默认是隐藏的。请按以下步骤打开：

1. 打开透镜草的“关于”页，连续点击 Build 一项的值五次，直到出现“已显示开发者设置”的提示。
2. 在“设置 › 开发者”中打开“开发者模式”。
3. 侧栏中会出现“开发者工具”。进入其中的“插件”页。

## 登记并启动插件

在开发者工具中登记的插件称为**开发实例**。透镜草会直接从你的目录中读取它，修改代码以后不需要重新安装。

1. 在“插件”页中点击“登记来源”。
2. 在“登记开发来源”表单中，将“开发配置名称”填为 `dev`，将“plugin.json 的绝对路径”填为 `D:\hello-lookinggrass\plugin.json`，其他字段留空，然后点击“登记来源”。
3. 透镜草会弹出“登记插件开发来源”对话框，询问是否允许这个插件从这个来源加载开发代码。核对信息以后，点击“登记来源”。
4. 在列表中选择 Hello LookingGrass，点击“启动”。

“开发配置名称”用来区分不同的开发实例。透镜草会按这个名称为开发实例单独保存配置和数据，所以它不会影响已经安装的同一个插件。名称只能包含小写字母、数字、短横线和下划线。

## 查看日志

插件的状态变为“运行中”以后，点击详情中的“查看日志”，或者进入“开发者工具 › 插件日志”，就能看到这样一条日志：

```text
会话状态变化 {"state":"idle"}
```

这说明插件已经启动，并收到了当前的会话状态。如果你现在启动游戏，还会出现一条状态为 `live` 的日志。

## 修改代码

修改 `entry.mjs` 以后，先点击“停止”，再点击“启动”，透镜草就会加载新的代码。从目录运行开发实例时，透镜草每次启动插件都会重新读取整个目录。

如果插件没能启动，详情的顶部会显示原因。常见的问题和解决方法见[开发与调试](./debugging.md#排查问题)。

## 下一步

你已经运行了第一个插件。接下来，建议你：

- 跟着[教程：战斗计时器](./tutorial.md)，用 TypeScript 和 Vite 写一个带有页面、悬浮窗和设置页的完整插件。
- 阅读“基础”部分的各个章节，从[插件的结构](./structure.md)开始，系统地了解 manifest、权限、订阅和页面等概念。
