import { test } from 'node:test'
import assert from 'node:assert/strict'
import { messages, setLanguage, tr } from '../web/i18n.mjs'
import * as T from '../web/timeline.mjs'

test('both translations preserve placeholders and never reinterpret user text', () => {
  const parameters = (s) => (s.match(/\{\d+\}/g) ?? []).sort()
  for (const [key, pair] of Object.entries(messages)) {
    assert.equal(pair.length, 2, key)
    assert(pair.every((s) => s.trim().length), key)
    assert.deepEqual(parameters(pair[0]), parameters(pair[1]), key)
  }
  const p = T.project('Sin título')
  const layer = T.newTrack(p, 'text')
  try {
    setLanguage('en')
    assert.equal(tr('confirmRemoval', '{1}', 'one clip').includes('“{1}” and one clip'), true)
    assert.equal(T.trackName(layer), 'Text 2')
    assert.equal(T.trackName({ ...layer, autoName: false }), 'Texto 2')
    assert.equal(p.name, 'Sin título')
    assert.throws(() => T.removeAsset(p, 'missing'), /no longer in the library/)
  } finally {
    setLanguage('es')
  }
})

function sample() {
  const p = T.project('Demo')
  const a = {
    id: 'a',
    name: 'Test',
    kind: 'video',
    width: 2560,
    height: 1440,
    duration: 10,
    fps: 60,
    audio: [{ label: 'Juego' }, { label: 'Mic' }],
  }
  p.assets.push(a)
  const c = T.insert(p, a, 0)
  return { a, c, p }
}

