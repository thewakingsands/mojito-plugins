import type { DataService } from '@ffcafe/mojito-plugin-sdk'
import type { ReplayMapImage } from '../view-model.js'

export type MapRow = Omit<ReplayMapImage, 'from'>
const COLUMNS = ['Id', 'SizeFactor', 'OffsetX', 'OffsetY'] as const

/**
 * The image and the projection of these rows of the Map sheet; incomplete when the host has no game data open, as
 * opposed to rows the open data lacks or does not lay out as expected, which are left out.
 */
export async function readMaps(
  data: Pick<DataService, 'rows'>,
  ids: readonly number[],
): Promise<{ maps: Map<number, MapRow>; complete: boolean }> {
  const maps = new Map<number, MapRow>()
  if (!ids.length) return { maps, complete: true }
  let rows: Awaited<ReturnType<DataService['rows']>>
  try {
    rows = await data.rows('Map', [...new Set(ids)], 'none', { columns: COLUMNS })
  } catch (error) {
    return { maps, complete: (error as { code?: string } | null)?.code !== 'unavailable' }
  }
  for (const row of rows) {
    const [id, sizeFactor, offsetX, offsetY] = row.subrows[0]?.cells ?? []
    if (
      id?.type === 'string' &&
      id.value &&
      sizeFactor?.type === 'number' &&
      sizeFactor.value > 0 &&
      offsetX?.type === 'number' &&
      offsetY?.type === 'number'
    )
      maps.set(row.rowId, {
        id: id.value,
        sizeFactor: sizeFactor.value,
        offsetX: offsetX.value,
        offsetY: offsetY.value,
      })
  }
  return { maps, complete: true }
}
