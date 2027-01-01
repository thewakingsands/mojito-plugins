# AGENTS.md

本仓库是透镜草的插件 SDK、包格式编解码器、开发者示例和官方插件的 pnpm monorepo，另有一个 Cargo workspace。
使用说明见 [README.zh-CN.md](README.zh-CN.md)，SDK、打包工具和官方插件的发布流程见 [docs/releasing.md](docs/releasing.md)。

## 文档规则

- **语言**：文档以中文为主。代码标识、命令、文件名、协议名，以及习惯用英文的专有名词（Plugin API、manifest、capability、worker、IPC、HMR、CI、Electron、Velopack 等）保持英文，不硬译。
- **README 中英两份**：`README.md` 写英文，同目录的 `README.zh-CN.md` 写中文，两份内容一致，开头互相链接：英文版写 `English | [简体中文](README.zh-CN.md)`，中文版写 `[English](README.md) | 简体中文`。改其中一份时同时改另一份。
- **独立可读**：仓库里的文档要不依赖外部系统就能读懂。不写内部工单编号、评论链接、spec 版本，也不写某人的意见或决定过程；需要理由时直接写理由本身（写“光泽渐变显得过时，不用”，不写“某某认为像 Aero”）。
- **规范与设计记录分开**：
  - 规范写给之后改代码的人和 Agent，用“要／不要”的句式，适用于新功能。
  - 设计记录写某个页面或流程现在是什么样、为什么这样。
  - 本仓库的规范是本文件和 SDK 的 `docs/guide/style.md`（插件样式规则）；SDK 的 `GUIDE.md` 和 `docs/` 中的其余页面是对外文档。
- **随代码更新**：改变规范或页面行为的提交，在同一个提交里更新对应的文档。文档和代码不一致时修正文档，不保留过时的段落。
- 提交信息和代码注释用英文。

SDK 开发文档在 `packages/plugin-sdk/docs/`，中文位于根目录，英文位于 `en/`，`GUIDE.md` 提供入口。正文随 SDK 发布，`.vitepress/` 保存站点配置并排除在 npm 包外。改动公开 API 或宿主行为约定时，同步更新中英文正文；完整签名链接到类型定义，示例与 `packages/plugin-sdk/src` 的实际导出一致。

## 目录结构

- `packages/plugin-sdk`：`@ffcafe/mojito-plugin-sdk`，插件作者使用的 SDK，以 LGPL-3.0-only 发布到 npm。
- `packages/package`：`@ffcafe/mojito-package`，Node CLI 和浏览器共用的 WASM 工具包。
- `packages/*` 的其余目录：官方插件及其依赖（`matcha`、`combat-model`、`combat-statistics`、`overlay-plugins`、`raidboss`、`plugin-raidboss`、`raidboss-tools`、`plugin-skill-display`、`deepseek-tts`、`ping`）。这些包都是 `private`，不发布到 npm；官方插件以签名的 `.lgpkg` 包发布，列表见 `scripts/pack-official.mjs`。
- `examples/*`：开发者示例和测试插件，同属 pnpm workspace。
- `crates/package`：包格式编解码器、CLI `mojito-package`、C ABI（`ffi` feature）和插件包工作台（`crates/package/web`）。
- `crates/plugin-protocol` 和 `include/`：原生插件协议和 C 头文件。
- `crates/ping`：官方插件“延迟显示”（`packages/ping`）的原生后台 DLL。
- `scripts/`：官方包打包（`pack-official.mjs`）、悬浮窗模板构建（`overlay-templates/`）、插件包工作台构建、冒烟测试和遥测验收脚本。
- `vendor/matcha-overlay`：git submodule，Matcha 的界面，也是 pnpm workspace 成员。`packages/raidboss/vendor/cactbot` 是改编的 cactbot 副本。`vendor/` 下的内容不经过 biome 检查。

## 构建与检查

环境：Node 24（`.nvmrc`）、pnpm 12.13.0（`packageManager`）、stable Rust。`pnpm build` 会构建 `crates/ping` 的 Windows DLL：在 Windows 上需要 `x86_64-pc-windows-msvc` target，在其他系统上还需要 cargo-xwin 和 `lld`（提供 `lld-link`）。首次检出先运行 `git submodule update --init --recursive` 和 `pnpm install --frozen-lockfile`。

根目录 `package.json` 中的脚本：

- `pnpm build`：构建 Rust CLI（`build:package`）和所有 workspace 包，包括 WASM 打包工具；`pnpm build:official` 等同于它。
- `pnpm build:package:npm`：构建 npm 打包工具，需要 `wasm32-unknown-unknown` target 和 `wasm-bindgen-cli` 0.2.129。`pnpm test:package:npm` 验证 CLI、原生互操作和安装后的 tarball。
- `pnpm docs:dev`、`pnpm docs:build`、`pnpm docs:preview`：启动、构建和预览插件开发文档。
- `pnpm build:web`：构建插件包工作台到 `dist/package-web`（需要 `wasm32-unknown-unknown` target 和 `wasm-bindgen-cli` 0.2.129）。
- `pnpm typecheck`、`pnpm lint`（`biome check`）、`pnpm lint:fix`（`biome check --write`）。
- `pnpm test`：vitest 加上 `scripts/overlay-templates/*.test.mjs`。
- `pnpm test:package`：Rust 编解码器、协议、CLI 和 FFI 的测试与冒烟测试。
- `pnpm test:official`：`scripts/pack-official.test.mjs`。
- `pnpm pack:official <private.jwk> <expected-fingerprint>`：为官方插件签名打包。

