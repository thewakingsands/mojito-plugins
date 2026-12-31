// @vitest-environment jsdom
import type { ClockState } from '@ffcafe/mojito-plugin-sdk'
import { describe, expect, it } from 'vitest'
import { anchor, createBar, displayTime } from './timeline'

const clock = (now: number | null, patch: Partial<ClockState> = {}): ClockState => ({
  now,
  source: 'replay',
  base: 'packet-unix',
  generation: 1,
  paused: false,
  ...patch,
})
describe('adjacent clock samples', () => {
  it('does not infer a speed spike from batched updates or rewind on delayed delivery', () => {
    const first = anchor(null, clock(1000), 0)
    const running = anchor(first, clock(1250), 250)
    const burst = anchor(running, clock(1260), 251)
    expect(burst.rate).toBe(1)
    const delayed = anchor(burst, clock(1500), 540)
    expect(displayTime(delayed, 540)).toBe(displayTime(burst, 540))
    const caughtUp = anchor(delayed, clock(1750), 750)
    expect(displayTime(caughtUp, 750)).toBe(1750)
    expect(displayTime(anchor(caughtUp, clock(100, { generation: 2 }), 800), 800)).toBe(100)
  })

  it('uses source deltas and fixes live rate at one', () => {
    const first = anchor(null, clock(1000), 0)
    expect(first.rate).toBe(0)
    const double = anchor(first, clock(3000), 1000)
    expect(double.rate).toBe(2)
    expect(anchor(double, clock(4000), 2000).rate).toBe(1)
    expect(anchor(null, clock(0, { source: 'live' }), 0).rate).toBe(1)
  })
  it('does not move live time backwards when a delayed calibration arrives', () => {
    const first = anchor(null, clock(1000, { source: 'live' }), 0)
    const delayed = anchor(first, clock(1100, { source: 'live' }), 200)
    expect(delayed.clock.now).toBe(1200)
    expect(delayed.rate).toBe(1)
    expect(anchor(delayed, clock(1400, { source: 'live' }), 250).clock.now).toBe(1250)
    expect(anchor(delayed, clock(1400, { source: 'live' }), 500).clock.now).toBe(1500)
    expect(anchor(delayed, clock(500, { source: 'live', generation: 2 }), 500).clock.now).toBe(500)
  })
  it('excludes a long pause and starts a fresh adjacent pair on resume', () => {
    const running = anchor(anchor(null, clock(1000), 0), clock(3000), 1000)
    const paused = anchor(running, clock(3500, { paused: true }), 1250)
    const still = anchor(paused, clock(3500, { paused: true }), 91250)
    const resumed = anchor(still, clock(3500), 101250)
    expect([paused.rate, still.rate, resumed.rate]).toEqual([2, 2, 2])
    expect(resumed.clock.now).toBe(3500)
    expect(anchor(resumed, clock(4500), 102250).rate).toBe(1)
  })
  it.each([{ generation: 2 }, { base: 'host-monotonic-unix' as const }, { source: null, now: null, base: null }])(
    'discards the baseline on %j',
    (patch) => {
      const old = anchor(anchor(null, clock(1000), 0), clock(3000), 1000)
      expect(anchor(old, clock(500, patch), 2000).rate).toBe(0)
    },
  )
  it('keeps empty, repeated and backwards samples finite', () => {
    const empty = anchor(null, clock(null, { source: null, base: null }), 0)
    const first = anchor(empty, clock(1000), 0)
    const repeated = anchor(first, clock(1000), 0)
    expect(repeated.rate).toBe(0)
    expect(anchor(repeated, clock(500), 1000).rate).toBe(0)
  })
})

const bar = { id: '1', setId: 'raid', text: 'Cast', endsAt: 30000, duration: false, spanMs: 30000 }
const scale = (row: HTMLElement) => row.querySelector<HTMLElement>('.track > div')!.style.transform

it('fills upcoming bars and uses the unrounded time for the six-second warning', () => {
  const { row, draw } = createBar(bar)
  draw(0, false)
  expect(scale(row)).toBe('scaleX(0)')
  draw(24000, false)
  expect(scale(row)).toBe('scaleX(0.8)')
  expect(row.classList.contains('soon')).toBe(false)
  draw(24001, false)
  expect(row.querySelector('strong')!.textContent).toBe('6.0s')
  expect(row.classList.contains('soon')).toBe(true)
  draw(25200, false)
  expect(scale(row)).toBe('scaleX(0.84)')
  draw(30100, false)
  expect(row.querySelector('strong')!.textContent).toBe('0.0s')
  expect(scale(row)).toBe('scaleX(1)')
  draw(null, false)
  expect(row.querySelector('strong')!.textContent).toBe('—')
  expect(row.classList.contains('soon')).toBe(false)
  expect(scale(row)).toBe('scaleX(0)')
})

it('drains an active bar from its original span without an expiry warning or a second prefix', () => {
  const { row, draw } = createBar({ ...bar, text: 'Active: Cast', duration: true, spanMs: 8000 })
  for (const [ms, fraction] of [
    [8000, 1],
    [4000, 0.5],
    [2000, 0.25],
    [0, 0],
  ] as const) {
    draw(30000 - ms, false)
    expect(scale(row)).toBe(`scaleX(${fraction})`)
    expect(row.classList.contains('soon')).toBe(false)
  }
  expect(row.querySelector('span')!.textContent).toBe('Active: Cast')
})

it.each([0, -1, Number.NaN, Number.POSITIVE_INFINITY])('leaves an invalid span of %s unfilled', (spanMs) => {
  const { row, draw } = createBar({ ...bar, spanMs })
  draw(27000, false)
  expect(scale(row)).toBe('scaleX(0)')
})
