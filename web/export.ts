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
  $('export').innerHTML = icon('ArrowUpFromLine') + (active ? 'Exportando…' : 'Exportar')
}
function result(job: Job) {
  const done = job.state === 'done'
  const title = done
    ? 'Video exportado'
    : job.state === 'cancelled'
      ? 'Exportación cancelada'
      : 'No se pudo exportar'
  lock(false)
  modal(
    title,
    `<p class="wrap">${html(job.message)}</p>
    ${done ? `<div class="summary wrap">${html(job.output)}</div>` : ''}
    <div class="actions">${done ? `<button class="border" id="folder">${icon('FolderOpen')} Mostrar en carpeta</button>` : ''}<button class="primary" id="done">Cerrar</button></div>`,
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
    'Exportando MP4',
    `<p class="wrap">${html(current?.output)}</p>
    <div class="progress"><div id="bar"></div></div><div class="line"><b id="pct">0 %</b><small>Podés cancelar sin modificar los originales.</small></div>
    <div class="actions"><button class="border" id="stop">Cancelar exportación</button></div>`,
  )
  $('stop').onclick = async () => {
    await api('cancel')
    if ($('stop')) {
      button('stop').disabled = true
      $('stop').textContent = 'Cancelando…'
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
    const suffix = !e.available ? ' · no disponible' : e.experimental ? ' · experimental' : ''
    const option = new Option(e.label + suffix, e.id)
    option.disabled = !e.available
    return option
  })
  select.replaceChildren(
    new Option('Automática · ' + (best?.label ?? 'CPU'), 'auto'),
    ...options,
    new Option('CPU · Software', 'cpu'),
  )
  select.value = selected
  const engine = selected === 'auto' ? best : hardware.find((e) => e.id === selected)
  const hint = $('encoderHint')
  const unavailable = engine && !engine.available
  if (unavailable) {
    hint.textContent = engine.label + ' no está disponible para ' + codec.toUpperCase() + '. Elegí otro motor.'
  } else if (engine?.experimental) {
    hint.textContent = engine.label + ' es experimental. Probá un fragmento corto antes de exportar todo.'
  } else if (selected === 'auto' && !best) {
    hint.textContent = 'Si hay que recodificar, se usará la CPU. La exportación puede tardar más.'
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
    'Exportar video',
    `<div class="pair">
    <label class="stack">Resolución<select id="resolution"><option value="0">Origen · ${resolution}</option><option value="720">720p · HD</option><option value="1080">1080p · Full HD</option><option value="1440">2K · 1440p QHD</option><option value="2160">4K · 2160p UHD</option></select></label>
    <label class="stack">Códec<select id="codec"><option value="auto">Según el original</option><option value="av1">AV1</option><option value="hevc">HEVC / H.265</option><option value="h264">H.264</option></select></label>
    <label class="stack">Perfil<select id="mode"><option value="balanced">Equilibrado</option><option value="quality">Mayor calidad</option><option value="small">Menor tamaño</option></select></label>
    <label class="stack">Codificación<select id="encoder"><option value="auto">Automática</option><option value="cpu">CPU · Software</option></select></label></div>
    <p id="encoderHint" role="status">Comprobando los codificadores disponibles…</p>
    <div class="summary" id="estimate"></div><small>El tamaño es aproximado. La salida es SDR. Con el perfil equilibrado y la codificación automática, Cleave puede copiar el video completo sin recodificar si solo editaste el audio.</small>
    <div class="actions"><button id="back">Cancelar</button><button disabled class="primary" id="saveVideo">${icon('ArrowUpFromLine')} Guardar MP4…</button></div>`,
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
        <p>MP4 · ${est.codec.toUpperCase()} · ${(est.bitrate / 1e6).toFixed(2)} Mb/s · AAC estéreo</p>
        <small>Duración ${clock(T.length(project))}</small>`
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
            'Los títulos superan el presupuesto de memoria. Reducí la resolución o la cantidad de títulos diferentes.',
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
