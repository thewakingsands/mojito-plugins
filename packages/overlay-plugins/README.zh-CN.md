# 悬浮窗插件

[English](README.md) | 简体中文

构建 SDK 和本工作区，在 `dist` 下为每个 OverlayPlugin 模板生成一个运行时目录：
`kagerou`、`skyline`、`faceroll`、`horizoverlay`、`cmskin`、`mopimopi1`、`ikegami`、`ember`、
`amethyst`、`klondike` 和 `glass`。构建会把固定的上游提交拉取到自己的临时目录。

Ember 和 Glass 需要透镜草 Plugin API 2.4.0，其他插件需要 API 2.0.0。
所有插件都需要 `ffcafe.combat-statistics/overlay` 服务 v1。先安装并启用战斗统计，
再启用悬浮窗插件。服务提供方停止后，恢复它并重新启用使用方即可重新连接。

战斗统计中的角色名受悬浮窗的 `identity.read` 权限控制。关闭权限时，悬浮窗显示玩家的替身名。
角色名可见性改变时，Ember 会清空最近场次列表。

Ember 通过结构化游戏数据更新队伍名单、技能和状态计时，以及 HP/MP 告警。

CMSkin、Ember、Faceroll、Glass、Horizoverlay、Ikegami 的旧式图标模式、Kagerou 和 MopiMopi1 显示宿主在 `/client/icon/job/<ClassJob 行号>` 提供的游戏职业图标，图片加载失败时显示职业缩写。Ember 也显示 `/client/icon/action/<id>` 和 `/client/icon/status/<id>` 提供的技能和状态图标。

Glass 使用结构化动作更新冷却计时，通过战斗统计判断死亡和场次警报。游戏在退出战斗后才报告本人阵亡时，Glass 也会播放死亡警报。重新打开 Glass 会恢复尚未结束的冷却计时。
在 Glass 设置里填入包内路径 `sounds/glass-alert.wav` 即可使用提示音，语音使用透镜草中配置的音色。

模板构建优先保留 WOFF2，并且只复制页面使用的字体字重。

Horizoverlay 默认在战斗统计列表中显示基础战斗职业。开启无职业选项后，也会显示没有识别出职业的统计行。

用现有的 Rust CLI 和 Ed25519 私钥 JWK 为每个插件生成包，例如：

```sh
mojito-package pack dist/kagerou private-key.json Kagerou.lgpkg lzma2
mojito-package pack dist/skyline private-key.json Skyline.lgpkg lzma2
mojito-package verify Kagerou.lgpkg
```

普通构建不需要签名密钥。插件主页链接到固定的上游源码，运行时目录通过 `SOURCE.txt` 记录
对应的补丁，并保留许可声明。模板页面直接从已安装的 `.lgpkg` 资源加载。

`src/combatants.ts` 的 `registerCombatants(ctx, channel)` 注册 `${channel}/combatants`，供现代页面的
`getCombatants` 调用。应在打开悬浮窗前注册，停止时释放；Ember 使用 `combat`。查询按 ID 与名称的并集筛选，
名称忽略大小写完整匹配，`props` 区分大小写。空筛选返回所有角色，空 `props` 返回全部可用字段。

支持 `ID`、`Name`、`Job`、`Level`、`CurrentHP`、`MaxHP`、`CurrentMP`、`MaxMP`、`PosX`、`PosY`、
`PosZ`、`Heading`、`OwnerID`、`TargetID`、`WorldID`、`CurrentWorldID`、`WorldName`、`BNpcID`、
`BNpcNameID` 和 `Type`。缺失值省略，已知无主人或目标时对应 ID 为 0。位置按游戏 x/z/y 输出，`PosZ` 为高度，
Heading 保留弧度。请求 `WorldName` 且数据可用时，从客户端的 `World` 表读取所属世界的显示名称。查询沿用 SDK 身份处理，
完成前来源发生变化时返回 `unavailable`。
