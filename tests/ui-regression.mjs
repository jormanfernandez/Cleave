import assert from 'node:assert/strict'
import { build } from 'esbuild'
import { chromium } from 'playwright-core'
import { insert, project, uid } from '../web/timeline.mjs'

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
      window.hold = location.search ? 'open' : ''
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
  await page.goto(url + '?delay')
  await pending()
  await page.click('#tabNotes')
  await page.fill('#notes', 'Antes de la apertura')
  await release()
  await saved()
  assert.equal((await saves())[0].notes, 'Antes de la apertura')
  assert.notEqual((await saves())[0].id, original.id)

  await page.goto(url)
  await saved()
  for (const width of [780, 1011, 1440]) {
    await page.setViewportSize({ width, height: 900 })
    const fits = await page.evaluate(async () => {
      const mark = document.querySelector('.app-mark')
      await mark.decode()
      const rect = (selector) => document.querySelector(selector).getBoundingClientRect()
      return mark.naturalWidth > 0 && rect('#export').right <= rect('.app-mark').left &&
        rect('.app-mark').right <= innerWidth && rect('#name').right <= rect('#undo').left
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
  assert.deepEqual(await page.evaluate(() => window.activations), [{ id: original.id, token: original.id }])

  await page.click('.tr-clip')
  await page.fill('#caption', 'Título guardado')
  const box = await page.locator('#screen').boundingBox()
  await page.mouse.click(box.x + box.width / 2, box.y + box.height * 0.78)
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
  await saved()
  assert.equal((await saves()).at(-1).id, copy.id)

  const node = await page.locator('.tr-clip').elementHandle()
  await page.click('[data-tool="marker"]')
  await saved()
  assert.deepEqual((await saves()).at(-1).markers, [0])
  assert.equal(await node.evaluate((el) => el.isConnected), true)
  assert.deepEqual(errors, [])
  console.log('OK · Apertura, cancelación, edición, conflicto de guardado y marcadores')
} finally {
  await browser.close()
}
