import { tr } from './i18n.mjs'
import type { Project, Clip, Asset } from './types'
import { pictureRect, dimensionsOf } from './geometry'
import * as T from './timeline.mjs'
import { TransitionPanel } from './transitionPanel'
import { $, input, html, clock, seconds, icon, formats, notify, videoRate, bytes } from './common'

interface Host {
  project: () => Project
  clip: () => Clip | undefined
  edit: (fn: (p: Project) => void) => void
  live: () => void
  action: (key: string) => void
}
const round = (v: number) => Number(v.toFixed(2))
function slider(key: string, name: string, value: number, min = 0, max = 100, unit = '%', step = 1) {
  return `<label class="slider"><span>${name}</span><input type="range" id="${key}" min="${min}" max="${max}" step="${step}" value="${round(value)}"><output>${round(value)}${unit}</output></label>`
}
function numberBox(key: string, name: string, value: number, max = 100) {
  return `<label class="stack">${name}<input type="number" id="${key}" min="0" max="${max}" step="0.1" value="${round(value)}"></label>`
}
function timing(c: Clip, hasSource: boolean) {
  const box = (key: string, name: string, time: number) =>
    `<label class="stack">${name}<input id="${key}" value="${clock(time)}" spellcheck="false"></label>`
  return `<section><h3>${icon('Clock3')} ${tr('time')}</h3><div class="pair">${box('at', tr('position'), c.start)}${box('dur', tr('duration'), c.duration)}</div>
    ${hasSource ? `<div class="pair">${box('sourceIn', tr('inPoint'), c.offset)}${box('sourceOut', tr('outPoint'), c.offset + c.duration)}</div>` : ''}
    ${c.group ? `<button id="unlink" class="sub">${icon('Link2')} ${tr('unlink')}</button>` : ''}</section>`
}
function sizeFields(c: Clip, a: Asset, p: Project) {
  const [width, height] = T.dimensions(p)
  const box = pictureRect(c, a, { width, height })
  return `<div class="pair size-fields">
    ${numberBox('visualWidth', tr('widthPx'), Math.round(box.width), 65536)}
    ${numberBox('visualHeight', tr('heightPx'), Math.round(box.height), 65536)}
    </div>`
}
function geometry(c: Clip, a: Asset | undefined, p: Project) {
  return `<section><h3>${icon('Move')} ${tr('transform')}<button id="reset" title="${tr('resetPosition')}">${icon('RotateCcw')}</button></h3>
    ${c.asset ? `<div class="choice"><button id="contain" class="${c.fit === 'contain' ? 'active' : ''}">${tr('fit')}</button><button id="cover" class="${c.fit === 'cover' ? 'active' : ''}">${tr('fill')}</button></div>` : ''}
    ${a ? sizeFields(c, a, p) : ''}
    ${slider('zoom', tr('scale'), c.zoom * 100, 5, 1000)}
    ${slider('x', tr('centerX'), c.x * 100)}${slider('y', tr('centerY'), c.y * 100)}</section>`
}
function video(c: Clip) {
  const filters = [
    ['none', 'Natural'],
    ['mono', tr('mono')],
    ['warm', tr('warm')],
    ['cool', tr('cool')],
    ['vivid', tr('vivid')],
  ]
  return `<section><h3>${icon('Crop')} ${tr('cropping')} <small>%</small><button id="uncrop" title="${tr('resetCrop')}">${icon('RotateCcw')}</button></h3>
    <label class="crop-canvas"><input type="checkbox" id="fitCanvas"> ${tr('matchCanvas')}</label>
    <div class="pair">${[tr('left'), tr('top'), tr('right'), tr('bottom')].map((v, i) => numberBox('crop' + i, v, c.crop[i] * 100, 98)).join('')}</div>
    <button id="cropEdit" class="border">${tr('framing')}</button></section>
    <section><h3>${icon('Palette')} ${tr('effects')}</h3>
    <select aria-label="${tr('filter')}" id="filter">${filters.map(([v, name]) => `<option value="${v}" ${v === c.filter ? 'selected' : ''}>${name}</option>`).join('')}</select>
    ${slider('blur', tr('blur'), c.blur, 0, 20, '', 0.5)}</section>`
}
function title(c: Clip) {
  return `<section><h3>${icon('Type')} ${tr('text')}</h3>
    <textarea rows="3" id="caption" aria-label="${tr('titleText')}">${html(c.text)}</textarea>
    ${slider('size', tr('size'), c.size, 1, 30, '%', 0.5)}
    <div class="line"><label>Color <input type="color" id="color" value="${html(c.color)}"></label>
    <label><input id="box" type="checkbox" ${c.box ? 'checked' : ''}> ${tr('background')}</label></div></section>`
}

