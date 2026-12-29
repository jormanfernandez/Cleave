import { tr } from './i18n.mjs'
import { bindLanguage } from './language'
import type { Asset, Clip, Kind, Project } from './types'
import * as T from './timeline.mjs'
import { Tracks } from './tracks'
import { Preview } from './preview'
import { bindScrubber, scrubPosition } from './scrubber'
import { Inspector } from './inspector'
import { Handles } from './handles'
import { bindQuickMenu } from './quick'
import { extractFrame, onFileDrop, onPaste, savePngButton, type Batch } from './transfer'
import { native } from './desktop'
import { cropEditor } from './crop'
import { Projects } from './projects'
import { confirmAction } from './projectDialog'
import { bindStorage } from './storage'
import { exporting, showExport } from './export'
import {
  $,
  input,
  api,
  bindIcons,
  icon,
  html,
  bytes,
  clock,
  seconds,
  notify,
  modal,
  dialog,
  ratioLabel,
  videoRate,
} from './common'

let p = T.draft()
let selected = '',
  time = 0
let recentAssets = ''
type Revision = { snapshot: Project; selection: string }
const before: Revision[] = [],
  after: Revision[] = []
const current = () => p
const clip = () => p.clips.find((c) => c.id === selected)
const button = (id: string) => $<HTMLButtonElement>(id)
const canvas = $<HTMLCanvasElement>('screen')
const projects = new Projects(current, load)
bindLanguage(() => {
  tracks.localize()
  projects.indicate()
  recentAssets = ''
  render()
})
bindIcons()
const tracks = new Tracks($('tracks'), {
  pause: () => preview.pause(),
  project: current,
  selected: () => selected,
  time: () => time,
  edit,
  action,
  notify,
  select,
  seek,
})
const preview = new Preview(canvas, {
  project: current,
  time: () => time,
  tick,
  notify,
  fault: (kind) => void api('fault', kind).catch(() => {}),
  state: (playing) => {
    $('play').innerHTML = icon(playing ? 'Pause' : 'Play')
    handles.update()
  },
  url: (a, s) => (s === undefined ? 'media/' : 'audio-' + s + '/') + a.id,
  proxy: async (a) => {
    await api('proxy', a.id)
    return 'proxy/' + a.id
  },
})
const handles = new Handles({
  project: current,
  clip,
  time: () => time,
  select,
  edit,
  preview,
  fitCanvas: () => inspector.fitCanvas,
})
const inspector = new Inspector({
  project: current,
  clip,
  edit,
  action,
  live: () => {
    preview.refresh()
    handles.update()
  },
})

