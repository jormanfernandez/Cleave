import {
  Save,
  createElement,
  HardDrive,
  Trash2,
  Camera,
  Scaling,
  Download,
  FolderOpen,
  ChevronDown,
  Undo2,
  Redo2,
  Keyboard,
  ArrowUpFromLine,
  Files,
  NotebookPen,
  Plus,
  Maximize,
  FolderPlus,
  SkipBack,
  SkipForward,
  StepBack,
  StepForward,
  Play,
  Pause,
  Proportions,
  SlidersHorizontal,
  Settings2,
  X,
  Music2,
  FileVideo,
  Image,
  Film,
  PlusCircle,
  ArrowRightToLine,
  Check,
  Clock3,
  Crop,
  Volume2,
  Palette,
  Move,
  Type,
  Layers,
  RotateCcw,
  Link2,
  Info,
  Folder,
  Scissors,
  FilePlus2,
} from 'lucide'

const icons = {
  Save,
  HardDrive,
  Trash2,
  Camera,
  Scaling,
  Download,
  FolderOpen,
  ChevronDown,
  Undo2,
  Redo2,
  Keyboard,
  ArrowUpFromLine,
  Files,
  NotebookPen,
  Plus,
  Maximize,
  FolderPlus,
  SkipBack,
  SkipForward,
  StepBack,
  StepForward,
  Play,
  Pause,
  Proportions,
  SlidersHorizontal,
  Settings2,
  X,
  Music2,
  FileVideo,
  Image,
  Film,
  PlusCircle,
  ArrowRightToLine,
  Check,
  Clock3,
  Crop,
  Volume2,
  Palette,
  Move,
  Type,
  Layers,
  RotateCcw,
  Link2,
  Info,
  Folder,
  Scissors,
  FilePlus2,
}

export const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T
export const input = (id: string) => $<HTMLInputElement>(id)
export function icon(name: keyof typeof icons) {
  return createElement(icons[name]).outerHTML
}
export function bindIcons() {
  document.querySelectorAll<HTMLElement>('[data-i]').forEach((el) => {
    el.outerHTML = icon(el.dataset.i as keyof typeof icons)
  })
  document
    .querySelectorAll('button[title]')
    .forEach((el) => el.setAttribute('aria-label', el.getAttribute('title')!))
}
export const html = (v: unknown) =>
  String(v)
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;')
export async function api<T = unknown>(op: string, payload: unknown = null): Promise<T> {
  const res = await fetch('api/' + op, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  })
  const data = await res.json()
  if (!res.ok) throw Error(data.error || 'No se pudo completar la operación')
  return data
}

export function bytes(n: number) {
  const i = n >= 1e9 ? 3 : n >= 1e6 ? 2 : n >= 1e3 ? 1 : 0
  return (
    (n / 1000 ** i).toLocaleString('es-AR', { maximumFractionDigits: 1 }) + ' ' + ['B', 'KB', 'MB', 'GB'][i]
  )
}
export function clock(n: number) {
  const ms = Math.round(n * 1000),
    s = Math.floor(ms / 1000)
  return (
    [Math.floor(s / 3600), Math.floor(s / 60) % 60, s % 60].map((v) => String(v).padStart(2, '0')).join(':') +
    '.' +
    String(ms % 1000).padStart(3, '0')
  )
}
export function seconds(value: string) {
  const parts = value.trim().replace(',', '.').split(':')
  if (parts.length > 3 || !parts.every((s) => /^\d+(\.\d+)?$/.test(s)))
    throw Error('Usá segundos o el formato hh:mm:ss.mmm')
  const time = parts.reduce((n, s) => n * 60 + Number(s), 0)
  if (time > 86400) throw Error('Tiempo fuera de rango')
  return time
}
let timeout = 0
export function notify(message: unknown) {
  const node = $('toast')
  node.textContent = message instanceof Error ? message.message : String(message)
  node.hidden = false
  window.clearTimeout(timeout)
  timeout = window.setTimeout(() => (node.hidden = true), 5100)
}
export const dialog = $<HTMLDialogElement>('dialog')
export function modal(title: string, body: string) {
  dialog.querySelector('h2')!.textContent = title
  $('body').innerHTML = body
  if (!dialog.open) dialog.showModal()
}
export const formats: [string, number][] = [
  ['Original', 0],
  ['16:9', 16 / 9],
  ['9:16', 9 / 16],
  ['1:1', 1],
  ['4:5', 4 / 5],
  ['21:9', 21 / 9],
]
export function ratioLabel(r: number) {
  return formats.find((f) => Math.abs(f[1] - r) < 1e-6)?.[0] || 'Manual'
}
export const videoRate = (fps: number) => Number(fps.toFixed(2)) + ' fps'
