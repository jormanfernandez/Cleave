import assert from 'node:assert/strict'

async function testScrub(page, click, shot) {
  await click('#home')
  assert(await page.isHidden('#scrub'))
  await click('#fullscreen')
  await page.waitForSelector('#scrub')
  assert(await page.isHidden('#selection'))
  const { x, y, width, height } = await page.locator('#scrub').boundingBox()
  const point = (part) => [x + 8 + (width - 16) * part, y + height / 2]
  await page.mouse.click(...point(0.25))
  await page.mouse.down()
  await page.mouse.move(...point(0.75), { steps: 7 })
  await page.mouse.up()
  assert.equal(await page.inputValue('#position'), '00:00:03.000')
  await page.keyboard.press('Delete')
  await page.keyboard.press('s')
  assert.equal(await page.locator('.tr-video .tr-clip').count(), 2)
  await page.waitForFunction(() => {
    const screen = document.querySelector('#screen')
    const ctx = screen.getContext('2d')
    const right = ctx.getImageData(screen.width * 0.94, screen.height / 2, 1, 1).data
    return right[1] > 100 && right[2] > 100
  })
  await shot('fullscreen')
  await page.keyboard.press('Space')
  await page.waitForFunction(() => document.querySelector('#scrub').valueAsNumber > 3.1)
  await page.mouse.click(...point(0.25))
  await page.waitForFunction(() => {
    const t = document.querySelector('#scrub').valueAsNumber
    return t > 1.1 && t < 2
  })
  await click('#play')
  await page.keyboard.press('End')
  assert.equal(await page.inputValue('#position'), '00:00:04.000')
  await page.keyboard.press('Escape')
  await page.locator('#scrub').waitFor({ state: 'hidden' })
  assert.equal(await page.inputValue('#position'), '00:00:04.000')
}

async function testResume(page, click, change) {
  await change('#position', '3')
  await click('#export')
  await page.selectOption('#mode', 'quality')
  await click('#close')
  // Simulate one decoder that never finishes seeking. Its replacement must
  // resume at the same position, even without receiving a final seeked event.
  await page.evaluate(() => {
    const proto = HTMLMediaElement.prototype
    const original = Object.getOwnPropertyDescriptor(proto, 'seeking')
    let stalled
    Object.defineProperty(proto, 'seeking', {
      configurable: true,
      get() {
        if (!(this instanceof HTMLVideoElement)) return original.get.call(this)
        stalled ??= this
        if (this === stalled) return true
        Object.defineProperty(proto, 'seeking', original)
        window.recovered = true
        return original.get.call(this)
      },
    })
  })
  await click('#play')
  await page.waitForFunction(() => window.recovered && document.querySelector('#position').value > '00:00:03.100')
  await page.waitForFunction(() => document.querySelector('#position').value === '00:00:04.000')
  await click('#play')
  await page.waitForFunction(() => {
    const time = document.querySelector('#position').value
    return time > '00:00:00.100' && time < '00:00:01.500'
  })
  await click('#play')
}

export async function testTransitions({ page, click, change, shot, run, output }) {
  await page.reload()
  await page.setViewportSize({ width: 1440, height: 900 })
  await click('#start')
  await change('#dur', '4')
  await change('#position', '2')
  await click('[data-tool=split]')
  await click('.tr-video .tr-clip')
  await page.selectOption('#transitionIn', 'fade')
  await change('#transitionInTime', '0.6')
  await page.selectOption('#transitionOut', 'wipe')
  await click('#applyCut')
  assert.equal(await page.locator('.tr-audio .tr-transition').count(), 3)
  await click('#undo')
  assert.equal(await page.locator('.tr-audio .tr-transition').count(), 2)
  await click('#redo')
  await page.locator('.tr-video .tr-clip').last().click()
  assert.equal(await page.inputValue('#transitionIn'), 'wipe')
  await page.uncheck('#withSound')
  await page.selectOption('#transitionOut', 'white')
  await click('#end')
  await page.waitForFunction(() => {
    const ctx = document.querySelector('#screen').getContext('2d')
    return ctx.getImageData(10, 10, 1, 1).data[1] > 230
  })
  assert.equal(await page.locator('.tr-audio .tr-transition').count(), 3)
  await page.selectOption('#transitionOut', 'slide')
  await change('#position', '2.25')
  await page.waitForFunction(() => {
    const screen = document.querySelector('#screen')
    const ctx = screen.getContext('2d')
    const left = ctx.getImageData(screen.width * 0.1, screen.height / 2, 1, 1).data
    const right = ctx.getImageData(screen.width * 0.9, screen.height / 2, 1, 1).data
    return left[0] > 100 && right[0] + right[1] + right[2] === 0
  })
  await click('.tr-video .tr-clip')
  await shot('transitions')
  await testScrub(page, click, shot)
  await click('#saveProject')
  await page.fill('#saveName', 'Transiciones')
  await click('#saveAs .primary')
  await page.waitForFunction(() => document.querySelector('#saved').textContent === 'Guardado')
  await page.reload()
  await click('#projects')
  await page.locator('.recents button').filter({ hasText: 'Transiciones' }).click()
  await click('.tr-video .tr-clip')
  assert.equal(await page.inputValue('#transitionInTime'), '0.6')
  assert.equal(await page.inputValue('#transitionOut'), 'wipe')
  await testResume(page, click, change)
  await click('#export')
  await page.selectOption('#codec', 'h264')
  await page.selectOption('#encoder', 'cpu')
  await click('#saveVideo')
  await page.locator('#done').waitFor({ timeout: 90000 })
  assert.match(await page.innerText('#dialog'), /AAC/)
  await click('#done')
  const stats = run('ffmpeg', ['-i', output, '-vf', 'signalstats,metadata=print:key=lavfi.signalstats.YAVG:file=-',
    '-an', '-f', 'null', '-'])
  const luma = [...stats.matchAll(/YAVG=([\d.]+)/g)].map(([, n]) => Number(n))
  const fps = luma.length / 4
  assert(luma[0] < 20 && luma[Math.round(fps)] > 50)
  assert(luma[Math.ceil(2 * fps)] < 25 && luma[Math.round(3 * fps)] > 50)
  assert(luma.at(-1) < 35)
  console.log('Fullscreen seek, playback recovery, transitions, reopening and MP4 OK')
}
