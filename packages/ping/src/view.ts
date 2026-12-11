import type { Value } from '@ffcafe/mojito-plugin-sdk'

/** What the overlay draws behind its text. */
export type Background = 'black' | 'transparent'

/** The `config` key `settings`, as the backend publishes and validates it. */
export interface Settings {
  template: string
  emptyText: string
  intervalSeconds: number
  usePingPackets: boolean
  fontFamily: string
  /** Points */
  fontSizePt: number
  background: Background
}

export interface OverlayView {
  /** Rendered text; line breaks of the template are kept */
  text: string
  /** The font the user picked, before the fallbacks */
  fontFamily: string
  /** Pixels, converted from points, so it may have a fraction */
  fontSize: number
  background: Background
}

export interface SettingsView {
  settings: Settings
}

export type LossUnavailable = 'permission' | 'other' | null

export interface StatusView {
  lossUnavailable: LossUnavailable
}

function record(value: Value): Record<string, Value> | null {
  return value && typeof value === 'object' && !Array.isArray(value) && !(value instanceof Uint8Array)
    ? (value as Record<string, Value>)
    : null
}

const integer = (value: Value) => typeof value === 'number' && Number.isInteger(value)

const isBackground = (value: Value): value is Background => value === 'black' || value === 'transparent'

export function overlayView(value: Value): OverlayView | null {
  const view = record(value)
  if (
    !view ||
    typeof view.text !== 'string' ||
    typeof view.fontFamily !== 'string' ||
    typeof view.fontSize !== 'number' ||
    !Number.isFinite(view.fontSize) ||
    view.fontSize <= 0 ||
    !isBackground(view.background)
  )
    return null
  return { text: view.text, fontFamily: view.fontFamily, fontSize: view.fontSize, background: view.background }
}

export function settingsView(value: Value): SettingsView | null {
  const settings = record(record(value)?.settings ?? null)
  if (
    !settings ||
    typeof settings.template !== 'string' ||
    typeof settings.emptyText !== 'string' ||
    !integer(settings.intervalSeconds) ||
    typeof settings.usePingPackets !== 'boolean' ||
    typeof settings.fontFamily !== 'string' ||
    !integer(settings.fontSizePt) ||
    !isBackground(settings.background)
  )
    return null
  return {
    settings: {
      template: settings.template,
      emptyText: settings.emptyText,
      intervalSeconds: settings.intervalSeconds as number,
      usePingPackets: settings.usePingPackets,
      fontFamily: settings.fontFamily,
      fontSizePt: settings.fontSizePt as number,
      background: settings.background,
    },
  }
}

export function statusView(value: Value): StatusView | null {
  const reason = record(value)?.lossUnavailable
  if (reason !== null && reason !== 'permission' && reason !== 'other') return null
  return { lossUnavailable: reason }
}

/** The result of the `fonts` command: the installed font families. */
export function fontList(value: Value): string[] {
  const fonts = record(value)?.fonts
  return Array.isArray(fonts) ? fonts.filter((font): font is string => typeof font === 'string') : []
}
