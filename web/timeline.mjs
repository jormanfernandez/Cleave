// @ts-check
import { tr } from './i18n.mjs'
/** @typedef {import('./types').Project} Project */
/** @typedef {import('./types').Clip} Clip */
/** @typedef {import('./types').Asset} Asset */
/** @typedef {import('./types').Kind} Kind */
/** @typedef {import('./types').Track} Track */
/** @typedef {import('./types').Transition} Transition */
/** @typedef {'transitionIn'|'transitionOut'} Edge */

export function uid() {
  if (crypto.randomUUID) return crypto.randomUUID().replaceAll('-', '')
  // WebView2's in-memory agent document has no secure origin for randomUUID.
  const bytes = crypto.getRandomValues(new Uint8Array(16))
  return Array.from(bytes, (n) => n.toString(16).padStart(2, '0')).join('')
}
/** @param {number} n @param {number} low @param {number} high */
export const clamp = (n, low, high) => Math.max(low, Math.min(n, high))
/** @param {Clip} c */
export const end = (c) => c.start + c.duration
/** @param {Project} p */
export const length = (p) => p.clips.reduce((v, c) => Math.max(v, end(c)), 0)
/** @param {Project} p @param {string} id */
export const trackEnd = (p, id) => p.clips.reduce((v, c) => (c.track === id ? Math.max(v, end(c)) : v), 0)
/** @param {Project} p */
export const source = (p) =>
  p.assets.find((a) => a.kind === 'video') ?? p.assets.find((a) => a.kind === 'image')
/** @param {Project} p */
export const fps = (p) => source(p)?.fps || 30
/** @param {Project} p @param {number} t */
export const frame = (p, t) => Math.max(0, Math.round(t * fps(p)) / fps(p))
/** @param {Project} p */
export function aspect(p) {
  const a = source(p)
  return p.ratio || (a && a.width && a.height ? a.width / a.height : 16 / 9)
}
/** @param {number} x */
const even = (x) => Math.max(2, 2 * Math.round(x / 2 + 1e-8))
/** @param {Project} p @param {'width'|'height'} axis @param {number} value @returns {[number, number]} */
export function proportionalSize(p, axis, value) {
  const side = even(value)
  const ratio = aspect(p)
  return axis === 'width' ? [side, even(side / ratio)] : [even(side * ratio), side]
}
/** @param {Project} p @param {number} resolution @returns {[number,number]} */
export function dimensions(p, resolution = 0) {
  const a = source(p),
    r = aspect(p)
  const short = resolution || p.canvasShortSide || (a && Math.min(a.width, a.height)) || 1080
  return r >= 1 ? [even(short * r), even(short)] : [even(short), even(short / r)]
}
/** @param {Project} p @param {number} ratio */
export function setRatio(p, ratio) {
  p.ratio = ratio
  delete p.canvasShortSide
}
/** @param {Asset} a @param {number[]} crop */
function cropSize(a, [left, top, right, bottom]) {
  return [a.width * (1 - left - right), a.height * (1 - top - bottom)]
}
/** @param {Asset} a @param {number[]} crop */
export function cropDimensions(a, crop) {
  return cropSize(a, crop).map(even)
}
/** @param {Clip} c */
export function resetTransform(c) {
  c.x = 0.5
  c.y = c.asset ? 0.5 : 0.78
  c.zoom = 1
  delete c.stretchX
  delete c.stretchY
}
/** @param {Project} p @param {Clip} c @param {Asset} a @param {number[]} crop */
export function cropToCanvas(p, c, a, crop) {
  unlocked(p, [c])
  validateCrop(crop)
  const [w, h] = cropSize(a, crop)
  const ratio = w / h
  if (!(ratio >= 0.125 && ratio <= 8)) throw Error(tr('invalidRatio'))
  c.crop = crop
  resetTransform(c)
  if (crop.every((v) => v === 0) && a === source(p)) {
    setRatio(p, 0)
    c.fit = 'contain'
    return
  }
  // Keep the exact aspect for export presets, including odd and fractional selections.
  p.ratio = ratio
  p.canvasShortSide = Math.min(w, h)
  c.fit = 'cover'
}
/** @param {Project} p @param {Clip} c */
export function resetCrop(p, c) {
  const a = p.assets.find((a) => a.id === c.asset)
  if (a && p.canvasShortSide) {
    const [w, h] = cropSize(a, c.crop)
    if (Math.abs(w / h - p.ratio) < 1e-8 && Math.abs(Math.min(w, h) - p.canvasShortSide) < 1e-6) {
      setRatio(p, 0)
      c.fit = 'contain'
    }
  }
  c.crop = [0, 0, 0, 0]
}
/** @param {Kind} kind @param {string} name @returns {Track} */
const channel = (kind, name) => ({
  id: uid(), kind, name, gain: 1, muted: false, locked: false,
  ...(kind === 'text' && { autoName: true }),
})
// Legacy projects have no flag. Treat their names as user-provided.
/** @param {Track} t */
export function trackName(t) {
  if (!t.autoName || t.kind !== 'text') return t.name
  return t.name === 'Títulos' ? tr('titles') : t.name.replace(/^Texto (?=\d+$)/, tr('text') + ' ')
}

