import { tr } from './i18n.mjs'
import type { Project, Preset, Job } from './types'
import { $, api, bytes, clock, dialog, html, icon, input, modal, videoRate } from './common'
import { titlePng } from './preview'
import * as T from './timeline.mjs'

interface Encoder {
  id: 'amd' | 'nvidia' | 'intel'
  label: string
  experimental: boolean
  available: boolean
}
interface Estimate {
  width: number
  height: number
  codec: string
  bitrate: number
  bytes: number
  fps: number
  encoders: { preferred: Encoder['id'] | 'cpu'; hardware: Encoder[] }
}
let busy = false
let current: Job | undefined
let request = 0
export function exporting() {
  return busy
}
const button = (id: string) => $<HTMLButtonElement>(id)
function lock(active: boolean) {
  busy = active
  button('close').disabled = active
  $('export').querySelector('span')!.textContent = active ? tr('exporting') : tr('export')
}
function result(job: Job) {
  const done = job.state === 'done'
  const title = done
    ? tr('exportSuccess')
    : job.state === 'cancelled'
      ? tr('exportCancelled')
      : tr('exportFailed')
  lock(false)
  modal(
    title,
    `<p class="wrap">${html(job.message)}</p>
    ${done ? `<div class="summary wrap">${html(job.output)}</div>` : ''}
    <div class="actions">${done ? `<button class="border" id="folder">${icon('FolderOpen')} ${tr('showFolder')}</button>` : ''}<button class="primary" id="done">${tr('close')}</button></div>`,
  )
  $('done').onclick = () => dialog.close()
  if (done) $('folder').onclick = () => void api('folder')
}
async function poll() {
  try {
    current = await api<Job>('job')
    if (current.state !== 'running') return result(current)
    const percent = Math.floor(current.progress * 100)
    $('bar').style.width = percent + '%'
    $('pct').textContent = percent + ' %'
    window.setTimeout(poll, 500)
  } catch (e) {
    failure(e)
  }
}
function failure(e: unknown) {
  result({ state: 'error', message: e instanceof Error ? e.message : String(e), output: '', progress: 0 })
}
function progress() {
  lock(true)
  modal(
    tr('exportingMP4'),
    `<p class="wrap">${html(current?.output)}</p>
    <div class="progress"><div id="bar"></div></div><div class="line"><b id="pct">0 %</b><small>${tr('safeCancel')}</small></div>
    <div class="actions"><button class="border" id="stop">${tr('cancelExport')}</button></div>`,
  )
  $('stop').onclick = async () => {
    await api('cancel')
    if ($('stop')) {
      button('stop').disabled = true
      $('stop').textContent = tr('cancelling')
    }
  }
  void poll()
}
function preset(): Preset {
  return {
    resolution: +input('resolution').value,
    encoder: input('encoder').value,
    codec: input('codec').value,
    mode: input('mode').value,
  }
}

function updateEncoders({ encoders: { preferred, hardware }, codec }: Estimate) {
  const select = $<HTMLSelectElement>('encoder')
  const selected = select.value
  const best = hardware.find((e) => e.id === preferred)
  const options = hardware.map((e) => {
    const suffix = !e.available ? tr('unavailable') : e.experimental ? ' · experimental' : ''
    const option = new Option(e.label + suffix, e.id)
    option.disabled = !e.available
    return option
  })
  select.replaceChildren(
    new Option(tr('auto') + ' · ' + (best?.label ?? 'CPU'), 'auto'),
    ...options,
    new Option('CPU · Software', 'cpu'),
  )
  select.value = selected
  const engine = selected === 'auto' ? best : hardware.find((e) => e.id === selected)
  const hint = $('encoderHint')
  const unavailable = engine && !engine.available
  if (unavailable) {
    hint.textContent = tr('engineUnavailable', engine.label, codec.toUpperCase())
  } else if (engine?.experimental) {
    hint.textContent = tr('experimental', engine.label)
  } else if (selected === 'auto' && !best) {
    hint.textContent = tr('cpuFallback')
  } else {
    hint.textContent = ''
  }
  hint.hidden = !hint.textContent
  return !unavailable
}

