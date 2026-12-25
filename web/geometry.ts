import type { Clip } from './types'
import { clamp } from './timeline.mjs'

export interface Size {
  width: number
  height: number
}
export interface Rectangle extends Size {
  left: number
  top: number
}

function centered(c: Clip, view: Size, width: number, height: number): Rectangle {
  return { left: c.x * view.width - width / 2, top: c.y * view.height - height / 2, width, height }
}

export function pictureRect(c: Clip, source: Size, view: Size): Rectangle {
  const [l, t, r, b] = c.crop
  const sw = source.width * (1 - l - r),
    sh = source.height * (1 - t - b)
  const fit = c.fit === 'contain' ? Math.min : Math.max
  const scale = fit(view.width / sw, view.height / sh) * c.zoom
  return centered(c, view, sw * scale * (c.stretchX ?? 1), sh * scale * (c.stretchY ?? 1))
}

export function titleLayout(c: Clip, view: Size, ctx: CanvasRenderingContext2D) {
  const size = (c.size * Math.min(view.width, view.height) * c.zoom) / 100
  const lines = c.text.split(/\r?\n/)
  const lineHeight = size * 1.2
  const font = `bold ${size}px "Segoe UI", sans-serif`
  ctx.font = font
  const padX = c.box ? size * 0.36 : 0,
    padY = c.box ? size * 0.12 : 0
  let width = 0
  for (const line of lines) width = Math.max(width, ctx.measureText(line).width)
  const bounds = centered(c, view, width + 2 * padX, lineHeight * lines.length + 2 * padY)
  return { bounds, size, lines, lineHeight, font, padX, padY }
}

export function dimensionsOf(c: Clip, source: Size, view: Size, w: number, h: number) {
  const base = pictureRect({ ...c, stretchX: 1, stretchY: 1 }, source, view)
  return { stretchX: clamp(w / base.width, 0.001, 100), stretchY: clamp(h / base.height, 0.001, 100) }
}

function anchor(c: Clip, view: Size, dx: number, dy: number): Clip {
  return { ...c, x: clamp(c.x + dx / view.width, 0, 1), y: clamp(c.y + dy / view.height, 0, 1) }
}

function direction(handle: string) {
  const x = handle.includes('w') ? -1 : handle.includes('e') ? 1 : 0
  const y = handle.includes('n') ? -1 : handle.includes('s') ? 1 : 0
  return { x, y }
}

export function resizeClip(
  c: Clip,
  view: Size,
  rect: Rectangle,
  handle: string,
  dx: number,
  dy: number,
  free = false,
): Clip {
  if (handle === 'move') return anchor(c, view, dx, dy)
  const { x, y } = direction(handle)
  const { width: w, height: h } = rect
  const corner = x !== 0 && y !== 0
  if (!c.asset || (corner && !free)) {
    // Project pointer motion onto the diagonal through the fixed corner.
    const ratio = 1 + (dx * x * w + dy * y * h) / (w * w + h * h)
    const zoom = clamp(c.zoom * ratio, 0.05, 10)
    const factor = zoom / c.zoom - 1
    return anchor({ ...c, zoom }, view, (x * w * factor) / 2, (y * h * factor) / 2)
  }
  const sx = c.stretchX ?? 1,
    sy = c.stretchY ?? 1
  const stretchX = clamp((sx * Math.max(2, w + dx * x)) / w, 0.001, 100)
  const stretchY = clamp((sy * Math.max(2, h + dy * y)) / h, 0.001, 100)
  return anchor(
    { ...c, stretchX, stretchY },
    view,
    (x * w * (stretchX / sx - 1)) / 2,
    (y * h * (stretchY / sy - 1)) / 2,
  )
}

// Crop in source coordinates. Recompute the fit multipliers so every remaining
// pixel stays put, including when the limiting axis of contain/cover changes.
export function cropClip(
  c: Clip,
  view: Size,
  source: Size,
  handle: string,
  dx: number,
  dy: number,
  fitCanvas: boolean,
): Clip {
  const rect = pictureRect(c, source, view)
  const [l, t, r, b] = c.crop
  const fullW = rect.width / (1 - l - r),
    fullH = rect.height / (1 - t - b)
  const snap = (v: number, length: number) => fitCanvas ? (2 * Math.round((v * length) / 2)) / length : v
  const sx = snap(dx / fullW, source.width)
  const sy = snap(dy / fullH, source.height)
  if (handle === 'move') {
    const shiftX = clamp(sx, -r, l)
    const shiftY = clamp(sy, -b, t)
    return { ...c, crop: [l - shiftX, t - shiftY, r + shiftX, b + shiftY] }
  }
  const { x, y } = direction(handle)
  const left = x < 0 ? clamp(l + sx, 0, 0.979999 - r) : l
  const top = y < 0 ? clamp(t + sy, 0, 0.979999 - b) : t
  const right = x > 0 ? clamp(r - sx, 0, 0.979999 - l) : r
  const bottom = y > 0 ? clamp(b - sy, 0, 0.979999 - t) : b
  const next = anchor(
    { ...c, crop: [left, top, right, bottom] },
    view,
    ((left - l - right + r) * fullW) / 2,
    ((top - t - bottom + b) * fullH) / 2,
  )
  return {
    ...next,
    ...dimensionsOf(next, source, view, fullW * (1 - left - right), fullH * (1 - top - bottom)),
  }
}
