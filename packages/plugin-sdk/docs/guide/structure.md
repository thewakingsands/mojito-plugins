# 插件的结构

本章介绍一个插件由哪些文件组成，`plugin.json` 中的每个字段有什么作用，以及给插件起 ID、写版本号、安排构建结果时需要注意的地方。读完本章以后，你应该能看懂任何一个插件的 `plugin.json`，并为自己的插件写出一份正确的 manifest。

## 插件包里有什么

透镜草加载的是一个**插件包**：一个根目录中放着 `plugin.json` 的目录。包中的其他文件，例如后台的入口文件、页面的 HTML、脚本、样式和图片，都放在这个目录或者它的子目录中。

最简单的插件包只有两个文件，一个 `plugin.json` 和一个后台入口文件。你在[快速开始](./quick-start.md)中写的就是这样的插件：

```text
hello-lookinggrass/
├─ plugin.json
└─ entry.mjs
```

稍微复杂一些的插件会有页面、图标和其他资源。如果用 Vite 等工具构建，构建的结果通常是这样的：

```text
dist/
├─ plugin.json        manifest
├─ entry.mjs          后台的入口文件
├─ main.html          侧栏中的页面
├─ overlay.html       悬浮窗
├─ icon.svg           侧栏图标
└─ assets/            构建工具生成的脚本和样式
   ├─ main-3f2a.js
   └─ main-9c1d.css
```

需要注意的是，插件包指的是**构建好的结果**。你的项目目录中可能还有 `src/`、`vite.config.ts`、`package.json` 和 `node_modules`，这些文件只在开发时使用，不属于插件包。透镜草只读取插件包中的文件，所以后台和页面用到的每一个文件，都要出现在构建结果中。

