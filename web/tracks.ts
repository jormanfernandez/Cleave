import { tr } from './i18n.mjs'
import type { Project, Clip, Track, Asset } from './types'
import * as T from './timeline.mjs'
import { Waves } from './waves'

export interface TrackHost {
  pause: () => void
  project: () => Project
  selected: () => string
  time: () => number
  select: (id: string) => void
  seek: (time: number) => void
  edit: (fn: (p: Project) => void, selectId?: string) => void
  action: (key: string) => void
  notify: (message: string) => void
}

type EditMode = 'move' | 'in' | 'out'
type Pointer = Pick<PointerEvent, 'clientX' | 'clientY' | 'altKey'>
type Drag = ReturnType<ReturnType<typeof T.prepareDrag>>
type Drop = {
  placement: T.Placement
  time: number
  track: string
  target: HTMLElement
}

const paths = {
  split: 'M8 6a3 3 0 1 1-6 0 3 3 0 0 1 6 0Zm0 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0ZM7.4 8 21 20M7.4 16 21 4',
  single: 'M4 5h16v3H4V5Zm0 8h5v6H4v-6Zm11 0h5v6h-5v-6Zm-3-3v12',
  join: 'M12 4v16M2 12h7M6 9l3 3-3 3m16-3h-7m3-3-3 3 3 3',
  unlink: 'M7 11 4 14a4 4 0 1 0 6 6l3-3m-2-10 3-3a4 4 0 1 1 6 6l-3 3M4 3l17 18',
  delete: 'M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15m-8 4v7m4-7v7',
  text: 'M4 7V4h16v3m-8-3v16m-4 0h8',
  marker: 'M5 3h14v18l-7-5-7 5Z',
  snap: 'M4 4h5v10a3 3 0 0 0 6 0V4h5v10a8 8 0 0 1-16 0V4Zm0 5h5m6 0h5',
  fit: 'M3 5v14M21 5v14M8 9l-3 3 3 3m8 0 3-3-3-3M5 12h14',
  minus: 'M5 12h14',
  plus: 'M5 12h14m-7-7v14',
  video: 'M3 5h12v14H3zm12 5 6-4v12l-6-4',
  audio: 'M8 17V6l12-3v11M8 17a3 3 0 1 1-3-3h3m12 0a3 3 0 1 1-3-3h3M8 10l12-3',
  locked: 'M5 10h14v11H5Zm3 0V7a4 4 0 0 1 8 0v3m-4 4v3',
  open: 'M5 10h14v11H5Zm3 0V7a4 4 0 0 1 8 0m-4 7v3',
  eye: 'M2 12q10-15 20 0-10 15-20 0ZM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z',
  hidden: 'M3 3l18 18M2 12q2-3 5-5m4-2q6-1 11 7-1 2-3 4m-3 2q-8 3-14-6',
  speaker: 'M3 9h4l5-5v16l-5-5H3ZM16 9q3 3 0 6m3-9q6 6 0 12',
  muted: 'M3 9h4l5-5v16l-5-5H3Zm13 1 5 5m0-5-5 5',
  link: 'M10 13a4 4 0 0 0 6 0l4-4a4 4 0 0 0-6-6l-2 2m2 6a4 4 0 0 0-6 0l-4 4a4 4 0 0 0 6 6l2-2',
  layers: 'M2 7l10-5 10 5-10 5Zm0 5 10 5 10-5M2 17l10 5 10-5',
  caret: 'M7 10l5 5 5-5',
}
type Icon = keyof typeof paths
function icon(name: Icon) {
  return `<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="${paths[name]}"/></svg>`
}

// Only static strings belong in this template. Clip titles and names use textContent.
function tool(name: Icon, title: string, caption = '') {
  return `<button type="button" data-tool="${name}" title="${title}" aria-label="${title}">${icon(name)}${caption ? `<span>${caption}</span>` : ''}</button>`
}
function toolbar() {
  return `<div class="tr-tools" role="toolbar" aria-label="${tr('trackTools')}">
    ${tool('split', tr('splitLinked'), tr('split'))}
    ${tool('single', tr('splitOnlyTip'))}
    ${tool('join', tr('joinTip'), tr('join'))}
    ${tool('unlink', tr('unlinkTip'))}
    ${tool('delete', tr('deleteTip'))}
    <i></i>
    ${tool('text', tr('addText'), tr('text'))}
    ${tool('marker', tr('toggleMarker'), tr('marker'))}
    <div class="tr-push"></div>
    ${tool('snap', tr('snap'))}
    <i></i>
    ${tool('fit', tr('fitAll'))}
    ${tool('minus', tr('zoomOut'))}
    <input class="tr-zoom" title="${tr('zoomTip')}" aria-label="${tr('zoom')}" type="range" min="0" max="1000" value="0">
    ${tool('plus', tr('zoomIn'))}
  </div>`
}

