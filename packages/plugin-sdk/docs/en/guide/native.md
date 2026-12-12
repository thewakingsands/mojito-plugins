# Native plugins

A plugin's background is usually a JavaScript module that runs in a browser Worker. A Worker runs in an isolated environment and is enough for the vast majority of needs, but it can only use the APIs the browser provides. If your plugin needs a capability the browser environment can't provide, such as using an existing C, C++ or Rust library, you can write the background as a Windows native DLL. Such a plugin is called a **native plugin**.

This chapter covers how native plugins differ from ordinary plugins, how LookingGrass loads and runs them, and how to build the Rust example in the repository.

## When to use a native plugin

A native plugin can do more, but it also costs more:

- **Users have to confirm the risk.** Native code runs directly on the user's computer, and LookingGrass's permission management can't restrict it. Every time a user installs or updates a native plugin, LookingGrass points out the risks and asks the user to confirm explicitly. LookingGrass also never marks a native plugin as "safe" or "trusted".
- **It only runs on Windows x64.** Native plugins currently support only Windows x64, with ABI version 1.
- **Development is harder.** A native plugin can't use the SDK's `context`, and has to encode and decode messages itself according to the protocol. It can only run from the build directory, and can't use the development server.

So first confirm that the feature really can't be implemented in a Worker before you consider a native plugin. For example, network access can use `context.http.request`, and saving files can use `context.storage` or `context.host.openWriteFile`; none of these needs native code.

## What users see

In the installation UI, users see a "原生插件" (Native plugin) notice: “（插件名称）为原生插件，将不受权限管理限制。” (The plugin (plugin name) is a native plugin and is not restricted by permission management.)

After the user clicks install or update, LookingGrass shows another confirmation dialog titled "安装原生插件" (Install native plugin) or "更新原生插件" (Update native plugin). It says “（插件名称）为原生插件，将以当前 Windows 账户的权限运行，不受权限管理限制，可访问本机文件、网络及其他程序” (The plugin (plugin name) is a native plugin. It will run with the permissions of the current Windows account, is not restricted by permission management, and can access local files, the network and other programs), reminds the user “请仅安装来自可信来源的原生插件” (Only install native plugins from trusted sources; when updating, “请仅更新来自可信来源的原生插件” (Only update native plugins from trusted sources)), and shows the plugin's source and the signer's fingerprint. The confirm button can't be clicked during the first 5 seconds, so that users have time to read all of this.

The onboarding flow on LookingGrass's first launch doesn't install native plugins. Users have to confirm the risk on the "插件" (Plugins) page and install them afterwards.

## How a native plugin runs

A native plugin doesn't run inside LookingGrass's main program. LookingGrass starts a separate process for each native plugin and loads the plugin's DLL in that process. Even if the DLL crashes, only that process ends, and neither LookingGrass itself nor other plugins are affected.

The plugin's DLL must be an x64 native DLL (PE32+), and can't be a .NET assembly.

The interaction between the DLL and LookingGrass has two layers:

- **ABI**: a set of C functions the DLL exports. LookingGrass uses them to create a plugin instance, feed in messages, take out messages and stop the plugin.
- **Protocol**: the messages passed through the ABI. A plugin calls LookingGrass's APIs through messages, such as reading the session or writing logs. In a Worker background, the SDK also makes these calls through the same messages.

## The manifest

A native plugin's `entry` must state the DLL's path, the platform it runs on and the ABI version:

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

`kind` is `native`, and `path` points to the DLL in the plugin package, whose extension must be `.dll`. `os`, `arch` and `abiVersion` can currently only be `win32`, `x64` and `1` respectively. Declare platform support only for DLLs you have actually tested on Windows x64.

A native plugin has every permission and doesn't need to declare any in `capabilities`, which is why `capabilities` is an empty array in the example. Its `http.request` can also reach any website, without the `networkOrigins` restriction. The risk warning users see when they install a native plugin already covers this, and the "权限" (Permissions) section of the plugin details only shows "原生插件拥有全部权限" (Native plugins have all permissions). The `capabilities` and `networkOrigins` fields still have to be present, and both can be empty arrays.

