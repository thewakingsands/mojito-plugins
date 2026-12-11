import type { Value } from '@ffcafe/mojito-plugin-sdk'
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'
import { overlayView } from './view.js'
import './style.css'

/**
 * The `font-family` for the user's font. Microsoft Sans Serif has no Chinese glyphs, so Chinese falls to Microsoft
 * YaHei as in the original ACT plugin on Chinese Windows; `sans-serif` covers systems without either.
 */
export function fontStack(family: string): string {
  return `"${family.replace(/["\\]/g, '\\$&')}", "Microsoft Sans Serif", "Microsoft YaHei", sans-serif`
}

async function main() {
  const app = document.querySelector<HTMLElement>('#app')!
  const text = document.createElement('p')
  text.className = 'ping'
  // Hidden until the first text arrives, so no empty black box shows while connecting.
  text.hidden = true
  app.append(text)
  let received = false
  const show = (value: Value) => {
    const view = overlayView(value)
    if (!view) return
    text.textContent = view.text
    text.style.fontFamily = fontStack(view.fontFamily)
    text.style.fontSize = `${view.fontSize}px`
    text.dataset.background = view.background
    text.hidden = view.text === ''
  }
  const bridge = await connectView()
  const subscription = bridge.subscribe('overlay', (batch) => {
    for (const item of batch.items) {
      received = true
      show(item)
    }
  })
  await subscription.ready
  // The subscription's own value wins over a slower snapshot.
  if (!received) {
    const value = await bridge.snapshot('overlay')
    if (!received && value) show(value)
  }
  window.addEventListener('pagehide', () => subscription.dispose(), { once: true })
}
if (typeof document !== 'undefined' && document.querySelector('#app')) void main()
