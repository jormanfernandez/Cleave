# Cleave

> **Disclaimer**
>
> Este es un slop video editing tool que Codex me ayudó a implementar, ya que estaba podrido de usar herramientas de video que querían que pagaras por cada cosa, y las gratis eran aún peores. Así que mandé este, que se ajusta justo a lo que necesito. Lo que no necesito está como opcional, experimental o directamente no implementado... Si te sirve, usalo sin drama. Si no te sirve, tampoco es que quiero reemplazar a Adobe Premiere.

Cleave es un editor sencillo de videos para Windows. Puedes recortar y unir clips, cambiar el encuadre, agregar títulos y mezclar pistas de audio. Todo se procesa en tu PC con [FFmpeg](https://github.com/FFmpeg/FFmpeg) en segundo plano. El resultado es un MP4 con audio estéreo.

**[Escalado y Video Optimizer](#escalado-y-video-optimizer)** · Amplía un recorte o reduce el peso del MP4 desde el editor o con [Agent Mode](#agent-mode).<br>
**[Upscaling and Video Optimizer](#escalado-y-video-optimizer)** · Enlarge a crop or shrink an MP4 in the editor or with [Agent Mode](#agent-mode).

**Idiomas compatibles** · Español latino (predeterminado) e inglés. Usa el globo **ES / EN** de la barra superior para cambiar de idioma.<br>
**Supported languages** · Latin American Spanish (default) and English. Use the **ES / EN** globe in the top bar to switch languages.

![Cleave con un montaje de Helldivers 2 y pistas de títulos, video y audio](docs/images/editor.png)

## Uso

Abre `Cleave.exe` con la carpeta `bin` al lado. Cada sesión empieza en **Sin título**, con el lienzo en blanco. Puedes editar y exportar sin crear un proyecto.

1. Suelta archivos del Explorador en cualquier parte de la ventana. Cleave agrega los videos, imágenes y audios compatibles a **Medios** sin cambiar la línea de tiempo.
2. Arrastra un medio a una pista. La guía marca el instante de entrada y el recuadro muestra la duración. Suéltalo sobre la **regla de tiempo** para crear una pista nueva en ese punto.
3. Arrastra los bordes de un clip para ajustar su duración o haz clic derecho para dividirlo o aplicar filtros.
4. En **Exportar**, elige la resolución y el perfil. Revisa el resumen y pulsa **Guardar MP4…**. Los perfiles **Equilibrado**, **Mayor calidad**, **Menor tamaño** y **Tamaño objetivo** pueden usar la GPU.

Con clic derecho en **Medios** puedes localizar el primer clip que usa un archivo, mostrarlo en el Explorador o quitarlo del montaje. El original queda en el disco.

En **Pantalla completa**, haz clic o arrastra la barra inferior para cambiar de posición. Si el video estaba en marcha, sigue reproduciéndose al soltar. Pulsa **Esc** para volver al editor.

En **Clip → Transiciones** puedes ajustar la entrada y la salida, elegir si se incluye el audio vinculado o aplicar un efecto a ambos lados de un corte. [Cómo usar las transiciones](docs/GUIA.md#transiciones).

| Recorte vertical | Títulos en la vista previa | Exportación |
| :---: | :---: | :---: |
| [![Recorte a 9:16](docs/images/encuadre.png)](docs/images/encuadre.png) | [![Edición de un título sobre el video](docs/images/titulos.png)](docs/images/titulos.png) | [![Exportación vertical de 720 × 1280 a 60 fps con AV1](docs/images/exportar.png)](docs/images/exportar.png) |

## Escalado y Video Optimizer

En **Recortar**, el lienzo se ajusta a la selección al soltar el borde. Si recortas un video de 1408 × 1190 a **982 × 808**, puedes exportarlo a ese tamaño sin franjas negras. Para duplicarlo, escribe **1964** en el ancho de exportación y Cleave calculará **1616** de alto.

Estas capturas muestran dos opciones de exportación para videos de **1280 × 720**. Haz clic en cada imagen para ampliarla.

| [Escalado · 720p a 1080p](docs/GUIA.md#ampliar-un-recorte) | [Video Optimizer · objetivo de 25 MB](docs/GUIA.md#reducir-el-tamaño-sin-cambiar-la-resolución) |
| --- | --- |
| [![Ancho de 1920 px y alto automático de 1080 px con Lanczos y H.264 sin pérdida](docs/images/escalado.png)](docs/images/escalado.png) | [![Video Optimizer con AMD AMF, objetivo de 25 MB y resolución de 1280 × 720](docs/images/video-optimizer.png)](docs/images/video-optimizer.png) |
| En **Exportar → Ancho y alto (px)**, escribe **1920**. El alto se ajusta a **1080**. También puedes empezar por el alto. Elige **Lanczos** para conservar detalle, **Spline** para suavizar o **Vecino más cercano** para pixel art. | En **Exportar**, conserva **Origen** o **Lienzo** y elige **Perfil → Tamaño objetivo · CPU o GPU**. Escribe **25** en MB. Deja **Codificación** en **Automática** para usar la primera GPU compatible o elige **CPU · 2 pasadas**. |
| El perfil **Video sin pérdida · H.264** conserva los fotogramas ya escalados. Puede generar archivos grandes. Para compartir el video, prueba **Mayor calidad**. | El objetivo incluye el audio y es aproximado. Si notas pérdida de detalle, prueba **30 MB** desde el mismo original. Deja margen si tienes un límite de subida estricto. |
| [Ejemplo para agentes · escalado.jsonl](docs/examples/escalado.jsonl) | Ejemplos para agentes · [Automática](docs/examples/video-optimizer-auto.jsonl) · [CPU](docs/examples/video-optimizer.jsonl) · [AMD AMF](docs/examples/video-optimizer-amd.jsonl) |

En la captura de Video Optimizer, **Automática** eligió **AMD AMF** para HEVC. El video sintético pasó de **40,11 MB a 20,35 MB** a 1280 × 720. El porcentaje de la captura es el ahorro previsto para 25 MB. El peso final depende del contenido.

En otra prueba con CPU y un video sintético de **24 segundos y 40,36 MB**, el objetivo de 25 MB produjo un MP4 de **24,71 MB** a 1280 × 720. La ampliación sin pérdida a 1920 × 1080 ocupó **382,71 MB**. Ambos perfiles mantuvieron los 30 fps y el audio estéreo en AAC.

**Automática** comprueba qué motores admiten el códec y el perfil elegidos. Si hay varias GPU, sigue el orden de alto rendimiento de Windows. Si ninguna funciona, Video Optimizer usa dos pasadas por CPU. Probamos [AMD AMF](https://github.com/GPUOpen-LibrariesAndSDKs/AMF/wiki/AMF-Encoder-Settings-and-Tuning-in-FFmpeg) con una Radeon RX 9070 XT en H.264, HEVC y AV1. NVIDIA NVENC e Intel Quick Sync siguen siendo experimentales.

## Proyectos

**El guardado es manual.** Usa **Ctrl + S** para guardar el montaje y las notas. La primera vez, elige un nombre. **Ctrl + W** cierra el proyecto y vuelve al lienzo en blanco. Si hay cambios pendientes, puedes guardarlos, descartarlos o cancelar el cierre.

Desde **Proyectos** puedes retomar un montaje, eliminarlo con la papelera o elegir **Eliminar todos**. Cleave pide confirmación y conserva los archivos originales y las exportaciones. [Guía de uso y pruebas](docs/GUIA.md).

## Agent Mode

Con `Cleave.exe --agent` puedes revisar fotogramas y audio, agregar medios, extraer capturas o fragmentos, ajustar títulos por lote y previsualizar el montaje. También puedes exportar el MP4, seguir el progreso y verificar el resultado. Todo corre localmente, sin abrir selectores de archivos ni usar el mouse o el teclado.

El agente intercambia una línea JSON por solicitud y respuesta a través de la entrada y la salida estándar. Para descubrir las operaciones disponibles, ejecuta esto en PowerShell 7 desde la carpeta de Cleave.

```powershell
'{"op":"capabilities"}' | .\Cleave.exe --agent | ConvertFrom-Json |
    Select-Object -ExpandProperty result
```

Usa `describe` para consultar la guía integrada. Indica los archivos con `--input` y la carpeta de salida con `--output-dir`. El guardado de proyectos requiere habilitar `--library` y solicitar `project.save` explícitamente.

### Ejecutar los ejemplos de exportación

Desde la carpeta de Cleave, ajusta las rutas a un video y una carpeta de salida existente. Ejecuta el comando que te interese en PowerShell 7. Cada ejemplo procesa el video completo, espera a que termine y verifica el MP4. Ambos parten del original y conservan los archivos existentes.

```powershell
$video = 'D:\Clips\prueba.mp4'
$destino = 'D:\Clips\Salidas'

# Escalado a 1920 px de ancho con alto automático
.\scripts\Invoke-CleaveAgent.ps1 -Inputs $video -OutputDirectory $destino -Requests .\docs\examples\escalado.jsonl

# Video Optimizer con selección automática y un objetivo de 25 MB
.\scripts\Invoke-CleaveAgent.ps1 -Inputs $video -OutputDirectory $destino -Requests .\docs\examples\video-optimizer-auto.jsonl

# Forzar dos pasadas por CPU con H.264
.\scripts\Invoke-CleaveAgent.ps1 -Inputs $video -OutputDirectory $destino -Requests .\docs\examples\video-optimizer.jsonl

# Video Optimizer con HEVC en una Radeon compatible
.\scripts\Invoke-CleaveAgent.ps1 -Inputs $video -OutputDirectory $destino -Requests .\docs\examples\video-optimizer-amd.jsonl
```

Para adaptar un ejemplo, cambia el mismo `preset` en `estimate` y `export`. Usa `width` o `height` para fijar un lado, o `mode: "target"` y `targetMB` para indicar el peso. En la última respuesta, `result.ok` indica si pasó la verificación y `result.bytes` da el tamaño real.

[Guía para agentes](docs/MODO_AGENTE.md) · [Ejemplo con medios y capturas](docs/examples/medios.jsonl) · [Ejemplo de edición y exportación](docs/examples/partida.jsonl)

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
| Supr | Quitar el archivo seleccionado en Medios o eliminar el clip y sus vínculos en la línea de tiempo |
| Ctrl + Z, Ctrl + Y | Deshacer y rehacer |
| Ctrl + I, Ctrl + S | Importar y guardar |
| Ctrl + W | Cerrar el proyecto o la edición rápida |
| Ctrl + V, F | Pegar medios y extraer un fotograma |
| Ctrl + rueda | Acercar o alejar la línea de tiempo |
| Alt + arrastrar | En **Recortar**, recortar solo el clip. En la línea de tiempo, arrastrar sin imán |
| Esc | Cancelar el arrastre |

## Compilar

Cierra Cleave antes de compilar. Si descargaste el repositorio como ZIP, descomprímelo primero.

**Con doble clic** · Abre [`Compilar.cmd`](Compilar.cmd) en Windows x64 con conexión a Internet. Elige **1** para español latino (predeterminado) o **2** para inglés. El script descarga y verifica las herramientas sin que tengas que instalar Node.js, pnpm ni Rust. Luego genera `Cleave.exe` y limpia los temporales. Conserva la carpeta `bin` junto al ejecutable.

**Manual** · Necesitas Windows x64, Node.js 24 y pnpm 11. Ejecuta este comando en PowerShell desde la raíz del repositorio.

```powershell
.\scripts\Build.ps1 -LocalRust -Test -Shortcut -Language es
```

Usa `-Language en` para iniciar en inglés. La preferencia guardada en el editor tiene prioridad. El script prepara Rust y FFmpeg, ejecuta las pruebas, genera `Cleave.exe` y crea el acceso directo en el escritorio.

## Créditos

- [FFmpeg y FFprobe](https://git.ffmpeg.org/ffmpeg.git) · [Compilación para Windows de Gyan Doshi](https://www.gyan.dev/ffmpeg/builds/) · [AMD AMF](https://github.com/GPUOpen-LibrariesAndSDKs/AMF) · [NVIDIA Video Codec SDK](https://developer.nvidia.com/video-codec-sdk) · [Intel oneVPL](https://github.com/intel/libvpl) · [libaom](https://aomedia.googlesource.com/aom/) · [x264](https://code.videolan.org/videolan/x264) · [x265](https://bitbucket.org/multicoreware/x265_git/)
- [Rust](https://github.com/rust-lang/rust) · [windows-rs](https://github.com/microsoft/windows-rs) · [rfd](https://github.com/PolyMeilex/rfd) · [Serde](https://github.com/serde-rs/serde) · [tiny_http](https://github.com/tiny-http/tiny-http) ([adaptación local](vendor/tiny_http/CLEAVE.md)) · [Otras bibliotecas](Cargo.toml)
- [TypeScript](https://github.com/microsoft/TypeScript) · [Lucide](https://github.com/lucide-icons/lucide) ([licencia](LICENSE-lucide.txt)) · [Microsoft Edge WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) · [webview2-rs](https://github.com/wravery/webview2-rs)
- [Node.js](https://github.com/nodejs/node) · [pnpm](https://github.com/pnpm/pnpm) · [esbuild](https://github.com/evanw/esbuild) · [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw) · [Playwright](https://github.com/microsoft/playwright)

## Licencia

Puedes usar el código de Cleave gratis, modificarlo como quieras y distribuir tus versiones. La [licencia MIT](LICENSE) pide que conserves el aviso de autoría y la licencia. Los componentes de terceros mantienen sus propias licencias.
