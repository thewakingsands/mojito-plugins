import { describe, expect, it } from 'vitest'
import { fontStack } from './overlay.js'

describe('fontStack', () => {
  it('puts the fallbacks after the chosen font', () => {
    expect(fontStack('Consolas')).toBe('"Consolas", "Microsoft Sans Serif", "Microsoft YaHei", sans-serif')
    expect(fontStack('微软雅黑')).toBe('"微软雅黑", "Microsoft Sans Serif", "Microsoft YaHei", sans-serif')
  })
  it('escapes quotes and backslashes', () => {
    expect(fontStack('a"b\\c')).toBe('"a\\"b\\\\c", "Microsoft Sans Serif", "Microsoft YaHei", sans-serif')
  })
})
