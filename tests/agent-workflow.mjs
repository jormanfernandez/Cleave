import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { once } from 'node:events'
import { createInterface } from 'node:readline'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync } from 'node:fs'
import { basename, dirname, join, resolve } from 'node:path'

const exe = resolve(process.argv[2] || 'target/debug/cleave.exe')
mkdirSync('.local', { recursive: true })
const base = realpathSync('.local')
const dir = mkdtempSync(join(base, 'workflow-'))
const env = { ...process.env, LOCALAPPDATA: dir, CLEAVE_TEST_HOME: join(dir, 'Cleave') }
const input = join(dir, 'prueba de edición.mp4')
const still = join(dir, 'fotograma ñ.png')
const options = ['--agent', '--input', input, '--output-dir', dir]
const preset = { resolution: 0, encoder: 'cpu', codec: 'h264', mode: 'balanced' }
const tool = (name, ...args) =>
  execFileSync(resolve('bin', name + '.exe'), ['-v', 'error', ...args], { windowsHide: true })
const probe = path => JSON.parse(tool('ffprobe', '-show_streams', '-of', 'json', path)).streams

function connect(args = []) {
  const proc = spawn(exe, [...options, ...args], { windowsHide: true, env })
  const closed = once(proc, 'close')
  proc.stderr.pipe(process.stderr)
  const lines = createInterface({ input: proc.stdout })[Symbol.asyncIterator]()
  const deadline = setTimeout(() => proc.kill(), 90000)
  let id = 0
  return {
    async call(op, args = {}, error = '') {
      proc.stdin.write(JSON.stringify({ id: ++id, op, ...args }) + '\n')
      const line = await lines.next()
      assert(!line.done, 'unexpected exit ' + op)
      const r = JSON.parse(line.value)
      assert.equal(r.id, id)
      if (error) {
        assert(r.error, 'expected ' + error + ' on ' + op)
        assert.equal(r.code, error, r.error)
      } else {
        assert(!r.error, op + ' ' + r.error)
      }
      return r
    },
    async close() {
      proc.stdin.end()
      const [status] = await closed
      clearTimeout(deadline)
      assert.equal(status, 0)
    },
  }
}

async function assets(call) {
  const caps = (await call('capabilities')).result
  const guide = (await call('describe')).result.guide
  for (const op of caps.operations) assert(guide.includes(op), op + ' missing in guide')
  const a = (await call('media.inspect')).result
  assert.equal(a.kind, 'video')
  assert.equal(a.width, 640)
  const { result: s } = await call('media.sample', { from: 0, to: 1, fps: 3, audio: true, crop: [0.25, 0, 0.5, 1], width: 320 })
  assert.equal(s.frames.length, 3)
  assert(existsSync(s.sheet))
  assert.equal(probe(s.frames[1].path)[0].width, 320)
  const audio = probe(s.audio.path)[0]
  assert.equal(audio.channels, 2)
  assert.equal(Number(audio.duration), 1)
  const samples = tool('ffmpeg', '-i', s.audio.path, '-f', 's16le', '-')
  assert(samples.subarray(0, 48000 * 4 * .14).every(b => b === 0))
  assert(samples.subarray(48000 * 4 * .3).some(b => b !== 0))
  const single = (await call('media.sample', { times: [2.121, 3.999] })).result
  assert.equal(single.frames[0].time, 2.1)
  assert(Math.abs(single.frames[1].time - 3.966667) < .00001)
  await call('media.sample', { times: [-1] }, 'OPERATION_FAILED')
  await call('media.sample', { crop: [0.9, 0, 1, 1] }, 'OPERATION_FAILED')
  await call('media.export', { format: 'png', name: '../escape.png' }, 'OPERATION_FAILED')
  await call('media.export', { format: 'png', name: 'CON.png' }, 'OPERATION_FAILED')
  // No video frame starts between 3.999 and 4. The encoder may still emit an audio-only container.
  await call('media.export', { format: 'mp4', name: 'empty.mp4', from: 3.999, to: 4 }, 'OPERATION_FAILED')
  assert(!existsSync(join(dir, 'empty.mp4')))
  const original = (await call('media.export', { format: 'original', name: 'copy.mp4' })).result
  assert.deepEqual(readFileSync(original.path), readFileSync(input))
  await call('media.export', { format: 'original', name: 'copy.mp4' }, 'OUTPUT_EXISTS')
  const image = (await call('media.export', { format: 'png', name: basename(still), time: .7 })).result
  assert.equal(image.asset.kind, 'image')
  assert.equal(image.asset.name, basename(still))
  assert.equal(image.asset.path, still)
  assert.equal(image.bytes, readFileSync(still).length)
  assert.equal(image.asset.width, 640)
  for (const format of ['mp4', 'wav']) {
    const r = await call('media.export', { format, name: 'segment.' + format, from: 1, to: 2 })
    assert(Math.abs(r.result.asset.duration - 1) < .05)
    assert.equal(probe(r.result.path).at(-1).channels, 2)
  }
  return image.media
}

