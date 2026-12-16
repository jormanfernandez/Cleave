# Cleave

> **Disclaimer**
>
> Este es un slop video editing tool que Codex me ayudó a implementar, ya que estaba podrido de usar herramientas de video que querían que pagaras por cada cosa, y las gratis eran aún peores. Así que mandé este, que se ajusta justo a lo que necesito. Lo que no necesito está como opcional, experimental o directamente no implementado... Si te sirve, usalo sin drama. Si no te sirve, tampoco es que quiero reemplazar a Adobe Premiere.

Cleave es un editor sencillo de videos para Windows. Podés recortar y unir clips, cambiar el encuadre, agregar títulos y mezclar pistas de audio. Todo se procesa en tu PC con [FFmpeg](https://github.com/FFmpeg/FFmpeg) en segundo plano. El resultado es un MP4 con audio estéreo.

![Cleave con un montaje de Helldivers 2 y pistas de títulos, video y audio](docs/images/editor.png)

## Uso

1. Abrí `Cleave.exe` con la carpeta `bin` al lado. Soltá archivos del Explorador en la ventana para agregarlos a **Medios**. También podés usar **Importar archivos** o **Ctrl + V**.
2. Arrastrá un medio a una pista en el instante deseado o soltalo en la regla para crear una pista nueva. Ajustá los bordes para acortarlo y usá el clic derecho para dividirlo o aplicar filtros.
3. En **Exportar**, elegí la resolución y revisá el peso estimado. **Automática** comprueba qué GPU admite el códec elegido y puede recurrir a la CPU.

| Recorte vertical | Títulos en la vista previa | Exportación |
| :---: | :---: | :---: |
| [![Recorte a 9:16](docs/images/encuadre.png)](docs/images/encuadre.png) | [![Edición de un título sobre el video](docs/images/titulos.png)](docs/images/titulos.png) | [![Exportación AV1 con AMD AMF](docs/images/exportar.png)](docs/images/exportar.png) |

Cada sesión empieza en **Sin título**. Podés exportar sin crear un proyecto. **Ctrl + S** guarda el montaje y las notas, y **Ctrl + W** vuelve al lienzo en blanco. El guardado es manual. Conservá los originales en su ubicación. [Guía de uso y pruebas](docs/GUIA.md).

## Compatibilidad

- **Windows 11 x64 con Microsoft Edge WebView2** · Probado con Radeon RX 9070 XT y AMD AMF en AV1, HEVC y H.264.
- **Windows 10 x64** · Sin verificar.
- **NVIDIA NVENC y Intel Quick Sync** · Experimentales, pendientes de prueba con esas GPU.

## Atajos

| Atajo | Acción |
| --- | --- |
| Espacio, ← y → | Reproducir o pausar, retroceder y avanzar un fotograma |
| S | Dividir el clip y las pistas vinculadas |
| Mayús + S | Dividir solo el clip seleccionado |
| U | Desvincular el grupo |
| J | Unir cortes consecutivos del mismo original desde el clip izquierdo |
| T, M | Agregar texto o alternar un marcador |
| Supr | Eliminar la selección y sus vínculos |
| Ctrl + Z, Ctrl + Y | Deshacer y rehacer |
| Ctrl + I, Ctrl + S | Importar y guardar |
| Ctrl + W | Cerrar el proyecto o la edición rápida |
| Ctrl + V, F | Pegar medios y extraer un fotograma |
| Ctrl + rueda, Alt + arrastrar | Ampliar la línea de tiempo o mover sin imán |

## Compilar

Cerrá Cleave antes de compilar. Si descargaste el repositorio como ZIP, descomprimilo primero.

**Con doble clic** · Abrí [`Compilar.cmd`](Compilar.cmd) en Windows x64 con conexión a Internet. Descarga y verifica las herramientas, genera `Cleave.exe` y limpia los temporales. No necesitás instalar Node.js, pnpm ni Rust. Conservá la carpeta `bin` junto al ejecutable.

**Manual** · Necesitás Windows x64, Node.js 24 y pnpm 11. Ejecutá este comando en PowerShell desde la raíz del repositorio.

```powershell
.\scripts\Build.ps1 -LocalRust -Test -Shortcut
```

El script prepara Rust y FFmpeg, ejecuta las pruebas, genera `Cleave.exe` y crea el acceso directo en el escritorio.

## Créditos

- [FFmpeg y FFprobe](https://git.ffmpeg.org/ffmpeg.git) · [Compilación para Windows de Gyan Doshi](https://www.gyan.dev/ffmpeg/builds/) · [AMD AMF](https://github.com/GPUOpen-LibrariesAndSDKs/AMF) · [NVIDIA Video Codec SDK](https://developer.nvidia.com/video-codec-sdk) · [Intel oneVPL](https://github.com/intel/libvpl) · [libaom](https://aomedia.googlesource.com/aom/) · [x264](https://code.videolan.org/videolan/x264) · [x265](https://bitbucket.org/multicoreware/x265_git/)
- [Rust](https://github.com/rust-lang/rust) · [windows-rs](https://github.com/microsoft/windows-rs) · [rfd](https://github.com/PolyMeilex/rfd) · [Serde](https://github.com/serde-rs/serde) · [tiny_http](https://github.com/tiny-http/tiny-http) ([adaptación local](vendor/tiny_http/CLEAVE.md)) · [Otras bibliotecas](Cargo.toml)
- [TypeScript](https://github.com/microsoft/TypeScript) · [Lucide](https://github.com/lucide-icons/lucide) ([licencia](LICENSE-lucide.txt)) · [Microsoft Edge WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) · [webview2-rs](https://github.com/wravery/webview2-rs)
- [Node.js](https://github.com/nodejs/node) · [pnpm](https://github.com/pnpm/pnpm) · [esbuild](https://github.com/evanw/esbuild) · [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw) · [Playwright](https://github.com/microsoft/playwright)

## Licencia

Podés usar el código de Cleave gratis, modificarlo como quieras y distribuir tus versiones. La [licencia MIT](LICENSE) pide que conserves el aviso de autoría y la licencia. Los componentes de terceros mantienen sus propias licencias.
