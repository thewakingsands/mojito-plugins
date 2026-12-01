import { expect, it } from 'vitest'
import { jobIcon, jobId } from './job-icons.js'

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