async function edit(call, png) {
  const initial = await call('project.create', { name: 'Sin diálogos', media: 0 })
  assert.equal(initial.result.clipCount, 2)
  const revision = (await call('media.add', { media: png })).revision
  assert.equal((await call('media.add', { media: png })).revision, revision)
  const before = (await call('project.get')).result.project
  assert.equal(before.assets.length, 2)
  assert.equal(before.clips.length, 2)
  await call('media.insert', { media: png, start: 2, duration: .5, newTrack: true })
  const batch = [
    { key: 'uno', text: 'hello!', startFrame: 6, endFrame: 30, x: .3, y: .25, color: '#ffe878' },
    { key: 'dos', text: 'qué tal?\notra línea', start: 1, end: 2 },
  ]
  await call('titles.apply', { revision, items: batch }, 'REVISION_CONFLICT')
  const { result, revision: rev } = await call('titles.apply', { items: batch })
  assert.equal(result.titles.length, 2)
  const sim = await call('titles.apply', { items: [{ key: 'uno', x: 0 }], dryRun: true })
  assert(sim.result.titles[0].clipped)
  assert.equal(sim.revision, rev)
  await call('titles.apply', { items: [{ key: 'uno', text: 'rollback' }, { key: 'dos', start: .8 }] }, 'INVALID_EDIT')
  await call('titles.apply', { items: [{ key: 'uno', star: 1 }] }, 'INVALID_EDIT')
  await call('titles.apply', { items: [{ key: 'uno', x: .5 }], revision: rev })
  const current = (await call('project.get')).result.project
  const one = current.clips.find(c => c.agentKey === 'uno')
  assert.equal(one.id, result.titles[0].id)
  assert.equal(one.text, 'hello!')
  assert.equal(one.color, '#ffe878')
  assert.equal(one.x, .5)
  assert.deepEqual(current.clips.slice(0, 2), before.clips)
  const view = (await call('project.preview', { titles: ['uno','dos'], width: 320 })).result
  assert.deepEqual(view.frames.map(f => f.frame), [6,18,29,30,45,59])
  assert(view.frames.every(f => f.titles.length === 1))
  assert(existsSync(view.sheet))
  const mp4 = (await call('project.preview', { from: .5, to: 2.7, width: 320 })).result.video.path
  assert.equal(probe(mp4)[0].width, 320)
  assert.equal(probe(mp4)[1].channels, 2)
  assert.equal((await call('project.get')).result.project.assets.length, 2)
  const saved = (await call('project.save')).result
  assert.equal(dirname(saved.path), join(dir, 'Cleave', 'Proyectos'))
  assert.equal(saved.projectId, initial.result.projectId)
  return saved.projectId
}

async function roundtrip(id) {
  const flags = ['--input', still, '--project-id', id, '--library']
  const a = connect(flags)
  const b = connect(flags)
  try {
    await a.call('project.open')
    await b.call('project.open')
    await b.call('titles.apply', { items: [{ key: 'dos', remove: true }] })
    const other = await b.call('project.get')
    assert.equal(other.result.project.clips.length, 4)
    await b.call('project.save')
    await a.call('project.save', {}, 'REVISION_CONFLICT')
    const job = (await a.call('export', { name: 'final.mp4', preset })).result
    assert.equal(job.phase, 'preparing')
    await a.call('cancel', { jobId: 'wrong' }, 'UNKNOWN_JOB')
    const done = await a.call('wait', { jobId: job.jobId })
    assert.equal(done.result.state, 'done')
    assert.equal(done.result.engine, 'CPU')
    const checked = await a.call('export.verify', { jobId: job.jobId, checkTitles: true, checkAudio: true })
    assert.equal(checked.result.ok, true, JSON.stringify(checked.result))
    assert.deepEqual(checked.result.audio.signal, [true,true])
    assert.equal(checked.result.titles.length, 2)
    await a.call('export', { name: 'final.mp4' }, 'OUTPUT_EXISTS')
    const target = { ...preset, width: 960, scaler: 'spline', mode: 'target', targetMB: 0.65 }
    const preview = (await a.call('project.preview', { preset: target, times: [0.5], width: 320 })).result
    assert.deepEqual([preview.width, preview.height], [960, 540])
    await a.call('export', { name: 'target.mp4', preset: target })
    assert.equal((await a.call('wait')).result.state, 'done')
    const scaled = (await a.call('export.verify', { checkAudio: true, checkTitles: true })).result
    assert(scaled.ok && !scaled.copied, JSON.stringify(scaled))
    assert.deepEqual([scaled.streams[0].width, scaled.streams[0].height], [960, 540])
    assert.deepEqual(scaled.audio.signal, [true, true])
    assert.equal(scaled.titles.length, 2)
  } finally {
    await a.close()
    await b.close()
  }
}

try {
  tool('ffmpeg', '-f', 'lavfi', '-i', 'testsrc2=s=640x360:r=30:d=4',
    '-itsoffset', '0.208', '-f', 'lavfi', '-i', 'sine=frequency=500:duration=3.792',
    '-ac', '2', '-c:a', 'aac', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', input)
  const original = readFileSync(input)
  const agent = connect(['--library'])
  let projectId
  try {
    const png = await assets(agent.call)
    projectId = await edit(agent.call, png)
  } finally {
    await agent.close()
  }
  await roundtrip(projectId)
  const restricted = connect()
  try {
    await restricted.call('project.save', {}, 'PERMISSION')
    await restricted.call('media.insert', { media: 999 }, 'UNKNOWN_MEDIA')
    await restricted.call('export.verify', {}, 'NOT_READY')
  } finally {
    await restricted.close()
  }
  assert.deepEqual(readFileSync(input), original)
  console.log('Agent workflow OK: samples, assets, revisions, title batch, preview, save, conflict, export, verification')
} finally {
  assert.equal(dirname(realpathSync(dir)), base)
  rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 250 })
}
