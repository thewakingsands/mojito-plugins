import type { Value } from '@ffcafe/mojito-plugin-sdk'
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'
import { overlayView } from './view.js'
import './style.css'

async function main() {
  const app = document.querySelector<HTMLElement>('#app')!
  const text = document.createElement('p')
  text.className = 'ping'
  app.append(text)
  let received = false
  const show = (value: Value) => {
    const view = overlayView(value)
    if (!view) return
    text.textContent = view.text
    text.style.fontSize = `${view.fontSize}px`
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
