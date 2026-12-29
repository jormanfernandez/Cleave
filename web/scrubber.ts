import { $, clock, icon, input, notify } from './common'
import { tr } from './i18n.mjs'
import { clamp, frame } from './timeline.mjs'
import type { Preview } from './preview'
import type { Project } from './types'

const slider = input('scrub')

export function scrubPosition(time: number) {
  if (!document.fullscreenElement) return
  slider.valueAsNumber = Math.min(time, +slider.max)
  slider.style.setProperty('--played', (100 * slider.valueAsNumber / +slider.max || 0) + '%')
  slider.setAttribute('aria-valuetext', clock(slider.valueAsNumber))
}

export function bindScrubber(preview: Preview, project: () => Project, time: () => number) {
  const hint = $('scrubTime')
  const button = $('fullscreen')
  let resume = false
  const position = (value: number) =>
    value >= +slider.max ? +slider.max : Math.min(+slider.max, frame(project(), value))

  button.onclick = () => void (document.fullscreenElement
    ? document.exitFullscreen()
    : document.querySelector('.monitor')!.requestFullscreen()).catch(notify)
  document.addEventListener('fullscreenchange', () => {
    const full = !!document.fullscreenElement
    const container = document.fullscreenElement ?? document.body
    container.append($('toast'))
    button.innerHTML = icon(full ? 'Minimize' : 'Maximize')
    button.title = tr(full ? 'exitFullscreen' : 'fullscreen')
    button.setAttribute('aria-label', button.title)
    scrubPosition(time())
    if (!full) {
      resume = false
      hint.hidden = true
      slider.blur()
    }
  })
  slider.onpointermove = (event) => {
    const box = slider.getBoundingClientRect()
    const x = event.clientX - box.left
    const fraction = clamp((x - 8) / (box.width - 16), 0, 1)
    hint.textContent = clock(position(fraction * +slider.max))
    hint.style.left = clamp(x, 54, box.width - 54) + 'px'
    hint.hidden = false
  }
  slider.onpointerleave = () => (hint.hidden = true)
  slider.onpointerdown = (event) => {
    if (!event.isPrimary || event.button !== 0) return
    resume = preview.playing
    preview.pause()
    slider.setPointerCapture(event.pointerId)
  }
  slider.oninput = () => preview.seek(position(slider.valueAsNumber))
  slider.onlostpointercapture = () => {
    if (resume && !preview.playing && time() < +slider.max && !document.hidden) preview.toggle()
    resume = false
  }
}