function select(id: string) {
  selected = id
  inspector.show(id ? 'clip' : 'project')
  tracks.syncSelection()
  handles.update()
}
function load(project: Project) {
  preview.pause()
  preview.clearCache()
  p = project
  selected = ''
  time = 0
  before.length = after.length = 0
  mediaTab(true)
  render()
  seek(0)
}
// Assets are immutable descriptors and notes have their own editing history.
function snapshot(p: Project): Project {
  return {
    ...p,
    notes: '',
    assets: p.assets.slice(),
    tracks: p.tracks.map((t) => ({ ...t })),
    markers: p.markers.slice(),
    clips: p.clips.map((c) => ({ ...c, crop: c.crop.slice() })),
  }
}
function edit(fn: (project: Project) => void, selectId?: string, markersOnly = false) {
  const old = snapshot(p)
  const prior = selected
  try {
    fn(p)
    T.validate(p)
    if (selectId !== undefined) selected = selectId
    before.push({ snapshot: old, selection: prior })
    let retained = 0
    for (let i = before.length - 1; i >= 0; i--) {
      const { clips, tracks, assets, markers } = before[i].snapshot
      retained += clips.length + tracks.length + Math.ceil((assets.length + markers.length) / 20)
      if (before.length - i > 80 || retained > 100000) {
        before.splice(0, i + 1)
        break
      }
    }
    after.length = 0
    projects.changed()
  } catch (e) {
    old.notes = p.notes
    p = old
    selected = prior
    notify(e)
  }
  if (markersOnly && p !== old) {
    button('undo').disabled = false
    button('redo').disabled = true
    tracks.refreshMarkers()
  } else render()
}
function history(from: Revision[], to: Revision[]) {
  const next = from.pop()
  if (!next) return
  preview.pause()
  to.push({ snapshot: p, selection: selected })
  next.snapshot.notes = p.notes
  if (next.snapshot.id !== p.id) {
    next.snapshot.id = p.id
    next.snapshot.name = p.name
  }
  p = next.snapshot
  selected = next.selection
  projects.changed()
  render()
  if (selected) inspector.show('clip')
}
function tick(t: number) {
  time = t
  if (document.activeElement !== input('position')) input('position').value = clock(t)
  tracks.tick(t)
  scrubPosition(t)
  if (!preview.playing) handles.update()
}
function seek(t: number) {
  preview.pause()
  preview.seek(t)
}
function resize() {
  const stage = $('stage'),
    r = T.aspect(p)
  const width = Math.max(1, Math.min(stage.clientWidth - 32, (stage.clientHeight - 32) * r))
  const scale = Math.min(window.devicePixelRatio, 1600 / width, (1000 * r) / width)
  const w = Math.round(width * scale),
    h = Math.round((width * scale) / r)
  if (w !== canvas.width || h !== canvas.height) {
    canvas.width = w
    canvas.height = h
    preview.refresh()
  }
  canvas.style.width = width + 'px'
  canvas.style.height = width / r + 'px'
  handles.update()
}
function render() {
  if (!clip()) selected = ''
  document.title = projects.displayName + ' — Cleave'
  input('name').value = projects.displayName
  input('notes').value = p.notes
  button('undo').disabled = !before.length
  button('redo').disabled = !after.length
  button('takeFrame').disabled = !p.assets.some((a) => a.kind === 'video') || capturing
  const has = p.clips.length > 0
  for (const id of ['export', 'play', 'home', 'end', 'next', 'prev', 'fullscreen']) button(id).disabled = !has
  const duration = T.length(p)
  $('duration').textContent = clock(duration)
  input('scrub').max = String(duration)
  input('scrub').disabled = !has
  $('empty').hidden = has
  canvas.hidden = !has
  $('empty').querySelector('h1')!.textContent = p.assets.length ? tr('addClip') : tr('welcome')
  $('empty').querySelector('p')!.textContent = p.assets.length
    ? tr('placeClip')
    : projects.draft ? tr('quickHint') : tr('firstFile')
  $('start').hidden = !!p.assets.length
  $('spec').textContent = T.dimensions(p).join(' × ') + '  ·  ' + videoRate(T.fps(p))
  $('ratio').querySelector('span')!.textContent = ratioLabel(p.ratio)
  resize()
  renderMedia()
  tracks.render()
  inspector.render()
  preview.refresh()
  tick(time)
}

