import { type DefaultTheme, defineConfig, type UserConfig } from 'vitepress'
import llmstxt from 'vitepress-plugin-llms'

function sidebar(english: boolean): DefaultTheme.SidebarItem[] {
  const prefix = english ? '/en/' : '/'
  const group = (en: string, zh: string, items: string[][]): DefaultTheme.SidebarItem => ({
    text: english ? en : zh,
    items: items.map(([en, zh, path]) => ({ text: english ? en : zh, link: `${prefix}${path}` })),
  })
  return [
    group('Get started', '开始', [
      ['Introduction', '简介', ''],
      ['Quick start', '快速开始', 'guide/quick-start'],
      ['Tutorial: combat timer', '教程：战斗计时器', 'guide/tutorial'],
    ]),
    group('Essentials', '基础', [
      ['Plugin structure', '插件的结构', 'guide/structure'],
      ['Activation and cleanup', '激活与清理', 'guide/activation'],
      ['Permissions', '权限', 'guide/permissions'],
      ['Reading game state', '读取会话与游戏状态', 'guide/game-state'],
      ['Subscriptions and batches', '订阅与批次', 'guide/subscriptions'],
      ['Game events', '游戏事件', 'guide/events'],
      ['Pages', '页面', 'guide/pages'],
      ['Pages and the background', '页面与后台通信', 'guide/views'],
      ['Overlays', '悬浮窗', 'guide/overlays'],
      ['Config and storage', '配置与存储', 'guide/storage'],
      ['Development and debugging', '开发与调试', 'guide/debugging'],
    ]),
    group('In depth', '深入', [
      ['Sessions, characters and clocks', '会话、角色与时钟', 'guide/sessions'],
      ['Ordered observations', '有序观测', 'guide/observations'],
      ['Game data', '游戏数据', 'guide/game-data'],
      ['Sound', '声音', 'guide/sound'],
      ['Network requests', '网络请求', 'guide/network'],
      ['Services between plugins', '插件之间的服务', 'guide/services'],
      ['Settings search', '设置搜索', 'guide/settings-search'],
      ['OverlayPlugin-compatible overlays', '兼容 OverlayPlugin 的悬浮窗', 'guide/overlayplugin'],
      ['Native plugins', '原生插件', 'guide/native'],
      ['Unit testing', '单元测试', 'guide/testing'],
    ]),
    group('Interface', '界面', [['Style guide', '样式指引', 'guide/style']]),
    group('Distribute', '分发', [
      ['Package and sign', '打包与签名', 'guide/packaging'],
      ['Publish and update', '发布与更新', 'guide/publishing'],
    ]),
    group('Reference', '参考', [
      ['Manifest', 'Manifest 字段', 'reference/manifest'],
      ['Capabilities', '权限列表', 'reference/capabilities'],
      ['Error codes', '错误码', 'reference/errors'],
      ['Services API', '服务 API', 'reference/context'],
      ['Data types', '数据类型', 'reference/data'],
      ['Page API', '页面 API', 'reference/view'],
      ['SDK entry points', 'SDK 入口', 'reference/sdk'],
    ]),
  ]
}

export default defineConfig({
  title: 'LookingGrass',
  description: 'LookingGrass plugin development documentation · 透镜草插件开发文档',
  base: '/mojito-plugins/docs/',
  markdown: { languageAlias: { mjs: 'javascript' } },
  locales: {
    root: {
      label: '简体中文',
      title: '透镜草',
      description: '透镜草插件开发文档',
      lang: 'zh-CN',
      themeConfig: {
        nav: [
          { text: '开发文档', link: '/' },
          { text: '插件包工作台', link: 'https://thewakingsands.github.io/mojito-plugins/', target: '_self' },
        ],
        sidebar: sidebar(false),
        outline: { label: '本页内容' },
        docFooter: { prev: '上一页', next: '下一页' },
        returnToTopLabel: '返回顶部',
        sidebarMenuLabel: '目录',
        darkModeSwitchLabel: '主题',
      },
    },
    en: {
      label: 'English',
      title: 'LookingGrass',
      description: 'LookingGrass plugin development documentation',
      lang: 'en',
      themeConfig: {
        nav: [
          { text: 'Documentation', link: '/en/' },
          { text: 'Package workbench', link: 'https://thewakingsands.github.io/mojito-plugins/', target: '_self' },
        ],
        sidebar: sidebar(true),
      },
    },
  },
  themeConfig: {
    socialLinks: [{ icon: 'github', link: 'https://github.com/thewakingsands/mojito-plugins' }],
    search: {
      provider: 'local',
      options: {
        locales: {
          root: {
            translations: {
              button: { buttonText: '搜索文档', buttonAriaLabel: '搜索文档' },
              modal: {
                noResultsText: '没有找到结果',
                resetButtonTitle: '清除搜索',
                footer: { selectText: '选择', navigateText: '切换', closeText: '关闭' },
              },
            },
          },
        },
      },
    },
  },
  vite: {
    // VitePress 1 and the plugin resolve different Vite type versions.
    plugins: llmstxt({
      domain: 'https://thewakingsands.github.io',
      excludeIndexPage: false,
      injectLLMHint: false,
    }) as unknown as NonNullable<UserConfig['vite']>['plugins'],
  },
})
