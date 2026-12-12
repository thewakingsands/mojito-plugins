# Quick start

This page takes you from an empty directory to writing the simplest possible plugin and running it in LookingGrass. The whole process takes about five minutes. All you need is a Windows computer with LookingGrass installed. You don't need to install Node.js or any other build tools, and you don't need to start the game.

The plugin does just one thing: whenever the connection state between LookingGrass and the game changes, it writes a log entry.

## Create the plugin

Create a new directory, for example `D:\hello-lookinggrass`, and create two files in it.

### `plugin.json`

The first file is `plugin.json`, the plugin's manifest. LookingGrass uses it to learn the plugin's name, where the entry file is and which permissions it needs:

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

The most important fields are:

- `id` is the plugin's unique identifier, written as `<namespace>.<plugin name>`. Once the plugin is published, it can't be changed.
- `apiVersion` is the range of Plugin API versions the plugin is compatible with. Write `^1.0.0`.
- `category` is the plugin's main use. It is required and must be `"feature"` (feature plugin) or `"overlay"`. This plugin shows no overlay, so it writes `"feature"`.
- `entry` points to the plugin's background file. `"kind": "worker"` means the background is a JavaScript module, which LookingGrass runs in a separate Web Worker.
- `capabilities` lists the permissions the plugin needs. This plugin only reads the session state, so it requests only `session.read`.
- `networkOrigins` lists the websites the plugin may access. This plugin doesn't use the network, so it is an empty array.

For a full description of each field, see [Manifest fields](../reference/manifest.md).

### `entry.mjs`

The second file is `entry.mjs`, the plugin's background:

```js
export async function activate(context) {
  const subscription = context.session.subscribe((batch) => {
    for (const session of batch.items) {
      context.log.info('Session state changed', { state: session.state })
    }
  })
  await subscription.ready
}
```

When LookingGrass starts the plugin, it calls the `activate` function exported by this file and passes in a `context` object. Everything the plugin uses, such as reading data and writing logs, is provided through `context`.

This code does the following:

1. `context.session.subscribe` subscribes to the **session**. The session is the connection between LookingGrass and a data source, which can be a running game or a recorded replay. The session's `state` is `idle` (not connected), `live` (connected to the game) or `replay` (playing a replay).
2. Whenever the session changes, the callback receives a batch, whose `items` are the session data from that period. After the subscription is established, the plugin first receives the current state once, so even if the game isn't running, you immediately get an `idle` entry.
3. `context.log.info` writes a log entry; the second argument holds additional fields.
4. `await subscription.ready` waits for the subscription to be established. If the subscription fails, `activate` fails too, and you can see the reason in the developer tools.

This file is an ordinary JavaScript module that LookingGrass can load directly, so no build step is needed. When the plugin stops, LookingGrass cancels this subscription automatically, so there is no need to write cleanup code here either.

## Open the developer tools

Developing plugins requires LookingGrass's developer tools, which are hidden by default. To open them:

1. Open LookingGrass's "关于" (About) page and click the value of the Build item five times in a row, until the message "已显示开发者设置" (Developer settings are now shown) appears.
2. In "设置 › 开发者" (Settings › Developer), turn on "开发者模式" (Developer mode).
3. "开发者工具" (Developer tools) appears in the sidebar. Go to the "插件" (Plugins) page inside it.

## Register and start the plugin

A plugin registered in the developer tools is called a **development instance**. LookingGrass reads it directly from your directory, so you don't need to reinstall after changing the code.

1. On the "插件" page, click "登记来源" (Register source).
2. In the "登记开发来源" (Register development source) form, set "开发配置名称" (Development profile name) to `dev` and "plugin.json 的绝对路径" (Absolute path of plugin.json) to `D:\hello-lookinggrass\plugin.json`, leave the other fields empty, and click "登记来源".
3. LookingGrass shows the "登记插件开发来源" (Register plugin development source) dialog, asking whether to allow this plugin to load development code from this source. After checking the information, click "登记来源".
4. Select Hello LookingGrass in the list and click "启动" (Start).

The "开发配置名称" tells different development instances apart. LookingGrass stores the configuration and data of a development instance separately under this name, so it doesn't affect an installed copy of the same plugin. The name may contain only lowercase letters, digits, hyphens and underscores.

## View the log

Once the plugin's state becomes "运行中" (Running), click "查看日志" (View logs) in the details, or go to "开发者工具 › 插件日志" (Developer tools › Plugin logs), and you will see an entry like this:

```text
Session state changed {"state":"idle"}
```

This shows that the plugin has started and received the current session state. If you start the game now, another entry with the state `live` will appear.

## Change the code

After changing `entry.mjs`, click "停止" (Stop) and then "启动", and LookingGrass loads the new code. When running a development instance from a directory, LookingGrass re-reads the whole directory every time it starts the plugin.

If the plugin fails to start, the reason is shown at the top of the details. For common problems and how to fix them, see [Development and debugging](./debugging.md#troubleshooting).

## Next steps

You have run your first plugin. Next, we suggest you:

- Follow [Tutorial: Combat timer](./tutorial.md) to write a complete plugin with a page, an overlay and a settings page, using TypeScript and Vite.
- Read the chapters of the "Basics" section, starting with [Plugin structure](./structure.md), to learn about the manifest, permissions, subscriptions, pages and other concepts systematically.