function el(className: string, parent: HTMLElement) {
  const node = document.createElement('div')
  node.className = className
  parent.append(node)
  return node
}

const pad = (n: number) => String(n).padStart(2, '0')
function stamp(sec: number, precision = 0) {
  const ms = Math.round(sec * 10 ** precision) * 10 ** (3 - precision)
  const s = Math.floor(ms / 1000),
    m = Math.floor(s / 60)
  const hours = m >= 60 ? Math.floor(m / 60) + ':' : ''
  const fraction = precision
    ? '.' +
      String(ms % 1000)
        .padStart(3, '0')
        .slice(0, precision)
    : ''
  return hours + pad(m % 60) + ':' + pad(s % 60) + fraction
}

const steps = [0.05, 0.1, 0.2, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 14400]
const DRAG_THRESHOLD = 3

export class Tracks {
  private readonly scroll: HTMLElement
  private readonly space: HTMLElement
  private readonly corner: HTMLElement
  private readonly ruler: HTMLCanvasElement
  private readonly lanes: HTMLElement
  private readonly head: HTMLElement
  private readonly line: HTMLElement
  private slider!: HTMLInputElement
  private readonly guide: HTMLElement
  private readonly clipNodes = new Map<string, HTMLElement>()
  private readonly rows = new Map<string, HTMLElement>()
  private readonly waves = new Waves()
  private projectId = ''
  private duration = 0
  private scale = 1
  private left = 0
  private viewport = 1
  private followFit = true
  private magnet = true
  private lastTime = 0
  private painting = false
  private refreshWaves = false
  private dragging = false
  private dropTarget?: HTMLElement
  private readonly dropPreview = document.createElement('div')
  private cancelDrag?: () => void
  private scrollX = 0

  constructor(
    private root: HTMLElement,
    private host: TrackHost,
  ) {
    root.classList.add('tracks')
    this.scroll = el('tr-scroll', root)
    this.space = el('tr-space', this.scroll)
    const header = el('tr-header', this.space)
    this.corner = el('tr-corner', header)
    this.ruler = document.createElement('canvas')
    this.ruler.className = 'tr-ruler'
    header.append(this.ruler)
    this.head = el('tr-head', header)
    this.lanes = el('tr-lanes', this.space)
    this.line = el('tr-line', this.space)
    this.guide = el('tr-guide', this.space)
    this.guide.hidden = true
    this.localize()
    this.bind()
    this.render()
  }

  localize() {
    this.root.style.setProperty('--wave-hint', JSON.stringify(tr('waveHint')))
    this.root.querySelector('.tr-tools')?.remove()
    this.root.insertAdjacentHTML('afterbegin', toolbar())
    this.slider = this.root.querySelector('.tr-zoom')!
    this.ruler.title = tr('scrub')
    this.corner.innerHTML = `${icon('layers')}<span>${tr('addTrack')}</span>${icon('caret')}
      <select title="${tr('addTrack')}" aria-label="${tr('addTrack')}">
        <option value="" disabled selected>${tr('addTrack')}</option>
        <option value="add-video">Video</option><option value="add-audio">Audio</option>
        <option value="add-text">${tr('text')}</option>
        <option value="clear">${tr('clearTracks')}</option>
      </select>
      <div class="tr-drop" data-placement="new">${icon('plus')} ${tr('newTrack')}</div>`
    this.root.querySelector('.tr-tools')!.addEventListener('click', (e) => {
      const button = (e.target as Element).closest<HTMLButtonElement>('[data-tool]')
      if (button?.dataset.tool) this.tool(button.dataset.tool)
    })
    this.corner.querySelector('select')!.onchange = (e) => {
      const select = e.target as HTMLSelectElement
      const key = select.value
      select.value = ''
      if (key === 'clear')
        this.host.edit((p) => {
          if (!T.clearEmptyTracks(p))
            throw Error(tr('keepTracks'))
        })
      else if (key) this.host.action(key)
    }
    this.slider.oninput = () =>
      this.zoom(this.minScale() * (this.maxScale() / this.minScale()) ** (+this.slider.value / 1000))
  }

