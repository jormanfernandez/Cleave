import { tr } from './i18n.mjs'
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
    <div class="line"><b>${tr('previews')}</b><strong>${bytes(cache)} / ${limit / 2 ** 30} GiB</strong></div>
    <div class="progress"><div style="width:${percent}%"></div></div>
    <small>${tr('limit')}</small>
    </div>
    ${row(tr('diagnostics'), bytes(errors))}
    ${row(tr('projectsNotes'), bytes(projects))}
    ${row(tr('savedMedia'), bytes(media))}
    ${row(tr('edge'), bytes(profile))}
    <p>${tr('cleanupHint')}</p>
    <small id="storageInfo" role="status">${html(message)}</small>
    <div class="actions"><button class="border" id="clearCache">${icon('Trash2')} ${tr('clearCache')}</button>
    <button class="primary" id="storageDone">${tr('done')}</button></div>`
}

export function bindStorage(pause: () => void, reset: () => void) {
  let revision = 0
  async function show(clear = false) {
    const ticket = ++revision
    const title = tr('localStorage')
    modal(
      title,
      '<p id="readingStorage">' +
        (clear ? tr('cleaning') : tr('calculating')) +
        '</p>',
    )
    const visible = () => ticket === revision && dialog.open && !!$('readingStorage')
    try {
      const usage = await api<Usage>(clear ? 'clear-cache' : 'storage')
      if (!visible()) return
      const status = clear
        ? usage.cache + usage.errors === 0
          ? tr('cleaned')
          : tr('inUse')
        : tr('edgeHint')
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
