# Development and debugging

When developing a plugin, you change code, run the plugin and check the result over and over. This chapter covers the tools LookingGrass provides for that loop: running a plugin in the “开发者工具” (Developer tools), using the Vite dev server to skip building every time, using HMR to update pages instantly, and viewing logs and troubleshooting.

If you haven't run a plugin in the developer tools yet, we recommend following the [Quick start](./quick-start.md) first.

## Opening the developer tools

The developer tools are hidden by default. To open them:

1. On LookingGrass's “关于” (About) page, click the value of the Build item 5 times within 4 seconds. LookingGrass shows “已显示开发者设置” (Developer settings are now shown).
2. In “设置 › 开发者” (Settings › Developer), turn on “开发者模式” (Developer mode).
3. “开发者工具” appears in the sidebar. For plugin development you use two of its pages: “插件” (Plugins) and “插件日志” (Plugin logs).

Once developer mode is on, the developer settings stay visible, and you don't need to click again the next time LookingGrass starts.

## Development instances

A plugin registered on the “插件” page of the developer tools is called a **development instance**. A development instance differs from a formally installed plugin in these ways:

- LookingGrass saves the config and data of a development instance separately, under the “开发配置名称” (development profile name) you enter when registering it. So even if the same plugin is installed on your computer, the development instance doesn't read its data, and certainly doesn't replace it. A development profile name can only contain lowercase letters, digits, hyphens and underscores, for example `dev`.
- In a development instance, `context.identity.environment` is `development`; for a formally installed plugin it is `production`.
- The pages and overlays of a development instance don't appear in the sidebar, the home page, settings or the “悬浮窗” (Overlays) page. They can only be previewed in the development plugin's details, as described below.

Select a development instance and its details appear on the right: at the top is the plugin's status along with the “启动” (Start), “停止” (Stop) and “移除来源” (Remove source) buttons; below that are the sections “权限” (Permissions), “视图” (Views) and “日志” (Logs). If the plugin fails to start, the reason for the failure is shown at the top of the details.

### Permissions

A development instance is granted the normal permissions declared in the manifest directly, while sensitive permissions are all off by default. This lets you first confirm that the plugin works properly without sensitive permissions.

If the plugin needs sensitive permissions, turn on the corresponding switches in the “权限” section of the details, then start the plugin. These switches can't be changed while the plugin is running; stop the plugin first. For what a plugin sees when a permission is missing, see [Permissions](./permissions.md).

## Two ways to run

When you register a development instance, you can choose between two ways to run it:

- **Run from the build directory**: fill in only “plugin.json 的绝对路径” (Absolute path to plugin.json), pointing to the `plugin.json` in the build output. You need to rebuild after every code change.
- **Use the dev server**: also fill in the address of the dev server. LookingGrass reads the background and pages directly from the Vite dev server, with no build needed.

The first way is simple and works for any plugin, including native plugins. The second skips the build step and can also use HMR to update pages instantly, which suits times when you change pages often.

## Running from the build directory

First build the plugin, for example:

```sh
npx vite build
```

Then, on the “插件” page, click “登记来源” (Register source), enter the development profile name and the absolute path of `dist\plugin.json`, for example `D:\my-plugin\dist\plugin.json`, and click “登记来源” again. LookingGrass shows a confirmation dialog with the build directory that will be run, and the source is saved only after you confirm.

Each time LookingGrass starts a development instance, it rereads the whole directory that contains `plugin.json`, skipping files that start with `.` and the `node_modules` directory. So after you change and rebuild the plugin, you only need to click “停止” in the details and then “启动” to load the new code.

## Using the dev server

With the dev server, LookingGrass forwards page and background requests to the Vite dev server, so you don't need to rebuild after changing code. This only works for plugins whose background is a Worker; run native plugins from the build directory.

### Configuring Vite

The dev server needs some configuration in `vite.config.ts`. Only the parts related to the dev server are listed below; for the configuration needed for building, see the [tutorial](./tutorial.md):

```ts
import { defineConfig } from 'vite'

const hmr = false

export default defineConfig(({ command }) => ({
  // The path during development; it must match the mount path entered when registering the source
  base: command === 'serve' ? '/my-plugin/' : './',
  // LookingGrass replaces this placeholder with the page's nonce
  html: { cspNonce: '__MOJITO_DEV_NONCE__' },
  server: {
    host: '127.0.0.1',
    port: 5173,
    strictPort: true,
    hmr,
    ws: hmr ? { host: '127.0.0.1', protocol: 'ws', clientPort: 5173 } : false,
  },
  plugins: [
    {
      name: 'mojito-dev-pages',
      apply: 'serve',
      // When not using HMR, remove the HMR client that Vite adds automatically
      transformIndexHtml: {
        order: 'post',
        handler: (html) => (hmr ? html : html.replace(/<script\b[^>]*\/@vite\/client"[^>]*><\/script>/g, '')),
      },
    },
  ],
}))
```

Here is an explanation of each item:

