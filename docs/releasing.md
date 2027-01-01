# 发布

本文档面向维护者，说明 SDK、打包工具和官方插件的发布流程，以及插件包工作台与文档站点的部署。各项发布都需要相应的发布授权。

## 发布 SDK

先在 `packages/plugin-sdk/package.json` 中设好版本号，再推送 `sdk-v<version>`。
tag 必须与该版本一致，并指向 `main` 上的提交。SDK 工作流会先构建、类型检查并测试 SDK，
再通过 OIDC 发布到 npm。

在 npm 上为 `@ffcafe/mojito-plugin-sdk` 配置可信发布者：仓库 `thewakingsands/mojito-plugins`，
工作流 `sdk-publish.yml`，不设 environment，允许运行 `npm publish`。不需要 npm token secret。
添加可信发布者后，须在两天内完成首次发布。

```sh
npm trust github @ffcafe/mojito-plugin-sdk --repo thewakingsands/mojito-plugins --file sdk-publish.yml --allow-publish
```

## 发布打包工具

`pnpm build:package:npm` 构建 WASM 和 JavaScript 包；`pnpm test:package:npm` 校验 CLI、原生互操作，以及 PATH 中没有 Rust 时安装的 npm tarball。
发布前确认打包工具的许可证，将正文和许可声明纳入 npm 包，并为 `@ffcafe/mojito-package` 配置本仓库 `package-publish.yml` 的 npm 可信发布者。
获授权后推送 `package-v<version>`，标签须匹配 `packages/package/package.json` 的版本并指向 `main` 上的提交。工作流完成构建和测试后通过 OIDC 发布。

## 为官方包签名

首次正式发布前，为全部官方插件生成一个 Ed25519 JWK，并保留下来用于以后的更新。
密钥放在仓库和插件输入目录之外：

```sh
pnpm pack:official /path/to/official.jwk EXPECTED_FINGERPRINT
```

先运行 `pnpm build:official`。构建会在插件 manifest 写入指向固定提交的 GitHub 源码链接。
签名命令先用 SDK 的 `manifest()` 检查全部构建清单，并核对 ID、源码链接和许可证；任何一份不合格时直接退出，
不清理也不创建 `dist/official`，不调用签名工具。全部通过后，它才清理 `dist/official`，为各官方插件写入已验证的
`.lgpkg` 包，并生成 `SHA256SUMS`。插件版本取自各自的 manifest。官方清单见 `scripts/official-plugins.mjs` 和
`scripts/overlay-templates/templates.mjs`。

推送任何 `official-v*` tag 前，为仓库配置 Actions Secret `MATCHA_UNIVERSALIS_API_KEY`。
即使只发布其他单个插件，工作流也会先构建全部插件。Key 缺失、为空或仅含空白时，工作流会在构建前报错。
只有官方构建步骤接收此 Key。它会以明文编入 Matcha 的 worker，必须使用可随客户端分发的值。
普通 CI 和本地构建不要求配置；未配置时 Matcha 禁用物价查询和上传。
上传者 ID 由 Matcha 首次激活时在本地随机生成，保存在插件配置中，清除插件数据后才会重新生成。

工作流通过 artifact 传递运行时目录和 CLI，再在单独的 job 中签名。
把共用私钥配置为 secret `OFFICIAL_SIGNING_JWK`，把它的公钥指纹配置为
变量 `OFFICIAL_SIGNER_FINGERPRINT`。签名产物继续作为 GitHub Release 附件保存。