  private bind() {
    this.scroll.onwheel = (e) => {
      if (!e.ctrlKey) return
      e.preventDefault()
      const x = T.clamp(this.x(e) - this.scroll.scrollLeft, 0, this.viewport)
      this.zoom(this.scale * (e.deltaY < 0 ? 1.25 : 0.8), x)
    }
    this.scroll.onscroll = () => this.requestPaint()
    this.scroll.onpointerdown = (e) => this.pointer(e)
    this.scroll.ondblclick = (e) => {
      const node = (e.target as Element).closest<HTMLElement>('.tr-clip')
      if (!node) return
      this.seek(this.x(e))
      if (!node.closest('.tr-text')) return
      const c = this.host.project().clips.find((c) => c.id === node.dataset.clip)
      if (!c) return
      this.host.select(c.id)
      if (this.host.time() < c.start || this.host.time() >= T.end(c)) this.host.seek(c.start)
      this.host.action('edit-text')
    }
    new ResizeObserver(() => this.layout()).observe(this.scroll)
  }

  private tool(key: string) {
    if (key === 'snap') {
      this.magnet = !this.magnet
      this.toolState()
    } else if (key === 'fit') {
      this.followFit = true
      this.scroll.scrollLeft = 0
      this.layout()
    } else if (key === 'plus' || key === 'minus') {
      this.zoom(this.scale * (key === 'plus' ? 1.5 : 1 / 1.5))
    } else this.host.action(key)
  }

  private toolState() {
    const selected = this.host.selected()
    this.root.querySelectorAll<HTMLButtonElement>('[data-tool]').forEach((button) => {
      const key = button.dataset.tool!
      if (['split', 'single', 'join', 'delete', 'unlink'].includes(key)) button.disabled = !selected
      if (key === 'snap') button.setAttribute('aria-pressed', String(this.magnet))
      if (key === 'fit') button.setAttribute('aria-pressed', String(this.followFit))
    })
  }

  render() {
    this.cancelDrag?.()
    const p = this.host.project()
    if (this.projectId !== p.id) {
      this.projectId = p.id
      this.followFit = true
      this.scroll.scrollTop = this.scroll.scrollLeft = 0
    }
    this.duration = T.length(p)
    this.space.style.setProperty('--tr-rows', String(Math.max(1, p.tracks.length)))
    this.clipNodes.clear()
    this.rows.clear()
    this.waves.reset()
    this.lanes.replaceChildren()
    for (const t of p.tracks) this.row(t)
    const names = new Map(p.assets.map((a) => [a.id, a.name]))
    for (const c of p.clips) this.clip(c, names.get(c.asset))
    if (!p.clips.length) {
      const lane = this.lanes.querySelector<HTMLElement>('.tr-video .tr-lane')
      if (lane) el('tr-empty', lane).textContent = tr('dropVideo')
    }
    this.highlight()
    this.layout()
  }

  private row(t: Track) {
    const row = el('tr-row tr-' + t.kind, this.lanes)
    row.classList.toggle('tr-muted', t.muted)
    row.classList.toggle('tr-locked', t.locked)
    row.dataset.track = t.id
    const header = el('tr-label', row)
    const audio = t.kind === 'audio'
    header.innerHTML = `${icon(t.kind)}<span class="tr-name"></span>
      ${
        audio
          ? tool(t.muted ? 'muted' : 'speaker', t.muted ? tr('unmute') : tr('mute'))
          : tool(t.muted ? 'hidden' : 'eye', t.muted ? tr('showTrack') : tr('hideTrack'))
      }
      ${tool(t.locked ? 'locked' : 'open', t.locked ? tr('unlock') : tr('lock'))}`
    const name = header.querySelector<HTMLElement>('.tr-name')!
    name.textContent = T.trackName(t)
    name.title = T.trackName(t) + tr('rename')
    name.ondblclick = () => this.rename(name, t)
    const [visible, lock] = header.querySelectorAll('button')
    visible.onclick = () =>
      this.host.edit(() => {
        t.muted = !t.muted
      })
    lock.onclick = () =>
      this.host.edit(() => {
        t.locked = !t.locked
      })
    if (audio) this.fader(header, t)
    if (t.kind !== 'text' && !t.locked) {
      const zones = el('tr-drops', header)
      zones.innerHTML = `<div class="tr-drop" data-placement="start">${tr('start')}</div>
        <div class="tr-drop" data-placement="end">${tr('end')}</div>`
    }
    const lane = el('tr-lane', row)
    this.rows.set(t.id, lane)
  }

