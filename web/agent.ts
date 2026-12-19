import { native } from './desktop'
import { titleImages } from './titleImages'
import { draft, insert, project } from './timeline.mjs'
import { apply, measure, place, type MediaPlacement } from './agentEdit'
import type { Asset, Project } from './types'

type Request =
  | { action: 'draft'; asset?: Asset; name?: string }
  | { action: 'insert'; project: Project; placement: MediaPlacement }
  | { action: 'apply'; project: Project; items: Parameters<typeof apply>[1]; exclusive: boolean }
  | { action: 'images'; project: Project; resolution: number; measure?: boolean }

async function prepare(input: Request) {
  switch (input.action) {
    case 'insert': return place(input.project, input.placement)
    case 'apply': return apply(input.project, input.items, input.exclusive)
    case 'images': {
      const images = await titleImages(input.project, input.resolution)
      return input.measure ? { ...images, layout: measure(input.project, input.resolution) } : images
    }
    case 'draft': {
      const p = input.name ? project(input.name) : draft()
      if (input.asset) {
        p.assets.push(input.asset)
        insert(p, input.asset, 0)
      }
      return p
    }
  }
}

const bridge = native
if (!bridge) throw Error('WebView2 is required')
bridge.addEventListener('message', async ({ data }: MessageEvent<Request>) => {
  try {
    bridge.postMessage(JSON.stringify({ result: await prepare(data) }))
  } catch (e) {
    bridge.postMessage(JSON.stringify({ error: String(e) }))
  }
})
bridge.postMessage('ready')