CI（`.github/workflows/checks.yml`）的 `plugins` job 等待 `changes` 判定变更范围。所有路径都运行 `pnpm install --frozen-lockfile`、`pnpm docs:build` 和 `pnpm lint`。只有确定变更全部是 `packages/plugin-sdk/docs/` 下的普通 Markdown 文件（不含 `.vitepress`）时，才跳过 Rust 工具链和插件检查。新分支、tag、空差异或无法确定范围时走完整检查。

完整检查在文档构建后按以下顺序执行：

1. 模板缓存未命中时运行 `pnpm build:official`。精确命中时复用 `packages/overlay-plugins/dist`，构建 Rust CLI 和其余 workspace 包，单独运行模板包的 `typecheck`，再用 `scripts/link-official-sources.mjs` 更新当前提交的来源链接。
2. 递归类型检查跳过已执行相同 `tsc --noEmit` 的八个包：`act-log`、`combat-statistics`、`deepseek-tts`、`matcha`、`overlay-plugins`、`ping`、`plugin-raidboss` 和 `plugin-skill-display`。保留 `raidboss` 的 `typecheck:tests` 和 `examples/tsconfig.json` 检查。CI 不再直接调用根目录的 `pnpm typecheck`；改动根 `typecheck` 脚本或这八个包的检查方式时，须同步更新 `checks.yml` 的类型检查步骤。
3. 运行 `pnpm lint`、`pnpm test`、`pnpm test:official`、`pnpm test:package:npm`，再构建 `examples/overlayplugin-fixture`。仅在 `plugins` 成功后保存新模板缓存。

改动 Rust 代码、协议、头文件或 `examples/catalog` 时，codec job 还会在 Linux 和 Windows 上运行 `cargo fmt --all --check`、`mojito-package` 和 `ping` 的 `cargo clippy`、Cargo 测试和冒烟测试；`ping` 的集成测试只在 Windows 上运行。web job 在 PR 中构建受影响的工作台。提交前在本地跑过对应的检查。

启用 `PAGES_DEPLOY_ENABLED` 后，推送到 `main` 会通过 `.github/workflows/pages.yml` 发布工作台和文档。`build` job 将两者打包为同一个 Pages 产物并上传，`deploy` job 等待上传完成后再部署。

格式：TypeScript/JavaScript/JSON 由 biome 格式化（2 空格缩进、行宽 120、单引号、不写分号）；Rust 由 `rustfmt.toml` 约束（2 空格缩进，style edition 2024）。

## SDK 与宿主的版本锁定

- 宿主以 `github:thewakingsands/mojito-plugins#<commit>&path:packages/plugin-sdk` 引用 SDK，pnpm 通过 `prepare` 脚本构建。原生 crate 的 Cargo git 依赖通过 `rev` 固定到与 SDK 相同的提交。包名和插件 ID 要保持不变。
- `sdk-v*` tag 会把 SDK 发布到 npm（`.github/workflows/sdk-publish.yml`）。不要给只供宿主锁定的提交推送这类 tag；发布时 tag 必须与 `packages/plugin-sdk/package.json` 的版本一致，并指向 `main` 上的提交。
- `package-v*` tag 发布 `@ffcafe/mojito-package`（`.github/workflows/package-publish.yml`），须匹配该包版本并指向 `main`。npm 产物携带预编译 WASM；发布前须具备确认适用的许可证和 npm 发布权限。
- 宿主从不含 submodule 的 GitHub tarball 安装 SDK，因此 Matcha 用 `link:` 引用 `vendor/matcha-overlay`，`pnpm-workspace.yaml` 设置 `frozenLockfile: false`。本仓库的检查仍要使用 `--frozen-lockfile`。
- 同时改两个仓库时，开发阶段用临时的本地链接或 Cargo override，最后提交锁定的 git 源；不要提交本地 override。
- SDK 包的 `files` 包含 `dist`、`GUIDE.md`、`docs` 和 `COPYING`；移动或重命名这些文档时同步修改 `files`。

## Plugin API 版本

Plugin API 的版本是 `packages/plugin-sdk/src/schema.ts` 中的 `pluginApiVersion`，宿主从 SDK 读取它。

- 增加新的接口或功能时，只提高第三段（`1.0.0` → `1.0.1`），前两段保持不变。
- 不要引入破坏性变更，主版本原则上永远不变。声明 `^1.0.0` 的现有插件要能继续工作。
- 不要在文档和 SDK 的类型注释中标注某项功能从哪个版本开始提供（包括 `@since`）。文档只让作者写 `^1.0.0`。
