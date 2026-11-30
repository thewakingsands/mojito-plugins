[English](README.md) | 简体中文

# 深层迷宫图鉴

显示选中怪物的名称、HP、攻略和控制抗性。查阅页支持搜索死者宫殿、天之御柱、正统优雷卡和朝圣交错路的怪物，并可手动选择楼层攻略。方向键移动标签焦点，Enter 或空格打开当前标签。

## 构建

在仓库根目录执行以下命令。

```sh
pnpm --filter @ffcafe/mojito-plugin-deep-dungeon build
```

构建使用 `data/` 中已审阅的 JSON 离线生成图鉴。每条攻略记录所取材的 Wiki 页面、修订号和章节。包内的 `licenses/Wiki-data.md` 为改编的简体中文攻略标注来源及 CC BY-NC-SA 3.0 许可。插件代码采用 AGPL-3.0-only。

客户端名称通过 `session.dataLanguage` 调用 `data.rows`，读取已核实的 BNpcName 第 0 列。客户端名称不可用时，插件使用 Wiki 名称和 ID。Plugin API 下限为 `^2.0.0`。
