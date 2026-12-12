# 原生插件

插件的后台通常是一个 JavaScript 模块，运行在浏览器的 Worker 中。Worker 运行在隔离的环境中，也足够应付绝大多数需求，但它只能使用浏览器提供的 API。如果你的插件需要浏览器环境无法提供的能力，例如使用一个现有的 C、C++ 或 Rust 库，可以把后台写成一个 Windows 原生 DLL，这样的插件称为**原生插件**。

本章介绍原生插件与普通插件有什么不同，透镜草怎样加载和运行它，以及怎样构建仓库中的 Rust 示例。

## 什么时候使用原生插件

原生插件能做的事情更多，但代价也更大：

- **用户需要确认风险。** 原生代码直接在用户的电脑上运行，透镜草的权限管理无法限制它。用户每次安装或更新原生插件时，透镜草都会提示其中的风险，请用户明确确认。透镜草也从不将原生插件标记为“安全”或“可信”。
- **只能在 Windows x64 上运行。** 原生插件目前只支持 Windows x64，使用的 ABI 版本为 1。
- **开发更麻烦。** 原生插件不能使用 SDK 中的 `context`，需要自己按照协议编码和解码消息；它只能从构建目录运行，不能使用开发服务器。

所以，请先确认这项功能确实无法在 Worker 中实现，再考虑原生插件。例如，访问网络可以使用 `context.http.request`，保存文件可以使用 `context.storage` 或 `context.host.openWriteFile`，这些都不需要原生代码。

## 用户看到什么

用户在安装界面中会看到一条“原生插件”的提示：“（插件名称）为原生插件，将不受权限管理限制。”

点击安装或更新以后，透镜草会再弹出一个“安装原生插件”或“更新原生插件”的确认框，说明“（插件名称）为原生插件，将以当前 Windows 账户的权限运行，不受权限管理限制，可访问本机文件、网络及其他程序”，提醒用户“请仅安装来自可信来源的原生插件”（更新时为“请仅更新来自可信来源的原生插件”），并显示插件的来源和签名者的指纹。确认按钮在最初的 5 秒内不能点击，以便用户读完这些内容。

首次启动透镜草时的引导流程不会安装原生插件，用户需要在“插件”页确认风险后再安装。

## 原生插件是怎样运行的

原生插件不在透镜草的主程序中运行。透镜草为每个原生插件启动一个独立的进程，在这个进程中加载插件的 DLL。即使 DLL 崩溃，也只会结束这个进程，不会影响透镜草本身和其他插件。

插件的 DLL 必须是 x64 的原生 DLL（PE32+），不能是 .NET 程序集。

DLL 与透镜草之间的交互分为两层：

- **ABI**：DLL 导出的一组 C 函数。透镜草通过它们创建插件实例、送入消息、取出消息和停止插件。
- **协议**：通过 ABI 传递的消息。插件通过消息调用透镜草的 API，例如读取会话、写入日志，在 Worker 后台中，SDK 也是通过同样的消息完成这些调用的。

## manifest

原生插件的 `entry` 需要写明 DLL 的路径、运行平台和 ABI 版本：

```json
{
  "schemaVersion": 1,
  "id": "example.native-session-notes",
  "name": "Native session notes example",
  "version": "0.1.0",
  "apiVersion": "^1.0.0",
  "category": "feature",
  "entry": {
    "kind": "native",
    "path": "mojito_native_example.dll",
    "os": "win32",
    "arch": "x64",
    "abiVersion": 1
  },
  "capabilities": [],
  "networkOrigins": []
}
```

`kind` 为 `native`，`path` 指向插件包中的 DLL，扩展名需要是 `.dll`。`os`、`arch` 和 `abiVersion` 目前只能分别是 `win32`、`x64` 和 `1`。请只为在 Windows x64 上实际测试过的 DLL 声明平台支持。

原生插件拥有全部权限，不需要在 `capabilities` 中声明，所以示例中的 `capabilities` 是空数组。它的 `http.request` 也可以访问任何网站，不受 `networkOrigins` 的限制。用户安装原生插件时看到的风险提示已经说明了这一点，插件详情的“权限”一节也只会显示“原生插件拥有全部权限”。`capabilities` 和 `networkOrigins` 这两个字段仍然需要写，可以都写成空数组。

