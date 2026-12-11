import { PluginError } from '@ffcafe/mojito-plugin-sdk'
import { describe, expect, it, vi } from 'vitest'
import { errorText, filterFonts, fromForm, NOTICES, notice, saveQueue, stepValue, toForm } from './settings.js'

const settings = {
  template: 'Ping {ping_ms_na}, 丢包率 {lost}',
  emptyText: '没有数据...',
  intervalSeconds: 3,
  usePingPackets: true,
  fontFamily: 'Microsoft Sans Serif',
  fontSizePt: 12,
  background: 'black' as const,
}

describe('settings form', () => {
  it('converts settings to form values and back', () => {
    expect(toForm(settings)).toEqual({ ...settings, intervalSeconds: '3', fontSizePt: '12' })
    expect(fromForm(toForm(settings))).toEqual(settings)
    expect(fromForm({ ...toForm(settings), background: 'transparent' }).background).toBe('transparent')
  })
  it('leaves range checks to the backend and sends unparsable numbers as null', () => {
    const form = toForm(settings)
    expect(fromForm({ ...form, intervalSeconds: '99' }).intervalSeconds).toBe(99)
    expect(fromForm({ ...form, intervalSeconds: '' }).intervalSeconds).toBeNull()
    expect(fromForm({ ...form, fontSizePt: 'abc' }).fontSizePt).toBeNull()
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
      message: '字体大小必须是 8 到 54 之间的整数',
      retryable: false,
    })
    expect(errorText(error)).toBe('保存失败：字体大小必须是 8 到 54 之间的整数')
    expect(errorText(new Error(''))).toBe('保存失败，请重试')
  })
})

describe('stepValue', () => {
  it('steps from the number in the field', () => {
    expect(stepValue('3', 5, 1, 1, 10)).toBe(4)
    expect(stepValue(' 3 ', 5, -1, 1, 10)).toBe(2)
  })
  it('stops at the ends of the range', () => {
    expect(stepValue('10', 5, 1, 1, 10)).toBe(10)
    expect(stepValue('1', 5, -1, 1, 10)).toBe(1)
    expect(stepValue('99', 5, -1, 1, 10)).toBe(10)
    expect(stepValue('-4', 5, 1, 1, 10)).toBe(1)
  })
  it('steps from the saved value when the field holds no whole number', () => {
    for (const text of ['', '   ', '12.5', 'abc']) {
      expect(stepValue(text, 12, 1, 8, 54)).toBe(13)
      expect(stepValue(text, 12, -1, 8, 54)).toBe(11)
    }
  })
})

describe('filterFonts', () => {
  const fonts = ['Arial', 'Consolas', 'Microsoft Sans Serif', '微软雅黑', '等线']
  it('matches part of the name, ignoring case', () => {
    expect(filterFonts(fonts, 'cons')).toEqual(['Consolas'])
    expect(filterFonts(fonts, 'SANS')).toEqual(['Microsoft Sans Serif'])
    expect(filterFonts(fonts, '雅黑')).toEqual(['微软雅黑'])
    expect(filterFonts(fonts, 'nothing')).toEqual([])
  })
  it('lists every font for an empty query', () => {
    expect(filterFonts(fonts, '')).toEqual(fonts)
    expect(filterFonts(fonts, '  ')).toEqual(fonts)
  })
})

describe('saveQueue', () => {
  it('saves again after the running save when changes came in meanwhile', async () => {
    const finishes: (() => void)[] = []
    let saves = 0
    let idle = 0
    const queue = saveQueue(
      () =>
        new Promise<void>((resolve) => {
          saves++
          finishes.push(resolve)
        }),
      () => idle++,
    )
    queue.request()
    queue.request()
    queue.request()
    expect(saves).toBe(1)
    expect(queue.busy()).toBe(true)
    finishes.shift()!()
    await vi.waitFor(() => expect(saves).toBe(2))
    expect(idle).toBe(0)
    finishes.shift()!()
    await vi.waitFor(() => expect(idle).toBe(1))
    expect(saves).toBe(2)
    expect(queue.busy()).toBe(false)
  })
  it('keeps going after a failed save', async () => {
    let saves = 0
    let idle = 0
    const queue = saveQueue(
      () => {
        saves++
        return Promise.reject(new Error('x'))
      },
      () => idle++,
    )
    queue.request()
    queue.request()
    await vi.waitFor(() => expect(idle).toBe(1))
    expect(saves).toBe(2)
  })
})
