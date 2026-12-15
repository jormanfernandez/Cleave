import type { Asset, Clip, Project, Track } from './types'
import { clamp, end, fps, length } from './timeline.mjs'
import { pictureRect, titleLayout } from './geometry'

export interface PreviewHost {
  project: () => Project
  time: () => number
  tick: (seconds: number) => void
  state: (playing: boolean) => void
  notify: (message: string) => void
  url: (asset: Asset, stream?: number) => string
  proxy: (asset: Asset) => Promise<string>
}

type Context = CanvasRenderingContext2D
type Picture = HTMLImageElement | HTMLVideoElement

const looks: Record<string, string> = {
  mono: 'grayscale(100%)',
  warm: 'sepia(22%) saturate(120%)',
  cool: 'saturate(110%) hue-rotate(10deg)',
  vivid: 'saturate(135%) contrast(108%)',
}

function drawPicture(ctx: Context, clip: Clip, image: Picture) {
  const w = image instanceof HTMLVideoElement ? image.videoWidth : image.naturalWidth
  const h = image instanceof HTMLVideoElement ? image.videoHeight : image.naturalHeight
  if (!w || !h) return

  const { width, height } = ctx.canvas
  const [left, top, right, bottom] = clip.crop
  const sw = w * (1 - left - right)
  const sh = h * (1 - top - bottom)
  if (sw <= 0 || sh <= 0) return
  const { left: x, top: y, width: dw, height: dh } = pictureRect(clip, { width: w, height: h }, ctx.canvas)
  const blur = (clip.blur * Math.min(width, height)) / 1080
  const look = looks[clip.filter] || ''
  ctx.filter = blur ? (look ? look + ' ' : '') + 'blur(' + blur + 'px)' : look || 'none'
  ctx.drawImage(image, w * left, h * top, sw, sh, x, y, dw, dh)
  ctx.filter = 'none'
}

function drawTitle(ctx: Context, clip: Clip, view: { width: number; height: number } = ctx.canvas) {
  if (!clip.text) return
  const { bounds, size, lines, lineHeight, padY } = titleLayout(clip, view, ctx)
  const x = clip.x * view.width
  const top = bounds.top + padY
  ctx.textAlign = 'center'
  ctx.textBaseline = 'middle'
  if (clip.box) {
    ctx.fillStyle = 'rgba(0,0,0,0.70)'
    ctx.beginPath()
    ctx.roundRect(bounds.left, bounds.top, bounds.width, bounds.height, size * 0.16)
    ctx.fill()
  }
  ctx.fillStyle = clip.color
  lines.forEach((line, i) => ctx.fillText(line, x, top + (i + 0.5) * lineHeight))
}

export async function titlePng(clip: Clip, width: number, height: number) {
  const canvas = document.createElement('canvas')
  const ctx = canvas.getContext('2d')!
  const view = { width, height }
  const { bounds, size } = titleLayout(clip, view, ctx)
  // Rasterize only the title at output scale. Keep the same chroma grid as the full frame.
  const pad = Math.ceil(size * 0.6) + 4
  const left = 2 * Math.floor(Math.max(0, bounds.left - pad) / 2)
  const top = 2 * Math.floor(Math.max(0, bounds.top - pad) / 2)
  canvas.width = 2 * Math.ceil(Math.min(width, bounds.left + bounds.width + pad) / 2) - left
  canvas.height = 2 * Math.ceil(Math.min(height, bounds.top + bounds.height + pad) / 2) - top
  const region = [left, top, canvas.width, canvas.height]
  ctx.translate(-left, -top)
  drawTitle(ctx, clip, view)
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/png'))
  canvas.width = canvas.height = 0
  if (!blob) throw Error('No se pudo preparar el título para la exportación')
  const png = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result).split(',')[1])
    reader.onerror = () => reject(reader.error)
    reader.readAsDataURL(blob)
  })
  return { png, region }
}