## ABI

C 语言的函数声明见仓库中的 [mojito_plugin_v1.h](https://github.com/thewakingsands/mojito-plugins/blob/main/include/mojito_plugin_v1.h)。DLL 需要导出一个函数 `mojito_plugin_get_api_v1`，它返回一张函数表 `mojito_plugin_api_v1`，其中包括 `create`、`submit`、`poll`、`request_stop` 和 `destroy` 这几个函数。

一次激活中，透镜草按以下顺序调用它们：

1. **创建实例。** 透镜草调用 `create`，传入透镜草的函数表 `mojito_host_api_v1` 和一条 `hello` 消息。`hello` 中包含这次激活的 ID、Plugin API 版本、插件的身份、各项权限的状态、各项限制、时钟的状态和这次激活的存储目录。这张函数表中有一个 `wake` 回调和它需要的 `host_ctx`。插件需要把这两个值复制下来，不能保存函数表本身的指针。
2. **交换消息。** 透镜草用 `submit` 把消息交给插件。插件有消息要发给透镜草时，先把它放进自己的队列，再调用 `wake(host_ctx)` 通知透镜草；透镜草随后调用 `poll` 取出消息。
3. **准备完成。** 插件完成初始化以后，发送一条 `ready` 消息。它的作用与 Worker 后台中 `activate` 返回相同，插件的状态从此变为“运行中”。
4. **停止。** 插件需要停止时，透镜草调用 `request_stop`。插件完成收尾工作以后，发送一条 `stopped` 消息。
5. **销毁。** 透镜草取出 `stopped` 消息以后，调用 `destroy` 释放实例。`destroy` 之后，插件不能再调用 `wake`。

每个函数都返回一个状态码：

| 状态码 | 含义 |
| --- | --- |
| `MOJITO_OK` | 成功。 |
| `MOJITO_EMPTY` | `poll` 时，插件没有待发送的消息。 |
| `MOJITO_NEED_BUFFER` | `poll` 时，透镜草提供的缓冲区不够大。插件需要把所需的长度写入输出参数，透镜草会用更大的缓冲区再次调用。 |
| `MOJITO_BUSY` | `submit` 时，插件暂时无法接收新的消息。透镜草会等插件下一次调用 `wake` 以后，再重新送入这条消息，所以插件可以接收消息时，请调用一次 `wake`。 |
| `MOJITO_INVALID_ARGUMENT`、`MOJITO_INTERNAL_ERROR`、`MOJITO_STOPPING` | 参数错误、内部错误，或者插件正在停止。 |

### 线程和时间

透镜草在同一个线程上依次调用这些函数，不会同时调用。`wake` 可以在任何线程上调用，它只用于通知，不会在调用期间回过头来调用插件的函数。

透镜草调用的每个函数都必须很快返回，不能在其中等待网络、文件或者其他耗时的操作。耗时的工作请放到插件自己的线程中完成，完成以后把结果放进队列，再调用 `wake`。插件停止时，请先等这些线程全部结束，再发送 `stopped` 消息。

透镜草对原生插件有以下时间限制，超过以后会结束插件：

- 每次调用 DLL 中的函数，都要在 100 毫秒内返回。
- 从启动到发送 `ready`，不能超过 10 秒。
- 从 `request_stop` 到发送 `stopped`，不能超过 10 秒。
- `submit` 持续返回 `MOJITO_BUSY` 的时间不能超过 5 秒。

## 协议

ABI 中传递的每一条消息，都是一个用 MessagePack 编码的对象，其中总是包含三个字段：`protocol`（固定为 `1`）、`activationId`（这次激活的 ID，来自 `hello`）和 `kind`（消息的种类）。`activationId` 与当前激活不一致的消息会被拒绝。

协议的 Rust 类型定义和编码、解码的实现见仓库中的 [plugin-protocol](https://github.com/thewakingsands/mojito-plugins/tree/main/crates/plugin-protocol)。主要的消息种类如下：

| `kind` | 方向 | 用途 |
| --- | --- | --- |
| `hello` | 透镜草 → 插件 | 激活开始时的第一条消息。 |
| `ready`、`stopped` | 插件 → 透镜草 | 插件准备完成、停止完成。 |
| `request`、`response` | 双向 | 调用一个方法，以及它的结果。 |
| `cancel` | 双向 | 取消一个还没有完成的请求。 |
| `subscribe`、`subscribed`、`batch`、`ack`、`unsubscribe`、`subscriptionClosed` | 双向 | 建立订阅、接收批次、确认批次、取消订阅，以及订阅结束的通知。 |
| `capabilitiesChanged`、`clockSync`、`clockReset` | 透镜草 → 插件 | 权限状态或时钟发生了变化。 |

例如，读取当前会话的请求是这样一个对象：

```json
{ "protocol": 1, "activationId": "…", "kind": "request", "id": 0, "method": "session.get", "params": null }
```

透镜草处理完成以后，会返回一条 `id` 相同的 `response` 消息，其中 `ok` 表示是否成功，成功时结果在 `value` 中，失败时错误在 `error` 中。

方法名与 SDK 内部使用的名称相同，例如 `session.get`、`log.write`、`storage.write`。Worker 后台中 `context` 的每个方法都对应一个这样的请求或订阅，SDK 中的 [client.ts](https://github.com/thewakingsands/mojito-plugins/blob/main/packages/plugin-sdk/src/client.ts) 列出了它们的对应关系和参数的格式，[transport.ts](https://github.com/thewakingsands/mojito-plugins/blob/main/packages/plugin-sdk/src/transport.ts) 则是请求、订阅和确认批次的完整实现。编写原生插件时，可以把它们当作协议的参考。

## `hello` 的字段

每次激活的第一条消息都是 `hello`，它的字段如下：

| 字段 | 类型 | 含义 |
| --- | --- | --- |
| `apiVersion` | 字符串 | 这次激活使用的 Plugin API 版本。 |
| `identity.id` | 字符串 | 插件 ID。 |
| `identity.version` | 字符串 | 插件版本。 |
| `identity.activationId` | 字符串 | 这次激活的 ID，与信封的 `activationId` 相同。 |
| `identity.mode` | `worker` 或 `native` | 后台的类型。 |
| `identity.environment` | `production` 或 `development` | 正式安装的插件为 `production`，开发实例为 `development`。 |
| `limits` | 对象 | 各项限制，结构见 SDK 的 `context.limits`。 |
| `capabilities` | 对象 | 每项权限的当前状态。 |
| `clock` | 对象 | 时钟的状态。 |
| `storagePath` | 字符串 | 只在原生插件中出现。该插件存储目录的绝对路径，例如 `C:\Users\me\AppData\Roaming\LookingGrass\plugins\example.plugin\data\storage`。 |

`storagePath` 是 Windows 形式的绝对路径，目录在激活之前已经创建，与 `context.storage` 使用的是同一个目录。Worker 后台和插件页面拿不到本机路径，SDK 的 `decodeHello` 也不读取这个字段，原生插件需要自己从 `hello` 中解析。

`limits`、`capabilities` 和 `clock` 是透镜草自己的结构，Rust 的 [plugin-protocol](https://github.com/thewakingsands/mojito-plugins/tree/main/crates/plugin-protocol) 没有为它们定义类型，需要时直接从信封中取出。身份与 `storagePath` 则由 [plugin-protocol 的 `Hello`](https://github.com/thewakingsands/mojito-plugins/blob/main/crates/plugin-protocol/src/message.rs) 解析，`Hello::decode` 会校验上面这些字段。

## 直接读写存储目录

原生插件可以直接把 `storagePath` 当作根目录，用自己的文件 API 组合出路径，不需要经过 `storage.*`：

```rust
let path = std::path::Path::new(storage_path).join("notes.json");
```

绕开 `storage.*` 以后，宿主不再替你处理下面这些事情，需要插件自己负责：

- **写入不是原子的。** 宿主写入时先写临时文件再替换，直接写文件时没有这一步，写到一半被结束时文件可能只写了一半。需要时请自己写临时文件再改名。
- **路径不再被检查。** 宿主会拒绝超出存储目录的路径。直接读写时，`..` 或者符号链接指向的位置都不受限制，请只使用自己拼出的路径。
- **单个文件的大小不再被检查。** 宿主对 `storage.*` 有单个文件 3 MiB 的限制，直接写文件时不检查。

路径只在本次激活内有效，不要把它写进配置文件。用户清除插件数据时，这个目录会被删除并重建，下次激活拿到的是新路径。

和 `storage.*` 混用时，两边看到的是同一份数据，但不要用两边同时写同一个文件。

## 构建 Rust 示例

仓库中的 [examples/plugin-native-rust](https://github.com/thewakingsands/mojito-plugins/tree/main/examples/plugin-native-rust) 是一个完整的 Rust 示例。它是一个独立的 Cargo workspace，依赖仓库中的 `plugin-protocol`，导出上文介绍的 C ABI。

示例做的事情很简单：

1. 在 `create` 中发送一个 `session.get` 请求，读取当前的会话。
2. 收到这个请求的 `response` 以后，把 `hello` 中的 `storagePath` 连同读取的结果写进 `log.write` 请求，然后发送 `ready`。
3. 在 `request_stop` 中清空还没有发送的消息，发送 `stopped`。

示例中的所有工作都在透镜草调用它的那个线程上完成，没有使用其他线程。真正的插件如果有自己的线程，需要按照上一节的要求，在发送 `stopped` 之前结束它们。

在装有 Rust 的 Windows x64 电脑上，从仓库根目录运行：

```sh
node examples/plugin-native-rust/build.mjs
```

构建脚本会为 `x86_64-pc-windows-msvc` 构建 release 版本的 DLL，并把它和 `plugin.json` 一起复制到示例的 `dist` 目录中。

## 开发与调试

开发时，在开发者工具中登记 `dist` 目录中的 `plugin.json`，然后点击“启动”。插件启动以后，可以在“插件日志”中看到示例写下的日志。原生插件只能从构建目录运行，不能使用开发服务器；修改代码以后，请重新构建，再停止并启动插件。开发者工具的用法见[开发与调试](./debugging.md)。

插件没能启动或者被结束时，开发插件详情中会显示原因。与原生插件有关的常见原因如下：

| 原因 | 含义 |
| --- | --- |
| `native_create_failed` | `create` 没有返回 `MOJITO_OK`。 |
| `native_activation_timeout` | 插件在 10 秒内没有发送 `ready`。 |
| `native_export_timeout` | 某次函数调用没有在 100 毫秒内返回。 |
| `native_input_stalled` | `submit` 持续返回 `MOJITO_BUSY`。 |
| `native_stop_timeout` | 插件在 `request_stop` 之后 10 秒内没有发送 `stopped`。 |
| `native_protocol_error` | 插件发出的消息无法解码，或者不符合协议。 |

发布时，用 `dist` 目录作为[打包](./packaging.md)的输入。打包工具可以在任何系统上打包和检查原生插件，但这不会改变 DLL 本身能在哪些平台上运行。

## 限制

| 项目 | 限制 |
| --- | --- |
| 平台 | Windows x64，ABI 版本 1。 |
| DLL | x64 原生 DLL（PE32+），不能是 .NET 程序集。 |
| 单条消息 | 不能超过 4 MiB。 |
| 存储的单个文件 | 通过 `storage.*` 写入时不能超过 3 MiB，manifest 中的 `storage.fileBytes` 也不能设得比它大。直接写存储目录时宿主不检查大小。 |
| 读取游戏资源 | `data.resource` 读取的资源超过 3 MiB 时，调用会失败，错误码为 `quota_exceeded`。 |
| 运行方式 | 只能从构建目录运行，不能使用开发服务器。 |
| 管理员权限 | 只能通过 manifest 的 [`requiresAdmin`](../reference/manifest.md#requiresadmin) 声明，不能自行请求提权。游戏以管理员身份运行时，插件仍以普通权限运行。 |

## 小结

- 原生插件的后台是一个 Windows x64 DLL，在独立的进程中运行。只有在 Worker 无法实现需要的功能时，才考虑使用它。
- 用户每次安装或更新原生插件，都需要确认风险。
- DLL 导出 C ABI，透镜草通过 `submit` 和 `poll` 与它交换 MessagePack 编码的消息。
- 每次函数调用都要很快返回，耗时的工作请放到插件自己的线程中。
- 原生插件的 `hello` 带着自己的存储目录，可以直接用文件 API 读写；但宿主对 `storage.*` 的保护在这种情况下不生效。
