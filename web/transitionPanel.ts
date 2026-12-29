import { $, icon, input } from './common'
import { tr } from './i18n.mjs'
import * as T from './timeline.mjs'
import type { Clip, Project, Transition } from './types'

const edges = ['transitionIn', 'transitionOut'] as const
const defaultFade: Transition = { kind: 'fade', seconds: 0.5 }

function row(c: Clip, edge: typeof edges[number], video: boolean) {
  const value = c[edge]
  const choices: Transition['kind'][] = video ? ['fade', 'white', 'slide', 'wipe'] : ['fade']
  const options = choices.map(kind =>
    `<option value="${kind}" ${value?.kind === kind ? 'selected' : ''}>${tr(kind)}</option>`)
  const seconds = value ? Number(value.seconds.toFixed(3)) : ''
  return `<div class="transition-row">
    <label for="${edge}">${tr(edge)}</label>
    <select id="${edge}"><option value="">${tr('noTransition')}</option>${options.join('')}</select>
    <label class="transition-time">
      <input type="number" id="${edge}Time" aria-label="${tr('transitionTime', tr(edge))}"
        min="0" max="${T.transitionRoom(c, edge)}" step="0.1" value="${seconds}" ${value ? '' : 'disabled'}>s
    </label></div>`
}

export class TransitionPanel {
  private selected = ''
  private includeSound = true

  markup(p: Project, c: Clip) {
    const video = T.track(p, c).kind === 'video'
    const linked = video && T.linked(p, c).some(v => T.track(p, v).kind === 'audio')
    const next = T.nextClip(p, c)
    const gap = next ? next.start - T.end(c) : 0
    if (this.selected !== c.id) {
      this.selected = c.id
      this.includeSound = linked && T.linked(p, c).every(v => !T.track(p, v).locked &&
        edges.every(edge => v[edge]?.seconds === c[edge]?.seconds))
    }
    return `<section class="transitions"><h3>${icon('Blend')}${tr('transitions')}</h3>
      ${edges.map(edge => row(c, edge, video)).join('')}
      ${linked ? `<label class="transition-link"><input id="withSound" type="checkbox"
        ${this.includeSound ? 'checked' : ''}> ${tr('withSound')}</label>` : ''}
      ${next ? `<button id="applyCut" class="border" title="${tr('cutHint')}">${icon('ArrowRightToLine')}
        ${tr(c.transitionOut ? 'applyCut' : 'fadeCut')}</button>
        ${gap > 0.001 ? `<small>${tr('cutGap', Number(gap.toFixed(3)))}</small>` : ''}` : ''}
      </section>`
  }

  bind(c: Clip, edit: (fn: (p: Project) => void) => void) {
    const sound = input('withSound')
    if (sound) sound.onchange = () => (this.includeSound = sound.checked)
    for (const edge of edges) {
      const select = $<HTMLSelectElement>(edge)
      const duration = input(edge + 'Time')
      select.onchange = () => {
        const kind = select.value as Transition['kind']
        const seconds = c[edge]?.seconds ?? defaultFade.seconds
        edit(p => T.setTransition(p, c, edge, kind ? { kind, seconds } : undefined, !!sound?.checked))
      }
      duration.onchange = () => {
        const seconds = duration.valueAsNumber
        const value = seconds === 0 ? undefined : { ...c[edge]!, seconds }
        edit(p => T.setTransition(p, c, edge, value, !!sound?.checked))
      }
    }
    const pair = $('applyCut')
    if (pair) pair.onclick = () =>
      edit(p => T.setTransition(p, c, 'transitionOut', c.transitionOut ?? defaultFade, !!sound?.checked, true))
  }
}