- **`base`**: All files on the dev server live under this path. LookingGrass uses it to tell the dev servers of different plugins apart, so you need to enter the same mount path when registering the source. When building, the relative path `./` is used.
- **`html.cspNonce`**: When LookingGrass reads a page's HTML from the dev server, it replaces `__MOJITO_DEV_NONCE__` in it with the nonce used for this load, and the page's content security policy only allows scripts with this nonce to run. Vite adds this attribute to the tags it generates; for any `<script>` you write in HTML yourself, add `nonce="__MOJITO_DEV_NONCE__"` too.
- **`server`**: Pins the dev server's address and port. The address you enter when registering the source must match it.
- **`mojito-dev-pages`**: Even with HMR turned off, Vite still adds the HMR client script to pages. This small plugin removes it when HMR isn't used.

The `<link>` in a page that references the base stylesheet also needs the `vite-ignore` attribute:

```html
<link rel="stylesheet" href="/host/mojito-base.css" vite-ignore>
```

Otherwise, Vite prepends `base` to this address, making it `/my-plugin/host/mojito-base.css`, and the page can't find LookingGrass's base stylesheet.

### Registering the source

First start the dev server:

```sh
npx vite
```

Then, on the “插件” page, click “登记来源” and fill in the following:

| Field | What to enter |
| --- | --- |
| “开发配置名称” (Development profile name) | For example `dev`. |
| “开发服务器来源（可选）” (Dev server origin, optional) | The dev server's address, for example `http://127.0.0.1:5173`. Give only the protocol, host and port, with no trailing `/`. |
| “plugin.json 的绝对路径” (Absolute path to plugin.json) | The `plugin.json` in the project root, for example `D:\my-plugin\plugin.json`. |
| “挂载路径（可选）” (Mount path, optional) | The same as the development `base` in `vite.config.ts`, for example `/my-plugin/`. When you fill in the dev server origin, this field is required too. |
| “Worker 入口（可选）” (Worker entry, optional) | The background's source file, for example `src/worker.ts`. Available only when the dev server origin is filled in. |
| “页面热更新（HMR）” (Page hot update (HMR)) | Off by default; see below. |

The mount path must meet these requirements:

- It starts with `/`, ends with `/`, and can't be just `/`.
- It can't be under `/host/` or `/plugin/`, which LookingGrass uses itself.
- It can't contain spaces, and can't overlap with the mount path of another development source.

About “Worker 入口”: if you leave it empty, LookingGrass reads the file that `entry.path` in the manifest points to, for example `entry.mjs`, from the dev server. That file is usually a build result and doesn't exist on the dev server. So when using the dev server, fill this field with the background's source file, which Vite serves directly.

After you click “登记来源”, LookingGrass shows a confirmation dialog with the code's origin (the dev server address plus the mount path), the path of the local manifest, and the state of page hot update. Click confirm after checking that everything is right, and the source is saved; if you cancel, it isn't saved.

### After changing code

- **Pages**: If HMR is enabled, Vite updates or reloads the page automatically. If it isn't, close the page and open it again, for example close the preview window and click “预览” (Preview) once more.
- **Background**: Click “停止” in the details, then “启动”. Background code is loaded only when the plugin starts, and HMR doesn't update it.

## Page hot update (HMR)

HMR updates the page you're looking at as soon as you save its code, without closing and reopening it. Enabling it takes two steps:

1. In `vite.config.ts`, change `hmr` to `true`.
2. When registering the source, check “页面热更新（HMR）”. HMR needs the dev server, so you must also fill in the dev server origin.

Pages are loaded through LookingGrass's own protocol, so Vite can't find the dev server from the page's address; that's why the config uses `ws` to specify the address and port of the HMR connection.

You don't need to enter this connection's address separately, because LookingGrass works it out from the dev server origin and the mount path: replace `http://` with `ws://`, or `https://` with `wss://`, then add the mount path. For example, `http://127.0.0.1:5173` and `/my-plugin/` give `ws://127.0.0.1:5173/my-plugin/`. The confirmation dialog shown at registration displays this address; check that it matches Vite's `ws` setting and the development `base`. If you use the dev server without checking HMR, the dialog shows “页面热更新：关闭” (Page hot update: off).

The HMR connection isn't restricted by `networkOrigins` in the manifest, because this address has already been confirmed by you in the dialog.

HMR only updates pages. After changing background code, you still need to stop and restart the plugin.

## Previewing pages and overlays

The pages and overlays of a development instance are all listed in the “视图” section of the details. Click “预览”, and LookingGrass opens it in a separate window:

- The preview window of a feature page is 960 × 640.
- The preview window of an overlay is the same size as its `defaultSize`. It is a normal window with an opaque background, and isn't always shown on top of other windows; see [Overlays](./overlays.md#previewing-overlays-during-development) for details.

After a preview window is open, click “打开 DevTools” (Open DevTools) on the same row, and you can inspect the page's elements, console and network requests just as when debugging a normal web page.

With developer mode on, overlays of formally installed plugins can also be debugged from the “悬浮窗” page, using “打开 DevTools” in each overlay's “更多操作” (More actions) menu.

