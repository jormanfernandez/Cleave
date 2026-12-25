import { $, bytes, icon, input } from './common'
import { locale, tr } from './i18n.mjs'
import * as T from './timeline.mjs'
import type { Preset, Project } from './types'

export function settingsMarkup(project: Project) {
  const size = T.dimensions(project).join(' × ')
  const native = project.canvasShortSide ? tr('canvas') : tr('source')
  return `<fieldset id="exportSettings">
    <div class="pair">
      <label class="stack">${tr('resolution')}<select id="resolution">
        <option value="0">${native} · ${size}</option>
        <option value="720">720p · HD</option><option value="1080">1080p · Full HD</option>
        <option value="1440">2K · 1440p QHD</option><option value="2160">4K · 2160p UHD</option>
        <option value="custom">${tr('customSize')}</option>
      </select></label>
      <div class="stack">${tr('linkedSize')}
        <div class="linked-size" title="${tr('linkedSizeHint')}">
          <input type="number" id="exportWidth" min="2" max="8192" step="2" aria-label="${tr('widthPx')}">
          ${icon('Link2')}
          <input type="number" id="exportHeight" min="2" max="8192" step="2" aria-label="${tr('heightPx')}">
        </div>
      </div>
    </div>
    <div class="pair">
      <label class="stack">${tr('profile')}<select id="mode">
        <option value="balanced">${tr('balanced')}</option><option value="quality">${tr('quality')}</option>
        <option value="small">${tr('small')}</option><option value="target">${tr('targetProfile')}</option>
        <option value="lossless">${tr('losslessProfile')}</option>
      </select></label>
      <label class="stack">${tr('scalingFilter')}<select id="scaler">
        <option value="auto">${tr('automaticScale')}</option>
        <option value="lanczos">${tr('detailedScale')}</option>
        <option value="spline">${tr('smoothScale')}</option>
        <option value="neighbor">${tr('pixelScale')}</option>
      </select></label>
    </div>
    <div class="pair" id="sizeGoal" hidden>
      <label class="stack">${tr('targetMB')}<input id="targetMB" type="number" min="0.01" step="0.01"></label>
      <div id="savings"></div>
    </div>
    <div class="pair">
      <label class="stack">${tr('codec')}<select id="codec"><option value="auto">${tr('matchSource')}</option>
        <option value="av1">AV1</option><option value="hevc">HEVC / H.265</option><option value="h264">H.264</option>
      </select></label>
      <label class="stack">${tr('encoder')}<select id="encoder"><option id="autoEncoder" value="auto">${tr('auto')}</option>
        <option id="cpuEncoder" value="cpu">CPU · Software</option></select></label>
    </div>
    <small id="scaleInfo" hidden></small>
  </fieldset>`
}

function originalBytes(project: Project) {
  const tracks = new Set(project.tracks.filter(t => t.kind === 'video' && !t.muted).map(t => t.id))
  const videos = project.clips.filter(c => tracks.has(c.track))
  if (videos.length !== 1) return 0
  const clip = videos[0]
  const source = project.assets.find(a => a.id === clip.asset)
  return source?.kind === 'video' && clip.duration === source.duration && T.length(project) === clip.duration
    ? source.bytes : 0
}

function showSavings(original: number, target: number) {
  const note = $('savings')
  note.replaceChildren()
  if (!original) return
  note.textContent = tr('referenceSize', bytes(original))
  if (target <= 0) return
  const savings = document.createElement('b')
  const percent = (1 - target * 1e6 / original) * 100
  savings.textContent = percent > 0
    ? tr('savings', percent.toLocaleString(locale(), { maximumFractionDigits: 1 }))
    : tr('noSavings')
  note.append(savings)
}

type Refresh = (typing?: boolean) => void