function mediaTab(media: boolean) {
  $('tabMedia').classList.toggle('active', media)
  $('tabNotes').classList.toggle('active', !media)
  $('media').hidden = !media
  $('notesPane').hidden = media
}
function updateFoot() {
  const n = p.assets.length
  $('foot').textContent = n
    ? n + ' ' + (n === 1 ? tr('file') : tr('files')) + ' · ' + bytes(p.assets.reduce((v, a) => v + a.bytes, 0))
    : tr('formats')
}
function renderMedia() {
  const key = p.id + p.assets.map((a) => a.id).join(',')
  if (key === recentAssets) return
  recentAssets = key
  updateFoot()
  $('assets').innerHTML = p.assets.length
    ? ''
    : `<div class="no-media">${icon('Files')}<b>${tr('emptyLibrary')}</b><small>${tr('dragHint')}</small></div>`
  for (const a of p.assets) {
    const card = document.createElement('article')
    card.className = 'asset'
    card.dataset.asset = a.id
    card.tabIndex = 0
    card.setAttribute('aria-haspopup', 'menu')
    card.setAttribute('aria-label', a.name)
    card.onkeydown = (e) => {
      if (e.target !== card || e.repeat) return
      if (e.key === 'Enter') add(a, T.length(p))
      else if (e.key === 'Delete') removeMedia(a)
      else return
      e.stopPropagation()
      e.preventDefault()
    }
    card.onpointerdown = (e) => tracks.dragFromLibrary(e, a)
    card.title =
      a.path +
      '\n' +
      (a.kind === 'video' ? videoRate(a.fps) + ' · ' + (a.bitrate / 1e6).toFixed(1) + ' Mb/s · ' : '') +
      bytes(a.bytes) +
      '\n' + tr('addHint')
    card.ondblclick = (e) => {
      if (!(e.target as Element).closest('button')) add(a, T.length(p))
    }
    const details = [
      a.codec.toUpperCase(),
      a.width ? a.width + ' × ' + a.height : '',
      a.kind === 'image' ? '' : clock(a.duration).slice(0, -4),
    ]
      .filter(Boolean)
      .join(' · ')
    card.innerHTML = `<div class="thumb">${a.kind === 'audio' ? icon('Music2') : `<img draggable="false" loading="lazy" alt="" src="thumb/${a.id}">`}</div>
      <div class="meta"><b class="ellipsis">${html(a.name)}</b><small>${html(details)}</small>
      <div><button class="here" title="${tr('insertHere')}">${icon('PlusCircle')} ${tr('insert')}</button>
      <button class="append" title="${tr('append')}">${icon('ArrowRightToLine')} ${tr('atEnd')}</button></div></div>`
    card.querySelector<HTMLButtonElement>('.here')!.onclick = () => add(a, T.frame(p, time))
    card.querySelector<HTMLButtonElement>('.append')!.onclick = () => add(a, T.length(p))
    savePngButton(a, card.querySelector<HTMLElement>('.meta')!)
    $('assets').append(card)
  }
}
function removeMedia(a: Asset) {
  preview.pause()
  const clips = p.clips.filter((c) => c.asset === a.id)
  if (clips.some((c) => T.track(p, c).locked))
    return notify(tr('unlockMedia'))
  const remove = () => {
    dialog.close()
    edit(() => T.removeAsset(p, a.id))
    if (!p.assets.includes(a)) {
      seek(Math.min(time, T.length(p)))
      notify(tr('removedMedia'))
    }
  }
  if (!clips.length) return remove()
  const target = clips.length === 1 ? tr('usesFile') : tr('useFile', clips.length)
  confirmAction(tr('removeMedia'), tr('confirmRemoval', a.name, target), tr('removeMedia'), remove)
}
function mediaAction(key: string, a?: Asset) {
  if (key === 'import') return button('import').click()
  if (!a || !p.assets.includes(a)) return
  if (key === 'remove-media') return removeMedia(a)
  if (key === 'media-folder') return void api('media-folder', a.id).catch(notify)
  if (key === 'locate') {
    const first = p.clips.filter((c) => c.asset === a.id).sort((a, b) => a.start - b.start)[0]
    if (first) {
      seek(first.start)
      select(first.id)
    }
    return
  }
  if (key === 'new-track') return add(a, T.frame(p, time), true)
  if (key === 'insert' || key === 'append') add(a, key === 'insert' ? T.frame(p, time) : T.length(p))
}
function add(a: Asset | null, start: number, separate = false) {
  preview.pause()
  edit(() => {
    selected = T.insert(p, a, start, '', separate).id
  })
  if (selected) {
    seek(start)
    inspector.show('clip')
  }
}
let capturing = false
async function capture() {
  if (capturing) return
  preview.pause()
  const origin = p.id
  button('takeFrame').disabled = capturing = true
  try {
    await projects.ready()
    if (origin !== p.id) return
    const asset = await extractFrame(p, selected, time)
    if (p.id !== origin) return notify(tr('frameSaved') + asset.path)
    edit(() => p.assets.push(asset))
    mediaTab(true)
    $('assets').lastElementChild?.scrollIntoView({ block: 'nearest' })
    notify(tr('frameAdded', asset.width, asset.height))
  } catch (e) {
    notify(e)
  } finally {
    capturing = false
    button('takeFrame').disabled = !p.assets.some((a) => a.kind === 'video')
  }
}