// One decoder per active source and timeline position. A picture can carry
// its synchronized audio even after independent cuts on the sound track.
class Player {
  readonly picture?: Picture
  private readonly media?: HTMLMediaElement
  private source?: MediaElementAudioSourceNode
  private level?: GainNode
  private disposed = false
  private failed = false
  private requested = NaN
  private volume = 0
  private offset = NaN
  private discontinuity = true

  constructor(
    kind: Asset['kind'],
    url: string | Promise<string>,
    redraw: () => void,
    failure: (message?: string) => void,
  ) {
    const fail = (message?: string) => {
      if (this.disposed || this.failed) return
      this.failed = true
      this.pause()
      failure(message)
      redraw()
    }
    if (kind === 'image') {
      const image = (this.picture = new Image())
      image.onload = redraw
      image.onerror = () => fail()
    } else {
      const media = (this.media = kind === 'video' ? document.createElement('video') : new Audio())
      media.preload = 'auto'
      media.muted = true
      if (media instanceof HTMLVideoElement) {
        this.picture = media
        media.playsInline = true
      }
      media.onloadedmetadata = () => {
        if (media instanceof HTMLVideoElement && !media.videoWidth) fail()
        else redraw()
      }
      media.onloadeddata = media.oncanplay = media.onseeked = media.onended = redraw
      media.onerror = () => fail()
    }
    const element = (this.media ?? this.picture)!
    if (typeof url === 'string') element.src = url
    else
      url.then(
        (src) => {
          if (!this.disposed) element.src = src
        },
        (error) => fail(String(error)),
      )
  }

  align(offset: number) {
    if (Math.abs(offset - this.offset) < 0.0001) return
    this.offset = offset
    this.discontinuity = true
    this.requested = NaN
  }

  time() {
    const m = this.media
    if (m && !this.failed && !m.paused && !m.ended && !m.seeking) return m.currentTime - this.offset
  }

  // Coalesce pointer moves while a decoder is already seeking to a keyframe.
  ready(time: number, precise: boolean) {
    if (this.failed) return true
    const m = this.media
    if (!m) return (this.picture as HTMLImageElement).naturalWidth > 0
    if (!m.readyState || m.seeking) return false
    const duration = Number.isFinite(m.duration) ? m.duration : Infinity
    const target = clamp(time + this.offset, 0, Math.max(0, duration - 0.001))
    const drift = Math.abs(m.currentTime - target)
    const tolerance = precise || this.discontinuity ? 0.0005 : 0.08
    if (drift > tolerance && this.requested !== target) {
      this.requested = target
      if (m.playbackRate !== 1) m.playbackRate = 1
      m.currentTime = target
      return false
    }
    if (m.playbackRate !== 1 && (precise || this.discontinuity)) m.playbackRate = 1
    else if (!m.paused && !m.ended) this.synchronize(m, target - m.currentTime)
    this.discontinuity = false
    return m.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA || m.ended
  }

  // A second decoder may start a few milliseconds late after a cut. Catch
  // up gradually rather than interrupt audio with repeated small seeks.
  private synchronize(media: HTMLMediaElement, delta: number) {
    const tolerance = this.volume ? 0.022 : 0.011
    const correction = this.volume ? 0.015 : 0.04
    if (Math.abs(delta) < 0.004 || (media.playbackRate - 1) * delta < 0) {
      if (media.playbackRate !== 1) media.playbackRate = 1
    } else if (Math.abs(delta) > tolerance && media.playbackRate === 1) {
      media.playbackRate = 1 + Math.sign(delta) * correction
    }
  }

  gain(value: number, context?: AudioContext) {
    const m = this.media
    if (!m || this.failed) return
    if (value > 0 && context && !this.level) {
      this.source = context.createMediaElementSource(m)
      this.level = context.createGain()
      this.level.channelCountMode = 'explicit'
      this.level.channelCount = 2
      this.level.gain.value = value
      this.source.connect(this.level).connect(context.destination)
    }
    if (this.level && this.volume !== value) {
      this.level.gain.setTargetAtTime(value, this.level.context.currentTime, 0.005)
    }
    this.volume = value
    m.muted = !value
    m.preservesPitch = !!value
    m.volume = this.level ? 1 : Math.min(1, value)
  }