test('draft identity does not depend on the project name and never reuses state', () => {
  const p = T.draft()
  T.insert(p, null, 0)
  assert.equal(p.id, T.DRAFT_ID)
  assert.notEqual(T.project(p.name).id, p.id)
  assert.equal(T.draft().clips.length, 0)
})
test('paired transitions span different sources, keep gaps and fade only linked audio', () => {
  const { p, c, a } = sample()
  const b = { ...a, id: 'b' }
  p.assets.push(b)
  const right = T.insert(p, b, 10.25, c.track, false, 0.4)
  const effect = { kind: 'slide', seconds: 1 }
  T.setTransition(p, c, 'transitionOut', effect, true, true)
  assert.equal(T.length(p), 10.65)
  assert.equal(right.start, 10.25)
  assert.equal(right.offset, 0)
  assert.deepEqual(c.transitionOut, { ...effect, seconds: 0.4 })
  assert.deepEqual(right.transitionIn, c.transitionOut)
  for (const audio of T.linked(p, c).slice(1))
    assert.deepEqual(audio.transitionOut, { kind: 'fade', seconds: 0.4 })
  assert.equal(T.transitionLevel(right, 10.25), 0)
  assert(Math.abs(T.transitionLevel(c, 9.8) - 0.5) < 1e-6)
  assert.equal(T.transitionLevel(c, 10), 0)
  T.setTransition(p, c, 'transitionOut', undefined, false, true)
  assert.equal(c.transitionOut, undefined)
  assert.equal(right.transitionIn, undefined)
  assert.equal(p.clips[1].transitionOut.kind, 'fade')
  T.setTransition(p, p.clips[1], 'transitionOut', undefined)
  assert.equal(p.clips[1].transitionOut, undefined)
  assert.equal(p.clips[2].transitionOut.kind, 'fade')
  T.validate(p)
})
test('locked audio prevents partial changes and invalid settings are rejected', () => {
  const { p, c } = sample()
  const right = T.split(p, c, 5)
  T.track(p, p.clips.at(-1)).locked = true
  const before = structuredClone(p)
  const effect = { kind: 'wipe', seconds: 0.5 }
  assert.throws(() => T.setTransition(p, c, 'transitionOut', effect, true, true))
  assert.deepEqual(p, before)
  T.setTransition(p, c, 'transitionOut', effect, false, true)
  assert.equal(right.transitionIn.kind, 'wipe')
  assert.equal(p.clips[1].transitionOut, undefined)
  for (const seconds of [NaN, 0, -2]) assert.throws(() =>
    T.setTransition(p, c, 'transitionOut', { kind: 'fade', seconds }))
  p.clips[1].transitionIn = effect
  assert.throws(() => T.validate(p))
  delete p.clips[1].transitionIn
  c.transitionIn = { ...effect, seconds: 5 }
  assert.throws(() => T.validate(p))
})
test('only outer edges survive split and join, shorter trims scale both effects', () => {
  const { p, c } = sample()
  const entry = { kind: 'white', seconds: 1 }
  const exit = { kind: 'fade', seconds: 2 }
  T.setTransition(p, c, 'transitionIn', entry, true)
  T.setTransition(p, c, 'transitionOut', exit, true)
  const right = T.split(p, c, 5)
  assert.equal(right.transitionIn, undefined)
  assert.equal(c.transitionOut, undefined)
  T.setTransition(p, c, 'transitionOut', exit)
  assert.throws(() => T.join(p, c, false), /transición/)
  T.setTransition(p, c, 'transitionOut', undefined)
  T.join(p, c, false)
  assert.deepEqual(c.transitionIn, entry)
  assert.deepEqual(c.transitionOut, exit)
  T.changeTime(p, c, -8.5, 'out')
  assert.equal(c.transitionIn.seconds, 0.5)
  assert.equal(c.transitionOut.seconds, 1)
  T.validate(p)
})
test('splitting and rejoining a title keeps its agent key on the original clip only', () => {
  const p = T.project('Demo')
  const left = T.insert(p, null, 0)
  left.agentKey = 'intro'
  const right = T.split(p, left, 1)
  assert.equal(left.agentKey, 'intro')
  assert.equal(right.agentKey, undefined)
  T.join(p, left, false)
  assert.equal(p.clips.length, 1)
  assert.equal(p.clips[0].agentKey, 'intro')
})
test('removing a source handles split and unlinked streams atomically and protects locked tracks', () => {
  const { p, c, a } = sample()
  T.split(p, c, 2, true)
  const title = T.insert(p, null, 1)
  p.tracks.at(-1).locked = true
  const copy = structuredClone(p)
  assert.throws(() => T.removeAsset(p, a.id), /Desbloquea/)
  assert.deepEqual(p, copy)
  p.tracks.at(-1).locked = false
  T.removeAsset(p, a.id)
  assert.deepEqual(p.assets, [])
  assert.deepEqual(p.clips, [title])
  T.validate(p)
})
test('ReLive creates a linked picture and two independently controllable channels', () => {
  const { p, c } = sample()
  assert.equal(T.linked(p, c).length, 3)
  assert.deepEqual(
    p.tracks.slice(-2).map((t) => t.name),
    ['Juego', 'Mic'],
  )
  assert.deepEqual(
    p.clips.slice(1).map((v) => v.stream),
    [0, 1],
  )
  p.tracks[3].gain = 0.5
  assert.equal(p.tracks[2].gain, 1)
  T.validate(p)
})
test('split, create a gap, snap, then join without changing source offsets', () => {
  const { p, c } = sample()
  const right = T.split(p, c, 3)
  T.changeTime(p, right, 5, 'move')
  assert.equal(T.length(p), 15)
  assert.equal(right.offset, 3)
  assert.equal(T.snap(p, right, 3.01, 0.1), 3)
  assert.throws(() => T.join(p, c, false))
  T.join(p, c, true)
  assert.equal(T.length(p), 10)
  assert.equal(p.clips.length, 3)
  T.validate(p)
})
test('individual cut leaves picture and other audio intact', () => {
  const { p, c } = sample()
  const r = T.split(p, p.clips[1], 7, true)
  T.changeTime(p, r, 2, 'move')
  assert.equal(p.clips.length, 4)
  assert.equal(c.duration, 10)
  assert.equal(r.start, 9)
  assert.equal(T.linked(p, c).length, 2)
  T.validate(p)
})
test('a locked linked channel blocks a trim', () => {
  const { p, c } = sample()
  p.tracks.at(-1).locked = true
  assert.throws(() => T.changeTime(p, c, 1, 'in'))
  assert.equal(c.offset, 0)
})
test('in point follows source, out point cannot exceed footage', () => {
  const { p, c } = sample()
  T.changeTime(p, c, 1.25, 'in')
  assert.equal(c.offset, 1.25)
  assert.equal(T.end(c), 10)
  T.changeTime(p, c, 2, 'out')
  assert.throws(() => T.validate(p))
})
test('overlapping layers use new tracks, same-lane collisions are rejected', () => {
  const { p, c, a } = sample()
  const other = T.insert(p, a, 5)
  assert.notEqual(c.track, other.track)
  T.validate(p)
  other.track = c.track
  assert.throws(() => T.validate(p))
})
test('a canvas crop takes the source pixels, resets the transform and scales only on request', () => {
  const { a, c, p } = sample()
  Object.assign(a, { width: 1408, height: 1190 })
  Object.assign(c, { x: 0.35, y: 0.34, zoom: 1.4, stretchX: 0.8, stretchY: 1.3 })
  const audio = structuredClone(p.clips.slice(1))
  T.cropToCanvas(p, c, a, [0, 0, 426 / 1408, 382 / 1190])
  assert.deepEqual(T.dimensions(p), [982, 808])
  assert.deepEqual(T.dimensions(p, 1080), [1312, 1080])
  assert.deepEqual([c.x, c.y, c.zoom, c.stretchX, c.stretchY], [0.5, 0.5, 1, undefined, undefined])
  T.cropToCanvas(p, c, a, [82 / 1408, 108 / 1190, ...c.crop.slice(2)])
  assert.deepEqual(T.dimensions(p), [900, 700])
  assert.deepEqual(p.clips.slice(1), audio)
  T.resetCrop(p, c)
  assert.deepEqual(T.dimensions(p), [1408, 1190])
  assert.deepEqual(c.crop, [0, 0, 0, 0])
  assert.equal(p.canvasShortSide, undefined)
})

