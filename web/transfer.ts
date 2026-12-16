import type { Asset, Project } from './types'
import { $, api, dialog, notify } from './common'
import { native, stageDrop } from './desktop'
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
  return uploadBatch(files)
}

async function uploadBatch(files: File[]): Promise<Batch> {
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

async function fromExplorer(files: File[]): Promise<Batch> {
  if (!files.length) throw Error('Soltá archivos de video, imagen o audio. Las carpetas no se importan.')
  if (files.length > 4096) throw Error('Soltá hasta 4096 archivos por vez.')
  if (native?.postMessageWithAdditionalObjects) {
    const token = await stageDrop(native, files)
    return api<Batch>('drop', token)
  }
  // Edge running outside WebView2 cannot expose local paths. Reuse the streaming paste path.
  const extensions = new Set(await api<string[]>('extensions'))
  const allowed = files.filter((f) => f.size && extensions.has(f.name.split('.').pop()!.toLowerCase()))
  const result = await uploadBatch(allowed)
  if (allowed.length !== files.length)
    result.errors.push('Se omitieron archivos vacíos o de formatos no admitidos.')
  return result
}

export function onFileDrop(handler: (get: () => Promise<Batch>) => void) {
  const overlay = $('fileDrop')
  const blocked = () => dialog.open || $<HTMLButtonElement>('import').disabled
  const hide = () => { overlay.hidden = true }
  const over = (e: DragEvent) => {
    if (!e.dataTransfer?.types.includes('Files')) return
    e.preventDefault()
    overlay.hidden = blocked()
    e.dataTransfer.dropEffect = overlay.hidden ? 'none' : 'copy'
  }
  document.addEventListener('dragenter', over, true)
  document.addEventListener('dragover', over, true)
  document.addEventListener('dragleave', (e) => {
    if (!e.relatedTarget) hide()
  }, true)
  window.addEventListener('blur', hide)
  document.addEventListener('dragend', hide)
  document.addEventListener('drop', (e) => {
    hide()
    if (!e.dataTransfer?.types.includes('Files')) return
    e.preventDefault()
    e.stopPropagation()
    if (blocked()) return
    const files = Array.from(e.dataTransfer.items)
      .filter((item) => item.kind === 'file' && !item.webkitGetAsEntry()?.isDirectory)
      .map((item) => item.getAsFile())
      .filter((file): file is File => !!file)
    handler(() => fromExplorer(files))
  }, true)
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
