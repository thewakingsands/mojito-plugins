import { describe, expect, it } from 'vitest'
import { fontList, overlayView, settingsView, statusView } from './view.js'

const settings = {
  template: '{ping}',
  emptyText: '',
  intervalSeconds: 3,
  usePingPackets: true,
  fontFamily: 'Microsoft Sans Serif',
  fontSizePt: 12,
}
const overlay = { text: 'Ping 45ms', fontFamily: 'Consolas', fontSize: 16 }

describe('channel data', () => {
  it('accepts what the backend publishes', () => {
    expect(overlayView(overlay)).toEqual(overlay)
    expect(overlayView({ ...overlay, fontSize: 64 / 3 })).toEqual({ ...overlay, fontSize: 64 / 3 })
    expect(settingsView({ settings })).toEqual({ settings })
    expect(statusView({ lossUnavailable: null })).toEqual({ lossUnavailable: null })
    expect(statusView({ lossUnavailable: 'permission' })).toEqual({ lossUnavailable: 'permission' })
  })
  it('rejects anything else', () => {
    expect(overlayView(null)).toBeNull()
    expect(overlayView({ ...overlay, text: 1 })).toBeNull()
    expect(overlayView({ text: '', fontSize: 16 })).toBeNull()
    expect(overlayView({ ...overlay, fontSize: 0 })).toBeNull()
    expect(settingsView({ settings: { ...settings, fontSizePt: 12.5 } })).toBeNull()
    expect(settingsView({ settings: { ...settings, usePingPackets: 'yes' } })).toBeNull()
    expect(settingsView({})).toBeNull()
    expect(statusView({ lossUnavailable: 'maybe' })).toBeNull()
    expect(statusView([])).toBeNull()
  })
})

describe('fontList', () => {
  it('reads the font names and ignores anything else', () => {
    expect(fontList({ fonts: ['Arial', '微软雅黑'] })).toEqual(['Arial', '微软雅黑'])
    expect(fontList({ fonts: ['Arial', 1] })).toEqual(['Arial'])
    expect(fontList(null)).toEqual([])
  })
})