// Never persisted. A named project always gets a fresh ID, even if its name is "Sin título".
export const DRAFT_ID = '0'.repeat(32)
export const draft = () => ({ ...project('Sin título'), id: DRAFT_ID })

/** @param {Project} p @param {string} id */
export function removeAsset(p, id) {
  if (!p.assets.some((a) => a.id === id)) throw Error(tr('mediaGone'))
  unlocked(p, p.clips.filter((c) => c.asset === id))
  p.clips = p.clips.filter((c) => c.asset !== id)
  p.assets = p.assets.filter((a) => a.id !== id)
}
/** @param {string} name @returns {Project} */
export function project(name) {
  return {
    id: uid(),
    name,
    notes: '',
    ratio: 0,
    master: 1,
    assets: [],
    markers: [],
    clips: [],
    tracks: [channel('text', 'Títulos'), channel('video', 'Video 1'), channel('audio', 'Audio 1')],
  }
}
/** @param {Project} p @param {Kind} kind */
export function newTrack(p, kind) {
  const names = new Set(p.tracks.filter((t) => t.kind === kind).map((t) => t.name))
  const base = { video: 'Video ', audio: 'Audio ', text: 'Texto ' }[kind]
  let n = names.size + 1
  while (names.has(base + n)) n++
  const t = channel(kind, base + n)
  const idx =
    kind === 'audio'
      ? -1
      : p.tracks.findIndex((a) => a.kind === kind || a.kind === 'audio' || kind === 'text')
  p.tracks.splice(idx < 0 ? p.tracks.length : idx, 0, t)
  return t
}
/** @param {Project} p */
export function clearEmptyTracks(p) {
  const used = new Set(p.clips.map((c) => c.track))
  const keep = p.tracks.filter((t) => t.locked || used.has(t.id))
  const kinds = new Set(keep.map((t) => t.kind))
  const before = p.tracks.length
  p.tracks = p.tracks.filter((t) => {
    if (t.locked || used.has(t.id)) return true
    if (kinds.has(t.kind)) return false
    kinds.add(t.kind)
    return true
  })
  return before - p.tracks.length
}
/** @param {Project} p @param {Clip} c @returns {Track} */
export function track(p, c) {
  const t = p.tracks.find((t) => t.id === c.track)
  if (!t) throw Error(tr('trackMissing'))
  return t
}
/** @param {Project} p @param {Clip} c */
export const linked = (p, c) => (c.group ? p.clips.filter((v) => v.group === c.group) : [c])
/** @param {Project} p @param {Clip[]} list */
export function unlocked(p, list) {
  if (list.some((c) => track(p, c).locked)) throw Error(tr('unlockFirst'))
}
/** @param {Project} p @param {Clip} c */
export function nextClip(p, c) {
  let next
  for (const other of p.clips) {
    if (other.track !== c.track || other.start <= c.start) continue
    if (!next || other.start < next.start) next = other
  }
  return next
}
/** @param {Clip} c @param {Edge} edge */
export function transitionRoom(c, edge) {
  const other = edge === 'transitionIn' ? c.transitionOut : c.transitionIn
  return Math.max(0, c.duration - (other?.seconds ?? 0))
}
/** @param {Clip} c @param {number} time */
export function transitionLevel(c, time) {
  if (c.transitionIn && time < c.start + c.transitionIn.seconds)
    return clamp((time - c.start) / c.transitionIn.seconds, 0, 1)
  if (c.transitionOut) return clamp((end(c) - time) / c.transitionOut.seconds, 0, 1)
  return 1
}
/** @param {Clip} c @param {Kind} kind */
function validateTransitions(c, kind) {
  for (const effect of [c.transitionIn, c.transitionOut]) {
    if (effect === undefined) continue
    if (!effect || !Number.isFinite(effect.seconds) || effect.seconds <= 0 || kind === 'text' ||
      (effect.kind !== 'fade' && (kind !== 'video' || !['white', 'slide', 'wipe'].includes(effect.kind))))
      throw Error(tr('transitionError'))
  }
  if ((c.transitionIn?.seconds ?? 0) + (c.transitionOut?.seconds ?? 0) > c.duration + 1e-7)
    throw Error(tr('transitionError'))
}
/** @param {Clip} c */
function fitTransitions(c) {
  const total = (c.transitionIn?.seconds ?? 0) + (c.transitionOut?.seconds ?? 0)
  if (total <= c.duration || c.duration <= 0) return
  for (const edge of /** @type {const} */ (['transitionIn', 'transitionOut'])) {
    const effect = c[edge]
    if (effect) c[edge] = { ...effect, seconds: effect.seconds * c.duration / total }
  }
}
/**
 * A paired transition edits the two edges independently, preserving gaps, source times and titles.
 * @param {Project} p @param {Clip} c @param {Edge} edge @param {Transition|undefined} effect
 * @param {boolean} [sound] @param {boolean} [pair]
 */
