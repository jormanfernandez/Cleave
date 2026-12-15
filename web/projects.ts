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
  token: string
}
type Conflict = { conflict: true; id: string; name: string }

export class Projects {
  private timer = 0
  private saving?: Promise<void>
  private activating: Promise<void> = Promise.resolve()
  private generation = 0
  private saved = 0
  private navigation = 0
  constructor(
    private current: () => Project,
    private load: (p: Project) => void,
  ) {}
  get dirty() {
    return this.saved !== this.generation
  }
  ready() {
    return this.activating
  }
  changed() {
    this.generation++
    $('saved').textContent = 'Guardando…'
    clearTimeout(this.timer)
    this.timer = window.setTimeout(() => void this.flush().catch(notify), 400)
  }
  async flush() {
    clearTimeout(this.timer)
    const target = this.generation
    while (this.saved < target) {
      this.saving ??= this.save().finally(() => {
        this.saving = undefined
      })
      await this.saving
    }
  }
  private async save() {
    try {
      await this.ready()
      const generation = this.generation
      const p = this.current()
      const name = p.name
      // api serializes immediately. A queued save must use the ID returned by the previous one.
      const result = await api<true | Conflict>('save', p)
      if (result !== true && result.conflict) this.useCopy(result, name)
      this.saved = generation
      if (!this.dirty) $('saved').textContent = 'Guardado'
    } catch (e) {
      $('saved').textContent = 'Sin guardar'
      throw e
    }
  }
  private useCopy(copy: Conflict, originalName: string) {
    const p = this.current()
    p.id = copy.id
    if (p.name === originalName) {
      p.name = copy.name
      if (input('name').value === originalName) input('name').value = p.name
      document.title = p.name + ' — Cleave'
    }
    notify('El proyecto cambió en disco. Tus cambios se guardaron en una copia y seguís editándola.')
  }
  private activate(project: Project, token: string) {
    const id = project.id
    this.activating = this.activating
      .then(async () => {
        await api('activate', { id, token })
      })
      .catch(notify)
    this.load(project)
  }
  private async open(id: string, active: () => boolean) {
    const generation = this.generation
    const { project, missing, token } = await api<Opened>('open', id)
    if (!active()) return
    if (this.dirty || generation !== this.generation)
      throw Error('El proyecto actual recibió cambios. Volvé a abrir Proyectos para continuar.')
    T.validate(project)
    this.activate(project, token)
    $('saved').textContent = 'Guardado'
    if (missing.length)
      notify(
        'No se encontraron los originales de ' + missing.join(', ') + '. Volvé a colocarlos en su ubicación.',
      )
  }
  async resume() {
    const navigation = ++this.navigation
    const generation = this.generation
    const active = () => navigation === this.navigation && generation === this.generation
    const { projects, errors } = await api<Library>('list')
    if (!active()) return
    if (errors.length) notify('No se pudieron leer ' + errors.length + ' proyectos. Se conservaron en disco.')
    if (projects.length) await this.open(projects[0].id, active)
  }
  async show() {
    this.navigation++
    const active = this.waiting('Leyendo proyectos…')
    try {
      await this.flush()
      if (!active()) return
      const { projects } = await api<Library>('list')
      if (active()) this.list(projects)
    } catch (e) {
      if (active()) modal('No se pudieron listar los proyectos', '<p>' + html(e) + '</p>')
    }
  }
  private waiting(message: string) {
    modal('Proyectos', '<p>' + html(message) + '</p>')
    const panel = $('body').firstElementChild!
    return () => dialog.open && panel.isConnected
  }
  private async switchTo(target: string | Project) {
    const active = this.waiting('Abriendo proyecto…')
    try {
      await this.flush()
      if (!active()) return
      if (this.dirty) throw Error('Hay cambios nuevos. Volvé a abrir Proyectos para continuar.')
      if (typeof target === 'string') await this.open(target, active)
      else {
        this.activate(target, '')
        this.changed()
      }
      if (active()) dialog.close()
    } catch (e) {
      if (active()) modal('No se pudo abrir el proyecto', '<p>' + html(e) + '</p>')
    }
  }
  private list(projects: Entry[]) {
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
      void this.switchTo(T.project(name))
    }
    dialog
      .querySelectorAll<HTMLButtonElement>('[data-id]')
      .forEach((btn) => (btn.onclick = () => void this.switchTo(btn.dataset.id!)))
  }
}
