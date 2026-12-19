import type { Asset, Clip, Project } from './types'
import { titleLayout } from './geometry'
import * as T from './timeline.mjs'

export type MediaPlacement = {
  asset: Asset
  start?: number
  offset?: number
  duration?: number
  track?: string
  newTrack?: boolean
}

type Change = Partial<Pick<Clip, 'text' | 'x' | 'y' | 'size' | 'zoom' | 'color' | 'box' | 'track'>> & {
  key: string
  start?: number
  end?: number
  startFrame?: number
  endFrame?: number
  remove?: boolean
}

const fields = new Set(['key', 'text', 'start', 'end', 'startFrame', 'endFrame',
  'track', 'size', 'color', 'box', 'zoom', 'x', 'y', 'remove'])

function validateChange(item: Change) {
  if (!item || typeof item.key !== 'string' || !item.key.trim() || item.key.length > 120)
    throw Error('missing or invalid title key')
  for (const [k, v] of Object.entries(item)) {
    if (!fields.has(k)) throw Error('unknown title field: ' + k)
    if (item.remove && k !== 'remove' && k !== 'key') throw Error('remove takes only key')
    if (v == null) throw Error('null title field: ' + k)
    if (['x', 'y', 'size', 'zoom'].includes(k) && !Number.isFinite(v)) throw Error('invalid ' + k)
  }
  if (item.remove !== undefined && typeof item.remove !== 'boolean') throw Error('invalid remove')
  if (item.text !== undefined && (typeof item.text !== 'string' || item.text.length > 8192))
    throw Error('invalid title text')
}

function lane(p: Project, id: string, kind: string) {
  const t = p.tracks.find(t => t.id === id)
  if (!t || t.kind !== kind || t.locked) throw Error('invalid or locked track: ' + id)
  return t
}

export function place(p: Project, m: MediaPlacement) {
  const { asset, offset = 0, start = T.length(p), track = '', newTrack = false } = m
  if (track && newTrack) throw Error('choose track or newTrack')
  if (track) lane(p, track, asset.kind === 'audio' ? 'audio' : 'video')
  if (start < 0 || offset < 0 || (asset.kind === 'image' && offset)) throw Error('invalid start or offset')
  const duration = m.duration ?? (T.initialDuration(asset) - offset)
  if (!p.assets.some(a => a.id === asset.id)) p.assets.push(asset)
  const before = p.clips.length
  T.insert(p, asset, start, track, newTrack, duration)
  const added = p.clips.slice(before)
  for (const c of added) c.offset = offset
  T.validate(p)
  return { project: p, added: added.map(c => c.id) }
}

function frameTime(p: Project, seconds?: number, frame?: number) {
  if (frame !== undefined) {
    if (seconds !== undefined || !Number.isSafeInteger(frame) || frame < 0) throw Error('invalid frame')
    return frame / T.fps(p)
  }
  if (seconds === undefined) return
  if (!Number.isFinite(seconds) || seconds < 0) throw Error('invalid seconds')
  return T.frame(p, seconds)
}

function setTitle(p: Project, item: Change, existing?: Clip) {
  const from = frameTime(p, item.start, item.startFrame) ?? existing?.start
  const to = frameTime(p, item.end, item.endFrame)
  if (from === undefined || (!existing && (to === undefined || !item.text)))
    throw Error('new titles require start, end and text')
  const duration = to === undefined ? existing!.duration : to - from
  if (duration < 0.001) throw Error('empty title interval')
  if (item.track !== undefined) lane(p, item.track, 'text')
  const c = existing ?? T.insert(p, null, from, item.track, false, duration)
  if (!existing) c.agentKey = item.key
  c.start = from
  c.duration = duration
  if (item.text !== undefined) c.text = item.text
  if (item.track !== undefined) c.track = item.track
  if (item.box !== undefined) c.box = item.box
  if (item.color !== undefined) c.color = item.color
  for (const k of ['x', 'y', 'size', 'zoom'] as const) {
    if (item[k] !== undefined) c[k] = item[k]
  }
  if (!c.text.trim() || !/^#[0-9a-f]{6}$/i.test(c.color)) throw Error('invalid text or color')
  return c
}

function exclusiveTitles(p: Project) {
  const visible = new Set(p.tracks.filter(t => !t.muted && t.kind === 'text').map(t => t.id))
  const clips = p.clips.filter(c => visible.has(c.track)).sort((a, b) => a.start - b.start)
  for (let i = 1; i < clips.length; i++) {
    const a = clips[i - 1], b = clips[i]
    if (T.end(a) > b.start + 1e-5)
      throw Error('overlap: ' + (a.agentKey || a.id) + ' / ' + (b.agentKey || b.id))
  }
}

// The native session commits only after the entire candidate passes validation.
export function apply(p: Project, items: Change[], exclusive: boolean) {
  const existing = new Map<string, Clip>()
  for (const c of p.clips.filter(c => !c.asset)) {
    for (const key of new Set([c.agentKey || c.id, c.id])) {
      if (existing.has(key)) throw Error('ambiguous title key: ' + key)
      existing.set(key, c)
    }
  }
  const changed = new Set<string>()
  const removed = new Set<string>()
  for (const item of items) {
    validateChange(item)
    const c = existing.get(item.key)
    if (c) T.unlocked(p, [c])
    if (c && changed.has(c.id)) throw Error('duplicate title key: ' + item.key)
    if (item.remove) {
      if (!c) throw Error('unknown title: ' + item.key)
      removed.add(c.id)
      changed.add(c.id)
      continue
    }
    const result = setTitle(p, item, c)
    existing.set(item.key, result)
    changed.add(result.id)
  }
  p.clips = p.clips.filter(c => !removed.has(c.id))
  if (exclusive) exclusiveTitles(p)
  T.validate(p)
  const report = measure(p, 0, p.clips.filter(c => changed.has(c.id)))
  return { project: p, titles: report, removed: [...removed] }
}

export function measure(p: Project, resolution: number, clips = p.clips) {
  const [width, height] = T.dimensions(p, resolution)
  const ctx = document.createElement('canvas').getContext('2d')!
  return clips.filter(c => !c.asset).map(c => {
    const { bounds } = titleLayout(c, { width, height }, ctx)
    const clipped = bounds.left < 0 || bounds.top < 0 ||
      bounds.left + bounds.width > width || bounds.top + bounds.height > height
    return { id: c.id, key: c.agentKey || c.id, start: c.start, end: T.end(c), bounds, clipped }
  })
}