## Viewing logs

The background's output is viewed on the “插件日志” page of the developer tools. Clicking “查看日志” (View logs) in a development plugin's details opens that plugin's logs directly.

The background can write logs with `context.log`. It has the levels `debug`, `info`, `warn` and `error`, and the second parameter can attach some fields in JSON format, which makes them easy to inspect in the logs:

```ts
context.log.info('Reading settings', { scope: 'party', showNames: true })
```

Output from `console.*` such as `console.log` in the background also appears in “插件日志”. In addition, LookingGrass itself records plugin starts, stops and failures, and these records are marked “宿主” (Host). Errors thrown by `activate` and their call stacks are shown here too.

On the “插件日志” page, you can filter logs by plugin and level, and click a log entry to see its details. “复制” (Copy) copies all the logs currently shown, and “清空” (Clear) clears the logs of the selected plugin, or all logs when “全部插件” (All plugins) is selected. Overly long logs are truncated and marked “已截断” (Truncated).

A few more things to know about plugin logs:

- Logs are kept only in memory, with at most the latest 1000 entries per plugin, and are cleared when LookingGrass exits.
- LookingGrass records plugin logs whether or not developer mode is on, so the logs of formally installed plugins can also be viewed here.
- Output from `console.*` in pages doesn't appear in “插件日志”; look at it in the page's DevTools.

## Troubleshooting

When a plugin fails to start, first look at the reason shown at the top of the development plugin's details, then check the detailed error in “插件日志”. The table below lists common problems:

| Symptom | Cause and fix |
| --- | --- |
| A manifest error is reported when registering or starting | A field in `plugin.json` doesn't meet the requirements. Follow the message and check against [Manifest fields](../reference/manifest.md). Common causes are an `id` containing disallowed characters, or an address in `networkOrigins` with a path or a trailing `/`. |
| An error about the dev server origin or mount path is reported when registering | The dev server origin can only contain the protocol, host and port, for example `http://127.0.0.1:5173`, with no trailing `/`. For the mount path requirements, see above. |
| Startup fails with the reason `incompatible_version` | The `apiVersion` range doesn't include LookingGrass's current Plugin API version. See [Plugin API versions](../index.md#plugin-api-versions). |
| Startup fails with the reason `not_found` | When running from the build directory, the file that `entry.path` points to doesn't exist. Build the plugin first, then check that the path is correct. |
| Startup fails with the reason `worker_failed` | The background couldn't finish starting. Possible causes:<br>· The background file has a syntax error, imports a module that wasn't bundled in, or imports a Node.js module. The background runs in a browser environment and can only use APIs the browser provides. When using the dev server, this error also appears if the file that “Worker 入口” points to doesn't exist.<br>· The background file doesn't export `activate`, or `activate` returned something other than a function.<br>· `activate` threw an error, for example by using a normal permission that isn't declared in the manifest (`permission_denied`), or by passing arguments that don't meet the requirements (`invalid_argument`). The error and call stack are shown in “插件日志”. |
| The page is blank | Check the console in the page's DevTools. Scripts on the dev server are blocked if they don't carry `nonce="__MOJITO_DEV_NONCE__"`. A page also can't use inline scripts, or load resources from outside the plugin package that aren't in `networkOrigins`. |
| `connectView()` fails with the error code `timeout` | The page wasn't loaded by LookingGrass, for example because you opened the HTML file directly in a browser. Open the page through “预览”. |
| The page has no LookingGrass styles during development | The `<link>` that references `/host/mojito-base.css` lacks `vite-ignore`, so Vite prepended the mount path to its address. |
| You changed the page but it doesn't change | Without HMR, you need to close the page and open it again. When running from the build directory, you also need to rebuild first. |
| You changed the background but the behavior doesn't change | The background is loaded only at startup; stop and restart the plugin. When running from the build directory, you also need to rebuild first. |
| `View update rejected` appears in the plugin logs | The value published by `context.views.set` was rejected by LookingGrass; see [Page and background communication](./views.md#when-lookinggrass-rejects-a-published-value). |
| A network request fails | Add the target site's origin to `networkOrigins`. If the request is made by the background through `context.http.request`, the plugin must also declare the `http.request` permission, and that permission must not be turned off. See [Network requests](./network.md) for details. |

## Unit tests

Running a plugin in LookingGrass is good for checking pages and overall behavior. The logic of a plugin's background, such as how statistics are calculated, is better checked with unit tests. The SDK provides `createTestContext`, which creates a `context` that doesn't depend on LookingGrass. See [Unit testing](./testing.md) for details.

## Summary

- Click the value of the Build item on the “关于” page repeatedly to show the developer settings, and after turning on “开发者模式” you can use the developer tools.
- A development instance saves its data separately by development profile name, has sensitive permissions off by default, and its pages and overlays can only be opened through “预览”.
- When running from the build directory, rebuild, then stop and start the plugin. With the dev server, no build is needed, and you can use HMR to update pages instantly.
- The background's logs are viewed in “插件日志”, and a page's console is viewed in the page's DevTools.