  play(onError: (error: Error) => void) {
    const m = this.media
    if (!m || this.failed || !m.paused || m.ended) return
    this.requested = NaN
    m.play().catch((error) => {
      if (!this.disposed && !this.failed && error.name !== 'AbortError' && !m.error) onError(error)
    })
  }

  pause() {
    this.media?.pause()
  }

  draw(ctx: Context, clip: Clip) {
    if (this.picture && !this.failed) drawPicture(ctx, clip, this.picture)
  }

  dispose() {
    this.disposed = true
    this.source?.disconnect()
    this.level?.disconnect()
    const m = this.media
    if (m) {
      m.onloadedmetadata = m.onloadeddata = m.oncanplay = m.onseeked = m.onended = m.onerror = null
      m.pause()
      m.removeAttribute('src')
      m.load()
    } else if (this.picture instanceof HTMLImageElement) {
      this.picture.onload = this.picture.onerror = null
      this.picture.removeAttribute('src')
    }
  }
}

type Lane = { track: Track; clips: Clip[] }
type Active = { track: Track; clip: Clip; asset?: Asset }
type Layer = { clip: Clip; input?: Input }
type Input = { player: Player; volume: number }

function lanes(project: Project): Lane[] {
  const byId = new Map<string, Clip[]>()
  const result = []
  for (const track of project.tracks) {
    if (track.muted) continue
    const clips: Clip[] = []
    byId.set(track.id, clips)
    result.push({ track, clips })
  }
  for (const clip of project.clips) byId.get(clip.track)?.push(clip)
  for (const lane of result) lane.clips.sort((a, b) => a.start - b.start)
  return result.reverse()
}

function firstUnfinished(clips: Clip[], time: number) {
  let low = 0,
    high = clips.length
  while (low < high) {
    const mid = (low + high) >>> 1
    if (end(clips[mid]) <= time) low = mid + 1
    else high = mid
  }
  return clips[low]
}

const shift = (clip: Clip) => clip.offset - clip.start

export class Preview {
  private readonly ctx: Context
  private audio?: AudioContext
  private readonly incompatible = new Set<string>()
  private readonly proxies = new Map<string, Promise<string>>()
  private readonly extracted = new Set<string>()
  private assets = new Map<string, Asset>()
  private lanes: Lane[] = []
  private inputs = new Map<string, Input>()
  private layers: Layer[] = []
  private frame = 0
  private running = false
  private destroyed = false
  private previous = 0
  private boundary = -1
  private duration = 0
  private rate = 30
  private moving = false
  private painted = -1
  private precise = true
  private draft?: Clip
  private projectId = ''

  constructor(
    private canvas: HTMLCanvasElement,
    private host: PreviewHost,
  ) {
    this.ctx = canvas.getContext('2d', { alpha: false })!
    document.addEventListener('visibilitychange', this.visibility)
    this.refresh()
  }

  get playing() {
    return this.running
  }

  showDraft(clip?: Clip) {
    this.draft = clip
    this.painted = -1
    this.redraw()
  }

  sourceFrame(id: string) {
    const source = this.layers.find((layer) => layer.clip.id === id)?.input?.player.picture
    if (source instanceof HTMLVideoElement && (source.seeking || source.readyState < 2)) return
    if (source instanceof HTMLImageElement && !source.naturalWidth) return
    return source
  }

  clearCache() {
    this.proxies.clear()
    this.incompatible.clear()
    this.extracted.clear()
  }

