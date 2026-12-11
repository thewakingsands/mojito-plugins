import type { Value } from '@ffcafe/mojito-plugin-sdk'
import { connectView } from '@ffcafe/mojito-plugin-sdk/view'
import { fontList, type LossUnavailable, type Settings, settingsView, statusView } from './view.js'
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
  fontFamily: string
  fontSizePt: string
  /** The checked radio's value */
  background: string
}

export function toForm(settings: Settings): FormValues {
  return {
    template: settings.template,
    emptyText: settings.emptyText,
    intervalSeconds: String(settings.intervalSeconds),
    usePingPackets: settings.usePingPackets,
    fontFamily: settings.fontFamily,
    fontSizePt: String(settings.fontSizePt),
    background: settings.background,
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
    fontFamily: form.fontFamily,
    fontSizePt: number(form.fontSizePt),
    background: form.background,
  }
}

/** The value the "−" and "+" buttons step from: what the field holds if it is a whole number, or else `saved`. */
export function stepBase(text: string, saved: number): number {
  const typed = text.trim() === '' ? Number.NaN : Number(text)
  return Number.isInteger(typed) ? typed : saved
}

/** The value after pressing "−" (`delta` -1) or "+" (1); always a whole number in range, so the save succeeds. */
export function stepValue(text: string, saved: number, delta: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, stepBase(text, saved) + delta))
}

