# 透镜草插件

[English](README.md) | 简体中文

本仓库包含透镜草（LookingGrass）的插件 SDK、打包工具、开发者示例和全部官方插件。透镜草的伤害统计、副本提示、悬浮窗等功能均由插件提供。

- **基于网页技术**：插件后台是标准的 ES module，页面是普通网页，可使用 Vite、React 等前端工具；开发时页面支持 HMR。
- **无需打包即可运行**：在透镜草中登记插件目录即可运行，无需修改透镜草本身。
- **完整的 TypeScript 类型**：会话、游戏状态、战斗事件和游戏数据通过订阅获取，SDK 附带完整的类型声明。
- **统一的界面风格**：宿主为每个页面注入 `--mojito-*` 样式变量，并提供可选的基础样式，插件页面可与主窗口保持一致，并随浅色、深色主题切换。
- **自行发布**：使用自己的密钥签名插件包，与 `catalog.json` 一同放在任意静态网站即可分发；用户添加该插件仓库后即可安装和更新插件。
- **支持原生插件**：需要更底层的能力时，可通过 C ABI 编写 Windows 原生 DLL 插件。

## 快速开始

一个插件只需要两个文件。`plugin.json` 声明插件的标识、入口和所需权限：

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

`entry.mjs` 是插件的后台，透镜草启动插件时调用 `activate(context)`：

```js
export async function activate(context) {
  const subscription = context.session.subscribe((batch) => {
    for (const session of batch.items) context.log.info('Session changed', { state: session.state })
  })
  await subscription.ready
  return () => subscription.dispose()
}
```

在透镜草的开发者工具中登记此目录并启动，即可在插件日志中看到会话状态的变化。完整的步骤，以及页面、悬浮窗、权限、打包与发布，请参阅[插件开发文档](https://thewakingsands.github.io/mojito-plugins/docs/)。

插件打包与校验可以使用 npm 工具 [`@ffcafe/mojito-package`](packages/package/README.zh-CN.md)，也可以使用浏览器中的[插件包工作台](https://thewakingsands.github.io/mojito-plugins/)：私钥和文件只在本机处理。

## 开发者示例

- [`examples/plugin-worker`](examples/plugin-worker)：一个只有后台的插件，订阅会话状态，写入日志并保存配置。
- [`examples/plugin-views`](examples/plugin-views/README.zh-CN.md)：一个带有页面和悬浮窗的插件，演示后台与页面之间的通信，以及开发时如何使用 HMR。
- [`examples/tts-provider`](examples/tts-provider)：一个为语音播报提供音色的插件，提供两个蜂鸣音色，并在两个 TTS 频道中朗读文字。
- [`examples/plugin-native-rust`](examples/plugin-native-rust)：一个用 Rust 编写的原生插件。
- [`examples/catalog`](examples/catalog/README.zh-CN.md)：一个静态发布的插件仓库，包含签名的 `.lgpkg` 包和对应的仓库元数据。
- [`examples/overlayplugin-fixture`](examples/overlayplugin-fixture/README.zh-CN.md)：一组合成的输入数据，用于测试兼容 OverlayPlugin 的悬浮窗。

## 官方插件

官方插件的源码均在本仓库中，可作为完整的参考实现。

| 插件          | 目录                           | 说明                                                                                     |
| ------------- | ------------------------------ | ---------------------------------------------------------------------------------------- |
| 战斗统计      | `packages/combat-statistics`   | 统计小队成员的伤害、治疗与承伤，记录每场战斗并支持回顾分析，同时为悬浮窗插件提供战斗数据 |
| Raidboss      | `packages/plugin-raidboss`     | 根据副本机制提供文字、音效与语音提示，并显示技能时间轴；触发规则来自 cactbot             |
| 伤害统计悬浮窗 | `packages/overlay-plugins`    | 收录 Kagerou、Ember、MopiMopi 等为 OverlayPlugin 编写的伤害统计悬浮窗                     |
| Matcha        | `packages/matcha`              | 提供 FATE、副本匹配与寻宝结果通知，以及市场板比价、潜水艇航行与钓鱼记录等功能             |
| SkillDisplay  | `packages/plugin-skill-display` | 以时间轴形式显示本人施放的技能                                                           |
| DeepSeek 语音 | `packages/deepseek-tts`        | 为语音播报提供 DeepSeek 的海星与暗潮两种音色                                             |
| ACT 日志      | `packages/act-log`             | 将实时采集或录制回放写入 ACT 格式的日志文件                                              |
| 延迟显示      | `packages/ping`                | 在悬浮窗中显示与游戏服务器之间的延迟和丢包率；原生后台位于 `crates/ping`                   |

战斗统计的战斗模型（`packages/combat-model`）负责拆分持续伤害、按增益分摊伤害。Raidboss 的运行时和规则集位于 `packages/raidboss`，社区规则包的构建工具位于 `packages/raidboss-tools`。悬浮窗模板按固定的上游提交构建，并应用本仓库中的补丁。

## 插件包格式

插件以 `.lgpkg` 文件分发：一个使用 Ed25519 签名的 7z 包，校验时检查签名、签名的 manifest 与包内的全部文件。同一个 Rust 编解码器（`crates/package`）同时提供命令行工具、Node-API addon，以及 Node 和浏览器共用的 WASM，透镜草宿主也使用它校验插件包。原生插件的协议与 C 头文件位于 `crates/plugin-protocol` 和 `include`。

## 许可证

[根许可证](LICENSE)为 AGPL-3.0-only，适用于本项目中未单独声明许可的自有代码。[插件 SDK](packages/plugin-sdk/LICENSE) 使用 LGPL-3.0-only，[打包工具](packages/package/LICENSE) 使用 AGPL-3.0-only。

第三方代码和素材（包括游戏素材）不在根许可证的适用范围内。相关声明见各组件随附的许可说明。

## 参与开发

需要 Node.js 24、pnpm 12 和 stable Rust。

```sh
git clone --recurse-submodules https://github.com/thewakingsands/mojito-plugins.git
cd mojito-plugins
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
pnpm install --frozen-lockfile
pnpm build
pnpm test
```

`pnpm docs:dev` 在本地预览插件开发文档。仓库约定与全部检查命令见 [AGENTS.md](AGENTS.md)，SDK、打包工具和官方插件的发布流程见 [docs/releasing.md](docs/releasing.md)。

宿主应用位于 [Mojito](https://github.com/thewakingsands/Mojito) 仓库。
