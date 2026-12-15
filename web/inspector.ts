import type { Project, Clip, Asset } from './types'
import { pictureRect, dimensionsOf } from './geometry'
import * as T from './timeline.mjs'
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
  return `<section><h3>${icon('Clock3')} Tiempo</h3><div class="pair">${box('at', 'Posición', c.start)}${box('dur', 'Duración', c.duration)}</div>
    ${hasSource ? `<div class="pair">${box('sourceIn', 'Inicio en origen', c.offset)}${box('sourceOut', 'Fin en origen', c.offset + c.duration)}</div>` : ''}
    ${c.group ? `<button id="unlink" class="sub">${icon('Link2')} Desvincular pistas</button>` : ''}</section>`
}
function sizeFields(c: Clip, a: Asset, p: Project) {
  const [width, height] = T.dimensions(p)
  const box = pictureRect(c, a, { width, height })
  return `<div class="pair size-fields">
    ${numberBox('visualWidth', 'Ancho (px)', Math.round(box.width), 65536)}
    ${numberBox('visualHeight', 'Alto (px)', Math.round(box.height), 65536)}
    </div>`
}
function geometry(c: Clip, a: Asset | undefined, p: Project) {
  return `<section><h3>${icon('Move')} Transformar<button id="reset" title="Restablecer posición y escala">${icon('RotateCcw')}</button></h3>
    ${c.asset ? `<div class="choice"><button id="contain" class="${c.fit === 'contain' ? 'active' : ''}">Ajustar</button><button id="cover" class="${c.fit === 'cover' ? 'active' : ''}">Rellenar</button></div>` : ''}
    ${a ? sizeFields(c, a, p) : ''}
    ${slider('zoom', 'Escala', c.zoom * 100, 5, 1000)}
    ${slider('x', 'Centro X', c.x * 100)}${slider('y', 'Centro Y', c.y * 100)}</section>`
}
function video(c: Clip) {
  const filters = [
    ['none', 'Natural'],
    ['mono', 'Blanco y negro'],
    ['warm', 'Cálido'],
    ['cool', 'Frío'],
    ['vivid', 'Vívido'],
  ]
  return `<section><h3>${icon('Crop')} Recorte <small>%</small><button id="uncrop" title="Restablecer recorte">${icon('RotateCcw')}</button></h3>
    <div class="pair">${['Izq.', 'Arriba', 'Der.', 'Abajo'].map((v, i) => numberBox('crop' + i, v, c.crop[i] * 100, 98)).join('')}</div>
    <button id="cropEdit" class="border">Editar encuadre…</button></section>
    <section><h3>${icon('Palette')} Color y efectos</h3>
    <select aria-label="Filtro de color" id="filter">${filters.map(([v, name]) => `<option value="${v}" ${v === c.filter ? 'selected' : ''}>${name}</option>`).join('')}</select>
    ${slider('blur', 'Desenfoque', c.blur, 0, 20, '', 0.5)}</section>`
}
function title(c: Clip) {
  return `<section><h3>${icon('Type')} Texto</h3>
    <textarea rows="3" id="caption" aria-label="Texto del título">${html(c.text)}</textarea>
    ${slider('size', 'Tamaño', c.size, 1, 30, '%', 0.5)}
    <div class="line"><label>Color <input type="color" id="color" value="${html(c.color)}"></label>
    <label><input id="box" type="checkbox" ${c.box ? 'checked' : ''}> Fondo</label></div></section>`
}

export class Inspector {
  private tab = 'project'
  private root = $('settings')
  private last = ''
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
    this.root.innerHTML = `<section><h3>${icon('Proportions')} Formato del lienzo</h3>
      <div class="ratios">${formats.map(([name, r]) => `<button data-r="${r}" class="${Math.abs(r - p.ratio) < 0.000001 ? 'active' : ''}"><b style="aspect-ratio:${r || 1.6}"></b>${name}</button>`).join('')}</div>
      <div class="custom"><input type="number" id="rw" min="1" aria-label="Ancho" value="${w}"> × <input type="number" min="1" id="rh" aria-label="Alto" value="${h}"><button id="applyRatio" title="Aplicar proporción personalizada">${icon('Check')}</button></div>
      <small>La proporción se conserva al exportar. Elegí la resolución al final.</small></section>
      <section><h3>${icon('Volume2')} Mezcla estéreo</h3>${slider('master', 'General', p.master * 100, 0, 200)}</section>
      <section><h3>${icon('Info')} Origen</h3>${
        a
          ? `<b class="ellipsis" title="${html(a.path)}">${html(a.name)}</b>
      <p>${a.width} × ${a.height} · ${html(a.codec.toUpperCase())} ${a.fps ? '· ' + videoRate(a.fps) : ''}</p>
      <small>${bytes(a.bytes)}${a.bitrate ? ' · ' + (a.bitrate / 1e6).toFixed(1) + ' Mb/s' : ''}${a.hdr ? ' · HDR' : ''}</small>`
          : '<small>El primer video define el códec, la resolución inicial y los fotogramas por segundo.</small>'
      }</section>`
    this.root
      .querySelectorAll<HTMLButtonElement>('[data-r]')
      .forEach((btn) => (btn.onclick = () => this.host.edit(() => (p.ratio = Number(btn.dataset.r)))))
    $('applyRatio').onclick = () => {
      const r = +input('rw').value / +input('rh').value
      if (r >= 0.125 && r <= 8 && +input('rw').value > 0) this.host.edit(() => (p.ratio = r))
      else notify('Ingresá una proporción entre 1:8 y 8:1')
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
    this.root.innerHTML = `<div class="clipname"><b class="ellipsis">${html(a?.name || 'Título')}</b>
      <small>${html(t.name)}${t.locked ? ' · Bloqueada' : ''}</small></div>
      <fieldset ${t.locked ? 'disabled' : ''}>
      ${t.kind === 'text' ? title(c) : ''}
      ${t.kind === 'audio' ? `<section><h3>${icon('Volume2')} Volumen del clip</h3>${slider('gain', 'Ganancia', c.gain * 100, 0, 200)}<small>${html(a?.audio[c.stream]?.label)} · ${html(a?.audio[c.stream]?.codec.toUpperCase())}</small></section>` : geometry(c, a, p)}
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
    $('reset').onclick = () =>
      this.host.edit(() => {
        c.x = 0.5
        c.y = t.kind === 'text' ? 0.78 : 0.5
        c.zoom = 1
        delete c.stretchX
        delete c.stretchY
      })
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
            if (n < 2 || n > 65536) throw Error('Usá un tamaño entre 2 y 65536 px.')
            const box = pictureRect(c, a, view)
            if (key === 'visualWidth') box.width = n
            else box.height = n
            Object.assign(c, dimensionsOf(c, a, view, box.width, box.height))
          })
      }
    }
    for (let i = 0; i < 4; i++)
      input('crop' + i).onchange = () =>
        this.host.edit(() => (c.crop[i] = Number(input('crop' + i).value) / 100))
    $('uncrop').onclick = () => this.host.edit(() => (c.crop = [0, 0, 0, 0]))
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
