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
签名命令会清理 `dist/official`，为各官方插件写入已验证的 `.lgpkg` 包，并生成 `SHA256SUMS`。
插件版本取自各自的 manifest。

`official-v*` tag 工作流在没有 secret 的情况下构建，通过 artifact 传递运行时目录和 CLI，
再在单独的 job 中签名。把共用私钥配置为 secret `OFFICIAL_SIGNING_JWK`，把它的公钥指纹配置为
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
发布 SDK 版本、推送 tag 和发布官方包都需要相应的发布授权。Cargo 使用的源码 tag `v0.1.0`
与官方发布 tag 相互独立。

## 插件包工作台与文档站点

插件包工作台构建到 `dist/package-web`，Worker 和 WASM 使用相对地址，因此可以部署在 Pages 的
`/mojito-plugins/` 路径下。只有仓库变量 `PAGES_DEPLOY_ENABLED` 为 `true` 时，推送到 `main`
才会构建工作台与文档，合成为一个 `dist/pages` 产物，并通过 `github-pages` environment 部署；
文档位于其中的 `docs/`。设置该变量之前，
先把 Pages 的来源设为 GitHub Actions、在该 environment 中允许 `main` 并授权部署；
工作流不会自动修改这些设置。