## The ABI

The C function declarations are in [mojito_plugin_v1.h](https://github.com/thewakingsands/mojito-plugins/blob/main/include/mojito_plugin_v1.h) in the repository. The DLL must export a function `mojito_plugin_get_api_v1`, which returns a function table `mojito_plugin_api_v1` that includes the functions `create`, `submit`, `poll`, `request_stop` and `destroy`.

Within one activation, LookingGrass calls them in the following order:

1. **Create an instance.** LookingGrass calls `create`, passing LookingGrass's function table `mojito_host_api_v1` and a `hello` message. `hello` contains this activation's ID, the Plugin API version, the plugin's identity, the state of each permission, the limits, the state of the clock, and this activation's storage directory. This function table has a `wake` callback and the `host_ctx` it needs. The plugin must copy these two values, and can't keep a pointer to the function table itself.
2. **Exchange messages.** LookingGrass hands messages to the plugin with `submit`. When the plugin has a message to send to LookingGrass, it first puts it in its own queue and then calls `wake(host_ctx)` to notify LookingGrass; LookingGrass then calls `poll` to take the message out.
3. **Ready.** After the plugin finishes initializing, it sends a `ready` message. It has the same effect as the return of `activate` in a Worker background, and from then on the plugin's state becomes "running".
4. **Stop.** When the plugin needs to stop, LookingGrass calls `request_stop`. After the plugin finishes its cleanup, it sends a `stopped` message.
5. **Destroy.** After LookingGrass takes out the `stopped` message, it calls `destroy` to release the instance. After `destroy`, the plugin must not call `wake` any more.

Each function returns a status code:

| Status code | Meaning |
| --- | --- |
| `MOJITO_OK` | Success. |
| `MOJITO_EMPTY` | During `poll`, the plugin has no message to send. |
| `MOJITO_NEED_BUFFER` | During `poll`, the buffer LookingGrass provided isn't large enough. The plugin must write the required length to the output parameter, and LookingGrass calls again with a larger buffer. |
| `MOJITO_BUSY` | During `submit`, the plugin can't accept new messages for the moment. LookingGrass waits until the plugin's next call to `wake` and then submits the message again, so call `wake` once when the plugin can accept messages. |
| `MOJITO_INVALID_ARGUMENT`, `MOJITO_INTERNAL_ERROR`, `MOJITO_STOPPING` | An invalid argument, an internal error, or the plugin is stopping. |

### Threads and timing

LookingGrass calls these functions one after another on the same thread, never at the same time. `wake` can be called on any thread. It is only for notification, and doesn't call back into the plugin's functions during the call.

Every function LookingGrass calls must return quickly, and must not wait for the network, files or other time-consuming operations inside it. Do time-consuming work in the plugin's own threads, put the results in the queue when done, and then call `wake`. When the plugin stops, wait for all those threads to finish before sending the `stopped` message.

LookingGrass applies the following time limits to native plugins, and ends the plugin when they're exceeded:

- Every call to a function in the DLL must return within 100 milliseconds.
- From startup to sending `ready`, no more than 10 seconds may pass.
- From `request_stop` to sending `stopped`, no more than 10 seconds may pass.
- `submit` may not keep returning `MOJITO_BUSY` for more than 5 seconds.

## The protocol

Every message passed through the ABI is an object encoded with MessagePack, and it always contains three fields: `protocol` (always `1`), `activationId` (this activation's ID, from `hello`) and `kind` (the kind of message). Messages whose `activationId` doesn't match the current activation are rejected.

The protocol's Rust type definitions and the encoding and decoding implementation are in [plugin-protocol](https://github.com/thewakingsands/mojito-plugins/tree/main/crates/plugin-protocol) in the repository. The main message kinds are as follows:

| `kind` | Direction | Purpose |
| --- | --- | --- |
| `hello` | LookingGrass → plugin | The first message when an activation begins. |
| `ready`, `stopped` | Plugin → LookingGrass | The plugin is ready, and the plugin has finished stopping. |
| `request`, `response` | Both | Call a method, and its result. |
| `cancel` | Both | Cancel a request that hasn't completed. |
| `subscribe`, `subscribed`, `batch`, `ack`, `unsubscribe`, `subscriptionClosed` | Both | Establish a subscription, receive batches, acknowledge batches, cancel a subscription, and the notice that a subscription has ended. |
| `capabilitiesChanged`, `clockSync`, `clockReset` | LookingGrass → plugin | The permission state or the clock has changed. |

For example, the request to read the current session is an object like this:

```json
{ "protocol": 1, "activationId": "…", "kind": "request", "id": 0, "method": "session.get", "params": null }
```

After LookingGrass handles it, it returns a `response` message with the same `id`, in which `ok` says whether it succeeded, the result is in `value` on success, and the error is in `error` on failure.

Method names are the same as the names the SDK uses internally, such as `session.get`, `log.write` and `storage.write`. Every method of `context` in a Worker background corresponds to one such request or subscription. [client.ts](https://github.com/thewakingsands/mojito-plugins/blob/main/packages/plugin-sdk/src/client.ts) in the SDK lists how they correspond and the formats of the parameters, and [transport.ts](https://github.com/thewakingsands/mojito-plugins/blob/main/packages/plugin-sdk/src/transport.ts) is the complete implementation of requests, subscriptions and batch acknowledgement. When writing a native plugin, you can use them as a reference for the protocol.

## The fields of hello

The first message of every activation is `hello`, with the following fields:

| Field | Type | Meaning |
| --- | --- | --- |
| `apiVersion` | string | The Plugin API version this activation uses. |
| `identity.id` | string | The plugin ID. |
| `identity.version` | string | The plugin version. |
| `identity.activationId` | string | This activation's ID, the same as the envelope's `activationId`. |
| `identity.mode` | `worker` or `native` | The kind of background. |
| `identity.environment` | `production` or `development` | `production` for an installed plugin, `development` for a development instance. |
| `limits` | object | The limits, with the same structure as the SDK's `context.limits`. |
| `capabilities` | object | The current state of each permission. |
| `clock` | object | The state of the clock. |
| `storagePath` | string | Appears only in native plugins. The absolute path of this plugin's storage directory, such as `C:\Users\me\AppData\Roaming\LookingGrass\plugins\example.plugin\data\storage`. |

`storagePath` is an absolute Windows path. The directory has already been created before activation, and it is the same directory `context.storage` uses. A Worker background and plugin pages can't get the local path, and the SDK's `decodeHello` doesn't read this field either, so a native plugin has to parse it from `hello` itself.

`limits`, `capabilities` and `clock` are LookingGrass's own structures. Rust's [plugin-protocol](https://github.com/thewakingsands/mojito-plugins/tree/main/crates/plugin-protocol) doesn't define types for them; take them out of the envelope when you need them. The identity and `storagePath` are parsed by [plugin-protocol's `Hello`](https://github.com/thewakingsands/mojito-plugins/blob/main/crates/plugin-protocol/src/message.rs), and `Hello::decode` validates the fields above.

## Reading and writing the storage directory directly

A native plugin can treat `storagePath` as its root directory and build paths with its own file APIs, without going through `storage.*`:

```rust
let path = std::path::Path::new(storage_path).join("notes.json");
```

Bypassing `storage.*` means LookingGrass no longer does the following for you, and the plugin has to take care of it itself:

- **Writes aren't atomic.** LookingGrass writes a temporary file and then replaces the target; writing directly skips that step, so a file can be left half-written if the plugin is stopped halfway. Write a temporary file and rename it yourself when it matters.
- **Paths aren't checked.** LookingGrass rejects paths outside the storage directory. When you read and write directly, `..` or a symlink pointing elsewhere isn't restricted, so only use paths you built yourself.
- **File sizes aren't checked.** LookingGrass limits `storage.*` to 3 MiB per file. Writing files directly isn't checked.

The path is only valid for the current activation; don't write it into a configuration file. When the user clears the plugin's data, this directory is deleted and recreated, and the next activation gets a new path.

When you mix the two, both see the same data, but don't write the same file from both at once.

## Building the Rust example

[examples/plugin-native-rust](https://github.com/thewakingsands/mojito-plugins/tree/main/examples/plugin-native-rust) in the repository is a complete Rust example. It is a standalone Cargo workspace that depends on the repository's `plugin-protocol` and exports the C ABI described above.

The example does something very simple:

1. In `create`, it sends a `session.get` request to read the current session.
2. After receiving the `response` to that request, it sends a `log.write` request with the result it read and the `storagePath` from `hello`, and then sends `ready`.
3. In `request_stop`, it clears the messages that haven't been sent yet and sends `stopped`.

All the work in the example is done on the thread LookingGrass calls it on, and no other threads are used. A real plugin that has its own threads must end them before sending `stopped`, as required in the previous section.

On a Windows x64 computer with Rust installed, run this from the repository root:

```sh
node examples/plugin-native-rust/build.mjs
```

The build script builds a release DLL for `x86_64-pc-windows-msvc`, and copies it together with `plugin.json` into the example's `dist` directory.

## Development and debugging

During development, register the `plugin.json` in the `dist` directory in the developer tools, then click "启动" (Start). After the plugin starts, you can see the log the example wrote in "插件日志" (Plugin log). A native plugin can only run from the build directory and can't use the development server; after changing the code, rebuild, then stop and start the plugin. For how to use the developer tools, see [Development and Debugging](./debugging.md).

When a plugin fails to start or is ended, the development plugin's details show the reason. The common reasons related to native plugins are as follows:

| Reason | Meaning |
| --- | --- |
| `native_create_failed` | `create` didn't return `MOJITO_OK`. |
| `native_activation_timeout` | The plugin didn't send `ready` within 10 seconds. |
| `native_export_timeout` | A function call didn't return within 100 milliseconds. |
| `native_input_stalled` | `submit` kept returning `MOJITO_BUSY`. |
| `native_stop_timeout` | The plugin didn't send `stopped` within 10 seconds after `request_stop`. |
| `native_protocol_error` | A message the plugin sent can't be decoded, or doesn't conform to the protocol. |

When publishing, use the `dist` directory as the input for [packaging](./packaging.md). The packaging tool can package and check a native plugin on any system, but this doesn't change which platforms the DLL itself can run on.

## Limits

| Item | Limit |
| --- | --- |
| Platform | Windows x64, ABI version 1. |
| DLL | An x64 native DLL (PE32+), not a .NET assembly. |
| A single message | No more than 4 MiB. |
| A single stored file | No more than 3 MiB when written through `storage.*`, and `storage.fileBytes` in the manifest can't be set larger than that. Writing the storage directory directly isn't checked. |
| Reading game resources | When a resource read by `data.resource` is larger than 3 MiB, the call fails with the error code `quota_exceeded`. |
| How it runs | Only from the build directory; the development server can't be used. |
| Administrator privileges | Only through [`requiresAdmin`](../reference/manifest.md#requiresadmin) in the manifest; don't request elevation yourself. When the game runs as administrator, the plugin still runs unelevated. |

## Summary

- A native plugin's background is a Windows x64 DLL that runs in a separate process. Consider it only when a Worker can't provide the feature you need.
- Users have to confirm the risk every time they install or update a native plugin.
- The DLL exports a C ABI, and LookingGrass exchanges MessagePack-encoded messages with it through `submit` and `poll`.
- Every function call must return quickly; do time-consuming work in the plugin's own threads.
- A native plugin's `hello` carries its own storage directory, so it can read and write files with its own file APIs; the protections `storage.*` provides don't apply in that case.
