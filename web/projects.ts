import { tr } from './i18n.mjs'
import type { Project } from './types'
import { $, input, html, api, dialog, modal, notify } from './common'
import { projectDialog, confirmAction, saveDialog, type Entry, type Library } from './projectDialog'
import * as T from './timeline.mjs'

interface Opened {
  project: Project
  missing: string[]
  token: string
}
type Conflict = { conflict: true; id: string; name: string }
type Target = string | Project
const close = () => dialog.close()

export class Projects {
  private requested = -1
  private copyFrom = ''
  private saving?: Promise<void>
  private activating: Promise<void> = Promise.resolve()
  private generation = 0
  private saved = 0
  locked = false
  constructor(
    private current: () => Project,
    private load: (p: Project) => void,
  ) {}
  get draft() {
    return this.current().id === T.DRAFT_ID
  }
  get dirty() {
    return this.saved !== this.generation
  }
  get displayName() {
    return this.draft ? tr('untitled') : this.current().name
  }
  get suggestion() {
    return this.current().assets[0]?.name.replace(/\.[^.]+$/, '') || tr('untitled')
  }
  start() {
    this.indicate()
    this.activating = api<void>('activate', { id: T.DRAFT_ID, token: '' })
    void this.activating.catch(notify)
  }
  ready() {
    return this.activating
  }
  indicate() {
    input('name').readOnly = this.draft
    $('closeProject').hidden = this.draft && !this.dirty
    const save = $<HTMLButtonElement>('saveProject')
    save.disabled = !this.draft && !this.dirty
    const title = this.draft ? tr('saveAsTip') : tr('saveChanges')
    save.title = title
    save.setAttribute('aria-label', title)
    $('notesHint').textContent = tr('keepNotes')
    $('saved').textContent = this.saving ? tr('saving') : this.dirty ? tr('unsaved') : this.draft ? tr('quickEdit') : tr('saved')
    $('saved').classList.toggle('pending', this.dirty)
  }
  changed() {
    this.generation++
    if (this.generation === this.saved + 1 || this.saving) this.indicate()
  }
  // Only explicit requests write a project. A queued click captures its own edit,
  // but inherits the actual ID if the previous save resolved a conflict.
  private flush(): Promise<void> {
    if (this.draft || !this.dirty || this.requested === this.generation) return this.saving ?? Promise.resolve()
    const generation = this.generation
    const original = this.current()
    const snapshot = this.saving ? structuredClone(original) : original
    const previous = this.saving
    this.requested = generation
    $('saved').textContent = tr('saving')
    const run = async () => {
      if (previous) await previous
      const p = this.current()
      if (snapshot.id !== p.id) {
        snapshot.id = p.id
        if (snapshot.name === original.name || snapshot.name === this.copyFrom) snapshot.name = p.name
      }
      const name = snapshot.name
      const result = await api<true | Conflict>('save', snapshot)
      if (result !== true && result.conflict) this.useCopy(result, name)
      this.saved = generation
    }
    const task = run().finally(() => {
      if (this.saving === task) {
        this.saving = undefined
        this.requested = -1
        this.indicate()
      }
    })
    this.saving = task
    return task
  }
  private useCopy(copy: Conflict, originalName: string) {
    this.copyFrom = originalName
    const p = this.current()
    p.id = copy.id
    if (p.name === originalName) {
      p.name = copy.name
      if (input('name').value === originalName) input('name').value = p.name
      document.title = p.name + ' — Cleave'
    }
    notify(tr('conflict'))
  }
  requestSave(then?: () => void) {
    if (this.draft) {
      saveDialog(this.suggestion, (name) => void this.commit(tr('savingProject'), () => this.promote(name), then))
    } else if (then) {
      void this.commit(tr('savingChanges'), () => this.flush(), then)
    } else void this.flush().catch(notify)
  }
  private async promote(name: string) {
    await this.ready()
    const p = this.current()
    const id = T.uid()
    const generation = this.generation
    const result = await api<true | Conflict>('save', { ...p, id, name })
    // Keep the selection, playhead and undo history when promoting a draft.
    p.id = result === true ? id : result.id
    p.name = result === true ? name : result.name
    this.saved = generation
    input('name').value = p.name
    document.title = p.name + ' — Cleave'
    this.indicate()
    if (!p.assets.length) $('empty').querySelector('p')!.textContent = tr('firstFile')
    close()
  }
  private waiting(message: string) {
    modal(tr('projects'), '<p>' + html(message) + '</p>')
    const panel = $('body').firstElementChild!
    return () => dialog.open && panel.isConnected
  }
  // Browsing and loading may be cancelled. Once the disk operation starts, finish it before dismissing.
  private async commit(message: string, run: () => Promise<void>, then?: () => void) {
    this.waiting(message)
    const dismiss = $<HTMLButtonElement>('close')
    dismiss.disabled = this.locked = true
    try {
      await run()
    } catch (e) {
      modal(tr('operationFailed'), '<p>' + html(e) + '</p>')
      return
    } finally {
      dismiss.disabled = this.locked = false
    }
    if (then && !this.dirty) then()
  }
  private async activate(project: Project, token = '') {
    await api('activate', { id: project.id, token })
    this.saved = this.generation
    this.load(project)
    this.indicate()
  }
  closeProject() {
    this.switchTo(T.draft(), true)
  }
  async beforeLeaving(proceed: () => void, cancel: () => void = close) {
    if (this.locked) return
    if (this.saving) {
      const active = this.waiting(tr('finishingSave'))
      try {
        await this.saving
      } catch (e) {
        if (active()) modal(tr('saveFailed'), '<p>' + html(e) + '</p>')
        return
      }
      if (!active()) return
    }
    if (!this.dirty) return proceed()
    confirmAction(tr('saveBeforeExit'), tr('unsavedWarning', this.displayName),
      tr('discard'), proceed, cancel, () => this.requestSave(proceed))
  }
  private switchTo(target: Target, direct = false) {
    if (target === this.current().id) return close()
    void this.beforeLeaving(() => void this.open(target), direct ? close : () => void this.show())
  }
  private async open(target: Target) {
    const active = this.waiting(tr('opening'))
    try {
      const generation = this.generation
      const opened = typeof target === 'string' ? await api<Opened>('open', target) : undefined
      if (!active()) return
      if (generation !== this.generation) throw Error(tr('editChanged'))
      const project = typeof target === 'string' ? opened!.project : target
      T.validate(project)
      await this.commit(tr('opening'), async () => {
        await this.activate(project, opened?.token)
        if (!opened && !this.draft) {
          this.changed()
          await this.flush()
        }
        close()
        if (opened?.missing.length)
          notify(tr('missingOriginal', opened.missing.join(', ')))
      })
    } catch (e) {
      if (active()) modal(tr('openFailed'), '<p>' + html(e) + '</p>')
    }
  }
  private remove(entries: Entry[]) {
    const current = entries.some((entry) => entry.id === this.current().id)
    const label = entries.length === 1 ? tr('deleteProject') : tr('deleteMany', entries.length)
    const subject = entries.length === 1 ? '“' + entries[0].name + '”' : tr('listedProjects', entries.length)
    const detail = tr('deleteWarning', subject) +
      (current ? tr('willClose') : '') +
      (current && this.dirty ? tr('willLoseChanges') : '') +
      '\n\n' + tr('keepOriginals')
    confirmAction(label, detail, label, () => void this.commit(tr('deleting'), async () => {
      const selection = entries.map(({ id, revision }) => ({ id, revision }))
      const { deleted } = await api<{ deleted: string[] }>('delete-projects', selection)
      if (deleted.includes(this.current().id)) await this.activate(T.draft())
      if (deleted.length !== entries.length)
        throw Error(tr('deleteFailed'))
      await this.show()
    }), () => void this.show())
  }
  async show() {
    const active = this.waiting(tr('loadingProjects'))
    try {
      await this.ready()
      await this.saving
      if (!active()) return
      const library = await api<Library>('list')
      if (!active()) return
      projectDialog(library, this.current().id, this.draft, {
        create: (name) => this.switchTo(T.project(name)),
        open: (id) => this.switchTo(id),
        quick: () => this.switchTo(T.draft()),
        save: () => this.requestSave(),
        remove: (entries) => this.remove(entries),
      })
    } catch (e) {
      if (active()) modal(tr('listFailed'), '<p>' + html(e) + '</p>')
    }
  }
}