function bindSize(project: Project, update: Refresh) {
  const resolution = input('resolution')
  const w = input('exportWidth'), h = input('exportHeight')
  const native = T.dimensions(project)
  const setSize = ([width, height]: number[]) => {
    w.value = String(width)
    h.value = String(height)
  }
  setSize(native)
  resolution.onchange = () => {
    if (resolution.value !== 'custom') setSize(T.dimensions(project, +resolution.value))
    else {
      w.focus()
      w.select()
    }
    update()
  }
  for (const field of [w, h]) {
    const other = field === w ? h : w
    field.oninput = () => {
      resolution.value = 'custom'
      const size = T.proportionalSize(project, field === w ? 'width' : 'height', +field.value)
      other.value = field.value ? String(size[field === w ? 1 : 0]) : ''
      update(true)
    }
    field.onchange = () => {
      const n = +field.value
      if (Number.isInteger(n) && n >= 2 && n <= 8192 && n % 2) {
        setSize(T.proportionalSize(project, field === w ? 'width' : 'height', n))
        update()
      }
    }
    field.onkeydown = event => {
      if (event.key === 'Enter') field.blur()
    }
  }
  return () => {
    const custom = resolution.value === 'custom'
    const width = +w.value, height = +h.value
    const scaled = width !== native[0] || height !== native[1]
    const filter = input('scaler')
    filter.disabled = !scaled
    const factor = width / native[0]
    $('scaleInfo').hidden = factor <= 1
    $('scaleInfo').textContent = tr('upscaleHint', factor.toLocaleString(locale(), { maximumFractionDigits: 2 }), native.join(' × '))
    if (custom && [width, height].some(n => !Number.isInteger(n) || n < 2 || n > 8192 || n % 2))
      throw Error(tr('sizeLimits'))
    return {
      resolution: custom ? 0 : +resolution.value,
      ...(custom && { width, height }),
      ...(scaled && filter.value !== 'auto' && { scaler: filter.value }),
    }
  }
}

function bindProfile(original: number, update: Refresh) {
  const mode = input('mode'), codec = input('codec'), encoder = input('encoder')
  const mb = input('targetMB')
  let previousCodec = ''
  let standardEncoder = 'auto', targetEncoder = 'auto'
  let previousMode = mode.value
  mode.onchange = () => {
    const target = mode.value === 'target'
    const lossless = mode.value === 'lossless'
    if (lossless && !codec.disabled) previousCodec = codec.value
    if (lossless) codec.value = 'h264'
    else if (codec.disabled) codec.value = previousCodec
    codec.disabled = lossless
    if (previousMode === 'target') targetEncoder = encoder.value
    else if (previousMode !== 'lossless') standardEncoder = encoder.value
    previousMode = mode.value
    encoder.disabled = lossless
    encoder.value = lossless ? 'cpu' : target ? targetEncoder : standardEncoder
    $('cpuEncoder').textContent = target ? tr('cpuPasses') : 'CPU · Software'
    $('sizeGoal').hidden = !target
    if (target && !mb.value) {
      const reference = original || Number($('estimate').dataset.bytes)
      if (reference) mb.value = String(Math.max(0.01, Number((reference * 0.75 / 1e6).toFixed(2))))
    }
    $('estimateHint').textContent = tr(lossless ? 'losslessHint' : target ? 'autoTargetHint' : 'estimateHint')
    update()
  }
  mb.oninput = () => update(true)
  for (const field of [codec, encoder, input('scaler')]) field.onchange = () => update()
  return () => {
    if (mode.value === 'target') {
      showSavings(original, +mb.value)
      if (!(+mb.value > 0)) throw Error(tr('validTarget'))
    }
    return {
      encoder: encoder.value,
      codec: codec.value,
      mode: mode.value,
      ...(mode.value === 'target' && { targetMB: +mb.value }),
    }
  }
}

export function bindSettings(project: Project, update: Refresh): () => Preset {
  const size = bindSize(project, update)
  const profile = bindProfile(originalBytes(project), update)
  return () => ({ ...size(), ...profile() })
}
