import type { Value } from '@ffcafe/mojito-plugin-sdk'
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'
import { type LossUnavailable, type Settings, settingsView, statusView } from './view.js'
import './style.css'

export const NOTICES: Record<Exclude<LossUnavailable, null>, string> = {
  permission:
    '透镜草正以普通权限运行，无法获取丢包率。如需显示丢包率，可以在“设置 › 游戏连接”中开启“以管理员身份运行”，透镜草重启后生效。',
  other: '暂时无法读取游戏的 TCP 连接统计，丢包率不可用。',
}

export function notice(reason: LossUnavailable): string | null {
  return reason ? NOTICES[reason] : null
}

/** What the form controls hold; number inputs give text. */
export interface FormValues {
  template: string
  emptyText: string
  intervalSeconds: string
  usePingPackets: boolean
  fontSize: string
}

export function toForm(settings: Settings): FormValues {
  return {
    template: settings.template,
    emptyText: settings.emptyText,
    intervalSeconds: String(settings.intervalSeconds),
    usePingPackets: settings.usePingPackets,
    fontSize: String(settings.fontSize),
  }
}

/** The backend checks the ranges; a number field that does not parse is sent as `null` for it to reject. */
export function fromForm(form: FormValues): Record<string, Value> {
  const number = (text: string) => {
    const value = text.trim() === '' ? Number.NaN : Number(text)
    return Number.isFinite(value) ? value : null
  }
  return {
    template: form.template,
    emptyText: form.emptyText,
    intervalSeconds: number(form.intervalSeconds),
    usePingPackets: form.usePingPackets,
    fontSize: number(form.fontSize),
  }
}

export function errorText(error: unknown): string {
  const message = error instanceof Error ? error.message : String(error)
  return message ? `保存失败：${message}` : '保存失败，请重试'
}

/**
 * Runs `save` one at a time. A request made while one runs is not dropped: one more save follows, and it reads the
 * form as it is then, so every change made meanwhile is sent. `idle` runs once nothing is left to save.
 */
export function saveQueue(save: () => Promise<void>, idle: () => void) {
  let running = false
  let again = false
  return {
    request() {
      if (running) {
        again = true
        return
      }
      running = true
      void (async () => {
        do {
          again = false
          await save().catch(() => {})
        } while (again)
        running = false
        idle()
      })()
    },
    busy: () => running,
  }
}

const template = `
<p id="notice" class="mojito-callout" data-tone="warn" role="status" hidden></p>
<form class="mojito-panel" novalidate>
  <div class="mojito-field" data-preference="template">
    <div><label for="template">显示文本</label><small>可使用 {ping}、{ping_ms_na}、{lost}、{server_ip}、{local_ip}，\\n 表示换行。</small></div>
    <textarea id="template" name="template" rows="2" maxlength="200" required></textarea>
  </div>
  <div class="mojito-field" data-preference="empty-text">
    <div><label for="emptyText">无数据文本</label><small>没有连接到游戏时显示。</small></div>
    <input id="emptyText" name="emptyText" maxlength="200">
  </div>
  <div class="mojito-field" data-preference="interval">
    <div><label for="intervalSeconds">刷新间隔</label><small>1 到 10 秒。</small></div>
    <input id="intervalSeconds" name="intervalSeconds" type="number" min="1" max="10" step="1">
  </div>
  <div class="mojito-field" data-preference="ping-packets">
    <div><label for="usePingPackets">使用游戏 Ping 包</label><small>关闭后只用 TCP 连接的统计测量延迟。</small></div>
    <input id="usePingPackets" name="usePingPackets" type="checkbox" role="switch">
  </div>
  <div class="mojito-field" data-preference="font-size">
    <div><label for="fontSize">字体大小</label><small>12 到 72 像素。</small></div>
    <input id="fontSize" name="fontSize" type="number" min="12" max="72" step="1">
  </div>
</form>
<p class="error" role="alert" hidden></p>`

async function main() {
  const app = document.querySelector<HTMLElement>('#app')!
  app.innerHTML = template
  const form = app.querySelector('form')!
  const field = <T extends HTMLElement>(name: keyof FormValues) => form.querySelector<T>(`#${name}`)!
  const text = (name: keyof FormValues) => field<HTMLInputElement | HTMLTextAreaElement>(name)
  const toggle = field<HTMLInputElement>('usePingPackets')
  const error = app.querySelector<HTMLElement>('.error')!
  const noticeElement = app.querySelector<HTMLElement>('#notice')!
  const controls = [...form.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>('input, textarea')]
  for (const control of controls) control.disabled = true

  let current: Settings | null = null
  const show = (settings: Settings) => {
    current = settings
    const values = toForm(settings)
    for (const name of ['template', 'emptyText', 'intervalSeconds', 'fontSize'] as const) {
      // Leave a field the user is typing in alone; its change event saves it.
      if (text(name) !== document.activeElement) text(name).value = values[name]
    }
    toggle.checked = values.usePingPackets
    for (const control of controls) control.disabled = false
  }

  const bridge = await connectView()
  const saves = saveQueue(
    async () => {
      const value = fromForm({
        template: text('template').value,
        emptyText: text('emptyText').value,
        intervalSeconds: text('intervalSeconds').value,
        usePingPackets: toggle.checked,
        fontSize: text('fontSize').value,
      })
      try {
        const saved = await bridge.command('settings', { type: 'set', value })
        error.hidden = true
        const view = settingsView({ settings: saved })
        if (view) current = view.settings
      } catch (reason) {
        error.textContent = errorText(reason)
        error.hidden = false
      }
    },
    // Shows what the backend kept, which undoes a value it rejected.
    () => {
      if (current) show(current)
    },
  )
  const save = () => {
    if (current) saves.request()
  }
  form.addEventListener('change', save)
  form.addEventListener('submit', (event) => event.preventDefault())

  const receive = (channel: string, value: Value) => {
    if (channel === 'settings') {
      const view = settingsView(value)
      // While saving, the form holds newer values than the channel.
      if (view && !saves.busy()) show(view.settings)
    } else {
      const view = statusView(value)
      if (!view) return
      const message = notice(view.lossUnavailable)
      noticeElement.textContent = message ?? ''
      noticeElement.hidden = !message
    }
  }
  const subscriptions = ['settings', 'status'].map((channel) => {
    let received = false
    const subscription = bridge.subscribe(channel, (batch) => {
      for (const item of batch.items) {
        received = true
        receive(channel, item)
      }
    })
    // The subscription's own value wins over a slower snapshot.
    void subscription.ready
      .then(() => (received ? null : bridge.snapshot(channel)))
      .then((value) => {
        if (!received && value) receive(channel, value)
      })
      .catch(() => {})
    return subscription
  })

  bridge.on('navigate-to-preference-item', ({ id }) => {
    const row = app.querySelector<HTMLElement>(`[data-preference="${CSS.escape(id)}"]`)
    if (!row) return
    row.scrollIntoView({ block: 'center' })
    row.querySelector<HTMLElement>('input, textarea')?.focus()
  })
  window.addEventListener(
    'pagehide',
    () => {
      for (const subscription of subscriptions) subscription.dispose()
    },
    { once: true },
  )
}
if (typeof document !== 'undefined' && document.querySelector('#app'))
  void main().catch((error) => {
    document.querySelector('#app')!.textContent = `延迟显示暂不可用：${String(error)}`
  })
