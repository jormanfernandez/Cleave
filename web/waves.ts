import { api } from './common'
import type { Clip } from './types'

const HZ = 100
const BLOCK = 60 * HZ
const MAX_SECONDS = 180
const CACHE_LIMIT = 100
// Fixed dBFS scale across all clips. Preserve zero for true silence.
const level = Float32Array.from({ length: 256 }, (_, n) => (n ? 1 + (20 * Math.log10(n / 255)) / 54 : 0))

type Entry = { clip: Clip; node: HTMLElement; audio: boolean }
type Span = { canvas: HTMLCanvasElement; start: number; end: number }
type Request = { id: string; stream: number; block: number }
type Batch = { request: Request; spans: Span[] }
type PeakBlock = { samples: Uint8Array; retryAt?: number }

function thumbnail(node: HTMLElement, id: string) {
  if (node.querySelector('img')) return
  const image = document.createElement('img')
  image.alt = ''
  image.draggable = false
  image.decoding = 'async'
  image.onerror = () => {
    image.hidden = true
  }
  image.src = 'thumb/' + encodeURIComponent(id)
  node.querySelector('.tr-caption')?.prepend(image)
}

function canvasFor(node: HTMLElement, left: number, width: number, height: number) {
  let canvas = node.querySelector('canvas')
  if (!canvas) {
    canvas = document.createElement('canvas')
    canvas.setAttribute('aria-hidden', 'true')
    node.prepend(canvas)
  }
  const ratio = Math.min(2, window.devicePixelRatio)
  const w = Math.min(8192, Math.ceil(width * ratio))
  const h = Math.ceil(height * ratio)
  if (canvas.width === w && canvas.height === h) canvas.getContext('2d')?.clearRect(0, 0, w, h)
  else {
    canvas.width = w
    canvas.height = h
  }
  canvas.style.left = left - 1 + 'px'
  canvas.style.width = width + 'px'
  canvas.style.height = height + 'px'
  return canvas
}

// Span coordinates are source sample indices, independent of timeline position.
function draw(span: Span, block: number, samples: Uint8Array) {
  const { canvas, start, end } = span
  const ctx = canvas.getContext('2d')
  if (!ctx || !samples.length) return
  const offset = block * BLOCK
  const step = (end - start) / canvas.width
  const first = Math.max(0, Math.floor((offset - start) / step))
  const last = Math.min(canvas.width, Math.ceil((offset + samples.length - start) / step))
  ctx.fillStyle = '#73e1c7'
  for (let x = first; x < last; x++) {
    const a = Math.max(0, Math.floor(start + x * step - offset))
    const b = Math.min(samples.length, Math.ceil(start + (x + 1) * step - offset))
    let peak = 0
    for (let i = a; i < b; i++) peak = Math.max(peak, samples[i])
    if (!peak) continue
    const size = Math.ceil(canvas.height * level[peak])
    ctx.fillRect(x, Math.floor((canvas.height - size) / 2), 1, size)
  }
}

export class Waves {
  private entries: Entry[] = []
  private visible = new Set<Entry>()
  private cache = new Map<string, PeakBlock>()
  private pending = new Map<string, Batch>()
  private active = false
  private delay = 0

  reset() {
    clearTimeout(this.delay)
    this.delay = 0
    this.pending.clear()
    this.entries = []
    this.visible.clear()
  }

  register(clip: Clip, node: HTMLElement, audio: boolean) {
    this.entries.push({ clip, node, audio })
  }

  update(scroll: HTMLElement, scale: number, viewport: number, headerBottom: number) {
    clearTimeout(this.delay)
    this.pending.clear()
    const x = scroll.scrollLeft
    const bottom = scroll.getBoundingClientRect().top + scroll.clientHeight
    const visible = new Map<Entry, { left: number; width: number; height: number }>()
    // Read layout before creating or resizing any canvases.
    for (const entry of this.entries) {
      const { clip, node } = entry
      const offset = x - clip.start * scale
      const left = Math.max(0, offset)
      const width = Math.min(clip.duration * scale, offset + viewport) - left
      if (width < 32 || node.classList.contains('tr-drag')) continue
      const bounds = node.getBoundingClientRect()
      if (bounds.top + (entry.audio ? 20 : 0) >= bottom || bounds.bottom - 4 <= headerBottom) continue
      visible.set(entry, { left, width, height: Math.floor(bounds.height) })
    }
    for (const entry of this.visible) {
      if (visible.has(entry)) continue
      entry.node.querySelector('canvas,img')?.remove()
      entry.node.classList.remove('tr-expand')
    }
    this.visible.clear()
    for (const [entry, area] of visible) {
      this.visible.add(entry)
      const { clip, node, audio } = entry
      if (!audio) {
        if (area.width >= 205) thumbnail(node, clip.asset)
        else node.querySelector('img')?.remove()
      } else if (area.width / scale <= MAX_SECONDS && area.height >= 38) {
        this.display(entry, area.left, area.width, area.height, scale)
      } else {
        node.querySelector('canvas')?.remove()
        node.classList.toggle('tr-expand', area.width / scale > MAX_SECONDS)
      }
    }
    this.delay = this.pending.size
      ? window.setTimeout(() => {
          this.delay = 0
          void this.load()
        }, 160)
      : 0
  }

  private display({ node, clip }: Entry, left: number, width: number, height: number, scale: number) {
    node.classList.remove('tr-expand')
    const canvas = canvasFor(node, left, width, height - 25)
    const start = (clip.offset + left / scale) * HZ
    const end = start + (width / scale) * HZ
    const span = { canvas, start, end }
    for (let block = Math.floor(start / BLOCK); block * BLOCK < end - 1e-7; block++) {
      const request = { id: clip.asset, stream: clip.stream, block }
      const key = JSON.stringify(request)
      const cached = this.cache.get(key)
      if (cached && (!cached.retryAt || performance.now() < cached.retryAt)) {
        this.cache.delete(key)
        this.cache.set(key, cached)
        draw(span, block, cached.samples)
      } else {
        let batch = this.pending.get(key)
        if (!batch) {
          batch = { request, spans: [] }
          this.pending.set(key, batch)
        }
        batch.spans.push(span)
      }
    }
  }

  private async load() {
    if (this.active || this.delay || !this.pending.size) return
    this.active = true
    const [key, { request }] = this.pending.entries().next().value!
    let result: PeakBlock
    try {
      const peaks = await api<number[]>('peaks', request)
      result = { samples: Uint8Array.from(peaks.slice(0, BLOCK)) }
    } catch {
      // A later viewport change can retry without a busy loop on a missing file.
      result = { samples: new Uint8Array(), retryAt: performance.now() + 30000 }
    }
    this.cache.delete(key)
    this.cache.set(key, result)
    if (this.cache.size > CACHE_LIMIT) this.cache.delete(this.cache.keys().next().value!)
    // Only the latest viewport may still need this block after an edit or a scroll.
    const batch = this.pending.get(key)
    this.pending.delete(key)
    this.active = false
    if (batch) for (const span of batch.spans) draw(span, request.block, result.samples)
    void this.load()
  }
}
