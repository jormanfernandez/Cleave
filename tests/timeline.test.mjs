import { test } from 'node:test'
import assert from 'node:assert/strict'
import * as T from '../web/timeline.mjs'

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
  assert.match(preview(2, 0, layer.id).error, /Desbloqueá/)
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
