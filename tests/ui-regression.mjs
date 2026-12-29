import assert from 'node:assert/strict'
import { build } from 'esbuild'
import { chromium } from 'playwright-core'
import { switchLanguage } from './language.mjs'
import { DRAFT_ID, insert, project, uid } from '../web/timeline.mjs'

// Serve the actual UI entirely in memory and control when each simulated disk request completes.
const bundle = await build({ entryPoints: ['web/app.ts'], bundle: true, write: false })
const original = project('Original')
insert(original, null, 0)
const other = project('Otro')
const copy = { conflict: true, name: 'Copia', id: uid() }
const browser = await chromium.launch({ channel: 'msedge', headless: true })
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
page.setDefaultTimeout(5000)
const errors = []
page.on('pageerror', (e) => errors.push(e.message))
const saved = () => page.waitForFunction(() => document.querySelector('#saved').textContent === 'Guardado')
const pending = () => page.waitForFunction(() => !!window.finish)
const hold = (op) => page.evaluate((op) => (window.hold = op), op)
const release = (reply) => page.evaluate((reply) => window.finish(reply), reply)
const saves = () => page.evaluate(() => window.saves)

try {
  await page.route('**/*', (route) => {
    const file = new URL(route.request().url()).pathname.slice(1) || 'index.html'
    if (file === 'app.js')
      return route.fulfill({ contentType: 'application/javascript', body: bundle.outputFiles[0].text })
    if (/^[\w.-]+\.(css|html|ico)$/.test(file)) return route.fulfill({ path: 'web/' + file })
    return route.abort()
  })
  await page.addInitScript(
    ({ original, other }) => {
      window.saves = []
      window.activations = []
      window.hold = ''
      window.fetch = async (url, options) => {
        const op = url.split('/').at(-1)
        const body = JSON.parse(options.body)
        if (op === 'save') window.saves.push(body)
        if (op === 'activate') window.activations.push(body)
        const reply =
          op === 'list'
            ? { projects: [original, other], errors: [] }
            : op === 'open'
              ? { project: body === original.id ? original : other, missing: [], token: body }
              : true
        if (window.hold !== op) return Response.json(reply)
        window.hold = ''
        return new Promise((resolve) => {
          window.finish = (data) => {
            delete window.finish
            resolve(Response.json(data ?? reply))
          }
        })
      }
    },
    { original, other },
  )

  const url = 'http://127.0.0.1:43985/'
  await page.goto(url)
  assert.equal(await page.inputValue('#name'), 'Sin título')
  assert.equal(await page.textContent('#saved'), 'Edición rápida')
  await page.click('#tabNotes')
  await page.fill('#notes', 'Antes de la apertura')
  await page.waitForTimeout(550)
  await page.click('#projects')
  await page.click('[data-id="' + original.id + '"]')
  await page.click('#cancelAction')
  await page.click('#close')
  assert.deepEqual(await saves(), [])
  assert.equal(await page.inputValue('#notes'), 'Antes de la apertura')
  await page.keyboard.press('Control+s')
  await page.fill('#saveName', 'Sin título')
  await page.click('#saveAs .primary')
  await saved()
  assert.equal((await saves())[0].notes, 'Antes de la apertura')
  await switchLanguage(page, 'en')
  assert.equal(await page.inputValue('#name'), 'Sin título')
  assert.equal(await page.textContent('#saved'), 'Saved')
  assert.equal(await page.isDisabled('#saveProject'), true)
  assert.equal((await saves()).length, 1)
  await switchLanguage(page, 'es')
  assert.notEqual((await saves())[0].id, original.id)
  assert.notEqual((await saves())[0].id, DRAFT_ID)

  await page.goto(url)
  await page.click('#projects')
  await page.click('[data-id="' + original.id + '"]')
  await saved()
  for (const width of [780, 1011, 1440]) {
    await page.setViewportSize({ width, height: 900 })
    const fits = await page.evaluate(async () => {
      const mark = document.querySelector('.app-mark')
      await mark.decode()
      const rect = (selector) => document.querySelector(selector).getBoundingClientRect()
      return mark.naturalWidth > 0 && rect('#export').right <= rect('.app-mark').left &&
        rect('.app-mark').right <= innerWidth && rect('#closeProject').right <= rect('#undo').left &&
        rect('#redo').right <= rect('#language').left && rect('#language').right <= rect('#help').left &&
        rect('#projects').right <= rect('#name').left
    })
    assert(fits, 'La marca debe quedar visible sin tapar controles a ' + width + ' px')
  }
  await hold('list')
  await page.click('#projects')
  await pending()
  await page.keyboard.press('Escape')
  await release()
  assert.equal(await page.isVisible('#dialog'), false)
  await hold('open')
  await page.click('#projects')
  await page.click('[data-id="' + other.id + '"]')
  await pending()
  await page.click('#close')
  await release()
  assert.equal(await page.inputValue('#name'), original.name)
  assert.deepEqual(await page.evaluate(() => window.activations), [
    { id: DRAFT_ID, token: '' },
    { id: original.id, token: original.id },
  ])

  await page.click('.tr-clip')
  await page.fill('#caption', 'Título guardado')
  const box = await page.locator('#screen').boundingBox()
  await page.mouse.click(box.x + box.width / 2, box.y + box.height * 0.78)
  await page.waitForTimeout(550)
  assert.deepEqual(await saves(), [])
  await page.click('#projects')
  await page.click('#close')
  assert.deepEqual(await saves(), [])
  await page.click('#saveProject')
  await saved()
  assert.equal((await saves())[0].clips[0].text, 'Título guardado')
  assert.equal(await page.isEnabled('#undo'), true)

  await hold('save')
  await page.click('#tabNotes')
  await page.fill('#notes', 'Primera edición')
  await page.keyboard.press('Control+s')
  await pending()
  await page.fill('#notes', 'Segunda edición')
  await page.keyboard.press('Control+s')
  await page.keyboard.press('Control+s')
  await release(copy)
  await saved()
  assert.deepEqual(
    (await saves()).slice(1).map((p) => [p.id, p.name, p.notes]),
    [
      [original.id, original.name, 'Primera edición'],
      [copy.id, copy.name, 'Segunda edición'],
    ],
  )
  assert.equal(await page.inputValue('#name'), copy.name)
  assert.match(await page.innerText('#toast'), /copia/)
  await page.click('#undo')
  await page.click('#saveProject')
  await saved()
  assert.equal((await saves()).at(-1).id, copy.id)

  const node = await page.locator('.tr-clip').elementHandle()
  await page.click('[data-tool="marker"]')
  await page.click('#saveProject')
  await saved()
  assert.deepEqual((await saves()).at(-1).markers, [0])
  assert.equal(await node.evaluate((el) => el.isConnected), true)
  await node.dispose()

  const capabilities = (codec, preferred) => ({
    width: 1920, height: 1080, codec, bytes: 1000000, bitrate: 2000000, fps: 60,
    encoders: {
      preferred,
      hardware: [
        { id: 'amd', label: 'AMD AMF', available: false, experimental: false },
        { id: 'nvidia', label: 'NVIDIA NVENC', available: preferred === 'nvidia', experimental: true },
        { id: 'intel', label: 'Intel Quick Sync', available: preferred === 'intel', experimental: true },
      ],
    },
  })
  async function finishEstimate(codec, preferred) {
    await pending()
    assert(await page.isDisabled('#saveVideo'))
    await release(capabilities(codec, preferred))
    await page.locator('#estimate[aria-busy="false"]').waitFor({ state: 'attached' })
  }
  async function choose(id, value, codec, preferred) {
    await hold('estimate')
    await page.selectOption(id, value)
    await finishEstimate(codec, preferred)
  }
  await hold('estimate')
  await page.click('#export')
  await finishEstimate('h264', 'nvidia')
  assert.match(await page.innerText('#encoderHint'), /NVIDIA NVENC es experimental/)
  assert(await page.isDisabled('#encoder option[value="amd"]'))
  await choose('#encoder', 'nvidia', 'h264', 'nvidia')
  await choose('#codec', 'av1', 'av1', 'intel')
  assert.equal(await page.inputValue('#encoder'), 'nvidia')
  assert(await page.isDisabled('#saveVideo'))
  assert.match(await page.innerText('#encoderHint'), /no está disponible para AV1/)
  await choose('#encoder', 'intel', 'av1', 'intel')
  assert(await page.isEnabled('#saveVideo'))
  assert.match(await page.innerText('#encoderHint'), /Intel Quick Sync es experimental/)
  await choose('#encoder', 'auto', 'av1', 'cpu')
  assert.match(await page.innerText('#encoderHint'), /CPU/)
  assert(await page.isEnabled('#saveVideo'))
  await choose('#mode', 'target', 'av1', 'intel')
  assert.equal(await page.inputValue('#encoder'), 'auto')
  assert.match(await page.innerText('#autoEncoder'), /Intel Quick Sync/)
  assert.match(await page.innerText('#encoderHint'), /Intel Quick Sync es experimental/)
  assert.match(await page.innerText('#estimateHint'), /GPU/)
  await choose('#codec', 'h264', 'h264', 'nvidia')
  assert.match(await page.innerText('#autoEncoder'), /NVIDIA NVENC/)
  assert.match(await page.innerText('#encoderHint'), /NVIDIA NVENC es experimental/)
  await choose('#codec', 'hevc', 'hevc', 'cpu')
  assert.match(await page.innerText('#autoEncoder'), /CPU · 2 pasadas/)
  assert.match(await page.innerText('#estimateHint'), /CPU/)
  assert.match(await page.innerText('#encoderHint'), /No hay una GPU compatible/)
  assert(await page.isEnabled('#saveVideo'))
  await choose('#codec', 'av1', 'av1', 'intel')
  await choose('#encoder', 'intel', 'av1', 'intel')
  await choose('#codec', 'h264', 'h264', 'nvidia')
  assert(await page.isDisabled('#saveVideo'))
  await choose('#encoder', 'nvidia', 'h264', 'nvidia')
  assert.match(await page.innerText('#encoderHint'), /NVIDIA NVENC es experimental/)
  await choose('#mode', 'balanced', 'h264', 'nvidia')
  assert.equal(await page.inputValue('#encoder'), 'auto')
  await choose('#mode', 'target', 'h264', 'nvidia')
  assert.equal(await page.inputValue('#encoder'), 'nvidia')
  assert(await page.isEnabled('#saveVideo'))
  await page.click('#back')
  await hold('estimate')
  await page.click('#export')
  await pending()
  await page.click('#close')
  await release(capabilities('av1', 'intel'))
  assert(await page.isHidden('#dialog'))
  assert.equal(await page.getAttribute('#estimate', 'aria-busy'), 'true')
  assert.deepEqual(errors, [])
  console.log('OK · Apertura, cancelación, edición, guardado, marcadores y selección de GPU')
} finally {
  await browser.close()
}
