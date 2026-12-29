import { tr } from './i18n.mjs'
import type { Project, Preset, Job } from './types'
import { $, api, bytes, clock, dialog, html, icon, input, modal, videoRate } from './common'
import { titleImages } from './titleImages'
import { bindSettings, settingsMarkup } from './exportSettings'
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
  bitrate: number | null
  bytes: number | null
  fps: number
  encoders: { preferred: Encoder['id'] | 'cpu'; hardware: Encoder[] }
}
let busy = false
let current: Job | undefined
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
    $('phase').textContent = current.message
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
    <b id="phase" role="status">${html(current?.message)}</b>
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
function updateEncoders({ encoders: { preferred, hardware }, codec }: Estimate, target: boolean) {
  const select = $<HTMLSelectElement>('encoder')
  if (select.disabled) {
    $('encoderHint').hidden = true
    return true
  }
  const selected = select.value
  const best = hardware.find((e) => e.id === preferred && e.available)
  const options = hardware.map((e) => {
    const suffix = !e.available ? tr('unavailable') : e.experimental ? ' · experimental' : ''
    const option = new Option(e.label + suffix, e.id)
    option.disabled = !e.available
    return option
  })
  const auto = $('autoEncoder')
  auto.textContent = tr('auto') + ' · ' + (best?.label ?? (target ? tr('cpuPasses') : 'CPU'))
  select.replaceChildren(auto, ...options, $('cpuEncoder'))
  select.value = selected
  const engine = selected === 'auto' ? best : hardware.find((e) => e.id === selected)
  if (target) $('estimateHint').textContent = tr(engine ? 'gpuTargetHint' : 'twoPassHint')
  const hint = $('encoderHint')
  const unavailable = engine && !engine.available
  if (unavailable) {
    hint.textContent = tr('engineUnavailable', engine.label, codec.toUpperCase())
  } else if (engine?.experimental) {
    hint.textContent = tr('experimental', engine.label)
  } else if (selected === 'auto' && !best) {
    hint.textContent = tr(target ? 'targetFallback' : 'cpuFallback')
  } else {
    hint.textContent = ''
  }
  hint.hidden = !hint.textContent
  return !unavailable
}

function showEstimate(est: Estimate, options: Preset, duration: number) {
  const size = est.bytes === null ? tr('variableSize') : '≈ ' + bytes(est.bytes)
  const rate = est.bitrate === null ? '' : (est.bitrate / 1e6).toFixed(2) + ' Mb/s · '
  const lowRate = options.mode === 'target' && est.bitrate !== null &&
    est.bitrate / (est.width * est.height * est.fps) < 0.04
  const panel = $('estimate')
  if (est.bytes !== null && options.mode !== 'target') panel.dataset.bytes = String(est.bytes)
  panel.innerHTML =
    `<div class="line"><b>${est.width} × ${est.height} · ${videoRate(est.fps)}</b><strong>${size}</strong></div>
    <p>MP4 · ${est.codec.toUpperCase()} · ${rate}${tr('stereo')}</p>
    <small>${tr('duration')} ${clock(duration)}</small>
    ${lowRate ? `<p class="rate-warning">${tr('lowRate')}</p>` : ''}`
}

export function showExport(project: Project) {
  if (busy) return
  modal(
    tr('exportVideo'),
    `${settingsMarkup(project)}
    <p id="encoderHint" role="status">${tr('checking')}</p>
    <div class="summary" id="estimate" role="status"></div><small id="estimateHint">${tr('estimateHint')}</small>
    <div class="actions"><button id="back">${tr('cancel')}</button><button disabled class="primary" id="saveVideo">${icon('ArrowUpFromLine')} ${tr('saveMP4')}</button></div>`,
  )
  let timer = 0
  let request = 0
  const panel = $('estimate')
  const visible = (id: number) => id === request && dialog.open && panel.isConnected
  dialog.addEventListener('close', () => {
    ++request
    window.clearTimeout(timer)
  }, { once: true })
  let ready: { options: Preset; size: [number, number] } | undefined
  function update(typing = false) {
    window.clearTimeout(timer)
    const id = ++request
    ready = undefined
    button('saveVideo').disabled = true
    $('estimate').setAttribute('aria-busy', 'true')
    if (typing) timer = window.setTimeout(() => void estimate(id), 180)
    else void estimate(id)
  }
  async function estimate(id: number) {
    if (!visible(id)) return
    try {
      const options = preset()
      const est = await api<Estimate>('estimate', { project, preset: options, titles: {} })
      if (!visible(id)) return
      const valid = updateEncoders(est, options.mode === 'target')
      showEstimate(est, options, T.length(project))
      if (valid) ready = { options, size: [est.width, est.height] }
      button('saveVideo').disabled = !valid
    } catch (e) {
      if (visible(id)) {
        $('encoderHint').hidden = true
        $('estimate').textContent = e instanceof Error ? e.message : String(e)
      }
    } finally {
      if (visible(id)) panel.setAttribute('aria-busy', 'false')
    }
  }
  const preset = bindSettings(project, update)
  $('back').onclick = () => dialog.close()
  $('saveVideo').onclick = async () => {
    if (!ready || busy) return
    const { options, size } = ready
    button('saveVideo').disabled = true
    $<HTMLFieldSetElement>('exportSettings').disabled = button('back').disabled = true
    lock(true)
    try {
      const { titles, regions } = await titleImages(project, size)
      current = await api<Job | undefined>('export', { project, preset: options, titles, regions })
      if (current) progress()
      else {
        lock(false)
        $<HTMLFieldSetElement>('exportSettings').disabled = button('back').disabled = button('saveVideo').disabled = false
      }
    } catch (e) {
      failure(e)
    }
  }
  void update()
}
