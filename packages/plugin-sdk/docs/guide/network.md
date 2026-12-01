# 网络请求

有些插件需要访问网络，例如从自己的服务器下载最新的副本时间轴，把战斗记录上传到网站，或者调用在线的语音合成服务。本章介绍插件怎样声明自己要访问的网站，页面和后台分别怎样发起请求，以及怎样在用户的浏览器中打开一个链接。

## 声明要访问的网站

插件能访问哪些网站，由 manifest 中的 `networkOrigins` 决定。它是一个 origin 的列表，origin 指网址中协议、主机和端口组成的部分：

```json
{
  "networkOrigins": ["https://api.example.com", "https://cdn.example.com"]
}
```

插件只能访问列表中的网站。如果插件声明了 `http.request` 权限，用户安装插件时，会在这项权限下看到这个列表。请只列出插件确实需要访问的网站；不需要访问网络的插件，写一个空数组即可。

每一项都需要是规范的 `http:` 或 `https:` origin：

| 写法 | 是否有效 | 原因 |
| --- | --- | --- |
| `https://api.example.com` | 有效 | |
| `http://127.0.0.1:8080` | 有效 | 非默认的端口需要写明。 |
| `https://api.example.com/` | 无效 | 结尾不能有 `/`。 |
| `https://api.example.com/v1` | 无效 | 不能带有路径。 |
| `https://API.example.com` | 无效 | 主机名需要使用小写。 |
| `https://api.example.com:443` | 无效 | 默认的端口不能写出来。 |
| `https://user:pass@api.example.com` | 无效 | 不能带有用户名或密码。 |
| `wss://api.example.com` | 无效 | 只支持 `http:` 和 `https:`。 |

简单地说，把网址交给浏览器的 `new URL(...)`，它的 `origin` 属性应当与你写的完全相同。manifest 中有无效的 origin 时，透镜草会拒绝这个 manifest。

同一个网站的不同子域名是不同的 origin。如果插件需要访问 `api.example.com` 和 `cdn.example.com`，就需要分别列出它们。

## 在页面中请求

插件的页面就是普通的网页。只要目标网站在 `networkOrigins` 中，页面就可以直接用 `fetch` 请求它，不需要另外申请权限：

```ts
const response = await fetch('https://api.example.com/notice.json')
const notice = (await response.json()) as { title: string }
document.querySelector('h1')!.textContent = notice.title
```

除了 `fetch`，页面还可以直接从这些网站加载以下资源：

- 图片、样式表、字体和音视频文件；
- 脚本，例如从 CDN 加载的第三方库。

有几类资源只能来自插件包，不能从网络上加载：

- `<iframe>` 中的页面；
- Web Worker 的脚本（也可以使用 Blob URL 创建 Worker）。

不在 `networkOrigins` 中的网站，页面无法访问，请求会被拦截。

页面的地址不属于目标网站，所以页面中的 `fetch` 是一次跨域请求，浏览器的 CORS 规则仍然适用：服务器需要在响应中允许跨域访问，页面才能读到响应的内容。如果你无法修改服务器的设置，请改为在后台发起请求，见下文。

### 页面中的链接

用户点击页面中指向插件包以外的链接时，例如 `<a href="https://example.com">`，或者页面调用了 `window.open`，页面本身不会离开。透镜草会询问用户是否在浏览器中打开这个地址，用户确认后，才会在系统的浏览器中打开它。这只适用于 `http:` 和 `https:` 地址，并且不受 `networkOrigins` 的限制。

## 在后台请求

插件的后台不能直接访问网络，`fetch` 在后台中无法使用。后台需要通过 `context.http.request`，由透镜草代为发起请求。

后台的网络请求需要敏感权限 `http.request`。与其他敏感权限一样，用户可以拒绝它，也可以在插件运行时撤回。

### 第一个请求

声明 `http.request` 权限，并在 `networkOrigins` 中列出目标网站以后，就可以发起请求：

```ts
import type { PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function fetchNotice(context: PluginContext) {
  const response = await context.http.request('https://api.example.com/notice.json', { timeoutMs: 10_000 })
  if (response.status !== 200) throw new Error(`服务器返回了 ${response.status}`)
  const notice = JSON.parse(new TextDecoder().decode(response.body)) as { title: string }
  context.views.set('notice', notice.title)
}
```

`request` 返回的对象包含：

