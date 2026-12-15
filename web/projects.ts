import type { Project } from './types'
import { $, input, html, icon, api, dialog, modal, notify } from './common'
import * as T from './timeline.mjs'

interface Entry {
  id: string
  name: string
  count: number
  modified: number
  notes: string
}
interface Library {
  projects: Entry[]
  errors: string[]
}
interface Opened {
  project: Project
  missing: string[]
}

export class Projects {
  private pending = false
  private timer = 0
  private saving: Promise<void> = Promise.resolve()
  private generation = 0
  constructor(
    private current: () => Project,
    private load: (p: Project) => void,
  ) {}
  get dirty() {
    return this.pending
  }
  changed() {
    this.pending = true
    this.generation++
    $('saved').textContent = 'Guardando…'
    clearTimeout(this.timer)
    this.timer = window.setTimeout(() => void this.flush().catch(notify), 400)
  }
  async flush() {
    clearTimeout(this.timer)
    if (!this.pending) return
    const p = structuredClone(this.current())
    const generation = this.generation
    const operation = this.saving
      .catch(() => {})
      .then(async () => {
        await api('save', p)
        if (generation === this.generation) {
          this.pending = false
          $('saved').textContent = 'Guardado'
        }
      })
    this.saving = operation
    try {
      await operation
    } catch (e) {
      $('saved').textContent = 'Sin guardar'
      throw e
    }
  }
  private async open(id: string) {
    const { project, missing } = await api<Opened>('open', id)
    T.validate(project)
    this.load(project)
    $('saved').textContent = 'Guardado'
    if (missing.length)
      notify(
        'No se encontraron los originales de ' + missing.join(', ') + '. Volvé a colocarlos en su ubicación.',
      )
  }
  async resume() {
    const { projects, errors } = await api<Library>('list')
    if (errors.length) notify('No se pudieron leer ' + errors.length + ' proyectos. Se conservaron en disco.')
    if (projects.length) await this.open(projects[0].id)
  }
  async show() {
    await this.flush()
    const { projects } = await api<Library>('list')
    modal(
      'Proyectos',
      `<form id="create"><input id="newName" maxlength="120" placeholder="Nombre del proyecto" aria-label="Nombre del nuevo proyecto" required><button class="primary">${icon('Plus')} Crear proyecto</button></form>
      <h3>Recientes</h3><div class="recents">${
        projects
          .map(
            (p) => `<button data-id="${html(p.id)}">${icon('Folder')}<div><b>${html(p.name)}</b>
      <small>${new Date(p.modified).toLocaleString('es-AR')} · ${p.count} archivos</small>${p.notes ? `<small class="ellipsis">${html(p.notes)}</small>` : ''}</div>${p.id === this.current().id ? icon('Check') : ''}</button>`,
          )
          .join('') || '<p>Acá van a aparecer tus proyectos guardados.</p>'
      }</div>
      <small>Guardado local automático. Los archivos originales se leen desde su ubicación.</small>`,
    )
    $('create').onsubmit = (e) => {
      e.preventDefault()
      const name = input('newName').value.trim()
      if (!name) return
      this.load(T.project(name))
      this.changed()
      dialog.close()
    }
    dialog.querySelectorAll<HTMLButtonElement>('[data-id]').forEach(
      (btn) =>
        (btn.onclick = async () => {
          try {
            await this.open(btn.dataset.id!)
            dialog.close()
          } catch (e) {
            modal('No se pudo abrir el proyecto', '<p>' + html(e) + '</p>')
          }
        }),
    )
  }
}
