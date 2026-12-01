# 插件 SDK

[中文开发文档](docs/index.md) · [English documentation](docs/en/index.md)

这是透镜草（LookingGrass）的插件 SDK，用来开发透镜草的插件。透镜草的代号是 Mojito，所以包名为 `@ffcafe/mojito-plugin-sdk`，样式变量也以 `--mojito-` 开头。

开发文档针对 Plugin API 1.0，按照从入门到深入的顺序编写：

- [简介](docs/index.md)介绍插件能做什么，以及后台、页面和 manifest 分别负责什么。
- [快速开始](docs/guide/quick-start.md)带你在几分钟内运行第一个插件。
- [教程](docs/guide/tutorial.md)一步一步地做一个完整的战斗计时器插件，包括页面、悬浮窗、设置和打包。
- “基础”和“深入”两部分的指南逐一讲解各个概念，“参考”部分列出每个字段、权限、错误码和方法的准确定义。

所有方法的完整签名也都在 SDK 的类型声明（`.d.ts`）中，你可以直接在编辑器中查看。

文档也可以在[网上阅读](https://thewakingsands.github.io/mojito-plugins/docs/)。如果你使用编码 Agent，可以让它从 [llms.txt](https://thewakingsands.github.io/mojito-plugins/docs/llms.txt) 中找到相关主题的 Markdown 页面。
