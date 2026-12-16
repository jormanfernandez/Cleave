import { tr, locale } from './i18n.mjs'
import { $, input, html, icon, modal, dialog } from './common'

export interface Entry {
  id: string
  name: string
  count: number
  modified: number
  revision: string
  notes: string
}

export interface Library {
  projects: Entry[]
  errors: string[]
}

interface Commands {
  save: () => void
  create: (name: string) => void
  open: (id: string) => void
  remove: (entries: Entry[]) => void
  quick: () => void
}

export function confirmAction(title: string, body: string, label: string, accept: () => void,
  cancel: () => void = () => dialog.close(), save?: () => void) {
  modal(title, `<p class="wrap">${html(body)}</p>
    <div class="actions">
      <button id="cancelAction" class="border">${tr('cancel')}</button>
      <button id="confirmAction" class="danger">${html(label)}</button>
      ${save ? `<button id="saveFirst" class="primary">${tr('saveContinue')}</button>` : ''}
    </div>`)
  $('cancelAction').onclick = cancel
  $('confirmAction').onclick = accept
  if (save) $('saveFirst').onclick = save
  $('cancelAction').focus()
}

function projectNameField(id: string) {
  const field = input(id)
  field.pattern = '.*\\S.*'
  field.oninvalid = () => field.setCustomValidity(tr('nameRequired'))
  field.oninput = () => field.setCustomValidity('')
  return field
}

export function saveDialog(suggestion: string, submit: (name: string) => void) {
  modal(tr('saveAs'), `<form id="saveAs">
    <label class="stack">${tr('projectName')}<input id="saveName" maxlength="120" required autocomplete="off"></label>
    <p>${tr('saveHelp')}</p>
    <div class="actions"><button type="button" id="cancelSave">${tr('cancel')}</button>
      <button class="primary">${icon('Save')} ${tr('saveProject')}</button></div>
  </form>`)
  const field = projectNameField('saveName')
  field.value = suggestion.slice(0, 120)
  field.select()
  field.focus()
  $('cancelSave').onclick = () => dialog.close()
  $('saveAs').onsubmit = (e) => {
    e.preventDefault()
    if (field.value.trim()) submit(field.value.trim())
  }
}

function row(p: Entry, active: boolean) {
  const time = new Date(p.modified).toLocaleString(locale(), { dateStyle: 'short', timeStyle: 'short' })
  return `<div class="project-row">
    <button data-id="${html(p.id)}" ${active ? 'aria-current="true"' : ''}>${icon('Folder')}
      <div><b class="ellipsis">${html(p.name)}</b>
      <small>${time} · ${p.count} ${p.count === 1 ? tr('file') : tr('files')}</small>
      ${p.notes ? `<small class="ellipsis">${html(p.notes)}</small>` : ''}</div>
      ${active ? icon('Check') : ''}</button>
    <button class="remove-project danger" title="${tr('deleteProject')}" aria-label="${tr('deleteNamed', html(p.name))}">${icon('Trash2')}</button>
  </div>`
}

export function projectDialog(library: Library, currentId: string, draft: boolean, commands: Commands) {
  const { projects, errors } = library
  modal(tr('projects'), `<div class="project-actions">
      <button id="quickEdit" class="border">${draft ? icon('FilePlus2') + tr('newQuick') : icon('X') + tr('closeProject')}</button>
      ${draft ? `<button id="saveCurrent" class="primary">${icon('Save')} ${tr('saveAs')}</button>` : ''}
    </div>
    <form id="create"><input id="newName" maxlength="120" placeholder="${tr('emptyName')}" aria-label="${tr('newName')}" required>
      <button class="border">${icon('Plus')} ${tr('createProject')}</button></form>
    <div class="line"><h3>${tr('savedList')} · ${projects.length}</h3>
      ${projects.length ? `<button class="danger" id="removeAll">${tr('deleteAll')}</button>` : ''}</div>
    <div class="recents">${projects.map((p) => row(p, p.id === currentId)).join('') ||
      `<p>${tr('noProjects')}</p>`}</div>
    ${errors.length ? `<p>${tr('unreadable', errors.length)}</p>` : ''}
    <small>${tr('manualSave')}</small>`)
  $('quickEdit').onclick = commands.quick
  if (draft) $('saveCurrent').onclick = commands.save
  const field = projectNameField('newName')
  $('create').onsubmit = (e) => {
    e.preventDefault()
    const name = field.value.trim()
    if (name) commands.create(name)
  }
  if (projects.length) $('removeAll').onclick = () => commands.remove(projects)
  dialog.querySelectorAll<HTMLElement>('.project-row').forEach((el, index) => {
    const entry = projects[index]
    el.querySelector<HTMLButtonElement>('[data-id]')!.onclick = () => commands.open(entry.id)
    el.querySelector<HTMLButtonElement>('.remove-project')!.onclick = () => commands.remove([entry])
  })
}
