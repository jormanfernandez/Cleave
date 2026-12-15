import { $, api, bytes, dialog, html, icon, modal } from './common'

interface Usage {
  cache: number
  limit: number
  errors: number
  profile: number
  projects: number
  media: number
}

function row(title: string, value: string) {
  return `<div class="tip"><span>${title}</span><b>${value}</b></div>`
}
function panel(usage: Usage, message: string) {
  const { cache, limit, errors, profile, projects, media } = usage
  const percent = Math.min(100, (100 * cache) / limit)
  return `<div class="summary">
    <div class="line"><b>Vistas previas</b><strong>${bytes(cache)} / ${limit / 2 ** 30} GiB</strong></div>
    <div class="progress"><div style="width:${percent}%"></div></div>
    <small>Al llegar al límite, Cleave descarta los archivos más antiguos. También revisa los temporales al abrir un proyecto.</small>
    </div>
    ${row('Diagnósticos de fallos', bytes(errors))}
    ${row('Proyectos y notas', bytes(projects))}
    ${row('Imágenes y medios guardados', bytes(media))}
    ${row('Perfil de Edge de Cleave', bytes(profile))}
    <p>La limpieza elimina vistas previas y diagnósticos. Conserva tus proyectos, medios, exportaciones y el perfil de Edge.</p>
    <small id="storageInfo" role="status">${html(message)}</small>
    <div class="actions"><button class="border" id="clearCache">${icon('Trash2')} Limpiar caché y diagnósticos</button>
    <button class="primary" id="storageDone">Listo</button></div>`
}

export function bindStorage(pause: () => void, reset: () => void) {
  let revision = 0
  async function show(clear = false) {
    const ticket = ++revision
    const title = 'Almacenamiento local'
    modal(
      title,
      '<p id="readingStorage">' +
        (clear ? 'Limpiando temporales…' : 'Calculando el espacio utilizado…') +
        '</p>',
    )
    const visible = () => ticket === revision && dialog.open && !!$('readingStorage')
    try {
      const usage = await api<Usage>(clear ? 'clear-cache' : 'storage')
      if (!visible()) return
      const status = clear
        ? usage.cache + usage.errors === 0
          ? 'Limpieza completada.'
          : 'Algunos archivos siguen en uso.'
        : 'El perfil incluye componentes administrados por Edge.'
      if (clear) reset()
      modal(title, panel(usage, status))
      $('clearCache').onclick = () => void show(true)
      $('storageDone').onclick = () => dialog.close()
    } catch (e) {
      if (visible()) $('readingStorage').textContent = String(e)
    }
  }
  $('storage').onclick = () => {
    pause()
    void show()
  }
  let reported = -Infinity
  function fault() {
    if (performance.now() - reported < 60000) return
    reported = performance.now()
    void api('fault').catch(() => {})
  }
  window.addEventListener('error', fault)
  window.addEventListener('unhandledrejection', fault)
}
