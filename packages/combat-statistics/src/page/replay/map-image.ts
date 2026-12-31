import { useEffect, useState } from 'react'

/** How far the map is smoothed, in pixels of the image: the game's hatching repeats every 2 to 3 */
const SMOOTH_PIXELS = 1
const smoothed = new Map<string, Promise<string | null>>()

/**
 * The game's map image smoothed once, so that its fine hatching reads as a tone instead of stripes when the review
 * magnifies it many times over; null when the host cannot serve it.
 */
async function smooth(src: string): Promise<string | null> {
  try {
    const image = new Image()
    image.src = src
    await image.decode()
    const canvas = new OffscreenCanvas(image.naturalWidth, image.naturalHeight)
    const context = canvas.getContext('2d')!
    context.filter = `blur(${SMOOTH_PIXELS}px)`
    context.drawImage(image, 0, 0)
    return URL.createObjectURL(await canvas.convertToBlob())
  } catch {
    return null
  }
}

/** The address of the smoothed image of a map; null while it loads and when it cannot be read */
export function useMapImage(id: string | null): string | null {
  const [url, setUrl] = useState<{ id: string; url: string | null } | null>(null)
  useEffect(() => {
    if (id === null) return
    let live = true
    let pending = smoothed.get(id)
    if (!pending) {
      pending = smooth(`/client/map/${id}`)
      smoothed.set(id, pending)
      // A failure is tried again next time, as the game data may have opened meanwhile.
      void pending.then((result) => result === null && smoothed.delete(id))
    }
    void pending.then((result) => live && setUrl({ id, url: result }))
    return () => {
      live = false
    }
  }, [id])
  return url?.id === id ? url.url : null
}
