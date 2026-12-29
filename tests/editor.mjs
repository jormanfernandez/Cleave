import { chromium } from 'playwright-core'
import { execFileSync, spawn } from 'node:child_process'
import { once } from 'node:events'
import {
  mkdtempSync,
  mkdirSync,
  existsSync,
  readFileSync,
  readdirSync,
  statSync,
  realpathSync,
  rmSync,
} from 'node:fs'
import { resolve, join, dirname, basename } from 'node:path'
import assert from 'node:assert/strict'
import { testCanvasCrop, testDirect } from './direct.mjs'
import { testLibrary } from './library.mjs'
import { testDrag } from './drag.mjs'
import { testTransitions } from './transitions.mjs'
import { testLanguage, switchLanguage } from './language.mjs'

mkdirSync('.local', { recursive: true })
const dir = mkdtempSync(resolve('.local', 'ui-'))
const output = join(dir, 'salida.mp4')
const source = process.env.CLEAVE_SAMPLE || join(dir, 'prueba.mp4')
const run = (tool, args) =>
  execFileSync(resolve('bin', tool + '.exe'), ['-v', 'error', ...args], {
    encoding: 'utf8',
    windowsHide: true,
  })
if (!existsSync(source)) {
  assert(!process.env.CLEAVE_SAMPLE)
  run('ffmpeg', [
    '-f',
    'lavfi',
    '-i',
    'testsrc2=size=1280x720:rate=30:duration=7',
    '-f',
    'lavfi',
    '-i',
    'sine=frequency=440:duration=7',
    '-c:v',
    'libx264',
    '-c:a',
    'aac',
    source,
  ])
}
const original = statSync(source)
const music = join(dir, 'audio.wav')
const still = join(dir, 'imagen.png')
const short = join(dir, 'clip corto.mp4')
run('ffmpeg', ['-f', 'lavfi', '-i', 'color=c=red:s=160x90:d=1', '-c:v', 'libx264', short])
run('ffmpeg', ['-f', 'lavfi', '-i', 'sine=frequency=880:duration=1.2', music])
run('ffmpeg', ['-f', 'lavfi', '-i', 'color=c=0x148B83:s=512x384', '-frames:v', '1', still])
console.log('Test artifacts', dir)
const child = spawn(resolve('target/debug/cleave.exe'), ['--server'], {
  windowsHide: true,
  env: {
    ...process.env,
    CLEAVE_TEST_HOME: dir,
    CLEAVE_TEST_CLIPBOARD: still,
    CLEAVE_TEST_FRAME_OUTPUT: join(dir, 'captura.png'),
    CLEAVE_TEST_OUTPUT: output,
    CLEAVE_FIXTURES: [source, music, still].join(';'),
  },
})
child.stderr.pipe(process.stderr)
let browser, page
const errors = []
let passed = false
try {
  const url = (await once(child.stdout, 'data'))[0].toString().trim()
  assert.match(url, /^http:\/\/127\.0\.0\.1:\d+\/[a-f0-9]{32}\/$/)
  assert.equal((await fetch(new URL('/', url))).status, 404)
  assert.equal(
    (
      await fetch(url + 'api/list', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', Origin: 'http://untrusted.test' },
        body: 'null',
      })
    ).status,
    404,
  )
  browser = await chromium.launch({ channel: 'msedge', headless: true })
  page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  page.setDefaultTimeout(9000)
  page.on('pageerror', (e) => {
    errors.push(e.message)
    console.error('pageerror', e.message)
  })
  page.on('console', (msg) => {
    if (msg.type() === 'error') console.error(msg.text())
  })
  page.on('response', async (r) => {
    if (r.status() >= 400) console.error(r.url().split('/').slice(-2), (await r.text()).slice(0, 240))
  })
  const click = (s) => page.locator(s).first().click()
  const shot = async (name) => page.screenshot({ path: join(dir, name + '.png') })
  const change = async (s, v) => {
    await page.fill(s, v)
    await page.locator(s).press('Enter')
  }
  await page.goto(url)
  await page.locator('.tr-scroll').waitFor()
  await shot('empty')
  await testLanguage({ page, dir, click, shot })
  await click('#storage')
  await page.locator('#clearCache').waitFor()
  assert.match(await page.innerText('#dialog'), /1 GiB/)
  await click('#storageDone')
  await testDrag({ page, click, still, music, short, shot })
  await click('#start')
  await page.locator('.tr-video .tr-clip').first().waitFor()
  assert.equal(await page.locator('.asset').count(), 3)
  await click('#play')
  await page.waitForFunction(() => document.getElementById('position').value > '00:00:00.400')
  await click('#play')
  await shot('import')
  // Long recordings defer waveform generation until the viewport spans <= 180 seconds.
  const zoomForWave = await page.locator('.tr-audio .tr-expand').count()
  if (zoomForWave) await page.locator('.tr-zoom').fill('600')
  await page.waitForFunction(() => {
    const wave = document.querySelector('.tr-audio canvas')
    return (
      wave &&
      wave
        .getContext('2d')
        .getImageData(0, 0, wave.width, wave.height)
        .data.some((n) => n > 0)
    )
  })
  await shot('waves')
  if (zoomForWave) await click('[data-tool="fit"]')
  await click('#cropEdit')
  await click('[data-ratio="0.5625"]')
  await shot('crop')
  await click('#applyCrop')
  assert.equal(await page.textContent('#ratio span'), '9:16')
  await click('#undo')
  await change('#dur', '3')
  await change('#position', '1')
  await click('[data-tool="split"]')
  assert.equal(await page.locator('.tr-clip').count(), 4)
  await click('#undo')
  assert.equal(await page.locator('.tr-clip').count(), 2)
  await click('#redo')
  await click('#undo')
  await click('#tabProject')
  await click('[data-r="0.5625"]')
  await click('#tabClip')
  await click('#cover')
  await page.uncheck('#fitCanvas')
  await change('#crop0', '3')
  await page.selectOption('#filter', 'vivid')
  await click('#home')
  await page.locator('.asset .here').nth(1).click()
  await click('[data-tool="text"]')
  await page.fill('#caption', 'Cleave · prueba en vertical')
  await page.locator('#caption').blur()
  await change('#dur', '2.9')
  await change('#position', '0.5')
  await page.waitForTimeout(650)
  await shot('portrait')
  await click('#tabNotes')
  await page.fill('#notes', 'Nota de prueba')
  assert.deepEqual(readdirSync(join(dir, 'Proyectos')), [])
  const at = await page.inputValue('#position')
  await switchLanguage(page, 'en')
  assert.equal(await page.inputValue('#position'), at)
  assert.equal(await page.inputValue('#caption'), 'Cleave · prueba en vertical')
  assert.equal(await page.inputValue('#notes'), 'Nota de prueba')
  assert.equal(await page.textContent('#saved'), 'Unsaved')
  assert.match(await page.innerText('#settings'), /Transform/)
  await shot('english')
  await click('#export')
  assert.equal(await page.textContent('#dialog h2'), 'Export video')
  await page.selectOption('#resolution', '720')
  await page.waitForFunction(() => document.getElementById('estimate').textContent.includes('720 × 1280'))
  await shot('export')
  await click('#saveVideo')
  await page.locator('#done').waitFor({ timeout: 90000 })
  assert.equal(await page.textContent('#dialog h2'), 'Video exported')
  assert.match(await page.innerText('#dialog'), /Stereo AAC/)
  console.log(await page.innerText('#dialog'))
  assert(existsSync(output))
  const probe = JSON.parse(run('ffprobe', ['-show_streams', '-show_format', '-of', 'json', output]))
  assert.equal(probe.streams[0].width, 720)
  assert.equal(probe.streams[0].height, 1280)
  assert.equal(probe.streams[1].channels, 2)
  assert.equal(probe.streams[1].codec_name, 'aac')
  assert(Math.abs(Number(probe.format.duration) - 3) < 0.05)
  console.log(
    'MP4',
    probe.streams[0].codec_name,
    probe.streams[0].nb_frames,
    'frames,',
    probe.format.size,
    'bytes',
  )
  await click('#done')
  await switchLanguage(page, 'es')
  assert.equal(await page.innerText('#export'), 'Exportar')
  assert.deepEqual(readdirSync(join(dir, 'Proyectos')), [])
  await page.locator('#notes').press('Control+s')
  assert.equal(await page.inputValue('#saveName'), basename(source).replace(/\.[^.]+$/, ''))
  await page.fill('#saveName', 'Montaje de prueba')
  await click('#saveAs .primary')
  await page.waitForFunction(() => document.getElementById('saved').textContent === 'Guardado')
  await page.reload()
  await page.locator('#start').waitFor()
  await click('#projects')
  await click('.recents [data-id]')
  await page.locator('.tr-text .tr-clip').first().waitFor()
  assert.equal(await page.inputValue('#notes'), 'Nota de prueba')
  assert.equal(await page.locator('.tr-clip').count(), 4)
  await page.locator('.asset .append').nth(2).click()
  await page.waitForFunction(() => document.getElementById('duration').textContent === '00:00:08.000')
  await page.setViewportSize({ width: 1100, height: 680 })
  await page.waitForTimeout(300)
  await shot('small')
  await click('#projects')
  await page.fill('#newName', 'Nuevo proyecto')
  await click('#create button')
  await click('#confirmAction')
  await page.locator('#dialog').waitFor({ state: 'hidden' })
  assert.equal(await page.locator('.asset').count(), 0)
  await click('#projects')
  await page.locator('.recents button').filter({ hasText: 'Nota de prueba' }).click()
  await page.locator('#dialog').waitFor({ state: 'hidden' })
  assert.equal(await page.locator('.asset').count(), 3)
  const list = readdirSync(join(dir, 'Proyectos'))
  assert.equal(list.length, 2)
  const stored = list.map((f) => JSON.parse(readFileSync(join(dir, 'Proyectos', f)))).find((p) => p.notes)
  assert.equal(stored.clips.find((c) => !c.asset).text, 'Cleave · prueba en vertical')
  assert.equal(stored.clips.find((c) => c.filter === 'vivid').crop[0], 0.03)
  assert.equal(statSync(source).mtimeMs, original.mtimeMs)
  await testDirect({ page, dir, click, change, shot, music, still, short, run })
  await page.waitForFunction(() =>
    [...document.querySelectorAll('.asset img')].some((i) => i.naturalWidth > 0),
  )
  const stat = async () =>
    (
      await fetch(url + 'api/storage', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: 'null',
      })
    ).json()
  const before = await stat()
  assert(before.media > 0 && before.projects > 0 && before.cache > 0)
  assert.equal(before.errors, 0)
  await click('#storage')
  await click('#clearCache')
  await page.locator('#storageInfo').waitFor()
  const after = await stat()
  assert.equal(after.cache, 0)
  assert.equal(after.projects, before.projects)
  assert.equal(after.media, before.media)
  await click('#storageDone')
  await testLibrary({ page, dir, click, shot, output })
  await testCanvasCrop({ page, dir, click, change, shot, run, output })
  if (!process.env.CLEAVE_SAMPLE) await testTransitions({ page, click, change, shot, run, output })
  assert.equal(statSync(source).mtimeMs, original.mtimeMs)
  assert.deepEqual(errors, [])
  passed = true
  console.log('Editor OK')
} catch (e) {
  if (page) {
    console.error((await page.locator('body').innerText()).slice(-1000))
    await page.screenshot({ path: join(dir, 'error.png') })
  }
  throw e
} finally {
  await browser?.close()
  if (child.exitCode === null && child.signalCode === null) {
    const ended = once(child, 'exit')
    child.kill()
    await ended
  }
  if (passed && !process.env.CLEAVE_KEEP_TESTS) {
    const path = realpathSync.native(dir)
    assert.equal(dirname(path), realpathSync.native('.local'))
    assert.match(basename(path), /^ui-[a-zA-Z0-9]{6}$/)
    rmSync(path, { recursive: true, maxRetries: 5 })
  }
}
