import type { Asset, Project } from './types'
import { api, notify } from './common'
import { activeVisuals, visualTime } from './handles'

export type Batch = { assets: Asset[]; errors: string[] }

async function upload(file: File) {
  const response = await fetch('api/upload', {
    method: 'POST',
    body: file,
    headers: { 'Content-Type': 'application/octet-stream', 'X-Cleave-Name': encodeURIComponent(file.name) },
  })
  const result = await response.json()
  if (!response.ok) throw Error(result.error || 'No se pudo pegar el archivo')
  return result as Asset
}

async function paste(files: File[]): Promise<Batch> {
  const refs = files.map(({ name, size }) => ({ name, size }))
  const originals = await api<Batch | null>('paste', { files: refs })
  if (originals) return originals
  const batch: Batch = { assets: [], errors: [] }
  for (const file of files) {
    try {
      batch.assets.push(await upload(file))
    } catch (e) {
      batch.errors.push(file.name + ' · ' + String(e))
    }
  }
  return batch
}

export function onPaste(handler: (get: () => Promise<Batch>) => void) {
  document.addEventListener('paste', (e) => {
    const el = e.target as HTMLElement
    if (
      el.closest(
        'input:not([type="range"]):not([type="checkbox"]),textarea,select,[contenteditable],dialog',
      ) ||
      document.querySelector('dialog[open]')
    )
      return
    const files = Array.from(e.clipboardData?.files ?? [])
    if (!files.length) return
    e.preventDefault()
    handler(() => paste(files))
  })
}

export async function extractFrame(p: Project, selected: string, time: number) {
  const videos = activeVisuals(p, time).filter((c) =>
    p.assets.some((a) => a.id === c.asset && a.kind === 'video'),
  )
  const c = videos.find((c) => c.id === selected) ?? videos[0]
  if (!c) throw Error('Ubicá el cabezal sobre un video visible para extraer un fotograma.')
  const source = p.assets.find((a) => a.id === c.asset)!
  const position = c.offset + visualTime(p, time) - c.start
  const next = Math.min(position, source.duration - 0.5 / (source.fps || 30))
  return api<Asset>('frame', { id: c.asset, time: Math.max(0, next) })
}

export function savePngButton(a: Asset, el: HTMLElement) {
  if (a.kind !== 'image' || !a.path.endsWith(a.id + '.png')) return
  const button = document.createElement('button')
  button.className = 'save-png'
  button.textContent = 'Guardar PNG…'
  button.title = 'Guardar una copia en otra carpeta'
  button.onclick = async () => {
    button.disabled = true
    try {
      const path = await api<string | null>('save-frame', { id: a.id })
      if (path) notify('PNG guardado en ' + path)
    } catch (e) {
      notify(e)
    } finally {
      button.disabled = false
    }
  }
  el.append(button)
}