  refresh() {
    const project = this.host.project()
    if (this.projectId !== project.id) {
      this.clearCache()
      this.projectId = project.id
      for (const input of this.inputs.values()) input.player.dispose()
      this.inputs.clear()
    }
    this.assets = new Map(project.assets.map((a) => [a.id, a]))
    this.lanes = lanes(project)
    this.duration = length(project)
    this.rate = fps(project)
    if (this.running && this.host.time() >= this.duration) this.pause()
    this.boundary = -1
    this.redraw()
  }

  seek(time: number) {
    this.freeze()
    this.precise = true
    this.host.tick(Number.isFinite(time) ? Math.max(0, time) : 0)
    this.boundary = -1
    this.redraw()
  }

  toggle() {
    if (this.running) return this.pause()
    if (!this.duration || this.destroyed) return
    if (this.host.time() >= this.duration) this.seek(0)
    this.audio ??= new AudioContext()
    this.audio.resume().catch(this.interrupted)
    this.running = true
    this.boundary = -1
    this.host.state(true)
    this.redraw()
  }

  pause() {
    if (!this.running) return
    this.running = false
    this.freeze()
    this.boundary = -1
    if (!this.destroyed) void this.audio?.suspend().catch(this.interrupted)
    this.host.state(false)
    this.redraw()
  }

  destroy() {
    this.destroyed = true
    document.removeEventListener('visibilitychange', this.visibility)
    this.pause()
    cancelAnimationFrame(this.frame)
    for (const input of this.inputs.values()) input.player.dispose()
    this.inputs.clear()
    this.layers = []
    void this.audio?.close()
  }

  private visibility = () => {
    if (document.hidden) this.pause()
  }

  private interrupted = (error: Error) => {
    if (!this.running) return
    this.pause()
    this.host.notify('No se pudo iniciar la reproducción. ' + error.message)
  }

  private freeze() {
    this.previous = 0
    for (const input of this.inputs.values()) input.player.pause()
  }

  private redraw = () => {
    if (!this.frame && !this.destroyed) this.frame = requestAnimationFrame(this.update)
  }

  // The decoded media clock includes device startup and buffering latency.
  // Titles, stills and gaps have no media clock and use elapsed wall time.
  private elapsed(time: number, now: number) {
    let pictureTime: number | undefined
    for (const { player, volume } of this.inputs.values()) {
      const current = player.time()
      if (current === undefined) continue
      if (volume) return Math.max(time, current)
      pictureTime ??= current
    }
    if (pictureTime !== undefined) return Math.max(time, pictureTime)
    return time + Math.max(0, now - this.previous) / 1000
  }

  private update = (now: number) => {
    this.frame = 0
    let time = this.host.time()
    if (this.running && this.previous) {
      time = Math.min(this.duration, this.elapsed(time, now))
      this.host.tick(time)
      if (time >= this.duration) this.pause()
    }
    if (time === this.duration && this.duration > 0) {
      time = Math.max(0, time - 0.5 / this.rate)
    }
    if (time >= this.boundary) this.plan(time)
    let ready = true
    for (const { player } of this.inputs.values()) {
      if (!player.ready(time, this.precise || !this.running)) ready = false
    }
    // Resume from media events. No busy loop while paused, seeking or building a proxy.
    if (!ready) return this.freeze()
    this.precise = false
    this.paint(time, now - this.previous)
    if (!this.running) return
    for (const { player } of this.inputs.values()) player.play(this.interrupted)
    this.previous = now
    this.redraw()
  }

  private paint(time: number, elapsed: number) {
    const frame = Math.floor(time * this.rate)
    const repeated = this.painted === frame && elapsed < 850 / this.rate
    if (this.painted !== -1 && (!this.moving || repeated)) return
    this.painted = frame
    this.ctx.fillStyle = '#000'
    this.ctx.fillRect(0, 0, this.canvas.width, this.canvas.height)
    for (const layer of this.layers) {
      const { input } = layer
      const clip = this.draft?.id === layer.clip.id ? this.draft : layer.clip
      if (input) input.player.draw(this.ctx, clip)
      else drawTitle(this.ctx, clip)
    }
  }

