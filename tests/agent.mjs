import assert from 'node:assert/strict'
import { spawnSync, execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { resolve, join } from 'node:path'
import { insert, validate } from '../web/timeline.mjs'

const exe = resolve(process.argv[2] || 'target/debug/cleave.exe')
mkdirSync('.local', { recursive: true })
const dir = mkdtempSync(resolve('.local/agent-'))
const clip = join(dir, 'prueba con acento á.mp4')
const out = join(dir, 'resultado final.mp4')
const tool = (name, ...args) =>
  execFileSync(resolve('bin', name + '.exe'), ['-v', 'error', ...args], { windowsHide: true })

function run(requests, args) {
  const input = requests.map((r, id) => JSON.stringify({ id, ...r })).join('\n') + '\n'
  const proc = spawnSync(exe, ['--agent', ...args], {
    input, windowsHide: true, encoding: 'utf8', timeout: 40000,
    env: { ...process.env, CLEAVE_TEST_HOME: dir, CLEAVE_FIXTURES: 'invalid', CLEAVE_TEST_OUTPUT: clip },
  })
  assert.ifError(proc.error)
  assert.equal(proc.status, 0, proc.stderr)
  const replies = proc.stdout.trim().split(/\r?\n/).map(line => JSON.parse(line))
  assert.equal(replies.length, requests.length)
  return replies
}

function pixels(t) {
  const frame = tool('ffmpeg', '-ss', String(t), '-i', out, '-frames:v', '1', '-an',
    '-vf', 'crop=300:130:330:15', '-pix_fmt', 'gray', '-f', 'rawvideo', '-')
  assert.equal(frame.length, 300 * 130)
  return frame.filter(n => n > 175).length
}

try {
  tool('ffmpeg', '-f', 'lavfi', '-i', 'color=black:s=640x360:r=30:d=4',
    '-f', 'lavfi', '-i', 'sine=frequency=500:duration=4', '-ac', '2',
    '-c:a', 'aac', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', clip)
  const original = readFileSync(clip)
  const files = ['--input', clip]
  const both = [...files, '--output', out]
  const [caps, imported, draft, missing, forbidden] = run([
    { op: 'capabilities' }, { op: 'import' }, { op: 'draft' },
    { op: 'export' }, { op: 'folder' },
  ], files)
  assert.equal(caps.result.protocol, 1)
  assert.equal(imported.result.assets[0].audio[0].label, 'Audio 1 · 2 ch')
  assert(missing.error && forbidden.error)
  const project = draft.result
  assert.equal(project.assets[0].id, imported.result.assets[0].id)
  assert.equal(project.clips[0].group, project.clips[1].group)
  for (const start of [0.5, 2.5]) {
    const c = insert(project, null, start)
    Object.assign(c, { duration: 1, x: 0.75, y: 0.22, text: 'hello <world>\nqué tal?' })
  }
  validate(project)
  const foreign = structuredClone(project)
  foreign.assets[0].path = join(dir, 'other.mp4')
  const preset = { resolution: 0, encoder: 'cpu', codec: 'h264', mode: 'balanced' }
  const [bad, direct, estimate, started, job, done, exists] = run([
    { op: 'export', project: foreign }, { op: 'export', output: 'override.mp4' },
    { op: 'estimate', project, preset }, { op: 'export', project, preset },
    { op: 'job' }, { op: 'wait' }, { op: 'export', project, preset },
  ], both)
  assert(bad.error && direct.error && exists.error)
  assert.equal(estimate.result.width, 640)
  assert.equal(started.result.state, 'running')
  assert(['running', 'done'].includes(job.result.state))
  assert.equal(done.id, 5)
  assert.equal(done.result.state, 'done', JSON.stringify(done))
  assert.equal(done.result.output, out)
  const info = JSON.parse(tool('ffprobe', '-show_streams', '-of', 'json', out))
  assert.equal(info.streams[0].nb_frames, '120')
  assert.equal(info.streams[1].channels, 2)
  assert.equal(pixels(0.1), 0)
  assert(pixels(1) > 150)
  assert.equal(pixels(2), 0)
  assert(pixels(3) > 150)

  const wrong = join(dir, 'bad.wav')
  assert(run([{ op: 'export', project }], [...files, '--output', wrong])[0].error)
  assert(!existsSync(wrong))
  const cancelled = join(dir, 'cancel.mp4')
  const long = structuredClone(project)
  long.clips = long.clips.filter(c => !c.asset)
  long.clips[1].duration = 3600
  const [begin, cancel, end] = run([
    { op: 'export', project: long, preset }, { op: 'cancel' }, { op: 'wait' },
  ], [...files, '--output', cancelled])
  assert.equal(begin.result.state, 'running')
  assert.equal(cancel.result, true)
  assert.equal(end.result.state, 'cancelled')
  assert(!existsSync(cancelled))
  assert.deepEqual(readFileSync(clip), original)
  console.log('Agent import, draft, scoped export, titles, stereo, cancellation and no overwrite OK')
} finally {
  rmSync(dir, { recursive: true, force: true, maxRetries: 8, retryDelay: 250 })
}
