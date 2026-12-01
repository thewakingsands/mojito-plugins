import type { Cell, DataService } from '@ffcafe/mojito-plugin-sdk'
import { expect, it, vi } from 'vitest'
import { readClientItems } from './item-data.js'

it('reads item metadata and the address of its icon from the current client without an HTTP service', async () => {
  const cells: Cell[] = Array.from({ length: 91 }, () => ({ type: 'number', value: 0 }))
  cells[9] = { type: 'string', value: '本地装备' }
  cells[10] = { type: 'number', value: 31001 }
  cells[11] = { type: 'number', value: 740 }
  cells[86] = { type: 'number', value: 2 }
  cells[87] = { type: 'boolean', value: true }
  const data = {
    rows: vi.fn(async () => [{ rowId: 42, subrows: [{ subrowId: null, cells }] }]),
  } as unknown as Pick<DataService, 'rows'>
  const signal = new AbortController().signal
  expect(await readClientItems(data, [42], 'chs', signal)).toEqual([
    {
      id: 42,
      n: { chs: '本地装备' },
      i: '/client/image/ui/icon/031000/031001.tex',
      s: 2,
      a: 1,
      l: 740,
      local: true,
    },
  ])
  expect(data.rows).toHaveBeenCalledWith('Item', [42], 'chs', { signal })
  cells[10] = { type: 'number', value: 0 }
  expect((await readClientItems(data, [42], 'chs', signal))[0]?.i).toBe('')
  cells[87] = { type: 'number', value: 1 }
  await expect(readClientItems(data, [42], 'chs', signal)).rejects.toThrow('Unsupported Item row layout')
})