/** The fonts whose name contains `query`, ignoring case; all of them for an empty query. */
export function filterFonts(fonts: readonly string[], query: string): string[] {
  const needle = query.trim().toLocaleLowerCase()
  return needle ? fonts.filter((font) => font.toLocaleLowerCase().includes(needle)) : [...fonts]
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

const stepper = (name: string, min: number, max: number, what: string) => `
    <div class="stepper">
      <input id="${name}" name="${name}" type="number" min="${min}" max="${max}" step="1">
      <button type="button" data-step="-1" aria-label="减少${what}">−</button>
      <button type="button" data-step="1" aria-label="增加${what}">+</button>
    </div>`

const template = `
<p id="notice" class="mojito-callout" data-tone="warn" role="status" hidden></p>
<form class="mojito-panel" novalidate>
  <div class="mojito-field" data-preference="template">
    <div><label for="template">显示文本</label><small>可使用 {ping}、{ping_ms_na}、{lost}、{server_ip}、{local_ip}。</small></div>
    <textarea id="template" name="template" rows="2" maxlength="200" spellcheck="false" required></textarea>
  </div>
  <div class="mojito-field" data-preference="empty-text">
    <div><label for="emptyText">无数据文本</label><small>没有连接到游戏时显示。</small></div>
    <input id="emptyText" name="emptyText" maxlength="200" spellcheck="false">
  </div>
  <div class="mojito-field" data-preference="interval">
    <div><label for="intervalSeconds">刷新间隔</label><small>1 到 10 秒。</small></div>${stepper('intervalSeconds', 1, 10, '刷新间隔')}
  </div>
  <div class="mojito-field" data-preference="ping-packets">
    <div>
      <label for="usePingPackets">启用高级延迟检测</label>
      <small>* 通过启用高级延迟检测，插件将捕获并读取游戏连接的内容，并使用心跳包计算延迟。</small>
      <small>* 这可以得到游戏客户端发送数据包到服务器和接收到响应数据包之间的真实延迟。</small>
      <small>* 但是，由于服务器 Tick Rate 的存在，这个延迟可能会比正常的 Ping 值大得多，并且会有较大的波动。</small>
      <small>* 如果你使用了任何类型的 VPN 软件那么通常你需要启用这个选项。</small>
    </div>
    <input id="usePingPackets" name="usePingPackets" type="checkbox" role="switch">
  </div>
  <div class="mojito-field" data-preference="font">
    <div><label for="fontFamily">字体</label><small>可以从列表中选择，也可以输入字体名。</small></div>
    <div class="font-picker">
      <input id="fontFamily" name="fontFamily" maxlength="64" autocomplete="off" spellcheck="false" role="combobox"
        aria-autocomplete="list" aria-expanded="false" aria-controls="font-list" disabled>
      <button type="button" class="font-toggle" tabindex="-1" aria-label="显示字体列表" disabled>
        <svg class="lucide" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"
          stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 9 6 6 6-6"/></svg>
      </button>
    </div>
  </div>
  <div class="mojito-field" data-preference="font-size">
    <div><label for="fontSizePt">字体大小</label><small>8 到 54 pt。</small></div>${stepper('fontSizePt', 8, 54, '字体大小')}
  </div>
  <div class="mojito-field" data-preference="background">
    <div><span id="background-label" class="field-label">悬浮窗背景</span><small>透明时只显示文字。</small></div>
    <div class="mojito-segmented" role="radiogroup" aria-labelledby="background-label">
      <label><input type="radio" name="background" value="black"> 黑色</label>
      <label><input type="radio" name="background" value="transparent"> 透明</label>
    </div>
  </div>
</form>
<div id="font-list" popover="manual" role="listbox" aria-label="本机字体"></div>
<p class="error" role="alert" hidden></p>`

type NumberField = 'intervalSeconds' | 'fontSizePt'

interface FontPicker {
  setFonts(fonts: string[]): void
  /** Enables or disables the controls; the list button stays disabled while there are no fonts. */
  enable(enabled: boolean): void
}

/**
 * The font field: an input with a list of the installed fonts below it. The input's own `change` event is not used:
 * it would save the half-typed text when a click on the list moves the focus, so `commit` saves instead.
 */
function fontPicker(
  input: HTMLInputElement,
  toggle: HTMLButtonElement,
  list: HTMLElement,
  saved: () => string | null,
  commit: () => void,
): FontPicker {
  let fonts: string[] = []
  let shown: string[] = []
  let active = -1
  let enabled = false
  const isOpen = () => list.matches(':popover-open')

  const setActive = (index: number) => {
    list.querySelector('.active')?.classList.remove('active')
    active = index
    const option = list.children[index] as HTMLElement | undefined
    if (option) {
      option.classList.add('active')
      // Scrolls the list only; scrollIntoView could scroll the page, which closes the list.
      const bottom = option.offsetTop + option.offsetHeight
      if (option.offsetTop < list.scrollTop) list.scrollTop = option.offsetTop
      else if (bottom > list.scrollTop + list.clientHeight) list.scrollTop = bottom - list.clientHeight
      input.setAttribute('aria-activedescendant', option.id)
    } else input.removeAttribute('aria-activedescendant')
  }

  const close = () => {
    if (isOpen()) list.hidePopover()
    input.setAttribute('aria-expanded', 'false')
    input.removeAttribute('aria-activedescendant')
    active = -1
  }

  const place = () => {
    const field = input.parentElement!.getBoundingClientRect()
    list.style.left = `${field.left}px`
    list.style.width = `${field.width}px`
    const below = field.bottom + 4
    const height = list.offsetHeight
    list.style.top = `${below + height > window.innerHeight && field.top - 4 - height >= 0 ? field.top - 4 - height : below}px`
  }

  const open = (names: string[], highlight: string | null) => {
    shown = names
    if (shown.length === 0) {
      close()
      return
    }
    const current = saved()
    list.replaceChildren(
      ...shown.map((name, index) => {
        const option = document.createElement('div')
        option.id = `font-option-${index}`
        option.setAttribute('role', 'option')
        option.setAttribute('aria-selected', String(name === current))
        option.textContent = name
        return option
      }),
    )
    if (!isOpen()) list.showPopover()
    input.setAttribute('aria-expanded', 'true')
    place()
    // The new options start at the top; a highlighted one scrolls into view below.
    list.scrollTop = 0
    setActive(highlight === null ? -1 : shown.indexOf(highlight))
  }

  const pick = (index: number) => {
    const name = shown[index]
    if (name === undefined) return
    input.value = name
    close()
    commit()
  }

  const restore = () => {
    const current = saved()
    if (current !== null) input.value = current
  }

  // Keeps the focus in the input, so picking from the list does not first save the half-typed text.
  for (const element of [toggle, list]) element.addEventListener('mousedown', (event) => event.preventDefault())
  toggle.addEventListener('click', () => {
    if (isOpen()) {
      close()
      return
    }
    input.focus()
    open(fonts, saved())
  })
  list.addEventListener('click', (event) => {
    const option = (event.target as Element).closest('[role="option"]')
    if (option) pick([...list.children].indexOf(option))
  })
  input.addEventListener('input', () => open(filterFonts(fonts, input.value), null))
  input.addEventListener('keydown', (event) => {
    // Enter and Esc belong to the input method while it composes.
    if (event.isComposing) return
    switch (event.key) {
      case 'ArrowDown':
      case 'ArrowUp': {
        event.preventDefault()
        if (!isOpen()) {
          open(filterFonts(fonts, ''), saved())
          return
        }
        const step = event.key === 'ArrowDown' ? 1 : -1
        setActive(active < 0 ? (step > 0 ? 0 : shown.length - 1) : (active + step + shown.length) % shown.length)
        return
      }
      case 'Enter':
        event.preventDefault()
        if (isOpen() && active >= 0) pick(active)
        else {
          close()
          commit()
        }
        return
      case 'Escape':
        event.preventDefault()
        if (isOpen()) close()
        else restore()
        return
    }
  })
  input.addEventListener('blur', () => {
    close()
    commit()
  })
  document.addEventListener('pointerdown', (event) => {
    const target = event.target as Node
    if (isOpen() && !list.contains(target) && !input.parentElement!.contains(target)) close()
  })
  window.addEventListener(
    'scroll',
    (event) => {
      if (event.target !== list) close()
    },
    true,
  )
  window.addEventListener('resize', close)

  const update = () => {
    input.disabled = !enabled
    toggle.disabled = !enabled || fonts.length === 0
  }
  return {
    setFonts(names) {
      fonts = names
      update()
    },
    enable(value) {
      enabled = value
      update()
    },
  }
}

async function main() {
  const app = document.querySelector<HTMLElement>('#app')!
  app.innerHTML = template
  const form = app.querySelector('form')!
  const field = <T extends HTMLElement>(name: Exclude<keyof FormValues, 'background'>) =>
    form.querySelector<T>(`#${name}`)!
  const text = (name: Exclude<keyof FormValues, 'background'>) => field<HTMLInputElement | HTMLTextAreaElement>(name)
  const toggle = field<HTMLInputElement>('usePingPackets')
  const fontInput = field<HTMLInputElement>('fontFamily')
  const error = app.querySelector<HTMLElement>('.error')!
  const noticeElement = app.querySelector<HTMLElement>('#notice')!
  const controls = [
    ...form.querySelectorAll<HTMLInputElement | HTMLTextAreaElement | HTMLButtonElement>(
      'input:not(#fontFamily), textarea, .stepper button',
    ),
  ]
  for (const control of controls) control.disabled = true

  let current: Settings | null = null

  const steppers = (['intervalSeconds', 'fontSizePt'] as const).map((name: NumberField) => {
    const input = field<HTMLInputElement>(name)
    const [down, up] = input.parentElement!.querySelectorAll('button')
    const min = Number(input.min)
    const max = Number(input.max)
    const refresh = () => {
      if (!current) return
      const base = stepBase(input.value, current[name])
      down.disabled = base <= min
      up.disabled = base >= max
    }
    for (const button of [down, up]) {
      // Keeps the focus in the field, so blurring it does not first save a half-typed value the step replaces.
      button.addEventListener('mousedown', (event) => {
        if (document.activeElement === input) event.preventDefault()
      })
      button.addEventListener('click', () => {
        if (!current) return
        input.value = String(stepValue(input.value, current[name], Number(button.dataset.step), min, max))
        input.dispatchEvent(new Event('change', { bubbles: true }))
        refresh()
      })
    }
    input.addEventListener('input', refresh)
    return refresh
  })

  const show = (settings: Settings) => {
    current = settings
    const values = toForm(settings)
    for (const name of ['template', 'emptyText', 'intervalSeconds', 'fontFamily', 'fontSizePt'] as const) {
      // Leave a field the user is typing in alone; its change event saves it.
      if (text(name) !== document.activeElement) text(name).value = values[name]
    }
    toggle.checked = values.usePingPackets
    for (const radio of form.querySelectorAll<HTMLInputElement>('input[name="background"]'))
      radio.checked = radio.value === values.background
    for (const control of controls) control.disabled = false
    fonts.enable(true)
    for (const refresh of steppers) refresh()
  }

  const bridge = await connectView()
  const saves = saveQueue(
    async () => {
      const value = fromForm({
        template: text('template').value,
        emptyText: text('emptyText').value,
        intervalSeconds: text('intervalSeconds').value,
        usePingPackets: toggle.checked,
        fontFamily: fontInput.value,
        fontSizePt: text('fontSizePt').value,
        background: form.querySelector<HTMLInputElement>('input[name="background"]:checked')?.value ?? '',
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
  const fonts = fontPicker(
    fontInput,
    form.querySelector<HTMLButtonElement>('.font-toggle')!,
    app.querySelector<HTMLElement>('#font-list')!,
    () => current?.fontFamily ?? null,
    () => {
      if (!current) return
      const name = fontInput.value.trim()
      // An emptied field goes back to the saved font instead of failing to save.
      fontInput.value = name || current.fontFamily
      if (name && name !== current.fontFamily) save()
    },
  )
  fonts.enable(false)
  form.addEventListener('change', (event) => {
    if (event.target !== fontInput) save()
  })
  form.addEventListener('submit', (event) => event.preventDefault())
  void bridge
    .command('settings', { type: 'fonts' })
    .then((value) => fonts.setFonts(fontList(value)))
    .catch(() => {})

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
    // Two queries: one with both selectors returns whichever comes first in the row, which is "黑色" even when "透明" is checked.
    ;(row.querySelector<HTMLElement>('input:checked') ?? row.querySelector<HTMLElement>('input, textarea'))?.focus()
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
