# Network requests

Some plugins need to access the network, for example to download the latest duty timeline from their own server, upload combat records to a website, or call an online speech synthesis service. This chapter covers how a plugin declares the websites it wants to access, how pages and the background each make requests, and how to open a link in the user's browser.

## Declaring the websites to access

Which websites a plugin can access is determined by `networkOrigins` in the manifest. It is a list of origins; an origin is the part of a URL made up of the protocol, host and port:

```json
{
  "networkOrigins": ["https://api.example.com", "https://cdn.example.com"]
}
```

A plugin can only access the websites in the list. If the plugin declares the `http.request` permission, users see this list under that permission when they install the plugin. List only the websites the plugin really needs to access; a plugin that doesn't need the network can simply use an empty array.

Each entry must be a canonical `http:` or `https:` origin:

| Form | Valid | Reason |
| --- | --- | --- |
| `https://api.example.com` | Valid | |
| `http://127.0.0.1:8080` | Valid | A non-default port must be written out. |
| `https://api.example.com/` | Invalid | There can't be a trailing `/`. |
| `https://api.example.com/v1` | Invalid | It can't contain a path. |
| `https://API.example.com` | Invalid | The host name must be lowercase. |
| `https://api.example.com:443` | Invalid | The default port must not be written out. |
| `https://user:pass@api.example.com` | Invalid | It can't contain a user name or password. |
| `wss://api.example.com` | Invalid | Only `http:` and `https:` are supported. |

Put simply, if you pass the URL to the browser's `new URL(...)`, its `origin` property should be exactly what you wrote. If the manifest contains an invalid origin, LookingGrass rejects the manifest.

Different subdomains of the same website are different origins. If a plugin needs to access both `api.example.com` and `cdn.example.com`, list each of them.

## Requests from pages

A plugin's page is an ordinary web page. As long as the target website is in `networkOrigins`, the page can request it directly with `fetch`, without applying for any other permission:

```ts
const response = await fetch('https://api.example.com/notice.json')
const notice = (await response.json()) as { title: string }
document.querySelector('h1')!.textContent = notice.title
```

Besides `fetch`, a page can also load the following resources directly from these websites:

- images, stylesheets, fonts and audio/video files;
- scripts, such as third-party libraries loaded from a CDN.

A few kinds of resources can only come from the plugin package and can't be loaded from the network:

- pages in an `<iframe>`;
- scripts of a Web Worker (you can also create a Worker with a Blob URL).

A page can't access websites that aren't in `networkOrigins`, and the requests are blocked.

A page's address doesn't belong to the target website, so `fetch` in a page is a cross-origin request and the browser's CORS rules still apply: the server must allow cross-origin access in its response before the page can read the response content. If you can't change the server's settings, make the request from the background instead, as described below.

### Links in pages

When the user clicks a link in the page that points outside the plugin package, such as `<a href="https://example.com">`, or the page calls `window.open`, the page itself doesn't navigate away. LookingGrass asks the user whether to open the address in a browser, and only opens it in the system's browser after the user confirms. This applies only to `http:` and `https:` addresses, and isn't limited by `networkOrigins`.

## Requests from the background

A plugin's background can't access the network directly, and `fetch` isn't available in the background. The background has to use `context.http.request`, which lets LookingGrass make the request on its behalf.

Network requests from the background require the sensitive permission `http.request`. Like other sensitive permissions, the user can deny it, and can also revoke it while the plugin is running.

### Your first request