  private rename(node: HTMLElement, t: Track) {
    if (t.locked || node.childElementCount) return
    const input = document.createElement('input')
    input.type = 'text'
    input.value = T.trackName(t)
    input.maxLength = 64
    input.setAttribute('aria-label', tr('trackName'))
    node.replaceChildren(input)
    input.focus()
    input.select()
    input.onkeydown = (e) => {
      e.stopPropagation()
      if (e.key === 'Escape') input.value = T.trackName(t)
      if (e.key === 'Enter' || e.key === 'Escape') input.blur()
    }
    input.onblur = () => {
      const next = input.value.trim()
      node.textContent = T.trackName(t)
      if (next && next !== T.trackName(t))
        this.host.edit(() => {
          t.name = next
          delete t.autoName
        })
    }
  }

  private fader(header: HTMLElement, t: Track) {
    const strip = el('tr-gain', header)
    strip.innerHTML = '<input type="range" min="0" max="200"><output></output>'
    const input = strip.querySelector('input')!
    const output = strip.querySelector('output')!
    input.value = String(Math.round(t.gain * 100))
    input.disabled = t.locked
    input.setAttribute('aria-label', tr('volume') + T.trackName(t))
    const paint = () => {
      output.textContent = input.value + '%'
      input.title = tr('volume') + T.trackName(t) + ' · ' + input.value + '%'
      input.setAttribute('aria-valuetext', input.value + '%')
    }
    paint()
    input.oninput = paint
    input.onchange = () =>
      this.host.edit(() => {
        t.gain = +input.value / 100
      })
  }

  private clip(c: Clip, name?: string) {
    const lane = this.rows.get(c.track)
    if (!lane) return
    const node = el('tr-clip', lane)
    node.dataset.clip = c.id
    node.tabIndex = 0
    node.setAttribute('role', 'button')
    const label = name || c.text || tr('text')
    node.title = `${label} · ${stamp(c.start, 3)} – ${stamp(T.end(c), 3)}`
    node.innerHTML = `<div class="tr-caption">${c.group ? icon('link') : ''}<b></b><small></small></div>
      <i data-handle="in" title="${tr('trimIn')}"></i><i data-handle="out" title="${tr('trimOut')}"></i>`
    node.querySelector('b')!.textContent = label
    node.querySelector('small')!.textContent = stamp(c.duration, c.duration < 10 ? 2 : 0)
    for (const edge of ['transitionIn', 'transitionOut'] as const) {
      const effect = c[edge]
      if (!effect) continue
      const mark = el('tr-transition ' + edge, node)
      mark.style.width = 100 * effect.seconds / c.duration + '%'
      node.title += '\n' + tr(edge) + ' · ' + tr(effect.kind) + ' · ' + Number(effect.seconds.toFixed(3)) + ' s'
    }
    if (c.asset) this.waves.register(c, node, !!lane.closest('.tr-audio'))
    node.onkeydown = (e) => {
      if (e.key === 'Enter') {
        this.host.select(c.id)
        this.host.seek(c.start)
      }
    }
    this.clipNodes.set(c.id, node)
  }

  syncSelection() {
    this.highlight()
    this.toolState()
  }

  private highlight() {
    const p = this.host.project()
    const current = p.clips.find((c) => c.id === this.host.selected())
    for (const c of p.clips) {
      const node = this.clipNodes.get(c.id)
      node?.classList.toggle('tr-selected', c === current)
      node?.classList.toggle('tr-related', c !== current && !!c.group && c.group === current?.group)
    }
  }

  private minScale() {
    return Math.min(1, (this.viewport - 18) / Math.max(30, this.duration))
  }

  private maxScale() {
    // Stay below Chromium's layout width ceiling, including room to drag past the edit.
    return Math.min(1600, 25_000_000 / Math.max(1, this.duration))
  }

  private zoom(scale: number, x?: number) {
    if (this.dragging) return
    const scroll = this.scroll.scrollLeft
    const cursor = this.host.time() * this.scale - scroll
    const pivot = x ?? (cursor >= 0 && cursor <= this.viewport ? cursor : this.viewport / 2)
    const time = (scroll + pivot) / this.scale
    this.followFit = false
    this.scale = T.clamp(scale, this.minScale(), this.maxScale())
    this.layout()
    this.scroll.scrollLeft = time * this.scale - pivot
    this.requestPaint()
  }

