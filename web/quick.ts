import {
  ArrowRightToLine,
  FolderOpen,
  ListPlus,
  PlusCircle,
  LocateFixed,
  ArrowLeft,
  Bookmark,
  Camera,
  Check,
  ChevronRight,
  Crop,
  Eraser,
  Move,
  Palette,
  PenLine,
  RotateCcw,
  Scan,
  Scissors,
  SquareSplitHorizontal,
  Trash2,
  Type,
  Unlink,
  UnfoldHorizontal,
  createElement,
} from 'lucide'
import { clock, html } from './common'
import { activeVisuals } from './handles'
import * as T from './timeline.mjs'
import type { Asset, Clip, Project, Track } from './types'

export interface QuickHost {
  mediaAction: (key: string, asset?: Asset) => void
  project: () => Project
  selected: () => string
  time: () => number
  action: (key: string) => void
  select: (id: string) => void
  pause: () => void
  seek: (time: number) => void
  hit: (clientX: number, clientY: number) => Clip | undefined
  contextTime: (clientX: number) => number
  edit: (fn: (p: Project) => void) => void
  notify: (s: string) => void
}

const colors = [
  ['none', 'Natural'],
  ['mono', 'Blanco y negro'],
  ['warm', 'Cálido'],
  ['cool', 'Frío'],
  ['vivid', 'Vívido'],
] as const
const blurs = [
  [0, 'Sin desenfoque'],
  [3, 'Suave'],
  [8, 'Medio'],
  [15, 'Intenso'],
] as const
const separator = '<hr role="separator">'
function svg(icon: typeof Check) {
  const node = createElement(icon)
  node.setAttribute('aria-hidden', 'true')
  return node.outerHTML
}

function item(key: string, icon: typeof Check, label: string, enabled = true, shortcut = '') {
  const hint = key === 'filters' ? svg(ChevronRight) : shortcut
  return `<button type="button" role="menuitem" tabindex="-1" data-quick="${key}" ${enabled ? '' : 'disabled'}>
    ${svg(icon)}${label}<span aria-hidden="true">${hint}</span></button>`
}

function choice(key: string, name: string, checked: boolean) {
  return `<button type="button" role="menuitemradio" tabindex="-1" data-quick="${key}" aria-checked="${checked}">
    <i aria-hidden="true"></i>${name}${checked ? svg(Check) : ''}</button>`
}

function effects(c: Clip) {
  const color = colors.map(([v, name]) => choice('filter-' + v, name, v === c.filter))
  const blur = blurs.map(([v, name]) => choice('blur-' + v, name, v === c.blur))
  return (
    item('back', ArrowLeft, 'Volver') +
    `<div role="group" aria-label="Color"><small>Color</small>${color.join('')}</div>
    <div role="group" aria-label="Desenfoque"><small>Desenfoque · ${html(c.blur)}</small>${blur.join('')}</div>` +
    separator +
    item('clear-filters', Eraser, 'Quitar todos los filtros', c.filter !== 'none' || c.blur > 0)
  )
}

function applyEffect(host: QuickHost, c: Clip, key: string) {
  const color = colors.find(([v]) => key === 'filter-' + v)
  const blur = blurs.find(([v]) => key === 'blur-' + v)
  const filter = color ? color[0] : blur ? c.filter : 'none'
  const amount = blur ? blur[0] : color ? c.blur : 0
  if (filter === c.filter && amount === c.blur) return
  host.edit((p) => {
    const target = p.clips.find((v) => v.id === c.id)!
    T.unlocked(p, [target])
    target.filter = filter
    target.blur = amount
  })
  const edited = host.project().clips.find((v) => v.id === c.id)
  if (edited?.filter !== filter || edited.blur !== amount) return
  if (color) host.notify('Color · ' + color[1])
  else if (blur) host.notify(amount ? 'Desenfoque · ' + blur[1].toLowerCase() : blur[1])
  else host.notify('Se quitaron los filtros')
}

function visualItems(p: Project, c: Clip, track: Track) {
  if (track.kind === 'audio') return ''
  const video = track.kind === 'video'
  const editable = !track.locked
  const visible = editable && !track.muted
  let rows = video
    ? item('quick-crop', Crop, 'Recortar en la vista', visible)
    : item('edit-text', PenLine, 'Editar texto', visible)
  rows += item('resize', Move, 'Mover y redimensionar', visible)
  if (video) {
    rows += item('crop', Scan, 'Editar encuadre…', visible)
    rows += item('filters', Palette, 'Filtros y desenfoque', editable)
    if (p.assets.find((a) => a.id === c.asset)?.kind === 'video')
      rows += item('frame', Camera, 'Extraer fotograma', !track.muted, 'F')
  }
  const reset = video ? 'Restablecer encuadre' : 'Restablecer posición y escala'
  return rows + item('reset-visual', RotateCcw, reset, editable) + separator
}