After declaring the `http.request` permission and listing the target website in `networkOrigins`, you can make a request:

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function fetchNotice(context: PluginContext) {
  const response = await context.http.request('https://api.example.com/notice.json', { timeoutMs: 10_000 })
  if (response.status !== 200) throw new Error(`The server returned ${response.status}`)
  const notice = JSON.parse(new TextDecoder().decode(response.body)) as { title: string }
  context.views.set('notice', notice.title)
}
```

The object returned by `request` contains:

| Field | Content |
| --- | --- |
| `status` | The HTTP status code. |
| `headers` | The response headers. All names are lowercase, and multiple headers with the same name are merged with commas. `set-cookie` isn't included. |
| `body` | The response content, of type `Uint8Array`. Text must be decoded with `TextDecoder`. |
| `url` | The final address. If the request went through redirects, it is the address after the last redirect. |

When the server returns a status code such as 404 or 500, `request` still returns normally, and the plugin checks `status` itself.

### Request options

The second parameter of `request` can contain the following options:

| Option | Content |
| --- | --- |
| `method` | `GET` (default), `HEAD`, `POST`, `PUT`, `PATCH` or `DELETE`. |
| `headers` | The request headers. Names are case-insensitive, but the same name can't appear twice. |
| `body` | The request content, either a string or a `Uint8Array`. A string is sent encoded as UTF-8. |
| `credentials` | Whether to use cookies: `omit` (default) or `include`. See below. |
| `timeoutMs` | The timeout, in milliseconds. |
| `signal` | An `AbortSignal` for cancelling the request. |

For example, to send a JSON request with an identity token:

```ts
const response = await context.http.request('https://api.example.com/reports', {
  method: 'POST',
  headers: { 'content-type': 'application/json', authorization: `Bearer ${token}` },
  body: JSON.stringify({ fights: 3 }),
  timeoutMs: 10_000,
})
```

A few request headers are managed by LookingGrass and can't be set by the plugin: `host`, `connection`, `transfer-encoding`, `upgrade`, `te`, `trailer`, and any header starting with `proxy-`. If you set `content-length`, it must match the actual length of `body`. If these requirements aren't met, the call fails with the error code `invalid_argument`.

Note that a request has a timeout only if you pass `timeoutMs`. If you don't, a server that doesn't respond makes the request wait forever. So set a suitable timeout for every request.

Requests use the system's proxy settings and certificates.

### Redirects

LookingGrass follows redirects automatically, up to 20 times. To make sure a plugin never accesses a website it didn't declare, **the target of every redirect must also be in `networkOrigins`**. If a redirect points to a website outside the list, the request fails with the error code `permission_denied`. By then, the earlier request has already been sent to the server.

The following rules also apply when following redirects:

- When redirecting to a different origin, LookingGrass keeps only the `accept`, `accept-language`, `content-type` and `content-length` request headers and removes all others, such as `authorization`. This way, a token sent to one website isn't carried over to another.
- With status code 303, the follow-up request becomes a `GET` and no longer has a request body.
- With status code 301 or 302 when the original method isn't `GET` or `HEAD`, LookingGrass doesn't follow the redirect and returns the 3xx response directly to the plugin.
- With status code 307 or 308, the follow-up request keeps the original method and body.

### Cookies

By default, requests don't send cookies, and cookies set by the server aren't saved. If a plugin needs to log in to a website and stay logged in for later requests, set `credentials` to `include`:

```ts
await context.http.request('https://api.example.com/login', {
  method: 'POST',
  body: 'user=me',
  headers: { 'content-type': 'application/x-www-form-urlencoded' },
  credentials: 'include',
})
const me = await context.http.request('https://api.example.com/me', { credentials: 'include' })
```

When you use `credentials: 'include'`:

- LookingGrass stores cookies separately for each plugin, and separately by origin. Cookies aren't shared between plugins, or between a plugin and the browser.
- Cookies set by the server are saved, and later requests with `credentials: 'include'` send them automatically.
- Cookies with an expiry time are saved to disk and remain valid after LookingGrass restarts.
- You can't also set `cookie` in `headers`; otherwise the call fails with the error code `invalid_argument`.

### Handling failures

`request` can fail for the following reasons:

| Error code | Reason |
| --- | --- |
| `unavailable` | The plugin didn't declare `http.request`, or the user denied or revoked it; the network connection failed; or there were more than 20 redirects. |
| `permission_denied` | The requested address, or the target of a redirect, isn't in `networkOrigins`. |
| `timeout` | The time given by `timeoutMs` was exceeded. |
| `invalid_argument` | The address isn't an `http:` or `https:` address, or contains a user name and password; or the headers or other options don't meet the requirements. |
| `cancelled` | The request was cancelled through `signal`. |

Of these, `unavailable` and `timeout` are very common while a plugin runs: the user may not have granted permission, and the network may be down. Treat these as normal states, and don't let the whole plugin fail because of them:

```ts
import { PluginError, type PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function refresh(context: PluginContext) {
  try {
    const response = await context.http.request('https://api.example.com/notice.json', { timeoutMs: 10_000 })
    context.views.set('notice', new TextDecoder().decode(response.body))
  } catch (error) {
    if (error instanceof PluginError && (error.code === 'unavailable' || error.code === 'timeout')) {
      // Not authorized, network down, or server too slow: show it as temporarily unavailable without affecting the plugin's other features
      context.views.set('notice', null)
      return
    }
    throw error
  }
}
```

If you want the page to tell "the user hasn't granted permission" apart from "the network is down", you can read the current state of `http.request` with `context.capabilities.get()`. See [Permissions](./permissions.md) for details.

::: tip Turn on permissions during development
All sensitive permissions of a development instance are off by default, so when you run a plugin in the developer tools, `http.request` isn't available at first. Turn it on in the "权限" (Permissions) section of the development plugin's details, then start the plugin. You can't change these switches while the plugin is running; stop the plugin first. See [Development and Debugging](./debugging.md) for details.
:::

## Requesting from a page or from the background

Each approach suits different situations:

| | Page | Background |
| --- | --- | --- |
| Permissions needed | Only `networkOrigins` | `networkOrigins` and the sensitive permission `http.request` |
| When it's available | Only while the page is open | Always, while the plugin is running |
| Cross-origin restrictions | The server must allow cross-origin access | Not subject to CORS |
| Suitable for | Content the page displays itself, such as announcements and images | Uploads related to game data, scheduled downloads while the plugin runs, services that don't support cross-origin access |

If the content shown on the page is only read from the web and doesn't need to be combined with game data, prefer requesting from the page, so the plugin doesn't need to apply for a sensitive permission.

## Opening links in the browser

Sometimes a plugin needs to take the user to a web page, such as the plugin's home page or an online combat report. In a page, an ordinary link does this; see [Links in Pages](#links-in-pages) above. In the background, you can call `context.host.openExternal`:

```ts
await context.views.onCommand('open-homepage', async () => {
  return context.host.openExternal('https://example.com/my-plugin')
})
```

`openExternal` doesn't require any permission and isn't limited by `networkOrigins`. On every call, LookingGrass shows a "打开外部链接" (Open external link) confirmation dialog that includes the plugin's ID and the full address. LookingGrass opens it in the system's browser only after the user clicks "在浏览器中打开" (Open in browser).

`openExternal` returns `opened` or `cancelled`, meaning the user opened the link or cancelled the operation. The address must be an `http:` or `https:` address and can't contain a user name or password; otherwise the call fails with the error code `invalid_argument`.

## Common mistakes

- **An address in `networkOrigins` has a path or a trailing `/`.** Write only the origin, such as `https://api.example.com`.
- **Listing only the first website and forgetting the redirect target.** If the server redirects the request to another website, such as a CDN, that website must also be listed in `networkOrigins`.
- **Using `fetch` in the background.** The background can't access the network directly. Use `context.http.request`.
- **Not setting `timeoutMs`.** A server that doesn't respond makes the request wait forever.
- **Treating `unavailable` as a plugin error.** Users can deny `http.request`, and the network can be down. A plugin should keep working without the network.
- **Forgetting to turn on sensitive permissions during development.** `http.request` is off by default in a development instance.

## Summary

- `networkOrigins` declares the websites a plugin can access. Each entry is a canonical `http:` or `https:` origin.
- Pages can request these websites directly with `fetch`, and can also load images, styles, fonts, audio/video and scripts from them, subject to the CORS rules.
- The background makes requests through `context.http.request`, which requires the sensitive permission `http.request`. The target of every redirect must be in `networkOrigins`.
- `context.host.openExternal` opens a link in the browser after the user confirms, and requires no permission.
