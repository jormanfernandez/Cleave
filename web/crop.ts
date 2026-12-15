import type { Asset, Clip } from './types'
import { clamp } from './timeline.mjs'
import { $, dialog, formats, input, modal } from './common'

export function cropEditor(
  asset: Asset,
  clip: Clip,
  source: CanvasImageSource,
  apply: (crop: number[], ratio: number) => void,
) {
  modal(
    'Recortar imagen',
    `<div id="cropOptions">${formats.map(([label, r]) => `<button data-ratio="${r}">${label}</button>`).join('')}</div>
    <div class="cropZone"><canvas id="cropImage"></canvas><div id="cropRect">
    ${['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'].map((d) => `<i data-h="${d}" style="cursor:${d}-resize"></i>`).join('')}</div></div>
    <div class="line"><small>Arrastrá los bordes para recortar o el centro para mover.</small><b id="measure"></b></div>
    <div class="actions"><label><input type="checkbox" id="match"> Usar esta proporción en todo el proyecto</label>
    <span class="grow"></span><button id="cancelCrop">Cancelar</button><button class="primary" id="applyCrop">Aplicar</button></div>`,
  )
  const canvas = $<HTMLCanvasElement>('cropImage')
  const box = $('cropRect')
  const { width: w, height: h } = asset
  const scale = Math.min(1500 / w, 980 / h)
  canvas.width = Math.round(w * scale)
  canvas.height = Math.round(h * scale)
  canvas.getContext('2d')!.drawImage(source, 0, 0, canvas.width, canvas.height)
  const zone = canvas.parentElement!
  zone.style.width = `min(100%, ${(57 * w) / h}vh)`
  let [l, t, r, b] = clip.crop
  r = 1 - r
  b = 1 - b
  const paint = () => {
    Object.assign(box.style, {
      left: l * 100 + '%',
      top: t * 100 + '%',
      width: (r - l) * 100 + '%',
      height: (b - t) * 100 + '%',
    })
    $('measure').textContent = Math.round(w * (r - l)) + ' × ' + Math.round(h * (b - t))
  }
  paint()
  dialog.querySelectorAll<HTMLButtonElement>('[data-ratio]').forEach(
    (btn) =>
      (btn.onclick = () => {
        const ratio = Number(btn.dataset.ratio) || w / h
        const k = (ratio * h) / w
        l = (1 - Math.min(1, k)) / 2
        t = (1 - Math.min(1, 1 / k)) / 2
        r = 1 - l
        b = 1 - t
        input('match').checked = true
        paint()
      }),
  )
  box.onpointerdown = (e) => {
    e.preventDefault()
    const edge = (e.target as HTMLElement).dataset.h
    const { width, height } = canvas.getBoundingClientRect()
    const [x, y, u, v] = [l, t, r, b]
    box.setPointerCapture(e.pointerId)
    box.onpointermove = (event) => {
      const dx = (event.clientX - e.clientX) / width,
        dy = (event.clientY - e.clientY) / height
      if (edge) {
        if (edge.includes('w')) l = clamp(x + dx, 0, u - 0.021)
        if (edge.includes('e')) r = clamp(u + dx, x + 0.021, 1)
        if (edge.includes('n')) t = clamp(y + dy, 0, v - 0.021)
        if (edge.includes('s')) b = clamp(v + dy, y + 0.021, 1)
      } else {
        const sx = clamp(dx, -x, 1 - u),
          sy = clamp(dy, -y, 1 - v)
        l = x + sx
        r = u + sx
        t = y + sy
        b = v + sy
      }
      paint()
    }
    box.onlostpointercapture = () => (box.onpointermove = null)
  }
  $('cancelCrop').onclick = () => dialog.close()
  $('applyCrop').onclick = () => {
    const ratio = input('match').checked ? (w * (r - l)) / (h * (b - t)) : 0
    dialog.close()
    apply([l, t, 1 - r, 1 - b], ratio)
  }
}