  private active(time: number) {
    const items: Active[] = []
    this.boundary = this.duration
    for (const lane of this.lanes) {
      const clip = firstUnfinished(lane.clips, time)
      if (!clip) continue
      if (clip.start > time) {
        this.boundary = Math.min(this.boundary, clip.start)
        continue
      }
      this.boundary = Math.min(this.boundary, end(clip))
      items.push({ track: lane.track, clip, asset: this.assets.get(clip.asset) })
    }
    return items
  }

  private plan(time: number) {
    const previous = this.inputs
    this.inputs = new Map()
    this.layers = []
    this.moving = false
    this.painted = -1
    const active = this.active(time)
    for (const item of active) {
      if (item.track.kind === 'text') this.layers.push({ clip: item.clip })
      if (item.track.kind === 'video' && item.asset) {
        const input = this.input(item.asset, item.clip, previous, item.asset.kind)
        this.layers.push({ clip: item.clip, input })
        if (item.asset.kind === 'video') this.moving = true
      }
    }
    if (this.running) this.mix(active, previous)
    for (const input of previous.values()) input.player.dispose()
    for (const input of this.inputs.values()) input.player.gain(input.volume, this.audio)
  }

  private mix(active: Active[], previous: Map<string, Input>) {
    const master = clamp(this.host.project().master, 0, 4)
    for (const { asset, track, clip } of active) {
      if (track.kind !== 'audio' || !asset) continue
      const volume = clamp(track.gain, 0, 4) * clamp(clip.gain, 0, 4) * master
      if (!volume) continue
      const codec = asset.audio[clip.stream]?.codec
      const unsupported = asset.kind === 'video' && !['aac', 'mp3', 'opus', 'vorbis', 'flac'].includes(codec)
      const extract =
        unsupported ||
        asset.audio.length > 1 ||
        this.extracted.has(asset.id) ||
        this.incompatible.has(asset.id)
      const shared = extract
        ? undefined
        : this.layers.find(
            (layer) =>
              layer.input &&
              layer.clip.asset === asset.id &&
              Math.abs(shift(layer.clip) - shift(clip)) < 0.0001,
          )?.input
      const input = shared ?? this.input(asset, clip, previous, 'audio', extract ? clip.stream : undefined)
      input.volume += volume
    }
  }

  private proxy(asset: Asset) {
    let url = this.proxies.get(asset.id)
    if (!url) {
      url = this.host.proxy(asset)
      this.proxies.set(asset.id, url)
      url.catch(() => this.proxies.delete(asset.id))
    }
    return url
  }

  private input(
    asset: Asset,
    clip: Clip,
    previous: Map<string, Input>,
    kind: Asset['kind'],
    stream?: number,
  ) {
    const proxy = kind === 'video' && this.incompatible.has(asset.id)
    // Concurrent layers may draw the same decoded frame with different transforms.
    const key = JSON.stringify([
      asset.id,
      kind,
      stream,
      proxy,
      kind === 'image' ? 0 : Math.round(shift(clip) * 10000),
    ])
    const shared = this.inputs.get(key)
    if (shared) return shared
    let player = previous.get(key)?.player
    if (player) previous.delete(key)
    else {
      const url = proxy ? this.proxy(asset) : this.host.url(asset, stream)
      player = new Player(kind, url, this.redraw, (message) => {
        if (kind === 'video' && !proxy) {
          this.host.notify('Preparando una vista compatible de ' + asset.name + '…')
          this.incompatible.add(asset.id)
        } else if (kind === 'audio' && stream === undefined) {
          this.extracted.add(asset.id)
        } else {
          this.host.notify(message || 'No se pudo previsualizar ' + asset.name)
        }
        this.boundary = -1
      })
    }
    player.align(shift(clip))
    const input = { player, volume: 0 }
    this.inputs.set(key, input)
    return input
  }
}
