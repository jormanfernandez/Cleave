import type { Project } from './types'
import { tr } from './i18n.mjs'
import { titlePng } from './preview'
import { dimensions, track } from './timeline.mjs'

export async function titleImages(project: Project, resolution: number) {
  const [w, h] = dimensions(project, resolution)
  const titles: Record<string, string> = {}
  const regions: Record<string, number[]> = {}
  const seen = new Map<string, string>()
  let bytesUsed = 0
  for (const c of project.clips) {
    if (c.asset || track(project, c).muted) continue
    const shape = JSON.stringify([c.text, c.size, c.zoom, c.x, c.y, c.color, c.box])
    const previous = seen.get(shape)
    if (previous) {
      titles[c.id] = '@' + previous
      continue
    }
    const { png, region } = await titlePng(c, w, h)
    regions[c.id] = region
    bytesUsed += png.length
    if (bytesUsed > 48 * 1024 * 1024) throw Error(tr('titlesTooLarge'))
    titles[c.id] = png
    seen.set(shape, c.id)
  }
  return { titles, regions }
}