  private layout() {
    this.left = this.corner.offsetWidth
    this.viewport = Math.max(64, this.scroll.clientWidth - this.left)
    if (this.followFit) this.scale = (this.viewport - 18) / Math.max(this.duration || 30, 4)
    this.scale = T.clamp(this.scale, this.minScale(), this.maxScale())
    this.slider.value = String(
      (1000 * Math.log(this.scale / this.minScale())) / Math.log(this.maxScale() / this.minScale()),
    )
    this.toolState()
    const width = this.duration * this.scale + (this.followFit ? 14 : this.viewport / 3)
    this.space.style.width = Math.ceil(this.left + Math.max(this.viewport, width)) + 'px'
    this.ruler.style.width = this.viewport + 'px'
    const step = steps.find((n) => n * this.scale >= 80) ?? steps.at(-1)!
    this.space.style.setProperty('--tr-tick', step * this.scale + 'px')
    for (const c of this.host.project().clips) {
      const node = this.clipNodes.get(c.id)
      if (node) this.place(node, c.start, c.duration)
    }
    this.lastTime = this.host.time()
    this.tick(this.lastTime)
    this.requestPaint()
  }

  private place(node: HTMLElement, start: number, duration: number) {
    const w = this.scale * duration
    node.style.left = start * this.scale + 'px'
    node.style.width = Math.max(3, w - 1) + 'px'
    node.classList.toggle('tr-tiny', w < 24)
    node.classList.toggle('tr-small', w < 140)
  }

  tick(time: number) {
    const x = time * this.scale
    const transform = `translateX(${Math.round(this.left + x)}px)`
    this.head.style.transform = this.line.style.transform = transform
    if (!this.dragging && time !== this.lastTime) {
      const old = this.lastTime * this.scale
      const edge = this.scroll.scrollLeft + this.viewport
      const jump = Math.abs(time - this.lastTime) >= 1
      if (x >= edge - 3 && (old < edge - 3 || jump)) this.scroll.scrollLeft = x - this.viewport * 0.15
      if (x < this.scroll.scrollLeft && (old >= this.scroll.scrollLeft || jump))
        this.scroll.scrollLeft = x - this.viewport * 0.85
    }
    this.lastTime = time
  }

  refreshMarkers() {
    this.requestPaint(false)
  }

  private requestPaint(waves = true) {
    this.refreshWaves ||= waves
    if (this.painting) return
    this.painting = true
    requestAnimationFrame(() => {
      this.painting = false
      this.paintRuler()
    })
  }