export function setTransition(p, c, edge, effect, sound = false, pair = false) {
  /** @type {{clip: Clip, edge: Edge}[]} */
  const changes = []
  /** @param {Clip} clip @param {Edge} side */
  function add(clip, side) {
    changes.push({ clip, edge: side })
    if (sound && track(p, clip).kind === 'video') {
      for (const other of linked(p, clip))
        if (track(p, other).kind === 'audio') changes.push({ clip: other, edge: side })
    }
  }
  add(c, edge)
  if (pair) {
    const next = nextClip(p, c)
    if (!next || edge !== 'transitionOut') throw Error(tr('transitionError'))
    add(next, 'transitionIn')
  }
  unlocked(p, changes.map(v => v.clip))
  const seconds = Math.min(effect?.seconds ?? 0, ...changes.map(v => transitionRoom(v.clip, v.edge)))
  const updates = changes.map(({ clip, edge }) => {
    const kind = track(p, clip).kind
    /** @type {Transition|undefined} */
    const value = effect && { kind: kind === 'audio' ? 'fade' : effect.kind, seconds }
    validateTransitions({ ...clip, [edge]: value }, kind)
    return { clip, edge, value }
  })
  for (const { clip, edge, value } of updates) {
    if (value) clip[edge] = value
    else delete clip[edge]
  }
}
/** @param {number[]} crop */
function validateCrop(crop) {
  if (
    crop.length !== 4 ||
    crop.some((n) => !Number.isFinite(n) || n < 0) ||
    crop[0] + crop[2] > 0.980000001 ||
    crop[1] + crop[3] > 0.980000001
  )
    throw Error(tr('visibleArea'))
}
/** @param {Project} p */
export function validate(p) {
  /** @type {Map<string,Clip[]>} */
  const tracks = new Map(p.tracks.map((t) => [t.id, []]))
  const assets = new Map(p.assets.map((a) => [a.id, a]))
  for (const c of p.clips) {
    const lane = tracks.get(c.track)
    if (!lane) throw Error(tr('trackMissing'))
    lane.push(c)
  }
  for (const t of p.tracks) {
    let cursor = 0
    for (const c of (tracks.get(t.id) ?? []).sort((a, b) => a.start - b.start)) {
      if (c.start < cursor - 1e-5)
        throw Error(tr('occupied'))
      if (c.start < 0 || c.offset < 0 || c.duration < 0.001 || !Number.isFinite(c.offset + end(c)))
        throw Error(tr('invalidDuration'))
      const a = assets.get(c.asset)
      if (t.kind !== 'text' && !a) throw Error(tr('missingFile'))
      if (
        (t.kind === 'video' && a?.kind === 'audio') ||
        (t.kind === 'text' && a) ||
        (t.kind === 'audio' && !a?.audio[c.stream])
      )
        throw Error(tr('incompatible'))
      if (a && a.kind !== 'image' && c.offset + c.duration > a.duration + 1e-5)
        throw Error(tr('tooLong'))
      if ([c.stretchX ?? 1, c.stretchY ?? 1].some((v) => !Number.isFinite(v) || v < 0.001 || v > 100))
        throw Error(tr('invalidSize'))
      validateCrop(c.crop)
      validateTransitions(c, t.kind)
      cursor = end(c)
    }
  }
}
/** @param {Asset | null} a */
export const initialDuration = (a) => (a ? (a.kind === 'image' ? 5 : a.duration) : 4)
/**
 * @param {Project} p @param {Asset | null} a @param {number} start
 * @param {string} [preferred] @param {boolean} [separate] @param {number} [duration]
 */
