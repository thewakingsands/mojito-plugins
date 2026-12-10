import { PluginError } from '@ffcafe/mojito-plugin-sdk'
import { describe, expect, it } from 'vitest'
import { errorText, fromForm, NOTICES, notice, toForm } from './settings.js'

const settings = {
  template: '延迟 {ping_ms_na}，丢包 {lost}',
  emptyText: '暂无延迟数据',
  intervalSeconds: 3,
  usePingPackets: true,
  fontSize: 20,
}

describe('settings form', () => {
  it('converts settings to form values and back', () => {
    expect(toForm(settings)).toEqual({ ...settings, intervalSeconds: '3', fontSize: '20' })
    expect(fromForm(toForm(settings))).toEqual(settings)
  })
  it('leaves range checks to the backend and sends unparsable numbers as null', () => {
    const form = toForm(settings)
    expect(fromForm({ ...form, intervalSeconds: '99' }).intervalSeconds).toBe(99)
    expect(fromForm({ ...form, intervalSeconds: '' }).intervalSeconds).toBeNull()
    expect(fromForm({ ...form, fontSize: 'abc' }).fontSize).toBeNull()
  })
  it('picks the notice by reason', () => {
    expect(notice(null)).toBeNull()
    expect(notice('permission')).toBe(NOTICES.permission)
    expect(NOTICES.permission).toContain('“设置 › 游戏连接”中开启“以管理员身份运行”')
    expect(notice('other')).toBe('暂时无法读取游戏的 TCP 连接统计，丢包率不可用。')
  })
  it('shows the reason a save failed', () => {
    const error = new PluginError({
      code: 'invalid_argument',
      message: '字体大小必须是 12 到 72 之间的整数',
      retryable: false,
    })
    expect(errorText(error)).toBe('保存失败：字体大小必须是 12 到 72 之间的整数')
    expect(errorText(new Error(''))).toBe('保存失败，请重试')
  })
})
