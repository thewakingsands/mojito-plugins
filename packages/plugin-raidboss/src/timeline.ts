import type { ClockState } from '@ffcafe/mojito-plugin-sdk'
import { element, type State } from './state'

export type Anchor = {
  clock: ClockState
  received: number
  rate: number
  baseline: { now: number | null; received: number }
  floor: number
}

export function displayTime(anchor: Anchor, local: number): number | null {
  const { clock, received, rate, floor } = anchor
  if (clock.now === null || clock.paused) return clock.now
  return Math.max(floor, clock.now + Math.max(0, local - received) * rate)
}

export function anchor(previous: Anchor | null, clock: ClockState, received: number): Anchor {
  const same =
    previous &&
    previous.clock.source === clock.source &&
    previous.clock.base === clock.base &&
    previous.clock.generation === clock.generation &&
    previous.clock.now !== null &&
    clock.now !== null
  let baseline = { now: clock.now, received }
  let floor = -Infinity
  let rate = same ? previous.rate : 0
  if (clock.now === null || !clock.source) rate = 0
  else if (clock.source === 'live') rate = 1
  else if (same && !previous.clock.paused && !clock.paused) {
    // View updates can arrive in bursts. Measure across multiple frames and keep
    // the display floor separate so a late sample cannot compound extrapolation.
    floor = displayTime(previous, received)!
    const elapsed = received - previous.baseline.received
    if (elapsed < 200) baseline = previous.baseline
    else {
      const delta = clock.now - previous.baseline.now!
      if (delta >= 0) {
        const measured = delta / elapsed
        const speeds = [1, 2, 5, 10]
        rate = speeds.find((speed) => Math.abs(measured - speed) <= speed * 0.2) ?? Math.min(measured, 10)
      }
    }
  }
  if (same && clock.source === 'live' && !clock.paused && !previous.clock.paused) {
    // Both live clocks advance at rate one; delivery latency must not move the existing timeline.
    clock = { ...clock, now: previous.clock.now! + Math.max(0, received - previous.received) }
  }
  return { clock, received, rate, baseline, floor }
}

type Bar = State['bars'][number]
export interface TimelineRow {
  row: HTMLDivElement
  matches(next: Bar): boolean
  draw(now: number | null, paused: boolean): void
}

export function createBar(bar: Bar): TimelineRow {
  const row = element('div')
  row.className = bar.duration ? 'timeline-bar active' : 'timeline-bar'
  const label = element('strong')
  const track = element('div')
  track.className = 'track'
  const fill = element('div')
  track.append(fill)
  row.append(element('span', bar.text), label, track)
  let tenths: number | null | undefined
  let paused = false
  let soon = false
  let progress = -1
  return {
    row,
    matches(next: Bar) {
      return (
        bar.setId === next.setId &&
        bar.id === next.id &&
        bar.duration === next.duration &&
        bar.endsAt === next.endsAt &&
        bar.spanMs === next.spanMs &&
        bar.text === next.text
      )
    },
    draw(now: number | null, pause: boolean) {
      const ms = now === null ? null : Math.max(0, bar.endsAt - now)
      const next = ms === null ? null : Math.round(ms / 100)
      if (next !== tenths || paused !== pause) {
        tenths = next
        paused = pause
        const time = next === null ? '—' : `${(next / 10).toFixed(1)}s`
        label.textContent = paused ? `${time} · 暂停` : time
      }
      const urgent = !bar.duration && ms !== null && ms < 6000
      if (soon !== urgent) {
        soon = urgent
        row.classList.toggle('soon', soon)
      }
      let fraction = 0
      if (ms !== null && bar.spanMs > 0 && Number.isFinite(bar.spanMs)) {
        const remaining = Math.min(1, ms / bar.spanMs)
        fraction = bar.duration ? remaining : 1 - remaining
      }
      if (progress !== fraction) {
        progress = fraction
        fill.style.transform = `scaleX(${progress})`
      }
    },
  }
}
