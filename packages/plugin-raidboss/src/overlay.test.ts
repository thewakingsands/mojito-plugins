// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { State } from './state'

const clock: State['clock'] = { now: 0, generation: 1, base: 'packet-unix', source: 'live', paused: false }
const idle = { generation: 1, revision: 1, bars: [], alerts: [], sourceError: '等待来源', clock }
const bar = { setId: 'one', id: '1', text: 'Cast', spanMs: 30000, endsAt: 6000, duration: false }
const running = { ...idle, revision: 2, bars: [bar], sourceError: '音频输出失败' }
let send: (batch: { items: unknown[] }) => void
const dispose = vi.fn()
vi.mock('@ffcafe/mojito-plugin-sdk/view', () => ({
  connectView: async () => ({
    subscribe: (_channel: string, fn: typeof send) => {
      send = fn
      return { ready: Promise.resolve(), dispose }
    },
    snapshot: async () => {
      send({ items: [running] })
      return idle
    },
  }),
}))

beforeEach(async () => {
  vi.useFakeTimers()
  dispose.mockClear()
  document.body.innerHTML = '<main><div class="notices" role="status"></div><div class="timeline"></div></main>'
  // The entry subscribes and reads the DOM at module load, after the page and clock exist.
  await import('./overlay')
})

afterEach(() => {
  window.dispatchEvent(new Event('pagehide'))
  document.body.replaceChildren()
  vi.useRealTimers()
  vi.resetModules()
})

it('keeps live timers moving through alert changes and rejects a stale snapshot and a previous session', () => {
  const row = document.querySelector('.timeline-bar')!
  expect(document.body.textContent).toBe('Cast6.0s')
  vi.advanceTimersByTime(112)
  expect(row.textContent).toBe('Cast5.9s')
  const info = { setId: 'one', id: 1, level: 'info', text: 'Info' }
  const alerts = [
    info,
    { ...info, id: 2, level: 'alarm', text: 'Old' },
    { ...info, id: 3, level: 'alarm', text: '<New>' },
  ]
  send({ items: [{ ...running, revision: 3, alerts }] })
  expect(document.querySelector('[role=status]')!.textContent).toBe('<New>OldInfo')
  expect(document.querySelector('.timeline-bar')).toBe(row)
  vi.advanceTimersByTime(800)
  expect(row.textContent).toBe('Cast5.1s')
  expect(vi.getTimerCount()).toBe(1)
  send({ items: [{ ...idle, generation: 2, moduleFault: 'fault' }, { ...running, revision: 100 }, null] })
  expect(document.body.textContent).toBe('')
  expect(vi.getTimerCount()).toBe(0)
  send({ items: [{ ...running, generation: 2 }] })
  expect(document.body.textContent).toBe('Cast6.0s')
  expect(vi.getTimerCount()).toBe(1)
  window.dispatchEvent(new Event('pagehide'))
  expect(vi.getTimerCount()).toBe(0)
  expect(dispose).toHaveBeenCalledOnce()
})

it('refreshes reused IDs, preserves simultaneous sets and freezes paused replay progress', () => {
  const active = { ...bar, duration: true, spanMs: 8000 }
  const paused = { ...running, revision: 3, clock: { ...clock, now: 4000, source: 'replay', paused: true } }
  send({ items: [{ ...paused, bars: [active, { ...bar, setId: 'two' }] }] })
  vi.advanceTimersByTime(2000)
  const fills = () => [...document.querySelectorAll<HTMLElement>('.track > div')].map((el) => el.style.transform)
  expect(document.querySelector('.active')!.textContent).toBe('Cast2.0s · 暂停')
  expect(document.querySelector('.soon')!.textContent).toBe('Cast2.0s · 暂停')
  expect(fills()[0]).toBe('scaleX(0.25)')
  send({ items: [{ ...paused, revision: 4, bars: [{ ...active, spanMs: 4000 }, bar] }] })
  expect(fills()[0]).toBe('scaleX(0.5)')
  send({ items: [{ ...paused, revision: 5, bars: [{ ...active, endsAt: 12000 }] }] })
  expect(fills()).toEqual(['scaleX(1)'])
  send({ items: [{ ...paused, revision: 6, bars: [bar] }] })
  expect(document.querySelector('.active')).toBeNull()
  expect(document.querySelector('.soon')!.textContent).toBe('Cast2.0s · 暂停')
})
