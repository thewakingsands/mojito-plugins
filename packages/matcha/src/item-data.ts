import type { Cell, DataService } from '@ffcafe/mojito-plugin-sdk'

// Item EXH declaration order, verified against the CN 2026.10.06 client.
const columns = { name: 9, icon: 10, level: 11, slots: 86, advanced: 87 }
/** The fixed address at which the host serves a texture of the game data; it does not check that the file exists */
export const clientImage = (path: string) => `/client/image/${path.toLowerCase()}`
/** The address of the standard-resolution texture of an icon */
export const iconImage = (id: number) =>
  clientImage(`ui/icon/${String(Math.floor(id / 1000) * 1000).padStart(6, '0')}/${String(id).padStart(6, '0')}.tex`)

const number = (cells: Cell[], index: number) => {
  const cell = cells[index]
  if (cell?.type !== 'number' || !Number.isInteger(cell.value) || cell.value < 0)
    throw new Error('Unsupported Item row layout')
  return cell.value
}

export async function readClientItems(
  data: Pick<DataService, 'rows'>,
  ids: number[],
  language: string,
  signal: AbortSignal,
) {
  const rows = await data.rows('Item', ids, language, { signal })
  return rows.map(({ rowId, subrows }) => {
    const cells = subrows[0]?.cells ?? []
    const name = cells[columns.name],
      advanced = cells[columns.advanced]
    if (name?.type !== 'string' || advanced?.type !== 'boolean') throw new Error('Unsupported Item row layout')
    const icon = number(cells, columns.icon)
    return {
      id: rowId,
      n: { [language]: name.value },
      i: icon ? iconImage(icon) : '',
      s: number(cells, columns.slots),
      a: advanced.value ? 1 : 0,
      l: number(cells, columns.level),
      local: true,
    }
  })
}