function canJoin(p: Project, c: Clip) {
  // join solo modifica la lista y los campos de primer nivel de cada clip.
  const clips = p.clips.map((v) => ({ ...v }))
  try {
    T.join({ ...p, clips }, clips[p.clips.indexOf(c)], true)
    return true
  } catch {
    return false
  }
}

function actions(p: Project, c: Clip | undefined, time: number) {
  const pos = T.frame(p, time)
  const marked = p.markers.some((t) => Math.abs(t - pos) < 0.5 / T.fps(p))
  const insert =
    item('text', Type, 'Insertar título', true, 'T') +
    item('marker', Bookmark, marked ? 'Quitar marcador' : 'Agregar marcador', true, 'M')
  if (!c) return insert
  const track = T.track(p, c)
  const group = T.linked(p, c)
  const linked = group.length > 1
  const unlocked = group.every((v) => !T.track(p, v).locked)
  const inside = (v: Clip) => pos > v.start + 0.001 && pos < T.end(v) - 0.001
  let rows = visualItems(p, c, track)
  rows += item(
    'split',
    Scissors,
    linked ? 'Dividir grupo' : 'Dividir clip',
    unlocked && group.every(inside),
    'S',
  )
  if (linked)
    rows += item(
      'single',
      SquareSplitHorizontal,
      'Dividir solo esta pista',
      !track.locked && inside(c),
      'Mayús + S',
    )
  rows += item('join', UnfoldHorizontal, 'Unir con el siguiente', unlocked && canJoin(p, c), 'J')
  if (c.group) rows += item('unlink', Unlink, 'Desvincular pistas', unlocked, 'U')
  return (
    rows +
    separator +
    insert +
    separator +
    item('delete', Trash2, linked ? 'Eliminar grupo' : 'Eliminar clip', unlocked, 'Supr')
  )
}

function stageClip(host: QuickHost, e: MouseEvent) {
  const hit = e.button === 2 ? host.hit(e.clientX, e.clientY) : undefined
  if (hit) return hit
  const active = activeVisuals(host.project(), host.time())
  return active.find((v) => v.id === host.selected()) ?? active[0]
}

function heading(p: Project, c: Clip | undefined, time: number) {
  const t = c && T.track(p, c)
  const state = t?.locked
    ? ' · Bloqueada'
    : t?.muted
      ? t.kind === 'audio'
        ? ' · Silenciada'
        : ' · Oculta'
      : ''
  const name = t ? t.name : 'Insertar'
  return `<div class="quick-heading"><b>${html(name)}</b>${state}<time>${clock(time)}</time></div>`
}

function mediaItems(p: Project, asset?: Asset) {
  if (!asset) return item('import', PlusCircle, 'Importar archivos…', true, 'Ctrl + I')
  const used = p.clips.some((c) => c.asset === asset.id)
  return (
    `<div class="quick-heading"><b>${html(asset.name)}</b></div>` +
    item('insert', PlusCircle, 'Insertar en el cabezal') +
    item('append', ArrowRightToLine, 'Agregar al final') +
    item('new-track', ListPlus, 'Insertar en pista nueva') +
    item('locate', LocateFixed, 'Ir al primer clip', used) +
    separator +
    item('media-folder', FolderOpen, 'Mostrar en carpeta') +
    item('remove-media', Trash2, 'Quitar de Medios' + (used ? '…' : ''), true, 'Supr')
  )
}

function position(menu: HTMLElement, x: number, y: number) {
  menu.style.left = T.clamp(x + 3, 6, innerWidth - menu.offsetWidth - 6) + 'px'
  menu.style.top = T.clamp(y + 3, 6, innerHeight - menu.offsetHeight - 6) + 'px'
}

function navigate(menu: HTMLElement, e: KeyboardEvent) {
  const items = [...menu.querySelectorAll<HTMLButtonElement>('button:enabled')]
  const i = items.findIndex((b) => b === document.activeElement)
  const next = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: -1 }[e.key]
  if (next === undefined) return
  e.preventDefault()
  items[(next + items.length) % items.length].focus()
}