export function showExport(project: Project) {
  if (busy) return
  const resolution = T.dimensions(project).join(' × ')
  modal(
    tr('exportVideo'),
    `<div class="pair">
    <label class="stack">${tr('resolution')}<select id="resolution"><option value="0">${tr('source')} · ${resolution}</option><option value="720">720p · HD</option><option value="1080">1080p · Full HD</option><option value="1440">2K · 1440p QHD</option><option value="2160">4K · 2160p UHD</option></select></label>
    <label class="stack">${tr('codec')}<select id="codec"><option value="auto">${tr('matchSource')}</option><option value="av1">AV1</option><option value="hevc">HEVC / H.265</option><option value="h264">H.264</option></select></label>
    <label class="stack">${tr('profile')}<select id="mode"><option value="balanced">${tr('balanced')}</option><option value="quality">${tr('quality')}</option><option value="small">${tr('small')}</option></select></label>
    <label class="stack">${tr('encoder')}<select id="encoder"><option value="auto">${tr('auto')}</option><option value="cpu">CPU · Software</option></select></label></div>
    <p id="encoderHint" role="status">${tr('checking')}</p>
    <div class="summary" id="estimate"></div><small>${tr('estimateHint')}</small>
    <div class="actions"><button id="back">${tr('cancel')}</button><button disabled class="primary" id="saveVideo">${icon('ArrowUpFromLine')} ${tr('saveMP4')}</button></div>`,
  )
  const update = async () => {
    const id = ++request
    button('saveVideo').disabled = true
    $('estimate').setAttribute('aria-busy', 'true')
    try {
      const est = await api<Estimate>('estimate', { project, preset: preset(), titles: {} })
      if (id !== request || !$('estimate')) return
      const valid = updateEncoders(est)
      $('estimate').innerHTML =
        `<div class="line"><b>${est.width} × ${est.height} · ${videoRate(est.fps)}</b><strong>≈ ${bytes(est.bytes)}</strong></div>
        <p>MP4 · ${est.codec.toUpperCase()} · ${(est.bitrate / 1e6).toFixed(2)} Mb/s · ${tr('stereo')}</p>
        <small>${tr('duration')} ${clock(T.length(project))}</small>`
      button('saveVideo').disabled = !valid
    } catch (e) {
      if (id === request && $('estimate')) {
        $('encoderHint').hidden = true
        $('estimate').textContent = String(e)
      }
    } finally {
      if (id === request && $('estimate')) $('estimate').setAttribute('aria-busy', 'false')
    }
  }
  dialog.querySelectorAll('select').forEach((el) => (el.onchange = update))
  $('back').onclick = () => dialog.close()
  $('saveVideo').onclick = async () => {
    const options = preset(),
      [w, h] = T.dimensions(project, options.resolution)
    button('saveVideo').disabled = true
    lock(true)
    try {
      const titles: Record<string, string> = {}
      const regions: Record<string, number[]> = {}
      const seen = new Map<string, string>()
      let bytesUsed = 0
      for (const c of project.clips) {
        if (c.asset || T.track(project, c).muted) continue
        const shape = JSON.stringify([c.text, c.size, c.zoom, c.x, c.y, c.color, c.box])
        const previous = seen.get(shape)
        if (previous) {
          titles[c.id] = '@' + previous
          continue
        }
        const { png, region } = await titlePng(c, w, h)
        regions[c.id] = region
        bytesUsed += png.length
        if (bytesUsed > 48 * 1024 * 1024)
          throw Error(
            tr('titlesTooLarge'),
          )
        titles[c.id] = png
        seen.set(shape, c.id)
      }
      current = await api<Job | undefined>('export', { project, preset: options, titles, regions })
      if (current) progress()
      else {
        lock(false)
        button('saveVideo').disabled = false
      }
    } catch (e) {
      failure(e)
    }
  }
  void update()
}