| 字段 | 内容 |
| --- | --- |
| `status` | HTTP 状态码。 |
| `headers` | 响应头。名称都是小写的，同名的多个响应头会用逗号合并。`set-cookie` 不包含在其中。 |
| `body` | 响应的内容，类型为 `Uint8Array`。文本需要用 `TextDecoder` 解码。 |
| `url` | 最终的地址。如果请求经过了重定向，它是最后一次重定向以后的地址。 |

服务器返回 404、500 这类状态码时，`request` 仍然正常返回，由插件自己检查 `status`。

### 请求的选项

`request` 的第二个参数可以包含以下选项：

| 选项 | 内容 |
| --- | --- |
| `method` | `GET`（默认）、`HEAD`、`POST`、`PUT`、`PATCH` 或 `DELETE`。 |
| `headers` | 请求头，名称不区分大小写，但同一个名称不能出现两次。 |
| `body` | 请求的内容，可以是字符串或 `Uint8Array`。字符串会以 UTF-8 编码发送。 |
| `credentials` | 是否使用 cookie，`omit`（默认）或 `include`，见下文。 |
| `timeoutMs` | 超时时间，单位为毫秒。 |
| `signal` | 用于取消请求的 `AbortSignal`。 |

例如，发送一个带有身份令牌的 JSON 请求：

```ts
const response = await context.http.request('https://api.example.com/reports', {
  method: 'POST',
  headers: { 'content-type': 'application/json', authorization: `Bearer ${token}` },
  body: JSON.stringify({ fights: 3 }),
  timeoutMs: 10_000,
})
```

有几个请求头由透镜草管理，插件不能设置：`host`、`connection`、`transfer-encoding`、`upgrade`、`te`、`trailer`，以及以 `proxy-` 开头的请求头。如果设置了 `content-length`，它必须与 `body` 的实际长度一致。不符合这些要求时，调用会失败，错误码为 `invalid_argument`。

请注意，只有传入了 `timeoutMs`，请求才会有超时限制。如果不传，一个没有响应的服务器会让请求一直等待下去。所以，请为每个请求设置一个合适的超时时间。

请求会使用系统的代理设置和证书。

### 重定向

透镜草会自动跟随重定向，最多 20 次。为了保证插件不会访问未经声明的网站，**每一次重定向的目标也必须在 `networkOrigins` 中**。如果某次重定向指向了列表以外的网站，请求会失败，错误码为 `permission_denied`。这时，之前的请求已经发送到了服务器。

跟随重定向时，还有以下规则：

- 重定向到另一个 origin 时，透镜草只保留 `accept`、`accept-language`、`content-type` 和 `content-length` 这几个请求头，其余的请求头都会被去掉，例如 `authorization`。这样，发给一个网站的令牌不会被带到另一个网站。
- 状态码为 303 时，后续的请求会改为 `GET`，并且不再带有请求的内容。
- 状态码为 301 或 302，而原来的方法不是 `GET` 或 `HEAD` 时，透镜草不会跟随重定向，会把这个 3xx 响应直接返回给插件。
- 状态码为 307 或 308 时，后续的请求保持原来的方法和内容。

### Cookie

默认情况下，请求不会带上 cookie，服务器设置的 cookie 也不会被保存。如果插件需要登录某个网站，并在之后的请求中保持登录状态，可以把 `credentials` 设为 `include`：

```ts
await context.http.request('https://api.example.com/login', {
  method: 'POST',
  body: 'user=me',
  headers: { 'content-type': 'application/x-www-form-urlencoded' },
  credentials: 'include',
})
const me = await context.http.request('https://api.example.com/me', { credentials: 'include' })
```

使用 `credentials: 'include'` 时：

- 透镜草会为每个插件单独保存 cookie，并且按 origin 分开。插件之间、插件与浏览器之间都不会共享 cookie。
- 服务器设置的 cookie 会被保存下来，之后带有 `credentials: 'include'` 的请求会自动带上它们。
- 有过期时间的 cookie 会保存到磁盘上，透镜草重新启动以后仍然有效。
- 不能同时在 `headers` 中设置 `cookie`，否则调用会失败，错误码为 `invalid_argument`。

### 处理失败

`request` 可能因为以下原因失败：

| 错误码 | 原因 |
| --- | --- |
| `unavailable` | 插件没有声明 `http.request`，或者用户拒绝、撤回了它；网络连接失败；重定向超过了 20 次。 |
| `permission_denied` | 请求的地址，或者某次重定向的目标，不在 `networkOrigins` 中。 |
| `timeout` | 超过了 `timeoutMs` 指定的时间。 |
| `invalid_argument` | 地址不是 `http:` 或 `https:` 地址，或者带有用户名和密码；请求头或其他选项不符合要求。 |
| `cancelled` | 请求通过 `signal` 被取消了。 |

