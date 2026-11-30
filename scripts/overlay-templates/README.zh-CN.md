# 悬浮窗插件资源

[English](README.md) | 简体中文

`node scripts/overlay-templates/build.mjs` 把拉取到 `.tmp/overlay-templates/sources` 的固定版本上游源码
构建到 `packages/overlay-plugins/dist/<template>`，脚本中列出的每个模板一个目录。再构建
该工作区，补上各自的 manifest 和 worker。启动器独立构建。

脚本使用仓库中的 npm lock、各模板固定的构建工具（例如 Parcel 2.16.4）、Bun 1.3.11 和源码补丁。
依赖和生成的源码放在 `.tmp/overlay-templates`；固定版本的源码检出保持不变。运行时输出包含
`SOURCE.txt` 中的固定上游和补丁链接、`SOURCE.json` 中的上游元数据与适用的许可证。

包内页面使用现有的带沙箱兼容 preload 和所属插件的 ResourceProvider。页面只能跳转到插件声明的文档。
打包和服务配置见 [悬浮窗插件工作区的 README](../../packages/overlay-plugins/README.zh-CN.md)。

默认构建与官方打包共用 `templates.mjs` 清单。MopiMopi2 在取得再分发许可前不参与默认构建和官方打包；显式选择单个模板的构建入口保留供调查。默认构建先清理模板输出。官方打包只生成已验证的插件包和校验表。

随包 Aldrich、Lato 和 Material Icons 字体的补充许可记录见 [font-licenses](font-licenses/README.zh-CN.md)，已有 Fontsource 许可证继续随包提供。

## 发布前浏览器验收

发布改动过且已得到 Mojito 浏览器接入支持的官方模板前，用这一版实际构建产物及当前宿主或候选构建验收。用 Mojito 复制的地址在普通浏览器和 Linux OBS 打开，检查实际战斗行、透明清屏、重连、刷新和设置页。使用只含合成数据的隔离配置。

检查 `#access=` 已在模板启动前被消耗，模板自身的 `location.hash` 仍可导航和刷新。使用哈希路由的模板还要检查进入与退出设置、浏览器前进后退和场景切换后重建来源。在验收记录中写明版本、固定源码与实际操作结果，地址去掉凭据。

记录为 JSON。根对象含 `host`（测试的 Mojito 构建）和 `templates` 数组。每条记录写 `name`、包 `version`、`SOURCE.json` 的 `source`、`fragment`、`browser`、`obs` 和 `evidence`（证据位置）。实际通过后，三个结果写 `pass`。完成后运行：

```sh
node scripts/overlay-templates/verify-browser-release.mjs browser-report.json skyline kagerou
```

将示例模板名称替换为本次发布涉及的所有已支持模板。未指定名称时检查默认官方清单。保存该记录和输出，再继续官方发布流程。脚本只核对记录与构建产物，页面及 OBS 验收仍由发布者完成。