export function insert(p, a, start, preferred = '', separate = false, duration = initialDuration(a)) {
  const group = a?.kind === 'video' && a.audio.length ? uid() : ''
  /** @type {Clip[]} */
  const added = []
  /** @param {Kind} kind @param {number} [stream] */
  function add(kind, stream = 0) {
    const options = separate ? [] : p.tracks.filter((t) => t.kind === kind && !t.locked)
    const target = stream === 0 ? options.find((t) => t.id === preferred) : undefined
    const t =
      target ??
      options.find(
        (t) =>
          !p.clips.some(
            (c) => c.track === t.id && end(c) > start + 1e-5 && c.start < start + duration - 1e-5,
          ),
      ) ??
      newTrack(p, kind)
    if (kind === 'audio' && !p.clips.some((c) => c.track === t.id) && a && a.audio.length > 1)
      t.name = a.audio[stream].label || 'Audio ' + (stream + 1)
    /** @type {Clip} */
    const c = {
      id: uid(),
      group,
      track: t.id,
      asset: a?.id || '',
      stream,
      start,
      offset: 0,
      duration,
      x: 0.5,
      y: kind === 'text' ? 0.78 : 0.5,
      zoom: 1,
      fit: 'contain',
      crop: [0, 0, 0, 0],
      filter: 'none',
      blur: 0,
      gain: 1,
      text: kind === 'text' ? tr('yourText') : '',
      size: 6,
      color: '#ffffff',
      box: true,
    }
    added.push(c)
    p.clips.push(c)
  }
  if (!a) add('text')
  else {
    if (a.kind !== 'audio') add('video')
    a.audio.forEach((_, i) => add('audio', i))
  }
  if (!added.length) throw Error(tr('noTracks'))
  return added[0]
}
/** @typedef {'start' | 'end' | 'new' | 'time'} Placement */
/**
 * @param {Project} p @param {Asset} a @param {Placement} placement
 * @param {number} time @param {string} trackId
 */
function insertionPoint(p, a, placement, time, trackId) {
  if (placement === 'new') return time
  const target = p.tracks.find((t) => t.id === trackId)
  if (!target) throw Error(tr('trackMissing'))
  if (target.locked) throw Error(tr('unlockTarget'))
  const kind = a.kind === 'audio' ? 'audio' : 'video'
  if (target.kind !== kind) throw Error(tr('dropOnTrack', kind))
  if (placement === 'start') return 0
  if (placement === 'end') return trackEnd(p, trackId)
  if (placement === 'time') return time
  throw Error(tr('invalidTarget'))
}
/**
 * @param {Project} p @param {string} trackId @param {number} start
 * @param {number} duration @param {boolean} prepend
 */