其中，`unavailable` 和 `timeout` 是插件运行中很常见的情况：用户可能没有授权，网络也可能不通。请把这些情况当作正常的状态处理，不要让整个插件因此出错：

```ts
import { PluginError, type PluginContext } from '@ffcafe/mojito-plugin-sdk'

export async function refresh(context: PluginContext) {
  try {
    const response = await context.http.request('https://api.example.com/notice.json', { timeoutMs: 10_000 })
    context.views.set('notice', new TextDecoder().decode(response.body))
  } catch (error) {
    if (error instanceof PluginError && (error.code === 'unavailable' || error.code === 'timeout')) {
      // 没有授权、网络不通或者服务器太慢：显示为暂时无法获取，不影响插件的其他功能
      context.views.set('notice', null)
      return
    }
    throw error
  }
}
```

如果想在页面上区分“用户没有授权”和“网络不通”，可以用 `context.capabilities.get()` 读取 `http.request` 当前的状态，详见[权限](./permissions.md)。

::: tip 开发时打开权限
开发实例的敏感权限默认全部关闭，所以在开发者工具中运行插件时，`http.request` 一开始是不可用的。请在开发插件详情的“权限”一节中打开它，再启动插件。插件运行时不能修改这些开关，需要先停止插件。详见[开发与调试](./debugging.md)。
:::

## 在页面中请求，还是在后台请求

两种方式各有适合的场景：

| | 页面 | 后台 |
| --- | --- | --- |
| 需要的权限 | 只需要 `networkOrigins` | `networkOrigins` 和敏感权限 `http.request` |
| 何时可用 | 只在页面打开时 | 插件运行期间一直可用 |
| 跨域限制 | 服务器需要允许跨域访问 | 不受 CORS 限制 |
| 适合的场景 | 页面自己显示的内容，例如公告、图片 | 与游戏数据有关的上传，插件运行期间定时的下载，不支持跨域访问的服务 |

如果页面上显示的内容只是从网上读取、不需要和游戏数据结合，优先在页面中请求，这样插件不需要申请敏感权限。

## 在浏览器中打开链接

有时插件需要把用户带到一个网页，例如插件的主页，或者一份在线的战斗报告。在页面中，普通的链接就能做到这一点，见上文的[页面中的链接](#页面中的链接)。在后台中，可以调用 `context.host.openExternal`：

```ts
await context.views.onCommand('open-homepage', async () => {
  return context.host.openExternal('https://example.com/my-plugin')
})
```

`openExternal` 不需要声明任何权限，也不受 `networkOrigins` 的限制。每次调用时，透镜草都会显示一个“打开外部链接”的确认框，其中包括插件的 ID 和完整的地址。用户点击“在浏览器中打开”以后，透镜草才会在系统的浏览器中打开它。

`openExternal` 返回 `opened` 或者 `cancelled`，分别表示用户打开了链接和取消了操作。地址必须是 `http:` 或 `https:` 地址，并且不能带有用户名和密码，否则调用会失败，错误码为 `invalid_argument`。

## 常见错误

- **`networkOrigins` 中的地址带有路径或结尾的 `/`。** 请只写 origin，例如 `https://api.example.com`。
- **只列出了第一个网站，忘了重定向的目标。** 如果服务器会把请求重定向到另一个网站，例如 CDN，这个网站也需要列在 `networkOrigins` 中。
- **在后台使用 `fetch`。** 后台不能直接访问网络，请使用 `context.http.request`。
- **没有设置 `timeoutMs`。** 一个没有响应的服务器会让请求一直等待下去。
- **把 `unavailable` 当作插件的错误。** 用户可以拒绝 `http.request`，网络也可能不通，插件应当在没有网络的情况下继续工作。
- **开发时忘了打开敏感权限。** 开发实例的 `http.request` 默认是关闭的。

## 小结

- `networkOrigins` 声明插件可以访问的网站，每一项都是规范的 `http:` 或 `https:` origin。
- 页面可以直接用 `fetch` 请求这些网站，也可以从它们加载图片、样式、字体、音视频和脚本，但要遵守 CORS 规则。
- 后台通过 `context.http.request` 发起请求，需要敏感权限 `http.request`。每一次重定向的目标都必须在 `networkOrigins` 中。
- `context.host.openExternal` 在用户确认后用浏览器打开链接，不需要权限。