test('preset framing preserves the exact ratio, manual formats clear the native crop size', () => {
  const { a, c, p } = sample()
  Object.assign(a, { width: 1280, height: 720 })
  const margin = (1280 - 405) / 2560
  T.cropToCanvas(p, c, a, [margin, 0, margin, 0])
  assert.deepEqual(T.dimensions(p), [406, 720])
  assert.deepEqual(T.dimensions(p, 1080), [1080, 1920])
  T.setRatio(p, 1)
  assert.deepEqual(T.dimensions(p), [720, 720])
  T.resetCrop(p, c)
  assert.equal(T.aspect(p), 1)
  assert.throws(() => T.cropToCanvas(p, c, a, [0, 0, 0, 0.9]))
  assert.throws(() => T.cropToCanvas(p, c, a, [0.5, 0, 0.49, 0]))
  T.track(p, c).locked = true
  assert.throws(() => T.cropToCanvas(p, c, a, [0.1, 0, 0.2, 0]))
  assert.deepEqual(c.crop, [0, 0, 0, 0])
})

test('portrait, square, manual and original exports use even dimensions', () => {
  const { p } = sample()
  assert.deepEqual(T.dimensions(p), [2560, 1440])
  p.ratio = 9 / 16
  assert.deepEqual(T.dimensions(p, 1080), [1080, 1920])
  assert.deepEqual(T.dimensions(p, 2160), [2160, 3840])
  p.ratio = 1
  assert.deepEqual(T.dimensions(p, 720), [720, 720])
  p.ratio = 4 / 5
  assert.deepEqual(T.dimensions(p, 1440), [1440, 1800])
})