上传 job 使用 GitHub Actions 签发的短期 OIDC 令牌，将签名后的 `.lgpkg` 包发送至
`POST /api/admin/drafts`。用仓库变量或仓库 Secret `MOJITO_SERVER_URL` 配置服务端的 HTTPS `public_url`。
两者都设置时优先使用仓库变量。
上传地址同时用作令牌的 audience。`official-v*` tag 的写权限只授予受信任的发布维护者。
只发布单个插件时，在 tag 后面加上插件 ID 的最后一段，例如 `official-vX.Y.Z-ember` 或
`official-vX.Y.Z-skill-display`，GitHub Release 和后台草稿都只包含这一个插件。原生插件的 manifest 中写有指向
发布提交的源码链接，重新发布全部插件会改变它们的包内容，对已发布过的版本会被服务端拒绝，因此在只改动一个插件时
使用这种 tag。
上传后仍需在后台确认签名者并发布到 TEST、PROD。失败时使用 Actions 的“重新运行失败的作业”，
继续使用原来的签名产物。已发布过的版本若包内容相同则返回成功；内容变化时须提高对应插件的 manifest 版本号。
发布 SDK 版本、推送 tag 和发布官方包都需要相应的发布授权。宿主将原生 crate 和 SDK 固定到同一个提交，
在 Cargo 的 `rev` 和 pnpm 的 Git 引用中使用相同的提交哈希。

## 插件主要用途与重新发布

每个插件的 `plugin.json` 都必须声明一个 `category`。只有展示战斗统计数据的悬浮窗模板和皮肤写 `overlay`，其余插件即使只提供悬浮窗也写 `feature`。
官方的 7 个功能插件是 ACT 日志、战斗统计、DeepSeek 语音、Matcha、Raidboss、延迟显示和 SkillDisplay。
12 个战斗统计模板（包括 MopiMopi v1 和 MopiMopi2）归入“悬浮窗”。
`scripts/official-plugins.test.mjs` 单独列出了每个官方插件的用途，改动用途或官方清单时要同时修改它。

首次引入 `category` 时，缺少该字段的旧包无法通过新版宿主校验，需要配套发布全部官方插件。
后续调整分类只重发变更的插件。例如将 Matcha、Raidboss、延迟显示和 SkillDisplay 调整为功能插件时，
分别使用后缀为 `matcha`、`raidboss`、`ping` 和 `skill-display` 的单插件 tag，不重发其他同版包。

1. 核对后台草稿、TEST 和 PROD 中待更新插件的版本和签名者指纹，确认本批 manifest 的版本号都比已有版本高。
2. 按发布范围推送单插件 tag 或全量 `official-v<version>` tag，由工作流用 `OFFICIAL_SIGNING_JWK` 正式签名并上传后台草稿。
   本地用临时测试密钥运行 `pnpm test:official` 只能验证打包流程，产物不能发布。
3. 仓库条目从新签名的包生成（宿主的 `tools/catalog/entry.mjs`），不要手工修改条目中的 `manifest`：
   它必须与包中经过签名的 manifest 完全一致，只有 `category` 不同也会被拒绝安装。
4. 先发布到 TEST，核对官方目录中 7 个功能插件和 12 个悬浮窗的成员。确认四个调整分类的插件只在功能分类中，
   战斗统计模板只在悬浮窗分类中。验证安装战斗统计和 Ember，并检查四个插件全新安装和从旧版更新后设置与悬浮窗均可用。
5. 确认无误后把同一批包发布到 PROD，再按上一步复核一次。
6. 条目与签名清单不一致、分组错误或安装更新失败时，暂停推广。

发布说明中提醒第三方作者：补上 `category`，提高版本号，重新签名并重新生成仓库条目。也提醒用户：已安装插件的当前版本
或可以回退的版本缺少这个字段时，插件列表会显示“无法读取”；主动移除这样的插件可能会同时删除插件的数据。

## 插件包工作台与文档站点

插件包工作台构建到 `dist/package-web`，Worker 和 WASM 使用相对地址，因此可以部署在 Pages 的
`/mojito-plugins/` 路径下。只有仓库变量 `PAGES_DEPLOY_ENABLED` 为 `true` 时，推送到 `main`
才会构建工作台与文档，合成为一个 `dist/pages` 产物，并通过 `github-pages` environment 部署；
文档位于其中的 `docs/`。设置该变量之前，
先把 Pages 的来源设为 GitHub Actions、在该 environment 中允许 `main` 并授权部署；
工作流不会自动修改这些设置。

