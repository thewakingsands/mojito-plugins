import { expect, it } from 'vitest'
import { glowJobIcon, jobIcon, jobId, jobs } from './job-icons.js'

it('maps historical abbreviations and keeps non-job marks without an icon', () => {
  expect(['gld', 'pug', 'lwr', 'bot', 'BST'].map(jobId)).toEqual([1, 2, 12, 17, 43])
  for (const mark of ['', 'PET', 'LMB', 'ENC']) expect(jobIcon(jobId(mark))).toBeNull()
})

it('gives the address at which the host serves a job icon', () => {
  expect(jobIcon(jobId('WHM'))).toBe('/client/icon/job/24')
  expect(jobIcon(19)).toBe('/client/icon/job/19')
  expect(jobIcon(0)).toBeNull()
  expect(jobIcon(999)).toBeNull()
})

it('maps all supported jobs to distinct glowing client textures', () => {
  const urls = jobs.slice(1).map((_, index) => glowJobIcon(index + 1))
  expect(urls.every((url) => /^\/client\/icon\/62\d{3}$/.test(url ?? ''))).toBe(true)
  expect(new Set(urls).size).toBe(jobs.length - 1)
  expect(['PLD', 'WHM', 'RPR', 'SGE', 'VPR', 'PCT', 'BST', 'BOT'].map((job) => glowJobIcon(jobId(job)))).toEqual([
    '/client/icon/62401',
    '/client/icon/62406',
    '/client/icon/62419',
    '/client/icon/62420',
    '/client/icon/62421',
    '/client/icon/62422',
    '/client/icon/62423',
    '/client/icon/62511',
  ])
  for (const id of [0, 999, jobId('LMB')]) expect(glowJobIcon(id)).toBeNull()
})
