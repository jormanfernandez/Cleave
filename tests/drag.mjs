import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { basename } from 'node:path'

async function drag(page, index, target, fraction) {
  const card = page.locator('.asset .thumb').nth(index)
  await card.hover()
  await page.mouse.down()
  const lane = await page.locator(target).first().boundingBox()
  await page.mouse.move(lane.x + (lane.width - 18) * fraction, lane.y + lane.height / 2, { steps: 8 })
  await page.locator('.asset-tip').waitFor()
}

export async function testDrag({ page, click, still, music, short, shot }) {
  const files = [still, music, short].map(path => ({name: basename(path), data: readFileSync(path).toString('base64')}))
  files.push({name:'no-compatible.txt',data:'aG9sYQ=='})
  await page.evaluate((files) => {
    const transfer = new DataTransfer()
    for (const {name, data} of files)
      transfer.items.add(new File([Uint8Array.from(atob(data), (c) => c.charCodeAt(0))], name))
    const target = document.querySelector('.tr-lane')
    for (const type of ['dragenter','dragover','drop']) {
      const e = new DragEvent(type, { dataTransfer: transfer, bubbles: true, cancelable: true })
      target.dispatchEvent(e)
      if (!e.defaultPrevented) throw Error('El navegador no debe abrir el archivo')
      if (document.querySelector('#fileDrop').hidden !== (type === 'drop')) throw Error('Indicador de importación')
    }
  }, files)
  await page.waitForFunction(() => document.querySelectorAll('.asset').length === 3)
  assert.equal(await page.locator('.tr-clip').count(), 0)
  assert.match(await page.innerText('#toast'), /no admitidos/)
  const at = () => page.inputValue('#at')
  await drag(page, 0, '.tr-video .tr-lane', 0.25)
  await page.locator('.tr-drop-preview').waitFor()
  await shot('drop-time')
  const guide = await page.locator('.tr-guide').getAttribute('data-time')
  await page.mouse.up()
  assert.equal(await at(), '00:' + guide)
  assert(Math.abs(Number(guide.split(':').at(-1)) - 7.5) <= 1 / 25)
  assert.equal(await page.locator('.tr-video .tr-clip').count(), 1)

  await drag(page, 1, '.tr-audio .tr-lane', 0.4)
  await page.mouse.up()
  assert.equal(await at(), '00:00:05.000')
  await drag(page, 2, '.tr-video .tr-lane', 0.8)
  await page.locator('.tr-drop-preview.tr-conflict').waitFor()
  await page.mouse.up()
  await drag(page, 1, '.tr-video .tr-lane', 0.1)
  await page.mouse.up()
  assert.equal(await page.locator('.tr-clip').count(), 2)
  await drag(page, 2, '.tr-ruler', 0.4)
  await page.keyboard.press('Escape')
  await page.mouse.up()
  assert.equal(await page.locator('.asset-tip').count(), 0)
  assert.equal(await page.locator('.tr-clip').count(), 2)
  await drag(page, 2, '.tr-ruler', 0.4)
  await page.mouse.up()
  assert.equal(await page.locator('.tr-video').count(), 2)
  assert.equal(await at(), '00:00:05.000')
  await click('#undo')
  assert.equal(await page.locator('.tr-video').count(), 1)
  await click('#closeProject')
  await click('#confirmAction')
  await page.locator('#dialog').waitFor({state:'hidden'})
  assert.equal(await page.locator('.asset').count(), 0)
  console.log('Importación a Medios, arrastre por tiempo, pista nueva, colisiones y cancelación OK')
}