插件包中的文件，都用相对于包的根目录的路径来引用。例如，`plugin.json` 中的入口写作 `entry.mjs`，注册页面时写作 `main.html`，播放音效时写作 `sounds/alarm.ogg`。这些路径需要遵守一些规则，见本章最后的[包内路径的规则](#包内路径的规则)。

## plugin.json

`plugin.json` 是插件的 manifest，它告诉透镜草这个插件是谁、从哪里开始运行、需要哪些权限。透镜草在安装、启动插件之前，都会先读取并检查它。

下面是一个典型的 manifest。这个插件读取玩家的战斗状态，并在侧栏中显示一个计时器页面：

```json
{
  "schemaVersion": 1,
  "id": "example.combat-timer",
  "name": "战斗计时器",
  "version": "1.0.0",
  "apiVersion": "^1.0.0",
  "category": "feature",
  "entry": { "kind": "worker", "path": "entry.mjs" },
  "capabilities": ["session.read", "game.read", "ui.register"],
  "networkOrigins": [],
  "description": "显示当前这场战斗已经进行了多久。",
  "author": "Example"
}
```

我们按顺序看一下每个字段。

### `schemaVersion`

manifest 格式本身的版本，目前固定为 `1`。它描述的是 `plugin.json` 的写法，与插件的版本、Plugin API 的版本都无关。

### `id`

插件的唯一标识，例如 `example.combat-timer`。透镜草用它区分不同的插件：插件的配置、数据和用户的权限选择都按 ID 保存，更新插件时也按 ID 找到已经安装的旧版本。ID 的写法和选择方法见下文的[选择插件 ID](#选择插件-id)。

### `name`

显示给用户的名称，不能为空。插件列表、安装确认和插件详情中显示的都是它。

### `version`

插件自己的版本号，例如 `1.0.0`。每次发布新版本时，都需要修改它，详见下文的[版本号](#版本号)。

### `apiVersion`

插件兼容的 Plugin API 版本范围，请写 `^1.0.0`。只有当这个范围包含透镜草当前的 Plugin API 版本时，插件才能启动，详见下文的 [Plugin API 版本范围](#plugin-api-版本范围)。

### `category`

插件的主要用途，决定插件仓库把它列为“功能插件”还是“悬浮窗”。用户安装它主要是为了统计、日志、语音、数据服务等功能时，写 `"feature"`；主要是为了添加悬浮窗、模板或皮肤时，写 `"overlay"`。

两种用途都有的插件也只能选一个。上面的计时器同时提供页面和悬浮窗，但用户主要用它计时，所以写 `"feature"`。透镜草不会根据权限或注册的页面替你判断，也不会在缺少这个字段时补上默认值。准确的取值规则见 [Manifest 字段](../reference/manifest.md#category)。

### `entry`

插件后台的入口。对于用 JavaScript 编写的插件，写作：

```json
{ "kind": "worker", "path": "entry.mjs" }
```

`kind` 为 `worker` 表示后台运行在一个 Web Worker 中，`path` 是入口文件在插件包中的路径。入口文件的写法见下文的[入口文件](#入口文件)。如果后台是 Windows 原生 DLL，`entry` 的写法不同，详见[原生插件](./native.md)。

### `capabilities`

插件需要的权限列表。插件只能使用这里列出的权限，用户安装插件时也会看到这份列表。上面的例子需要读取会话（`session.read`）、读取游戏状态（`game.read`）和注册页面（`ui.register`）。

即使插件不需要任何权限，这个字段也不能省略，请写成空数组 `[]`。同一项权限不能重复出现，也不能写透镜草不认识的权限名称。权限的分类和用户看到的内容，详见[权限](./permissions.md)。

### `networkOrigins`

插件可以访问的网站。每一项都是一个 origin，也就是网址中协议、主机和端口组成的部分，例如 `https://api.example.com`。页面只能从这些网站加载数据和资源，后台发起网络请求时，目标地址也必须在这份列表中。

不需要访问网络的插件，请写成空数组 `[]`。每一项都需要是规范的 `http:` 或 `https:` origin，不能带有路径、结尾的 `/`、用户名或密码。所以，`https://api.example.com/` 和 `https://api.example.com/v1` 都是错误的写法。详见[网络请求](./network.md)。

### 描述信息

`description`、`author`、`homepage` 和 `license` 都可以省略，但填写时不能是空字符串。

- `description` 是插件的简介。它显示在安装确认和插件仓库的列表中，用户搜索插件时也会搜索它。
- `author` 是作者的名字。安装确认中显示为“作者声明”，因为透镜草无法核实它；真正能证明发布者身份的是插件包的签名，详见[打包与签名](./packaging.md)。
- `homepage` 是插件的主页地址。
- `license` 是插件的许可证，例如 `MIT`，它显示在插件详情的“许可证”一项中。

### 其他可选字段

还有几个字段只有用到相应的功能时才需要填写：

- `storage` 声明插件需要多少存储空间，详见[配置与存储](./storage.md)。
- `services` 声明插件提供或使用的服务，详见[插件之间的服务](./services.md)。
- `tts` 声明插件朗读文字时使用的语音频道，详见[声音](./sound.md)。

### 透镜草怎样检查 manifest

透镜草对 manifest 的检查很严格。只要出现以下任何一种情况，插件就无法登记、安装或启动：

- 缺少必需的字段，或者出现了未知的字段，例如把 `capabilities` 拼错了；
- 字段的值不符合要求，例如 ID 中有大写字母，或者 `networkOrigins` 中的地址带有路径；
- 权限重复，或者使用了透镜草不认识的权限名称；
- 路径不符合[包内路径的规则](#包内路径的规则)。

在开发者工具中登记或启动插件时，透镜草会显示具体是哪里出了错。每个字段的准确定义见 [Manifest 字段](../reference/manifest.md)。

## 选择插件 ID

插件 ID 写作 `<命名空间>.<插件名>`，例如 `example.combat-timer`。点前面的部分通常是你的名字或组织的名字，点后面的部分是插件的名字。透镜草的官方插件使用 `ffcafe` 作为命名空间，例如 `ffcafe.matcha`。

ID 需要满足以下要求：

- 有且只有一个点；
- 点两侧都不能为空，并且只能使用小写字母、数字、短横线（`-`）和下划线（`_`）；
- 总长度不超过 64 个字符；
- 点前面的部分不能是 Windows 的保留设备名，例如 `con`、`nul`、`com1`。

| ID | 是否可用 |
| --- | --- |
| `example.combat-timer` | 可以。 |
| `alice.party_list` | 可以。 |
| `Example.CombatTimer` | 不可以，包含大写字母。 |
| `combat-timer` | 不可以，没有点。 |
| `example.combat.timer` | 不可以，有两个点。 |
| `con.timer` | 不可以，`con` 是 Windows 的保留设备名。 |

### 发布以后不要修改 ID

请在第一次发布之前就确定 ID，之后不要再修改它。透镜草按 ID 识别插件，所以修改了 ID 的插件，在透镜草看来就是另一个插件：

- 它不会作为原插件的更新提供给用户，用户需要重新安装；
- 用户在原插件中保存的配置和数据、做出的权限选择都不会带过去；
- 其他插件使用你的服务时，写的是 `pluginId/name` 形式的完整名称，ID 变化以后，它们就找不到你的服务了。

插件的 `name` 可以随时修改，所以 ID 不需要追求好看，只要稳定、不和别人重复就可以了。

## 版本号与 Plugin API 版本

manifest 中的 `version` 和 `apiVersion` 都是版本号，但它们的作用完全不同：`version` 是插件自己的版本，`apiVersion` 说明插件需要哪个版本的透镜草 Plugin API。

### 版本号

`version` 使用 [SemVer](https://semver.org/lang/zh-CN/) 格式，并且需要写成规范的形式：

| 写法 | 是否可用 |
| --- | --- |
| `1.0.0` | 可以。 |
| `0.3.12` | 可以。 |
| `1.0.0-beta.1` | 可以，这是一个预发布版本。 |
| `1.0` | 不可以，缺少修订号。 |
| `v1.0.0` | 不可以，前面不能加 `v`。 |
| `01.0.0` | 不可以，数字不能有多余的前导零。 |

每次发布新版本时，请提高 `version`，并保持 ID 不变。用户怎样收到更新，详见[发布与更新](./publishing.md)。

### Plugin API 版本范围

透镜草提供给插件的 API 有自己的版本号，称为 Plugin API 版本，本文档对应 **1.0**。`apiVersion` 使用 SemVer 范围的写法，请写 `^1.0.0`。透镜草更新时，会让这样写的插件继续正常工作。

启动插件之前，透镜草会检查这个范围是否包含自己的 Plugin API 版本。如果不包含，插件不会启动，错误码为 `incompatible_version`。

## 入口文件

`entry.path` 指向的文件是插件后台的入口。它需要满足以下要求：

- 文件的扩展名是 `.js` 或 `.mjs`；
- 它是一个 JavaScript 模块，并导出名为 `activate` 的函数，详见[激活与清理](./activation.md)；
- 它能在浏览器的 Web Worker 中运行。

最后一点值得特别注意。插件的后台运行在浏览器环境中，只能使用浏览器提供的 API，不能导入 `fs`、`path` 等 Node.js 的模块。后台用到的 npm 依赖，需要由构建工具打包进构建结果。

如果你用 TypeScript 编写后台，`entry.path` 要写构建以后的 JavaScript 文件，例如 `entry.mjs`，不能写 `src/worker.ts`。透镜草不会编译 TypeScript。只有在使用开发服务器时，才能在登记来源时另外填写一个源码入口，详见[开发与调试](./debugging.md)。

## 构建结果放在哪里

我们推荐把后台、页面和 `plugin.json` 一起构建到同一个目录中，例如 `dist`，让这个目录本身就是一个完整的插件包。这样，开发、调试和打包时使用的都是同一份文件：

- **开发时**，在开发者工具中登记 `dist\plugin.json` 的绝对路径。透镜草每次启动插件时，都会重新读取这个目录，但会跳过以 `.` 开头的文件和 `node_modules` 目录。所以，重新构建以后，只需要停止插件再启动，就能加载新的代码。
- **打包时**，把整个 `dist` 目录交给打包工具，详见[打包与签名](./packaging.md)。

用 Vite 时，可以在构建结束后把 `plugin.json` 复制到 `dist` 中，[教程](./tutorial.md)中有完整的配置。

## 包内路径的规则

manifest 中写的路径，以及插件包中每一个文件的路径，都需要遵守以下规则。这些规则主要是为了让同一个插件包在 Windows 上也能正确地解压和读取：

- 使用 `/` 分隔各级目录，路径相对于包的根目录，开头不加 `/`。总长度不能超过 240 个字符。
- 不能包含 `\`、`:`、`<`、`>`、`"`、`|`、`?`、`*` 或控制字符。
- 用 `/` 分开的每一部分都不能为空，也不能是 `.` 或 `..`。所以，路径中不能有连续的 `//`，也不能用 `../` 指向包外的文件。
- 每一部分都不能以点或空格结尾，也不能是 Windows 的保留设备名，例如 `nul` 或 `aux`。带上扩展名也不行，例如 `nul.txt`。
- 同一个包中不能有仅大小写不同的两个路径，例如 `Icon.svg` 和 `icon.svg`，因为它们在 Windows 上是同一个文件。

| 路径 | 是否可用 |
| --- | --- |
| `entry.mjs` | 可以。 |
| `pages/main.html` | 可以。 |
| `./entry.mjs` | 不可以，包含 `.`。 |
| `pages\main.html` | 不可以，需要用 `/` 分隔。 |
| `../shared/icon.svg` | 不可以，不能指向包外。 |
| `notes./readme.txt` | 不可以，`notes.` 以点结尾。 |

## 常见错误

| 现象 | 原因 |
| --- | --- |
| 提示 `Unknown field` | 字段名拼错了，或者写了 manifest 不支持的字段。 |
| 提示 `Missing field` | 缺少必需的字段，例如还没有写 `category`。 |
| 提示 `Invalid category` | `category` 不是 `"feature"` 或 `"overlay"`，例如写成了 `"Feature"`、`"all"` 或数组。 |
| 提示 `Invalid plugin ID` | ID 中有大写字母、空格或多个点。 |
| 提示 `Network origin must be a canonical http: or https: origin` | 地址结尾多了 `/`，或者带有路径。 |
| 启动失败，原因为 `not_found` | `entry.path` 指向的文件不在插件包中。请先构建，再检查路径。 |
| 启动失败，原因为 `incompatible_version` | `apiVersion` 的范围不包含透镜草当前的 Plugin API 版本。 |
| 打包失败，提示文件名有问题 | 构建结果中有仅大小写不同的文件，或者有以点、空格结尾的文件名，它们在 Windows 上会冲突。 |

## 小结

- 插件包是一个根目录中有 `plugin.json` 的目录，里面放的是构建好的文件。
- `plugin.json` 声明了插件的 ID、名称、版本、主要用途、入口、权限和可以访问的网站，透镜草会严格检查它。
- ID 由小写字母、数字、短横线和下划线组成，中间有一个点。发布以后不要修改它。
- `version` 是插件自己的版本，`apiVersion` 是插件需要的 Plugin API 版本范围，写 `^1.0.0` 即可。
- 入口文件是一个导出 `activate` 的 JavaScript 模块，运行在浏览器的 Web Worker 中。
