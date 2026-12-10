import { describe, expect, it } from 'vitest'
import { overlayView, settingsView, statusView } from './view.js'

const settings = { template: '{ping}', emptyText: '', intervalSeconds: 3, usePingPackets: true, fontSize: 20 }

describe('channel data', () => {
  it('accepts what the backend publishes', () => {
    expect(overlayView({ text: '延迟 45ms', fontSize: 20 })).toEqual({ text: '延迟 45ms', fontSize: 20 })
    expect(settingsView({ settings })).toEqual({ settings })
    expect(statusView({ lossUnavailable: null })).toEqual({ lossUnavailable: null })
    expect(statusView({ lossUnavailable: 'permission' })).toEqual({ lossUnavailable: 'permission' })
  })
  it('rejects anything else', () => {
    expect(overlayView(null)).toBeNull()
    expect(overlayView({ text: 1, fontSize: 20 })).toBeNull()
    expect(overlayView({ text: '', fontSize: 20.5 })).toBeNull()
    expect(settingsView({ settings: { ...settings, usePingPackets: 'yes' } })).toBeNull()
    expect(settingsView({})).toBeNull()
    expect(statusView({ lossUnavailable: 'maybe' })).toBeNull()
    expect(statusView([])).toBeNull()
  })
})