function includeMedia(assets: Asset[], paste: boolean, start: number) {
  const empty = !p.clips.length
  const first = empty ? 0 : start
  let inserted = ''
  edit(() => {
    let cursor = first
    for (const source of assets) {
      let a = p.assets.find((b) => b.path === source.path)
      if (!a) {
        p.assets.push(source)
        a = source
      }
      if (paste || (empty && !inserted)) {
        const added = T.insert(p, a, cursor)
        if (!inserted) inserted = added.id
        cursor = T.end(added)
      }
    }
    if (inserted) selected = inserted
  })
  mediaTab(true)
  if (inserted && selected === inserted) {
    seek(first)
    inspector.show('clip')
  }
  if (paste && selected === inserted) notify(tr('pasted'))
}

function addToLibrary(assets: Asset[]) {
  const paths = new Set(p.assets.map((a) => a.path.toLowerCase()))
  const added = assets.filter((a) => {
    const key = a.path.toLowerCase()
    if (paths.has(key)) return false
    paths.add(key)
    return true
  })
  mediaTab(true)
  if (!added.length) return tr('alreadyAdded')
  edit(() => p.assets.push(...added))
  $('assets').lastElementChild?.scrollIntoView({ block: 'nearest' })
  return added.length === 1 ? tr('oneAdded') : tr('manyAdded', added.length)
}

async function ingest(get?: () => Promise<Batch>, libraryOnly = false) {
  if (button('import').disabled) return
  preview.pause()
  const origin = p.id,
    start = T.frame(p, time)
  button('import').disabled = button('start').disabled = true
  $('foot').textContent = get && !libraryOnly ? tr('pasting') : tr('metadata')
  try {
    await projects.ready()
    if (origin !== p.id) return
    const { assets, errors } = get ? await get() : await api<Batch>('import')
    if (origin !== p.id) return notify(tr('changedProject'))
    const messages: string[] = []
    if (assets.length) {
      if (libraryOnly) messages.push(addToLibrary(assets))
      else includeMedia(assets, !!get, start)
    }
    messages.push(...errors.slice(0, 3))
    if (errors.length > 3) messages.push(tr('moreErrors', errors.length - 3))
    if (messages.length) notify(messages.join('\n'))
  } finally {
    button('import').disabled = button('start').disabled = false
    updateFoot()
  }
}
function drop(key: string) {
  const [, id, place, at, lane] = key.split(':')
  const a = p.assets.find((asset) => asset.id === id)
  if (!a) return
  preview.pause()
  let inserted: Clip | undefined
  edit(() => {
    inserted = T.dropAsset(p, a, place as T.Placement, +at, lane)
    selected = inserted.id
  })
  if (inserted && selected === inserted.id) {
    seek(inserted.start)
    inspector.show('clip')
  }
}
function action(key: string) {
  if (key === 'frame') return void capture()
  if (key.startsWith('drop:')) return drop(key)
  if (key === 'resize' || key === 'quick-crop') return handles.setMode(key === 'resize' ? 'resize' : 'crop')
  if (key === 'edit-text') return handles.editText()
  if (key === 'undo') return history(before, after)
  if (key === 'redo') return history(after, before)
  if (key === 'text') return add(null, T.frame(p, time))
  if (key.startsWith('add-'))
    return edit(() => {
      T.newTrack(p, key.slice(4) as Kind)
    })
  const pos = T.frame(p, time)
  if (key === 'marker')
    return edit(
      () => {
        const idx = p.markers.findIndex((t) => Math.abs(t - pos) < 0.5 / T.fps(p))
        if (idx >= 0) p.markers.splice(idx, 1)
        else p.markers.push(pos)
      },
      undefined,
      true,
    )
  const c = clip()
  if (!c) return notify(tr('selectClip'))
  preview.pause()
  if (key === 'crop') {
    const asset = p.assets.find((a) => a.id === c.asset)
    const frame = preview.sourceFrame(c.id)
    if (!frame || !asset) return notify(tr('waitImage'))
    return cropEditor(asset, c, frame, inspector.fitCanvas, (crop, match) =>
      inspector.applyCrop(c, asset, crop, match),
    )
  }
  edit(() => {
    if (key === 'reset-visual') {
      T.unlocked(p, [c])
      T.resetTransform(c)
      T.resetCrop(p, c)
      c.fit = 'contain'
    }
    if (key === 'split' || key === 'single') selected = T.split(p, c, pos, key === 'single').id
    if (key === 'join') T.join(p, c, true)
    if (key === 'unlink' || key === 'delete') {
      const group = T.linked(p, c)
      T.unlocked(p, group)
      if (key === 'unlink') group.forEach((v) => (v.group = ''))
      else p.clips = p.clips.filter((v) => !group.includes(v))
    }
  })
}

