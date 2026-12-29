import { tr } from './i18n.mjs'
import type { Clip, Project } from './types'
import { $, notify } from './common'
import { clamp, cropDimensions, cropToCanvas, dimensions, end, fps, length, track } from './timeline.mjs'
import { cropClip, pictureRect, resizeClip, titleLayout } from './geometry'
import type { Preview } from './preview'

interface Host {
  project: () => Project
  clip: () => Clip | undefined
  time: () => number
  select: (id: string) => void
  edit: (fn: (p: Project) => void) => void
  fitCanvas: () => boolean
  preview: Preview
}

export function visualTime(p: Project, time: number) {
  return time === length(p) ? Math.max(0, time - 0.5 / fps(p)) : time
}
export function activeVisuals(p: Project, time: number) {
  const at = visualTime(p, time)
  const active = new Map<string, Clip>()
  for (const c of p.clips) if (c.start <= at && end(c) > at) active.set(c.track, c)
  return p.tracks
    .filter((t) => !t.muted && t.kind !== 'audio' && active.has(t.id))
    .map((t) => active.get(t.id)!)
}
const sides = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w']
const px = (n: number) => n + 'px'
type Mode = 'resize' | 'crop'

export class Handles {
  private readonly box = $('selection')
  private readonly stage = $('stage')
  private readonly canvas = $<HTMLCanvasElement>('screen')
  private readonly measure = document.createElement('canvas').getContext('2d')!
  private mode: Mode = 'resize'
  private last = ''
  private cancelDrag?: () => void
  private editor?: HTMLTextAreaElement
  private get project() {
    return this.host.project()
  }
  constructor(private host: Host) {
    this.box.innerHTML =
      sides.map((d) => `<i data-dir="${d}" style="cursor:${d}-resize"></i>`).join('') + '<output></output>'
    $('sizeMode').onclick = () => this.setMode('resize')
    $('cropMode').onclick = () => this.setMode(this.mode === 'crop' ? 'resize' : 'crop')
    this.stage.addEventListener('pointerdown', (e) => this.start(e))
    this.canvas.ondblclick = (e) => {
      if (document.fullscreenElement) return
      const c = this.hit(e.clientX, e.clientY)
      if (c && !c.asset) {
        this.host.select(c.id)
        this.editText()
      }
    }
    document.addEventListener(
      'keydown',
      (e) => {
        if (!this.cancelDrag) return
        if (e.key === 'Escape') this.cancelDrag()
        e.preventDefault()
        e.stopPropagation()
      },
      true,
    )
  }
  private source(c: Clip) {
    return this.project.assets.find((a) => a.id === c.asset)
  }
  private bounds(c: Clip, screen: DOMRect) {
    const a = this.source(c)
    return a ? pictureRect(c, a, screen) : titleLayout(c, screen, this.measure).bounds
  }
  private active(c: Clip) {
    const t = track(this.project, c),
      at = visualTime(this.project, this.host.time())
    return t.kind !== 'audio' && !t.muted && !t.locked && c.start <= at && end(c) > at
  }
  hit(clientX: number, clientY: number) {
    const screen = this.canvas.getBoundingClientRect()
    const x = clientX - screen.left,
      y = clientY - screen.top
    if (x < 0 || y < 0 || x > screen.width || y > screen.height) return
    return activeVisuals(this.project, this.host.time()).find((c) => {
      const rect = this.bounds(c, screen)
      return x >= rect.left && y >= rect.top && x <= rect.left + rect.width && y <= rect.top + rect.height
    })
  }
  setMode(mode: Mode) {
    const c = this.host.clip()
    if (!c || !this.active(c) || (!c.asset && mode === 'crop'))
      return notify(tr('visibleClip'))
    this.host.preview.pause()
    this.mode = mode
    this.update()
  }
  update() {
    const c = this.host.clip()
    if (c?.id !== this.last) {
      this.mode = 'resize'
      this.last = c?.id ?? ''
    }
    const show = !!c && !this.host.preview.playing && !this.editor && this.active(c)
    this.box.hidden = !show
    $('modes').hidden = !show
    if (!show) return
    $('cropMode').hidden = !c.asset
    $('sizeMode').setAttribute('aria-pressed', String(this.mode === 'resize'))
    $('cropMode').setAttribute('aria-pressed', String(this.mode === 'crop'))
    this.outline(c)
  }
  private outline(c: Clip, drag = false, cropSize?: number[]) {
    const screen = this.canvas.getBoundingClientRect()
    const stage = this.stage.getBoundingClientRect()
    const rect = this.bounds(c, screen)
    // Leave room to double-click even a single character between the handles.
    const padX = c.asset ? 0 : Math.max(4, (30 - rect.width) / 2)
    const padY = c.asset ? 0 : Math.max(4, (26 - rect.height) / 2)
    const left = screen.left - stage.left + rect.left - padX,
      top = screen.top - stage.top + rect.top - padY
    // Keep handles reachable when a fitted layer extends beyond the monitor.
    const x = clamp(left, 7, stage.width - 15),
      y = clamp(top, 7, stage.height - 15)
    const width = clamp(left + rect.width + padX * 2 - x, 8, stage.width - x - 7)
    const height = clamp(top + rect.height + padY * 2 - y, 8, stage.height - y - 7)
    Object.assign(this.box.style, { left: px(x), top: px(y), width: px(width), height: px(height) })
    this.box.dataset.mode = this.mode
    this.box.classList.toggle('cropping', !!cropSize)
    this.box.classList.toggle('title-layer', !c.asset)
    this.box.classList.toggle('compact-x', width < 42)
    this.box.classList.toggle('compact-y', height < 42)
    const label = this.box.querySelector('output')!
    label.hidden = !drag
    if (drag) {
      const [w, h] = dimensions(this.project)
      const size = cropSize ?? [
        Math.round((rect.width * w) / screen.width),
        Math.round((rect.height * h) / screen.height),
      ]
      label.textContent = size.join(' × ')
      label.style.top = y > 32 ? '-29px' : '8px'
    }
  }
  private start(e: PointerEvent) {
    if (document.fullscreenElement || e.button !== 0 || !e.isPrimary || this.cancelDrag) return
    const target = e.target as HTMLElement
    const handle = target.dataset.dir
    if (target !== this.canvas && !handle) return
    const focused = document.activeElement
    if (focused instanceof HTMLElement && focused.matches('input,textarea,select')) focused.blur()
    const c = handle ? this.host.clip() : this.hit(e.clientX, e.clientY)
    if (!c) {
      this.host.select('')
      return
    }
    this.host.preview.pause()
    if (c.id !== this.host.clip()?.id) this.host.select(c.id)
    if (!this.active(c)) return
    e.preventDefault()
    this.drag(e, c, handle ?? 'move')
  }
  private drag(e: PointerEvent, c: Clip, handle: string) {
    const screen = this.canvas.getBoundingClientRect()
    const rect = this.bounds(c, screen)
    const source = this.source(c)
    const fitCanvas = this.mode === 'crop' && this.host.fitCanvas() && !e.altKey
    const cropping = this.mode === 'crop' && source && (handle !== 'move' || fitCanvas)
    const target = e.target as HTMLElement
    let draft: Clip | undefined
    const move = (m: PointerEvent) => {
      if (m.pointerId !== e.pointerId) return
      const dx = m.clientX - e.clientX,
        dy = m.clientY - e.clientY
      if (!draft && Math.hypot(dx, dy) < 2) return
      draft = cropping
        ? cropClip(c, screen, source, handle, dx, dy, fitCanvas)
        : resizeClip(c, screen, rect, handle, dx, dy, m.shiftKey)
      // Keep the source under the pointer until the new canvas is committed.
      if (!fitCanvas || handle === 'move') this.host.preview.showDraft(draft)
      this.outline(draft, true, fitCanvas && source ? cropDimensions(source, draft.crop) : undefined)
    }
    const finish = (commit: boolean) => {
      target.removeEventListener('pointermove', move)
      target.removeEventListener('pointerup', up)
      target.removeEventListener('lostpointercapture', cancel)
      window.removeEventListener('blur', cancel)
      this.cancelDrag = undefined
      if (target.hasPointerCapture(e.pointerId)) target.releasePointerCapture(e.pointerId)
      if (!draft) return
      this.host.preview.showDraft()
      const next = draft
      if (!commit || this.host.clip() !== c) return this.update()
      if (fitCanvas && source) {
        if (next.crop.every((v, i) => v === c.crop[i])) return this.update()
        this.host.edit((p) => cropToCanvas(p, c, source, next.crop))
      } else this.host.edit(() => Object.assign(c, next))
    }
    const cancel = () => finish(false)
    const up = (ev: PointerEvent) => {
      if (ev.pointerId === e.pointerId) finish(true)
    }
    this.cancelDrag = cancel
    target.setPointerCapture(e.pointerId)
    target.addEventListener('pointermove', move)
    target.addEventListener('pointerup', up)
    target.addEventListener('lostpointercapture', cancel)
    window.addEventListener('blur', cancel)
  }
  editText() {
    const c = this.host.clip()
    if (!c || c.asset || this.editor || !this.active(c)) return
    this.host.preview.pause()
    const el = (this.editor = document.createElement('textarea'))
    el.id = 'inlineTitle'
    el.setAttribute('aria-label', tr('editInline'))
    el.title = tr('editInlineHint')
    el.value = c.text
    el.wrap = 'off'
    this.stage.append(el)
    this.host.preview.showDraft({ ...c, text: '' })
    this.update()
    const position = () => {
      const field = $<HTMLTextAreaElement>('caption')
      if (field) field.value = el.value
      const screen = this.canvas.getBoundingClientRect(),
        stage = this.stage.getBoundingClientRect()
      const layout = titleLayout({ ...c, text: el.value }, screen, this.measure)
      const width = Math.min(stage.width - 12, Math.max(92, layout.bounds.width + 26))
      const height = Math.min(stage.height - 12, Math.max(30, layout.lineHeight * layout.lines.length + 14))
      Object.assign(el.style, {
        color: c.color,
        font: layout.font,
        lineHeight: px(layout.lineHeight),
        width: px(width),
        height: px(height),
        left: px(
          clamp(screen.left - stage.left + c.x * screen.width - width / 2, 6, stage.width - width - 6),
        ),
        top: px(
          clamp(screen.top - stage.top + c.y * screen.height - height / 2, 6, stage.height - height - 6),
        ),
        paddingTop: px(Math.max(2, (height - layout.lineHeight * layout.lines.length) / 2 - 1)),
      })
    }
    const watcher = new ResizeObserver(position)
    watcher.observe(this.canvas)
    el.oninput = position
    el.onkeydown = (event) => {
      if (event.isComposing) return
      if (event.key === 'Escape' || (event.key === 'Enter' && !event.shiftKey)) {
        event.preventDefault()
        if (event.key === 'Escape') el.value = c.text
        el.blur()
      }
    }
    el.onblur = () => {
      watcher.disconnect()
      this.editor = undefined
      el.remove()
      this.host.preview.showDraft()
      const field = $<HTMLTextAreaElement>('caption')
      if (field) field.value = el.value
      if (c.text !== el.value && this.host.clip() === c) this.host.edit(() => (c.text = el.value))
      else this.update()
    }
    position()
    el.focus()
    el.select()
  }
}
