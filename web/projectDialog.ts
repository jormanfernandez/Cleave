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
      <button id="cancelAction" class="border">Cancelar</button>
      <button id="confirmAction" class="danger">${html(label)}</button>
      ${save ? '<button id="saveFirst" class="primary">Guardar y continuar</button>' : ''}
    </div>`)
  $('cancelAction').onclick = cancel
  $('confirmAction').onclick = accept
  if (save) $('saveFirst').onclick = save
  $('cancelAction').focus()
}

export function saveDialog(suggestion: string, submit: (name: string) => void) {
  modal('Guardar como proyecto', `<form id="saveAs">
    <label class="stack">Nombre del proyecto<input id="saveName" maxlength="120" required autocomplete="off"></label>
    <p>Se guardarán el montaje y las notas. Usá Ctrl + S para guardar los próximos cambios.</p>
    <div class="actions"><button type="button" id="cancelSave">Cancelar</button>
      <button class="primary">${icon('Save')} Guardar proyecto</button></div>
  </form>`)
  const field = input('saveName')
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
  const time = new Date(p.modified).toLocaleString('es-AR', { dateStyle: 'short', timeStyle: 'short' })
  return `<div class="project-row">
    <button data-id="${html(p.id)}" ${active ? 'aria-current="true"' : ''}>${icon('Folder')}
      <div><b class="ellipsis">${html(p.name)}</b>
      <small>${time} · ${p.count} ${p.count === 1 ? 'archivo' : 'archivos'}</small>
      ${p.notes ? `<small class="ellipsis">${html(p.notes)}</small>` : ''}</div>
      ${active ? icon('Check') : ''}</button>
    <button class="remove-project danger" title="Eliminar proyecto" aria-label="Eliminar ${html(p.name)}">${icon('Trash2')}</button>
  </div>`
}

export function projectDialog(library: Library, currentId: string, draft: boolean, commands: Commands) {
  const { projects, errors } = library
  modal('Proyectos', `<div class="project-actions">
      <button id="quickEdit" class="border">${draft ? icon('FilePlus2') + ' Nueva edición rápida' : icon('X') + ' Cerrar proyecto'}</button>
      ${draft ? `<button id="saveCurrent" class="primary">${icon('Save')} Guardar como proyecto</button>` : ''}
    </div>
    <form id="create"><input id="newName" maxlength="120" placeholder="Nombre del proyecto vacío" aria-label="Nombre del nuevo proyecto" required>
      <button class="border">${icon('Plus')} Crear proyecto</button></form>
    <div class="line"><h3>Guardados · ${projects.length}</h3>
      ${projects.length ? '<button class="danger" id="removeAll">Eliminar todos…</button>' : ''}</div>
    <div class="recents">${projects.map((p) => row(p, p.id === currentId)).join('') ||
      '<p>Todavía no hay proyectos guardados.</p>'}</div>
    ${errors.length ? `<p>Cleave no pudo leer ${errors.length} archivo(s) de proyecto. Se conservarán en disco.</p>` : ''}
    <small>Guardado manual con Ctrl + S. Al cerrar un proyecto volvés a un lienzo en blanco.</small>`)
  $('quickEdit').onclick = commands.quick
  if (draft) $('saveCurrent').onclick = commands.save
  $('create').onsubmit = (e) => {
    e.preventDefault()
    const name = input('newName').value.trim()
    if (name) commands.create(name)
  }
  if (projects.length) $('removeAll').onclick = () => commands.remove(projects)
  dialog.querySelectorAll<HTMLElement>('.project-row').forEach((el, index) => {
    const entry = projects[index]
    el.querySelector<HTMLButtonElement>('[data-id]')!.onclick = () => commands.open(entry.id)
    el.querySelector<HTMLButtonElement>('.remove-project')!.onclick = () => commands.remove([entry])
  })
}