function help() {
  const tips = [
    [tr('space'), tr('playPause')],
    ['←  →', tr('step')],
    [tr('splitKeys'), tr('splitShortcut')],
    ['U', tr('unlinkShortcut')],
    ['J', tr('joinShortcut')],
    ['T  /  M', tr('titleShortcut')],
    ['F', tr('extractShortcut')],
    ['Ctrl + V', tr('pasteShortcut')],
    [tr('del'), tr('removeShortcut')],
    ['Ctrl + Z  /  Y', tr('undoShortcut')],
    ['Ctrl + I  /  S', tr('saveShortcut')],
    ['Ctrl + W', tr('closeShortcut')],
    [tr('zoomKeys'), tr('zoomShortcut')],
    [tr('moveKeys'), tr('moveShortcut')],
  ]
  modal(
    tr('shortcuts'),
    tips.map(([k, v]) => `<div class="tip"><span>${v}</span><kbd>${k}</kbd></div>`).join('') +
      `<p>${tr('editHelp')}</p>`,
  )
}
function keyboard(e: KeyboardEvent) {
  if (dialog.open) return
  const key = e.key.toLowerCase()
  if (document.fullscreenElement) {
    if (key === 'escape') {
      void document.exitFullscreen().catch(notify)
      return
    }
    if (e.target === input('position')) {
      if (key === 'enter') input('position').blur()
      return
    }
    const controls: Record<string, string> = {
      ' ': 'play', arrowleft: 'prev', arrowright: 'next', home: 'home', end: 'end',
    }
    const control = controls[key]
    if (control && !e.ctrlKey && !e.altKey) {
      e.preventDefault()
      if (!e.repeat || control !== 'play') button(control).click()
    }
    return
  }
  if (e.ctrlKey && key === 'w') {
    e.preventDefault()
    if (e.target instanceof HTMLElement) e.target.blur()
    if (!e.repeat) button('closeProject').click()
    return
  }
  const field =
    e.target instanceof HTMLInputElement ||
    e.target instanceof HTMLTextAreaElement ||
    e.target instanceof HTMLSelectElement ||
    (e.target as HTMLElement)?.isContentEditable
  if (e.ctrlKey && key === 's') {
    e.preventDefault()
    if (field) (e.target as HTMLElement).blur()
    if (!e.repeat) saveProject()
    return
  }
  if (field) {
    if (e.key === 'Enter' && e.target instanceof HTMLInputElement) e.target.blur()
    return
  }
  const ctrl: Record<string, string> = { z: e.shiftKey ? 'redo' : 'undo', y: 'redo', i: 'import' }
  const shortcuts: Record<string, string> = {
    ' ': 'play',
    arrowleft: 'prev',
    arrowright: 'next',
    home: 'home',
    end: 'end',
    s: e.shiftKey ? 'single' : 'split',
    j: 'join',
    m: 'marker',
    delete: 'delete',
    u: 'unlink',
    t: 'text',
    f: 'frame',
    '?': 'help',
  }
  const op = (e.ctrlKey ? ctrl : shortcuts)[key]
  if (!op || e.altKey) return
  e.preventDefault()
  if (e.repeat && op !== 'prev' && op !== 'next') return
  if (['play', 'prev', 'next', 'home', 'end', 'help', 'import'].includes(op)) $(op).click()
  else action(op)
}

