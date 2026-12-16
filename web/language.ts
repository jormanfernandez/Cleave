import { $, api, notify } from './common'
import { language, locale, setLanguage, tr, type Message } from './i18n.mjs'

// Only the editor shell uses data attributes. Dynamic panels translate when rendered.
function translateShell(select: HTMLSelectElement) {
  document.documentElement.lang = locale()
  select.value = language
  $('languageCode').textContent = language.toUpperCase()
  for (const el of document.querySelectorAll<HTMLElement>('[data-label]'))
    el.textContent = tr(el.dataset.label as Message)
  for (const attr of ['title', 'aria-label', 'placeholder']) {
    for (const el of document.querySelectorAll<HTMLElement>('[data-' + attr + ']')) {
      const text = tr(el.getAttribute('data-' + attr) as Message)
      el.setAttribute(attr, text)
      if (attr === 'title' && el instanceof HTMLButtonElement) el.setAttribute('aria-label', text)
    }
  }
}

export function bindLanguage(refresh: () => void) {
  const select = $<HTMLSelectElement>('language')
  translateShell(select)
  select.onchange = async () => {
    const next = select.value === 'en' ? 'en' : 'es'
    if (next === language) return
    select.disabled = true
    try {
      await api('language', next)
    } catch (e) {
      select.value = language
      notify(e)
      return
    } finally {
      select.disabled = false
    }
    setLanguage(next)
    $('toast').hidden = true
    translateShell(select)
    refresh()
  }
}
