import type { Value } from '@ffcafe/mojito-plugin-sdk'

/** The `config` key `settings`, as the backend publishes and validates it. */
export interface Settings {
  template: string
  emptyText: string
  intervalSeconds: number
  usePingPackets: boolean
  fontSize: number
}

export interface OverlayView {
  /** Rendered text; `\n` in the template is already a line break */
  text: string
  /** Pixels */
  fontSize: number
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

export function overlayView(value: Value): OverlayView | null {
  const view = record(value)
  if (!view || typeof view.text !== 'string' || !integer(view.fontSize)) return null
  return { text: view.text, fontSize: view.fontSize as number }
}

export function settingsView(value: Value): SettingsView | null {
  const settings = record(record(value)?.settings ?? null)
  if (
    !settings ||
    typeof settings.template !== 'string' ||
    typeof settings.emptyText !== 'string' ||
    !integer(settings.intervalSeconds) ||
    typeof settings.usePingPackets !== 'boolean' ||
    !integer(settings.fontSize)
  )
    return null
  return {
    settings: {
      template: settings.template,
      emptyText: settings.emptyText,
      intervalSeconds: settings.intervalSeconds as number,
      usePingPackets: settings.usePingPackets,
      fontSize: settings.fontSize as number,
    },
  }
}

export function statusView(value: Value): StatusView | null {
  const reason = record(value)?.lossUnavailable
  if (reason !== null && reason !== 'permission' && reason !== 'other') return null
  return { lossUnavailable: reason }
}