function shiftFollowing(p, trackId, start, duration, prepend) {
  const lane = p.clips.filter((c) => c.track === trackId)
  const following = lane.filter((c) => c.start >= start - 1e-5)
  if (!following.length) return
  const next = following.reduce((time, c) => Math.min(time, c.start), Infinity)
  const atEdge = Math.abs(next - start) <= 1e-5 || lane.some((c) => Math.abs(end(c) - start) <= 1e-5)
  if (!prepend && !atEdge) return
  // A prepend preserves the leading gap. At a cut, use any available gap first.
  const delta = prepend ? duration : start + duration - next
  if (delta <= 1e-5) return
  const groups = new Set(following.map((c) => c.group).filter(Boolean))
  const clips = new Set(following)
  for (const c of p.clips) if (groups.has(c.group)) clips.add(c)
  unlocked(p, [...clips])
  for (const [i, c] of p.clips.entries()) {
    if (clips.has(c)) p.clips[i] = { ...c, start: c.start + delta }
  }
}
/** @param {Project} p @param {Project} draft */
function applyDrop(p, draft) {
  for (const [i, c] of p.clips.entries()) {
    if (c !== draft.clips[i]) c.start = draft.clips[i].start
  }
  p.clips.push(...draft.clips.slice(p.clips.length))
  const tracks = new Map(p.tracks.map((t) => [t.id, t]))
  p.tracks = draft.tracks.map((t) => {
    const current = tracks.get(t.id)
    if (!current) return t
    if (current.name !== t.name) current.name = t.name
    return current
  })
}
/**
 * Stage the shift and the new streams together. An occupied or locked linked
 * channel must leave the original positions and track names intact.
 * @param {Project} p @param {Asset} a @param {Placement} placement
 * @param {number} [time] @param {string} [trackId]
 */
export function dropAsset(p, a, placement, time = 0, trackId = '') {
  const start = insertionPoint(p, a, placement, time, trackId)
  const draft = { ...p, tracks: p.tracks.map((t) => ({ ...t })), clips: [...p.clips] }
  if (placement === 'start' || placement === 'time')
    shiftFollowing(draft, trackId, start, initialDuration(a), placement === 'start')
  const added = insert(draft, a, start, trackId, placement === 'new')
  validate(draft)
  applyDrop(p, draft)
  return added
}
/** @param {Project} p @param {Clip} c @param {number} time @param {boolean} [single] */
export function split(p, c, time, single = false) {
  if (time <= c.start + 0.001 || time >= end(c) - 0.001)
    throw Error(tr('movePlayhead'))
  const list = single ? [c] : linked(p, c)
  unlocked(p, list)
  if (single) c.group = ''
  const group = c.group ? uid() : ''
  let result = c
  for (const v of list) {
    const delta = time - v.start
    const right = {
      ...structuredClone(v),
      id: uid(),
      group,
      start: time,
      offset: v.offset + delta,
      duration: v.duration - delta,
    }
    v.duration = delta
    delete v.transitionOut
    delete right.transitionIn
    fitTransitions(v)
    fitTransitions(right)
    delete right.agentKey
    p.clips.push(right)
    if (v === c) result = right
  }
  return result
}
/** @param {Project} p @param {Clip} c @param {boolean} closeGap */
export function join(p, c, closeGap) {
  const list = linked(p, c)
  const pairs = list.map((v) => {
    const right = nextClip(p, v)
    if (
      !right ||
      right.asset !== v.asset ||
      right.stream !== v.stream ||
      Math.abs(v.offset + v.duration - right.offset) > 1e-5
    )
      throw Error(tr('selectLeft'))
    if (!closeGap && Math.abs(end(v) - right.start) > 1e-5) throw Error(tr('gap'))
    if (v.transitionOut || right.transitionIn) throw Error(tr('innerTransition'))
    const { id, group, start, offset, duration, agentKey, transitionIn, ...style } = v
    const { id: i, group: g, start: s, offset: o, duration: d, agentKey: key, transitionOut, ...other } = right
    if (JSON.stringify(style) !== JSON.stringify(other))
      throw Error(tr('differentSettings'))
    return { v, right }
  })
  unlocked(p, pairs.map((pair) => pair.right).concat(list))
  if (
    pairs.some(({ right }) => right.group !== pairs[0].right.group || linked(p, right).length !== list.length)
  )
    throw Error(tr('unlinkFirst'))
  for (const { v, right } of pairs) {
    v.duration += right.duration
    if (right.transitionOut) v.transitionOut = right.transitionOut
    p.clips.splice(p.clips.indexOf(right), 1)
  }
}
/** @param {Project} p @param {Clip} c @param {number} delta @param {'move'|'in'|'out'|'source'} mode */
export function changeTime(p, c, delta, mode) {
  const list = linked(p, c)
  unlocked(p, list)
  const shift = mode === 'move' || mode === 'in'
  if (shift) delta = Math.max(delta, -Math.min(...list.map((v) => v.start)))
  for (const v of list) {
    const asset = p.assets.find((a) => a.id === v.asset)
    if (shift) v.start = Math.max(0, v.start + delta)
    if (mode === 'in' || mode === 'source') {
      if (asset && asset.kind !== 'image' && v.offset + delta < -1e-6)
        throw Error(tr('atStart'))
      v.offset = Math.max(0, v.offset + delta)
      v.duration -= delta
    }
    if (mode === 'out') v.duration += delta
    fitTransitions(v)
  }
}
/** @typedef {'move'|'in'|'out'} EditMode */
/**
 * Compute boundaries once at pointer-down. Preview changes never touch project history.
 * @param {Project} p @param {Clip} c @param {EditMode} mode @param {number} [playhead]
 */
