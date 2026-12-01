// @vitest-environment jsdom
import { cleanup, fireEvent, render } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { JobIcon, SkillIcon } from './icons.js'

afterEach(() => {
  cleanup()
  vi.useRealTimers()
})

const src = (view: { container: HTMLElement }) => view.container.querySelector('img.icon')?.getAttribute('src')

it('draws the icons from the addresses of the host', () => {
  expect(src(render(<JobIcon job={24} abbreviation="白" />))).toBe('/client/icon/job/24')
  expect(src(render(<SkillIcon skill="action:10" />))).toBe('/client/icon/action/10')
  expect(src(render(<SkillIcon skill="status:49" />))).toBe('/client/icon/status/49')
  // A skill of the limit break row has the icon of its action
  expect(src(render(<SkillIcon skill="action:203@source:1:1" />))).toBe('/client/icon/action/203')
})

it('draws the fallback without an address', () => {
  const job = render(<JobIcon job={null} abbreviation={undefined} />)
  expect(job.container.innerHTML).toBe('<span class="icon"></span>')
  const skill = render(<SkillIcon skill="unknown" fallback={<b>?</b>} />)
  expect(skill.container.innerHTML).toBe('<b>?</b>')
})

it('draws the fallback once an icon fails to load, and at once where it shows again', () => {
  const job = render(<JobIcon job={28} abbreviation="学" />)
  fireEvent.error(job.container.querySelector('img')!)
  expect(job.container.querySelector('img')).toBeNull()
  expect(job.container.querySelector('.job-tag.role-healer')?.textContent).toBe('学')
  job.unmount()
  expect(render(<JobIcon job={28} abbreviation="学" />).container.querySelector('img')).toBeNull()

  const skill = render(<SkillIcon skill="status:7001" />)
  fireEvent.error(skill.container.querySelector('img')!)
  expect(skill.container.innerHTML).toBe('<span class="icon"></span>')
})

it('tries an icon that failed to load again a minute later', () => {
  vi.useFakeTimers()
  const first = render(<SkillIcon skill="action:7101" />)
  fireEvent.error(first.container.querySelector('img')!)
  first.unmount()
  vi.advanceTimersByTime(60_000)
  expect(src(render(<SkillIcon skill="action:7101" />))).toBe('/client/icon/action/7101')
})
