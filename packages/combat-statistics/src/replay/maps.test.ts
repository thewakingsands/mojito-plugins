import type { DataService } from '@ffcafe/mojito-plugin-sdk'
import { expect, it, vi } from 'vitest'
import { readMaps } from './maps.js'

const row = (rowId: number, ...cells: [string, number, number, number]) => ({
  rowId,
  subrows: [
    {
      subrowId: null,
      cells: [
        { type: 'string' as const, value: cells[0] },
        ...cells.slice(1).map((value) => ({ type: 'number' as const, value: value as number })),
      ],
    },
  ],
})

it('reads the image and the projection of each Map row once, by column name and without a language', async () => {
  const rows = vi.fn<DataService['rows']>(async () => [row(1045, 'x6fe/01', 400, -100, -100), row(7, '', 100, 0, 0)])
  const { maps, complete } = await readMaps({ rows }, [1045, 7, 1045])
  expect(rows).toHaveBeenCalledWith('Map', [1045, 7], 'none', { columns: ['Id', 'SizeFactor', 'OffsetX', 'OffsetY'] })
  expect(complete).toBe(true)
  // A row without an image is left out
  expect([...maps]).toEqual([[1045, { id: 'x6fe/01', sizeFactor: 400, offsetX: -100, offsetY: -100 }]])
})

it('is incomplete only while no game data is open', async () => {
  const fail = (code: string) => ({ rows: async () => Promise.reject(Object.assign(new Error(code), { code })) })
  expect(await readMaps(fail('unavailable'), [1])).toEqual({ maps: new Map(), complete: false })
  expect(await readMaps(fail('not_found'), [1])).toEqual({ maps: new Map(), complete: true })
  const rows = vi.fn()
  expect(await readMaps({ rows }, [])).toEqual({ maps: new Map(), complete: true })
  expect(rows).not.toHaveBeenCalled()
})