test('custom exports derive either side from the crop, without accumulating rounding error', () => {
  const { a, c, p } = sample()
  Object.assign(a, { width: 1408, height: 1190 })
  T.cropToCanvas(p, c, a, [0, 0, 426 / 1408, 382 / 1190])
  assert.deepEqual(T.proportionalSize(p, 'width', 1964), [1964, 1616])
  assert.deepEqual(T.proportionalSize(p, 'height', 1080), [1312, 1080])
  assert.deepEqual(T.proportionalSize(p, 'width', 1963), [1964, 1616])
  assert.deepEqual(T.dimensions(p), [982, 808])
  T.setRatio(p, 9 / 16)
  assert.deepEqual(T.proportionalSize(p, 'width', 1080), [1080, 1920])
  assert.deepEqual(T.proportionalSize(p, 'height', 1920), [1080, 1920])
})
test('images and titles can extend the edit and have independent lengths', () => {
  const { p } = sample()
  const image = { id: 'b', kind: 'image', audio: [] }
  p.assets.push(image)
  const pic = T.insert(p, image, 10)
  T.changeTime(p, pic, 2, 'out')
  T.insert(p, null, 16)
  assert.equal(T.length(p), 20)
  T.validate(p)
})

test('drag previews are side-effect free, frame aligned, and support moving to a free layer', () => {
  const { p, c } = sample()
  const layer = T.newTrack(p, 'video')
  const original = structuredClone(p)
  const preview = T.prepareDrag(p, c, 'move', 5)
  assert.deepEqual(preview(4.98, 0.05, layer.id), { delta: 5, target: layer.id, error: '' })
  assert.equal(preview(4.98, 0).delta, 299 / 60)
  assert.equal(preview(-4, 0).delta, 0)
  assert.match(preview(2, 0, p.tracks.at(-1).id).error, /mismo tipo/)
  assert.deepEqual(p, original)
  layer.locked = true
  assert.match(preview(2, 0, layer.id).error, /Desbloquea/)
})

test('dragging trim handles stops at source, next clip and one frame', () => {
  const { p, c } = sample()
  const right = T.split(p, c, 4)
  T.changeTime(p, c, 1, 'in')
  const trimStart = T.prepareDrag(p, c, 'in')
  assert.equal(trimStart(-4, 0).delta, -1)
  assert.equal(trimStart(6, 0).delta, 3 - 1 / 60)
  assert.equal(T.prepareDrag(p, c, 'out')(8, 0).delta, 0)
  assert.equal(T.prepareDrag(p, right, 'out')(20, 0).delta, 0)
  T.changeTime(p, right, 2, 'move')
  assert.equal(T.prepareDrag(p, c, 'out')(8, 0).delta, 2)
  assert.equal(T.prepareDrag(p, right, 'in')(0, 0).delta, -2)
  assert.match(T.prepareDrag(p, right, 'move')(2, 0).error, /clip/)
  assert.equal(T.prepareDrag(p, right, 'move')(3.97, 0.1).delta, -2)
  T.validate(p)
})

test('audio on an adjoining lane can also block a linked picture move', () => {
  const { p, c } = sample()
  const sfx = { id: 'fx', name: 'fx', kind: 'audio', duration: 2, audio: [{ label: 'FX' }] }
  p.assets.push(sfx)
  T.insert(p, sfx, 10, p.tracks.at(-1).id)
  assert.match(T.prepareDrag(p, c, 'move')(1, 0).error, /clip/)
  assert.equal(T.prepareDrag(p, c, 'move')(12, 0).error, '')
  T.validate(p)
})

test('left trim cannot move the right edge when title hits time zero', () => {
  const p = T.project('Demo')
  const c = T.insert(p, null, 2)
  T.changeTime(p, c, -10, 'in')
  assert.equal(c.start, 0)
  assert.equal(T.end(c), 6)
})

