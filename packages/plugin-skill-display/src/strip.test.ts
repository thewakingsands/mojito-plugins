// @vitest-environment jsdom
import { expect, it } from 'vitest'
import { strip } from './page.js'
import type { Action, Settings } from './state.js'

const settings: Settings = { seconds: 10, scale: 100, newest: 'right' }
const action: Action = { key: '1:1', id: 20, at: 1000, name: 'Action', gcd: true, icon: 58 }

it('loads the icon of an action from the host and asks again for one that failed to load', () => {
  const root = document.createElement('div')
  document.body.append(root)
  const display = strip(root)
  display.update([action, { ...action, key: '1:2', id: 999, icon: null }], settings, 'resources')
  const [first, second] = root.querySelectorAll<HTMLElement>('.action')
  expect(first!.querySelector('img')?.getAttribute('src')).toBe('/client/icon/action/20')
  // An action whose row has no icon shows its ID.
  expect(second!.querySelector('img')).toBeNull()
  expect(second!.textContent).toBe('999')
  first!.querySelector('img')!.dispatchEvent(new Event('error'))
  expect(first!.querySelector('img')).toBeNull()
  expect(first!.textContent).toBe('20')
  // The next state carries the same action: its icon is requested once more.
  display.update([action], settings, 'resources')
  expect(first!.querySelector('img')?.getAttribute('src')).toBe('/client/icon/action/20')
})