export class Inspector {
  private transitions = new TransitionPanel()
  private tab = 'project'
  private root = $('settings')
  private last = ''
  private layerOnly = ''
  get fitCanvas() {
    return !this.layerOnly
  }
  applyCrop(c: Clip, a: Asset, crop: number[], match = this.fitCanvas) {
    this.host.edit((p) => {
      if (match) T.cropToCanvas(p, c, a, crop)
      else c.crop = crop
      this.layerOnly = match ? '' : c.id
    })
  }
  constructor(private host: Host) {
    $('tabClip').onclick = () => this.show('clip')
    $('tabProject').onclick = $('ratio').onclick = () => this.show('project')
  }
  show(tab: string) {
    const focused = document.activeElement
    if (focused instanceof HTMLElement && this.root.contains(focused)) focused.blur()
    this.tab = tab
    this.render()
  }
  render() {
    const c = this.host.clip()
    if (c?.id !== this.layerOnly) this.layerOnly = ''
    if (!c) this.tab = 'project'
    const useClip = this.tab === 'clip' && c
    $<HTMLButtonElement>('tabClip').disabled = !c
    $('tabClip').classList.toggle('active', !!useClip)
    $('tabProject').classList.toggle('active', !useClip)
    const key = useClip ? c.id : 'project'
    const pos = key === this.last ? this.root.scrollTop : 0
    this.last = key
    if (useClip) this.clip(c)
    else this.project()
    this.root.scrollTop = pos
  }
  private adjust(key: string, get: () => number, set: (v: number) => void, scale = 1, unit = '%') {
    const el = input(key)
    const before = get()
    el.oninput = () => {
      el.parentElement!.querySelector('output')!.textContent = el.value + unit
      set(+el.value / scale)
      this.host.live()
    }
    el.onchange = () => {
      set(before)
      this.host.edit(() => set(+el.value / scale))
    }
  }
  private project() {
    const p = this.host.project(),
      a = T.source(p)
    const [w, h] = T.dimensions(p)
    this.root.innerHTML = `<section><h3>${icon('Proportions')} ${tr('canvasFormat')}</h3>
      <div class="ratios">${formats.map(([name, r]) => `<button data-r="${r}" class="${Math.abs(r - p.ratio) < 0.000001 ? 'active' : ''}"><b style="aspect-ratio:${r || 1.6}"></b>${name}</button>`).join('')}</div>
      <div class="custom"><input type="number" id="rw" min="1" aria-label="${tr('width')}" value="${w}"> × <input type="number" min="1" id="rh" aria-label="${tr('height')}" value="${h}"><button id="applyRatio" title="${tr('customRatio')}">${icon('Check')}</button></div>
      <small>${tr('ratioHelp')}</small></section>
      <section><h3>${icon('Volume2')} ${tr('stereoMix')}</h3>${slider('master', tr('master'), p.master * 100, 0, 200)}</section>
      <section><h3>${icon('Info')} ${tr('source')}</h3>${
        a
          ? `<b class="ellipsis" title="${html(a.path)}">${html(a.name)}</b>
      <p>${a.width} × ${a.height} · ${html(a.codec.toUpperCase())} ${a.fps ? '· ' + videoRate(a.fps) : ''}</p>
      <small>${bytes(a.bytes)}${a.bitrate ? ' · ' + (a.bitrate / 1e6).toFixed(1) + ' Mb/s' : ''}${a.hdr ? ' · HDR' : ''}</small>`
          : `<small>${tr('sourceHelp')}</small>`
      }</section>`
    this.root
      .querySelectorAll<HTMLButtonElement>('[data-r]')
      .forEach((btn) => (btn.onclick = () => this.host.edit(() => T.setRatio(p, Number(btn.dataset.r)))))
    $('applyRatio').onclick = () => {
      const r = +input('rw').value / +input('rh').value
      if (r >= 0.125 && r <= 8 && +input('rw').value > 0) this.host.edit(() => T.setRatio(p, r))
      else notify(tr('ratioRange'))
    }
    this.adjust(
      'master',
      () => p.master,
      (v) => (p.master = v),
      100,
    )
  }
  private clip(c: Clip) {
    const p = this.host.project(),
      t = T.track(p, c),
      a = p.assets.find((a) => a.id === c.asset)
    this.root.innerHTML = `<div class="clipname"><b class="ellipsis">${html(a?.name || tr('title'))}</b>
      <small>${html(T.trackName(t))}${t.locked ? tr('locked') : ''}</small></div>
      <fieldset ${t.locked ? 'disabled' : ''}>
      ${t.kind === 'text' ? title(c) : ''}
      ${t.kind !== 'text' ? this.transitions.markup(p, c) : ''}
      ${t.kind === 'audio' ? `<section><h3>${icon('Volume2')} ${tr('clipVolume')}</h3>${slider('gain', tr('gain'), c.gain * 100, 0, 200)}<small>${html(a?.audio[c.stream]?.label)} · ${html(a?.audio[c.stream]?.codec.toUpperCase())}</small></section>` : geometry(c, a, p)}
      ${timing(c, !!a && a.kind !== 'image')}
      ${t.kind === 'video' ? video(c) : ''}</fieldset>`
    for (const key of ['at', 'dur', 'sourceIn', 'sourceOut'] as const) {
      const el = input(key)
      if (!el) continue
      el.onchange = () =>
        this.host.edit(() => {
          const v = seconds(el.value)
          if (key === 'at') T.changeTime(p, c, v - c.start, 'move')
          if (key === 'dur') T.changeTime(p, c, v - c.duration, 'out')
          if (key === 'sourceIn') {
            const delta = v - c.offset
            T.changeTime(p, c, delta, 'source')
          }
          if (key === 'sourceOut') T.changeTime(p, c, v - c.offset - c.duration, 'out')
        })
    }
    if (c.group) $('unlink').onclick = () => this.host.action('unlink')
    if (t.kind !== 'text') this.transitions.bind(c, this.host.edit)
    if (t.kind === 'audio') {
      this.adjust(
        'gain',
        () => c.gain,
        (v) => (c.gain = v),
        100,
      )
      return
    }
    for (const k of ['zoom', 'x', 'y'] as const)
      this.adjust(
        k,
        () => c[k],
        (v) => (c[k] = v),
        100,
      )
    $('reset').onclick = () => this.host.edit(() => T.resetTransform(c))
    if (t.kind === 'text') {
      this.adjust(
        'size',
        () => c.size,
        (v) => (c.size = v),
      )
      for (const key of ['caption', 'color'] as const) {
        const k = key === 'caption' ? 'text' : 'color',
          el = input(key),
          old = c[k]
        el.oninput = () => {
          c[k] = el.value
          this.host.live()
        }
        el.onchange = () => {
          c[k] = old
          this.host.edit(() => (c[k] = el.value))
        }
      }
      input('box').onchange = () => this.host.edit(() => (c.box = input('box').checked))
      return
    }
    for (const fit of ['contain', 'cover'] as const)
      $(fit).onclick = () =>
        this.host.edit(() => {
          c.fit = fit
          c.zoom = 1
          delete c.stretchX
          delete c.stretchY
        })
    if (a) {
      const [width, height] = T.dimensions(p)
      const view = { width, height }
      input('zoom').addEventListener('input', () => {
        const box = pictureRect(c, a, view)
        input('visualWidth').value = String(Math.round(box.width))
        input('visualHeight').value = String(Math.round(box.height))
      })
      for (const key of ['visualWidth', 'visualHeight']) {
        input(key).onchange = () =>
          this.host.edit(() => {
            const n = Number(input(key).value)
            if (n < 2 || n > 65536) throw Error(tr('sizeRange'))
            const box = pictureRect(c, a, view)
            if (key === 'visualWidth') box.width = n
            else box.height = n
            Object.assign(c, dimensionsOf(c, a, view, box.width, box.height))
          })
      }
    }
    const match = input('fitCanvas')
    match.checked = this.fitCanvas
    match.onchange = () => (this.layerOnly = match.checked ? '' : c.id)
    for (let i = 0; i < 4; i++)
      input('crop' + i).onchange = () => {
        if (!a) return
        const crop = c.crop.slice()
        crop[i] = Number(input('crop' + i).value) / 100
        this.applyCrop(c, a, crop)
      }
    $('uncrop').onclick = () => this.host.edit(() => T.resetCrop(p, c))
    $('cropEdit').onclick = () => this.host.action('crop')
    input('filter').onchange = () => this.host.edit(() => (c.filter = input('filter').value))
    this.adjust(
      'blur',
      () => c.blur,
      (v) => (c.blur = v),
      1,
      '',
    )
  }
}