test('a targeted multistream audio drop assigns each stream a different track', () => {
  const p = T.project('Demo')
  const a = { id: 'multi', kind: 'audio', duration: 50, audio: [{ label: 'Juego' }, { label: 'Mic' }] }
  p.assets.push(a)
  const chosen = p.tracks.at(-1)
  T.insert(p, a, 0, chosen.id)
  assert.equal(p.clips[0].track, chosen.id)
  assert.notEqual(p.clips[1].track, chosen.id)
  T.validate(p)
})

test('prepending a still moves all cuts and their audio, preserving gaps and offsets', () => {
  const { p, c } = sample()
  const right = T.split(p, c, 4)
  T.changeTime(p, right, 2, 'move')
  const title = T.insert(p, null, 1)
  const image = { id: 'pic', kind: 'image', audio: [] }
  p.assets.push(image)
  const added = T.dropAsset(p, image, 'start', 12, c.track)
  assert.equal(added.start, 0)
  assert.equal(added.duration, 5)
  assert.equal(added.track, c.track)
  for (const clip of T.linked(p, c)) assert.equal(clip.start, 5)
  for (const clip of T.linked(p, right)) {
    assert.equal(clip.start, 11)
    assert.equal(clip.offset, 4)
  }
  assert.equal(title.start, 1)
  T.validate(p)
})

test('appending uses the local end, even with a longer edit or a blank target', () => {
  const { p, c, a } = sample()
  T.insert(p, null, 28)
  const added = T.dropAsset(p, a, 'end', 4, c.track)
  assert.equal(added.start, 10)
  assert.equal(added.track, c.track)
  assert.equal(T.trackEnd(p, c.track), 20)
  assert.equal(T.length(p), 32)
  const blank = T.newTrack(p, 'video')
  const first = T.dropAsset(p, a, 'end', 8, blank.id)
  assert.equal(first.start, 0)
  assert.equal(first.track, blank.id)
  T.validate(p)
})

test('dropping at a cut inserts all streams in sync without moving the preceding clip', () => {
  const { p, c, a } = sample()
  const right = T.split(p, c, 3)
  const added = T.dropAsset(p, a, 'time', 3, c.track)
  assert.equal(T.linked(p, added).length, 3)
  for (const clip of T.linked(p, added)) assert.equal(clip.start, 3)
  for (const clip of T.linked(p, c)) assert.equal(T.end(clip), 3)
  for (const clip of T.linked(p, right)) assert.equal(clip.start, 13)
  assert.equal(p.tracks.length, 4)
  T.validate(p)
})

test('dropping on a trailing edge uses the available gap before shifting the next cut', () => {
  const { p, c } = sample()
  const right = T.split(p, c, 3)
  T.changeTime(p, right, 2, 'move')
  const picture = { id: 'pic', kind: 'image', audio: [] }
  p.assets.push(picture)
  const added = T.dropAsset(p, picture, 'time', T.end(c), c.track)
  assert.equal(added.start, 3)
  for (const clip of T.linked(p, right)) {
    assert.equal(clip.start, 8)
    assert.equal(clip.offset, 3)
  }
  T.validate(p)
})

test('a timed audio drop fits in a gap and a prepend shifts linked video too', () => {
  const { p, c } = sample()
  const audio = { id: 'fx', kind: 'audio', duration: 2, audio: [{ label: 'FX' }] }
  p.assets.push(audio)
  const target = p.clips[1].track
  T.changeTime(p, c, 5, 'move')
  const gap = T.dropAsset(p, audio, 'time', 1.25, target)
  assert.equal(gap.start, 1.25)
  assert.equal(gap.track, target)
  assert.equal(c.start, 5)
  T.dropAsset(p, audio, 'start', 0, target)
  assert.equal(gap.start, 3.25)
  for (const clip of T.linked(p, c)) assert.equal(clip.start, 7)
  T.validate(p)
})