  private paintRuler() {
    const width = this.viewport,
      height = this.ruler.clientHeight
    if (!height) return
    const ratio = window.devicePixelRatio
    if (this.ruler.width !== Math.round(ratio * width)) this.ruler.width = Math.round(ratio * width)
    if (this.ruler.height !== Math.round(ratio * height)) this.ruler.height = Math.round(ratio * height)
    const ctx = this.ruler.getContext('2d')!
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0)
    ctx.clearRect(0, 0, width, height)
    const step = steps.find((n) => n * this.scale >= 80) ?? steps.at(-1)!
    const precision = step >= 1 ? 0 : step >= 0.1 ? 1 : 2
    this.scrollX = this.scroll.scrollLeft
    const tick = (step * this.scale) / 5
    ctx.font = '11px "Segoe UI", sans-serif'
    for (let n = Math.floor(this.scrollX / tick); n * tick < this.scrollX + width; n++) {
      const x = Math.round(n * tick - this.scrollX)
      if (n % 5 === 0 && x >= -4) {
        const label = stamp((n * step) / 5, precision)
        ctx.fillStyle = '#c2b7a8'
        if (x + 6 + ctx.measureText(label).width <= width) ctx.fillText(label, x + 6, 13)
      }
      ctx.fillStyle = n % 5 === 0 ? '#8a7c6c' : '#554c41'
      ctx.fillRect(x, height - (n % 5 === 0 ? 10 : 5), 1, 10)
    }
    ctx.fillStyle = '#ffcb78'
    for (const t of this.host.project().markers) {
      const x = Math.round(t * this.scale - this.scrollX)
      if (x < -5 || x > width + 5) continue
      ctx.beginPath()
      ctx.moveTo(x - 5, height - 13)
      ctx.lineTo(x + 5, height - 13)
      ctx.lineTo(x + 5, height - 5)
      ctx.lineTo(x, height)
      ctx.lineTo(x - 5, height - 5)
      ctx.fill()
    }
    if (this.refreshWaves) {
      this.refreshWaves = false
      this.waves.update(this.scroll, this.scale, this.viewport, this.ruler.getBoundingClientRect().bottom)
    }
  }

  private x(e: Pick<MouseEvent, 'clientX'>) {
    return e.clientX - this.scroll.getBoundingClientRect().left - this.left + this.scroll.scrollLeft
  }

  contextTime(clientX: number) {
    return T.frame(this.host.project(), this.x({ clientX }) / this.scale)
  }

  private seek(x: number) {
    const p = this.host.project()
    const time = x / this.scale
    const marker = p.markers.find((t) => Math.abs(t - time) * this.scale < 6)
    const next = T.clamp(marker ?? T.frame(p, time), 0, this.duration)
    if (next !== this.host.time()) this.host.seek(next)
  }

  private pointer(e: PointerEvent) {
    if (e.button !== 0 || !e.isPrimary || this.dragging) return
    const target = e.target as HTMLElement
    if (target.closest('.tr-corner,.tr-label')) return
    const node = target.closest<HTMLElement>('.tr-clip')
    // A prevented pointer-down would otherwise skip pending inspector changes.
    const focused = document.activeElement
    if (focused instanceof HTMLElement && focused.matches('input,textarea,select')) focused.blur()
    const p = this.host.project()
    const c = node && p.clips.find((v) => v.id === node.dataset.clip)
    e.preventDefault()
    if (c) {
      this.host.select(c.id)
      if (T.track(p, c).locked) return
      const mode = (target.dataset.handle || 'move') as EditMode
      try {
        this.drag(e, p, c, mode)
      } catch (error) {
        this.host.notify((error as Error).message)
      }
    } else {
      if (target !== this.ruler) this.host.select('')
      this.seek(this.x(e))
      this.gesture(
        e,
        (point) => this.seek(this.x(point)),
        () => {},
        'seek',
      )
    }
  }

  private gesture(
    start: PointerEvent,
    move: (point: Pointer) => void,
    finish: (ok: boolean) => void,
    mode: 'seek' | 'clip' | 'asset',
  ) {
    this.dragging = true
    let last: Pointer = start
    let pending = 0
    const update = () => {
      pending = 0
      const x = this.x(last) - this.scroll.scrollLeft
      const asset = mode === 'asset'
      if (asset) {
        const r = this.scroll.getBoundingClientRect()
        if (last.clientY < r.top || last.clientY > r.bottom || x < 0 || x > this.viewport) {
          move(last)
          return
        }
        const y = last.clientY - this.ruler.getBoundingClientRect().bottom
        const bottom = r.bottom - last.clientY
        const before = this.scroll.scrollTop
        if (y >= 0 && y < 12) this.scroll.scrollTop -= 6
        else if (bottom < 12) this.scroll.scrollTop += 6
        if (this.scroll.scrollTop !== before) pending = requestAnimationFrame(update)
      }
      const dx = x < 12 ? x - 12 : x > this.viewport - 12 ? x - this.viewport + 12 : 0
      if (dx) {
        const offset = this.scroll.scrollLeft + T.clamp(dx * 0.3, -24, 24)
        if (mode !== 'seek' && offset + this.scroll.clientWidth > this.space.clientWidth) {
          this.space.style.width = Math.ceil(offset + this.scroll.clientWidth + 40) + 'px'
        }
        const before = this.scroll.scrollLeft
        this.scroll.scrollLeft = offset
        if (!pending && before !== this.scroll.scrollLeft) pending = requestAnimationFrame(update)
      }
      move(last)
    }
    const onMove = (e: PointerEvent) => {
      if (e.pointerId !== start.pointerId) return
      last = e
      if (!pending) pending = requestAnimationFrame(update)
    }
    const onUp = (e: PointerEvent) => {
      if (e.pointerId !== start.pointerId) return
      if (e.type === 'pointerup') move(e)
      stop(e.type === 'pointerup')
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault()
        stop(false)
      }
    }
    const cancel = () => stop(false)
    const capture = mode === 'asset' ? start.currentTarget as HTMLElement : undefined
    const stop = (ok: boolean) => {
      this.dragging = false
      this.cancelDrag = undefined
      cancelAnimationFrame(pending)
      window.removeEventListener('pointermove', onMove)
      window.removeEventListener('pointerup', onUp)
      window.removeEventListener('pointercancel', onUp)
      window.removeEventListener('keydown', onKey, true)
      window.removeEventListener('blur', cancel)
      capture?.removeEventListener('lostpointercapture', onUp)
      this.guide.hidden = true
      finish(ok)
    }
    if (mode !== 'seek') this.cancelDrag = cancel
    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', onUp)
    window.addEventListener('pointercancel', onUp)
    window.addEventListener('keydown', onKey, true)
    window.addEventListener('blur', cancel)
    capture?.addEventListener('lostpointercapture', onUp)
  }

  private drag(e: PointerEvent, p: Project, c: Clip, mode: EditMode) {
    const preview = T.prepareDrag(p, c, mode, this.host.time())
    const origin = mode === 'out' ? T.end(c) : c.start
    const from = this.x(e)
    const group = T.linked(p, c)
    let plan: Drag | undefined
    const move = (point: Pointer) => {
      if (!plan && Math.hypot(point.clientX - e.clientX, point.clientY - e.clientY) < DRAG_THRESHOLD) return
      const nearest = this.rowAt(point.clientY)
      const time = origin + (this.x(point) - from) / this.scale
      const radius = this.magnet && !point.altKey ? 8 / this.scale : 0
      plan = preview(time, radius, nearest?.dataset.track)
      this.ghost(group, c, mode, plan)
      this.showGuide(origin + plan.delta, !!plan.error)
    }
    const finish = (ok: boolean) => {
      if (!plan) return
      const { error, target, delta } = plan
      for (const clip of group) {
        const node = this.clipNodes.get(clip.id)
        if (!node) continue
        node.classList.remove('tr-drag', 'tr-conflict')
        node.style.transform = ''
        this.place(node, clip.start, clip.duration)
      }
      if (!ok || error || this.host.project() !== p || (Math.abs(delta) < 1e-7 && target === c.track)) {
        if (ok && error) this.host.notify(error)
        this.layout()
        return
      }
      this.host.edit((current) => {
        T.changeTime(current, c, delta, mode)
        c.track = target
      }, c.id)
    }
    this.gesture(e, move, finish, 'clip')
  }

  private rowAt(y: number) {
    const rows = this.lanes.children
    for (const row of rows) {
      const bounds = row.getBoundingClientRect()
      if (y >= bounds.top && y < bounds.bottom) return row as HTMLElement
    }
  }

  private ghost(group: Clip[], selected: Clip, mode: EditMode, plan: Drag) {
    const from = this.rows.get(selected.track)!
    const to = this.rows.get(plan.target)!
    const offset = to.getBoundingClientRect().top - from.getBoundingClientRect().top
    for (const clip of group) {
      const node = this.clipNodes.get(clip.id)!
      node.classList.add('tr-drag')
      node.classList.toggle('tr-conflict', !!plan.error)
      if (clip === selected) node.style.transform = `translateY(${offset}px)`
      const start = clip.start + (mode === 'out' ? 0 : plan.delta)
      const duration = clip.duration + (mode === 'move' ? 0 : mode === 'out' ? plan.delta : -plan.delta)
      this.place(node, start, duration)
    }
  }

  private showGuide(t: number, conflict: boolean) {
    this.guide.hidden = false
    this.guide.classList.toggle('tr-conflict', conflict)
    this.guide.style.left = this.left + t * this.scale + 'px'
    this.guide.classList.toggle('tr-flip', t * this.scale - this.scroll.scrollLeft > this.viewport - 95)
    this.guide.dataset.time = stamp(t, 3)
  }

  dragFromLibrary(start: PointerEvent, asset: Asset) {
    if (!start.isPrimary || start.button !== 0 || this.dragging || (start.target as Element).closest('button')) return
    const card = start.currentTarget as HTMLElement
    const project = this.host.project()
    let tip: HTMLElement | undefined
    let drop: Drop | undefined
    let blocked = false
    const move = (point: Pointer) => {
      if (!tip) {
        if (Math.hypot(point.clientX - start.clientX, point.clientY - start.clientY) < DRAG_THRESHOLD) return
        this.host.pause()
        this.root.dataset.dragKind = asset.kind === 'audio' ? 'audio' : 'video'
        card.classList.add('asset-dragging')
        tip = el('asset-tip', document.body)
      }
      const node = document.elementFromPoint(point.clientX, point.clientY)
      drop = node && this.scroll.contains(node) ? this.destination(node, point, asset) : undefined
      blocked = !!drop && this.occupied(drop, asset)
      this.indicateDrop(drop, asset, blocked)
      const instruction = node?.closest('.tr-row') ? tr('blocked') : tr('dragTrack')
      tip.textContent = !drop ? instruction : blocked ? tr('occupiedHint') :
        drop.placement === 'new' ? tr('newTrack') + ' · ' + stamp(drop.time, 3) :
        drop.placement === 'time' ? tr('dropInsert') : asset.name
      tip.classList.toggle('invalid', blocked || (!drop && !!node?.closest('.tr-row')))
      tip.style.left = Math.max(6, Math.min(innerWidth - 296, point.clientX + 14)) + 'px'
      tip.style.top = Math.max(6, point.clientY - 43) + 'px'
    }
    const finish = (ok: boolean) => {
      if (card.hasPointerCapture(start.pointerId)) card.releasePointerCapture(start.pointerId)
      if (!tip) return
      tip.remove()
      card.classList.remove('asset-dragging')
      delete this.root.dataset.dragKind
      this.clearDrop()
      if (ok && drop && !blocked && project === this.host.project()) {
        this.host.action(`drop:${asset.id}:${drop.placement}:${drop.time}:${drop.track}`)
      } else this.layout()
    }
    card.setPointerCapture(start.pointerId)
    this.gesture(start, move, finish, 'asset')
  }

  private occupied(drop: Drop, asset: Asset) {
    if (drop.placement !== 'time') return false
    const end = drop.time + T.initialDuration(asset)
    let overlaps = false
    for (const c of this.host.project().clips) {
      if (c.track !== drop.track) continue
      if (Math.abs(c.start - drop.time) <= 1e-5 || Math.abs(T.end(c) - drop.time) <= 1e-5) return false
      if (c.start < end - 1e-5 && T.end(c) > drop.time + 1e-5) overlaps = true
    }
    return overlaps
  }

  private indicateDrop(drop: Drop | undefined, asset: Asset, blocked: boolean) {
    if (this.dropTarget !== drop?.target) this.clearDrop()
    if (!drop) return
    this.dropTarget = drop.target
    drop.target.classList.toggle('tr-target', !blocked)
    this.showGuide(drop.time, blocked)
    const lane = this.rows.get(drop.track)
    if (!lane) return
    const box = this.dropPreview
    if (box.parentElement !== lane) {
      box.className = 'tr-drop-preview'
      box.textContent = asset.name
      lane.append(box)
    }
    const left = Math.round(drop.time * this.scale)
    box.classList.toggle('tr-conflict', blocked)
    box.style.left = left + 'px'
    box.style.width = Math.max(4, Math.round(T.initialDuration(asset) * this.scale)) + 'px'
    box.style.maxWidth = `max(0px, 100% - ${left}px)`
  }

  private clearDrop() {
    this.dropTarget?.classList.remove('tr-target')
    this.dropTarget = undefined
    this.dropPreview.remove()
    this.guide.hidden = true
  }

  private destination(node: Element, e: Pointer, asset: Asset): Drop | undefined {
    const zone = node.closest<HTMLElement>('[data-placement]')
    if (node === this.ruler || node.closest('.tr-corner') || node === this.space) {
      const time = node.closest('.tr-corner') ? 0 : this.dropTime(e)
      return { target: this.corner.querySelector('.tr-drop')!, placement: 'new', track: '', time }
    }
    const row = node.closest<HTMLElement>('.tr-row')
    const kind = asset.kind === 'audio' ? 'audio' : 'video'
    if (!row?.classList.contains('tr-' + kind) || row.classList.contains('tr-locked')) return
    const track = row.dataset.track!
    const placement = zone?.dataset.placement
    if (zone && (placement === 'start' || placement === 'end')) {
      const time = placement === 'start' ? 0 : T.trackEnd(this.host.project(), track)
      return { target: zone, placement, track, time }
    }
    if (!node.closest('.tr-lane')) return
    const time = this.dropTime(e, track)
    return { target: row, placement: 'time', track, time }
  }

  private dropTime(e: Pointer, track?: string) {
    const p = this.host.project()
    const time = Math.max(0, this.x(e) / this.scale)
    let best = T.frame(p, time)
    if (!this.magnet || e.altKey) return best
    const edgeRadius = 12 / this.scale
    let distance = edgeRadius
    const consider = (point: number) => {
      const d = Math.abs(time - point)
      if (d < distance) {
        best = point
        distance = d
      }
    }
    for (const clip of p.clips) {
      if (clip.track !== track) continue
      consider(clip.start)
      consider(T.end(clip))
    }
    if (distance < edgeRadius) return best
    distance = 8 / this.scale
    consider(0)
    consider(this.host.time())
    p.markers.forEach(consider)
    for (const clip of p.clips) {
      consider(clip.start)
      consider(T.end(clip))
    }
    return best
  }
}