function selectTarget(host: QuickHost, e: MouseEvent, lane: Element | null, clipNode: HTMLElement | null) {
  host.pause()
  const c = lane ? host.project().clips.find((v) => v.id === clipNode?.dataset.clip) : stageClip(host, e)
  if (lane) {
    const t = e.button === 2 ? host.contextTime(e.clientX) : host.time()
    host.seek(c ? T.clamp(t, c.start, T.end(c) - 0.0001) : t)
  }
  host.select(c?.id ?? '')
  return c
}

export function bindQuickMenu(host: QuickHost) {
  const stage = document.getElementById('stage')!
  stage.tabIndex = 0
  stage.setAttribute('aria-label', 'Vista previa')
  stage.setAttribute('aria-haspopup', 'menu')
  const menu = document.createElement('div')
  menu.id = 'quickMenu'
  menu.setAttribute('role', 'menu')
  menu.setAttribute('aria-label', 'Acciones rápidas')
  const scroll = document.querySelector('.tr-scroll')
  let left = 0,
    top = 0
  const close = () => {
    menu.remove()
    menu.onclick = menu.onkeydown = null
  }
  const outside = (e: Event) => {
    if (menu.isConnected && !menu.contains(e.target as Node)) close()
  }
  document.addEventListener('pointerdown', outside, true)
  document.addEventListener('focusin', outside)
  document.addEventListener('wheel', outside, { capture: true, passive: true })
  scroll?.addEventListener('scroll', () => {
    if (menu.isConnected && (scroll.scrollLeft !== left || scroll.scrollTop !== top)) close()
  })
  window.addEventListener('scroll', close)
  window.addEventListener('blur', close)
  window.addEventListener('resize', close)
  document.addEventListener('fullscreenchange', close)
  document.addEventListener('contextmenu', (e) => {
    const node = e.target as HTMLElement
    if (node.closest('input, textarea, select') || node.isContentEditable) return
    const lane = node.closest('.tr-lane')
    const library = node.closest<HTMLElement>('#media')
    if (!lane && !stage.contains(node) && !library) return
    e.preventDefault()
    if (library) host.pause()
    const card = node.closest<HTMLElement>('.asset')
    const clipNode = node.closest<HTMLElement>('.tr-clip[data-clip]')
    const c = library ? undefined : selectTarget(host, e, lane, clipNode)
    const p = host.project()
    const asset = card && p.assets.find((a) => a.id === card.dataset.asset)
    left = scroll?.scrollLeft ?? 0
    top = scroll?.scrollTop ?? 0
    const origin = card ?? library ?? clipNode ?? stage
    const rect = origin.getBoundingClientRect()
    const x = e.button === 2 ? e.clientX : rect.left + rect.width / 2
    const y = e.button === 2 ? e.clientY : rect.top + rect.height / 2
    const title = library ? '' : heading(p, c, host.time())
    const main = library ? mediaItems(p, asset ?? undefined) : actions(p, c, host.time())
    let filtering = false
    function show(filters: boolean, focus = '') {
      filtering = filters
      menu.innerHTML = title + (filters && c ? effects(c) : main)
      menu.scrollTop = 0
      position(menu, x, y)
      const selector = focus ? `[data-quick="${focus}"]` : 'button:enabled'
      menu.querySelector<HTMLElement>(selector)?.focus({ preventScroll: true })
    }
    function dismiss() {
      close()
      origin.focus({ preventScroll: true })
    }
    menu.onclick = (event) => {
      const key = (event.target as Element).closest<HTMLButtonElement>('button:enabled')?.dataset.quick
      if (!key) return
      if (key === 'filters') return show(true)
      if (key === 'back') return show(false, 'filters')
      dismiss()
      if (host.project() !== p) return
      if (library) return host.mediaAction(key, asset ?? undefined)
      if (host.selected() !== (c?.id ?? '')) return
      if (filtering && c) applyEffect(host, c, key)
      else host.action(key)
    }
    menu.onkeydown = (event) => {
      event.stopPropagation()
      if (asset && event.key === 'Delete' && !event.repeat) {
        event.preventDefault()
        menu.querySelector<HTMLButtonElement>('[data-quick="remove-media"]')?.click()
        return
      }
      if (event.key === 'Escape') dismiss()
      else if (event.key === 'ArrowLeft' && filtering) show(false, 'filters')
      else if (event.key === 'ArrowRight' && (event.target as HTMLElement).dataset.quick === 'filters')
        show(true)
      else navigate(menu, event)
    }
    const container = document.fullscreenElement ?? document.body
    container.append(menu)
    show(false)
  })
}