test('a new track creates dedicated lanes for the picture and each stream', () => {
  const { p, a } = sample()
  const previous = new Set(p.tracks.map((t) => t.id))
  const added = T.dropAsset(p, a, 'new', 11)
  assert.equal(T.track(p, added).kind, 'video')
  const group = T.linked(p, added)
  assert.equal(group.length, 3)
  for (const clip of group) {
    assert.equal(clip.start, 11)
    assert.ok(!previous.has(clip.track))
  }
  const audio = { id: 'fx', kind: 'audio', duration: 2, audio: [{ label: 'FX' }] }
  p.assets.push(audio)
  const first = T.dropAsset(p, audio, 'new')
  assert.equal(T.track(p, first).kind, 'audio')
  assert.equal(first.start, 0)
  assert.equal(p.tracks.length, previous.size + 4)
  T.validate(p)
})

test('locked, incompatible and missing destinations cannot redirect or partially shift a drop', () => {
  const { p, c, a } = sample()
  const mic = p.tracks.at(-1)
  mic.locked = true
  const before = structuredClone(p)
  assert.throws(() => T.dropAsset(p, a, 'start', 0, c.track), /Desbloquea/)
  assert.throws(() => T.dropAsset(p, a, 'end', 0, mic.id), /Desbloquea/)
  assert.throws(() => T.dropAsset(p, a, 'end', 0, p.tracks[2].id), /video/)
  assert.throws(() => T.dropAsset(p, a, 'time', 0, 'missing'), /ausente/)
  assert.deepEqual(p, before)
})

test('a collision on a linked lane or inside an existing clip leaves no side effects', () => {
  const { p, a, c } = sample()
  const audio = { id: 'fx', kind: 'audio', duration: 3, audio: [{ label: 'FX' }] }
  p.assets.push(audio)
  T.insert(p, audio, 10, p.tracks.at(-1).id)
  const before = structuredClone(p)
  assert.throws(() => T.dropAsset(p, a, 'start', 0, c.track), /Ya hay un clip/)
  assert.throws(() => T.dropAsset(p, a, 'time', 5, c.track), /Ya hay un clip/)
  assert.deepEqual(p, before)
})

test('invalid source, stream, crop and track assignments are rejected', () => {
  const { p, c } = sample()
  c.crop = [0.9, 0, 0.08, 0]
  T.validate(p)
  c.crop[2] = 0.09
  assert.throws(() => T.validate(p), /visible/)
  c.crop[0] = -1
  assert.throws(() => T.validate(p), /visible/)
  c.crop[0] = 0
  c.asset = 'missing'
  assert.throws(() => T.validate(p), /ausente/)
  c.asset = 'a'
  p.clips[1].stream = 5
  assert.throws(() => T.validate(p), /compatible/)
  p.clips[1].stream = 0
  c.track = 'missing'
  assert.throws(() => T.validate(p), /Pista/)
})

test('source in-point moves earlier without changing the timeline position at zero', () => {
  const { p, c } = sample()
  T.changeTime(p, c, 3, 'source')
  T.changeTime(p, c, -2, 'source')
  for (const v of T.linked(p, c)) {
    assert.equal(v.start, 0)
    assert.equal(v.duration, 9)
    assert.equal(v.offset, 1)
  }
  T.validate(p)
})

test('removing empty lanes preserves occupied, locked and unique tracks without reusing names', () => {
  const { p } = sample()
  T.newTrack(p, 'video')
  T.newTrack(p, 'video').locked = true
  T.newTrack(p, 'audio')
  assert.equal(T.clearEmptyTracks(p), 2)
  assert.equal(p.tracks.filter((t) => t.kind === 'video').length, 2)
  assert.equal(p.tracks.filter((t) => t.kind === 'text').length, 1)
  assert.equal(p.tracks.filter((t) => t.kind === 'audio').length, 2)
  assert.equal(T.newTrack(p, 'video').name, 'Video 4')
  T.validate(p)
})