export function prepareDrag(p, c, mode, playhead) {
  const group = linked(p, c)
  unlocked(p, group)
  const ignored = new Set(group)
  const other = p.clips.filter((v) => !ignored.has(v))
  const points = [0, ...p.markers, ...other.flatMap((v) => [v.start, end(v)])]
  if (playhead != null) points.push(playhead)
  const channels = new Map(p.tracks.map((t) => [t.id, t]))
  const origin = mode === 'out' ? end(c) : c.start
  const step = 1 / fps(p)
  let min = -Infinity,
    max = Infinity
  for (const v of group) {
    const asset = p.assets.find((a) => a.id === v.asset)
    const limited = asset && asset.kind !== 'image'
    if (mode !== 'out') min = Math.max(min, -v.start)
    if (mode === 'in') {
      if (limited) min = Math.max(min, -v.offset)
      max = Math.min(max, v.duration - Math.min(v.duration, step))
    }
    if (mode === 'out') {
      min = Math.max(min, Math.min(v.duration, step) - v.duration)
      if (limited) max = Math.min(max, Math.max(0, asset.duration - v.offset - v.duration))
    }
    if (mode !== 'move')
      for (const o of other) {
        if (o.track !== v.track) continue
        if (mode === 'in' && o.start < v.start) min = Math.max(min, end(o) - v.start)
        if (mode === 'out' && o.start > v.start) max = Math.min(max, o.start - end(v))
      }
  }
  /** @param {number} position @param {number} radius @param {string} [to] */
  function preview(position, radius, to = c.track) {
    const target = mode === 'move' ? to : c.track
    const lane = channels.get(target)
    let error = ''
    if (!lane || lane.kind !== channels.get(c.track)?.kind) error = tr('sameType')
    else if (lane.locked) error = tr('unlockTarget')
    else if (group.some((v) => v !== c && v.track === target))
      error = tr('differentTracks')
    let delta = frame(p, position) - origin
    if (radius > 0) {
      const offsets = mode === 'move' ? [0, c.duration] : [0]
      for (const point of points)
        for (const offset of offsets) {
          const d = point - offset - origin
          const distance = Math.abs(point - offset - position)
          if (d >= min - 1e-6 && d <= max + 1e-6 && distance < radius) {
            delta = d
            radius = distance
          }
        }
    }
    delta = clamp(delta, min, max)
    if (!error && mode === 'move') {
      const collision = group.some((v) =>
        other.some(
          (o) =>
            o.track === (v === c ? target : v.track) &&
            end(o) > v.start + delta + 1e-5 &&
            o.start < end(v) + delta - 1e-5,
        ),
      )
      if (collision) error = tr('chooseSpace')
    }
    return { delta, target, error }
  }
  return preview
}
/** @param {Project} p @param {Clip} c @param {number} pos @param {number} radius */
export function snap(p, c, pos, radius) {
  return c.start + prepareDrag(p, c, 'move')(pos, radius).delta
}
