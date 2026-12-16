interface WebView {
  addEventListener(type: 'message', handler: (e: MessageEvent) => void): void
  removeEventListener(type: 'message', handler: (e: MessageEvent) => void): void
  postMessage(value: string): void
  postMessageWithAdditionalObjects?(value: string, files: File[]): void
}

export const native = (window as Window & { chrome?: { webview?: WebView } }).chrome?.webview

// WebView2 provides the real file handles. Only a single-use batch ID goes through HTTP.
export function stageDrop(view: WebView, files: File[]): Promise<string> {
  const token = crypto.randomUUID()
  const message = 'drop:' + token
  return new Promise((resolve, reject) => {
    const finish = (ok: boolean) => {
      clearTimeout(timer)
      view.removeEventListener('message', receive)
      if (ok) resolve(token)
      else reject(Error('No se pudieron leer los archivos locales. Probá con Importar archivos.'))
    }
    const receive = (e: MessageEvent) => {
      if (e.data === message + ':ok') finish(true)
      if (e.data === message + ':error') finish(false)
    }
    const timer = window.setTimeout(() => finish(false), 8000)
    view.addEventListener('message', receive)
    try {
      view.postMessageWithAdditionalObjects!(message, files)
    } catch {
      finish(false)
    }
  })
}
