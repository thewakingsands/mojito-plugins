import type { Value } from '@ffcafe/mojito-plugin-sdk'
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'
import { element, type State } from './state'
import { type Anchor, anchor, createBar, type TimelineRow } from './timeline'

const notices = document.querySelector('.notices')!
const timeline = document.querySelector('.timeline')!
const priority = { alarm: 3, alert: 2, info: 1 }
let latest: State | undefined
const rows: TimelineRow[] = []
let current: Anchor | null = null
let frame: number | undefined
let stopped = false

function draw(local: number) {
  if (!current) return
  const { clock, received, rate } = current
  const now = clock.now === null ? null : clock.now + (clock.paused ? 0 : Math.max(0, local - received) * rate)
  for (const row of rows) row.draw(now, clock.paused)
}

function animate(local: number) {
  draw(local)
  frame = requestAnimationFrame(animate)
}

function receive(value: Value) {
  if (stopped || value === null) return
  const state = value as unknown as State
  if (
    latest &&
    (state.generation < latest.generation ||
      (state.generation === latest.generation && state.revision <= latest.revision))
  )
    return

  const previous = latest?.generation === state.generation ? latest : undefined
  latest = state
  const { alerts, bars } = state
  if (
    previous?.alerts.length !== alerts.length ||
    alerts.some(({ setId, id, level, text }, index) => {
      const old = previous.alerts[index]!
      return setId !== old.setId || id !== old.id || level !== old.level || text !== old.text
    })
  ) {
    notices.replaceChildren()
    for (const alert of alerts.toSorted((a, b) => priority[b.level] - priority[a.level] || b.id - a.id)) {
      const text = element('p', alert.text)
      text.className = alert.level
      notices.append(text)
    }
  }
  while (rows.length > bars.length) rows.pop()!.row.remove()
  for (let index = 0; index < bars.length; index++) {
    const bar = bars[index]!
    const old = rows[index]
    if (previous && old?.matches(bar)) continue
    const next = createBar(bar)
    if (old) old.row.replaceWith(next.row)
    else timeline.append(next.row)
    rows[index] = next
  }
  if (!rows.length) {
    if (frame !== undefined) cancelAnimationFrame(frame)
    frame = undefined
    current = null
    return
  }
  const received = performance.now()
  current = anchor(previous ? current : null, state.clock, received)
  draw(received)
  if (frame === undefined) frame = requestAnimationFrame(animate)
}

const bridge = await connectView()
const sub = bridge.subscribe('raidboss', (batch) => {
  for (const value of batch.items) receive(value)
})
window.addEventListener(
  'pagehide',
  () => {
    stopped = true
    if (frame !== undefined) cancelAnimationFrame(frame)
    sub.dispose()
  },
  { once: true },
)
await sub.ready
if (!stopped) receive(await bridge.snapshot('raidboss'))