function canNavigate() {
  if (!capturing && !button('import').disabled) return true
  notify(tr('waitMedia'))
  return false
}
function saveProject() {
  if (!canNavigate()) return
  if (projects.draft) preview.pause()
  projects.requestSave()
}
function controls() {
  bindStorage(
    () => preview.pause(),
    () => preview.clearCache(),
  )
  bindQuickMenu({
    project: current,
    mediaAction,
    selected: () => selected,
    time: () => time,
    select,
    action,
    edit,
    notify,
    seek,
    pause: () => preview.pause(),
    hit: (x, y) => handles.hit(x, y),
    contextTime: (x) => tracks.contextTime(x),
  })
  onPaste((get) => void ingest(get).catch(notify))
  onFileDrop((get) => void ingest(get, true).catch(notify))
  $('takeFrame').onclick = () => void capture()
  $('tabMedia').onclick = () => mediaTab(true)
  $('tabNotes').onclick = () => mediaTab(false)
  input('notes').oninput = () => {
    p.notes = input('notes').value
    projects.changed()
  }
  input('name').onchange = () => {
    const name = input('name').value.trim() || p.name
    if (projects.draft || name === p.name) {
      input('name').value = projects.displayName
      return
    }
    edit(() => (p.name = name))
  }
  $('start').onclick = $('import').onclick = () => void ingest().catch(notify)
  $('saveProject').onclick = saveProject
  $('closeProject').onclick = () => {
    if (!canNavigate()) return
    preview.pause()
    projects.closeProject()
  }
  $('projects').onclick = () => {
    if (!canNavigate()) return
    preview.pause()
    void projects.show().catch(notify)
  }
  $('close').onclick = () => dialog.close()
  dialog.oncancel = (e) => {
    if (exporting() || projects.locked) e.preventDefault()
  }
  $('undo').onclick = () => action('undo')
  $('redo').onclick = () => action('redo')
  $('help').onclick = () => {
    preview.pause()
    help()
  }
  $('export').onclick = () => {
    preview.pause()
    showExport(projects.draft ? { ...p, name: projects.suggestion } : p)
  }
  $('play').onclick = () => preview.toggle()
  $('home').onclick = () => seek(0)
  $('end').onclick = () => seek(T.length(p))
  $('prev').onclick = () => seek(T.frame(p, time - 1 / T.fps(p)))
  $('next').onclick = () => seek(Math.min(T.length(p), T.frame(p, time + 1 / T.fps(p))))
  input('position').onfocus = () => {
    preview.pause()
    input('position').select()
  }
  input('position').onchange = () => {
    try {
      const requested = seconds(input('position').value)
      const duration = T.length(p)
      const atEnd = Math.abs(duration - requested) <= 0.0005 || (document.fullscreenElement && requested > duration)
      seek(atEnd ? duration : requested)
    } catch (e) {
      notify(e)
    }
    input('position').value = clock(time)
  }
  bindScrubber(preview, current, () => time)
  const grip = $('grip')
  grip.onpointerdown = (e) => {
    grip.setPointerCapture(e.pointerId)
    grip.onpointermove = (ev) =>
      document.body.style.setProperty(
        '--height',
        T.clamp(innerHeight - ev.clientY - 5, 215, innerHeight - 325) + 'px',
      )
    grip.onlostpointercapture = () => (grip.onpointermove = null)
  }
  new ResizeObserver(resize).observe($('stage'))
  document.addEventListener('keydown', keyboard)
  const bridge = native
  if (bridge) {
    bridge.addEventListener('message', (event) => {
      if (event.data !== 'close' || projects.locked || exporting() || !canNavigate()) return
      if (document.activeElement instanceof HTMLElement) document.activeElement.blur()
      preview.pause()
      if (document.fullscreenElement) void document.exitFullscreen()
      void projects.beforeLeaving(() => bridge.postMessage('exit'))
    })
    bridge.postMessage('ready')
  }
  window.onbeforeunload = (e) => {
    if (projects.dirty || projects.locked || exporting()) {
      e.preventDefault()
      e.returnValue = true
    }
  }
  if (!native) window.setInterval(
    () => api('ping').catch(() => notify(tr('connectionLost'))),
    20000,
  )
}
controls()
projects.start()
render()
