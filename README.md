# Cleave

Editor de video local para Windows 11 x64. Abre una ventana independiente con Microsoft Edge. El motor de edición usa Rust, FFmpeg y FFprobe. La interfaz y sus íconos están incluidos en el ejecutable.

## Primer montaje

1. Abrí **Cleave** en el escritorio o ejecutá `Cleave.exe`. Hacé clic en el nombre de la barra superior para cambiarlo.
2. Elegí **Importar archivos**. El primer medio entra en la línea de tiempo si está vacía. Podés arrastrar el resto de la biblioteca, insertarlo donde está el cabezal o añadirlo al final.
3. Seleccioná un clip y arrastrá sus bordes para ajustar la duración. En **Clip → Tiempo** podés escribir segundos o `hh:mm:ss.mmm`. Cambiar el inicio de origen conserva la posición del clip en el montaje.
4. Para un video vertical, en **Clip → Recorte → Editar encuadre** elegí **9:16**, desplazá el área y aplicá el cambio. La casilla inferior permite usar esa proporción para todo el proyecto. También podés cambiar solo el lienzo en **Proyecto**, elegir **Rellenar** en cada clip y centrarlo arrastrando sobre la vista previa.
5. Agregá texto con **T**. Editá su contenido, fondo, tamaño y color y arrastralo en el monitor. Si superponés medios, la pista de arriba se ve por delante. Los huecos quedan negros y las pistas silenciadas u ocultas no se mezclan.
6. Usá la ganancia en cada clip de audio, el control de la pista y el volumen general en **Proyecto**. El MP4 final lleva una mezcla AAC estéreo de 48 kHz. Cada stream de audio importado tiene su propia pista. Un stream multicanal se mezcla en estéreo.
7. En **Exportar** revisá las dimensiones y el tamaño estimado, y elegí un archivo nuevo. Si se cancela, se descartan los temporales.

## Edición

| Atajo | Acción |
| --- | --- |
| Espacio, ← y → | Reproducir, pausar o avanzar por fotogramas |
| S | Dividir el clip y las pistas vinculadas |
| Mayús + S | Dividir solo el clip seleccionado |
| U | Desvincular el grupo |
| J | Unir desde la parte izquierda de un corte continuo, cerrando el hueco |
| T, M | Agregar texto o alternar un marcador |
| Supr | Eliminar la selección y sus vínculos |
| Ctrl + Z, Ctrl + Y | Deshacer y rehacer |
| Ctrl + I, Ctrl + S | Importar y guardar |
| Ctrl + rueda, Alt + arrastrar | Ampliar la línea de tiempo o mover sin imán |

Para unir dos fragmentos deben ser contiguos en el material de origen y conservar los mismos ajustes. Para juntar grabaciones distintas, colocalas una junto a otra con el imán activado. El doble clic en el nombre de una pista permite renombrarla. La división entre la vista previa y la línea de tiempo es ajustable.

## Proyectos y archivos

- **Proyectos** permite crear y reabrir montajes. La pestaña **Notas** se guarda con el proyecto. Al abrir Cleave se recupera el último proyecto modificado.
- Los archivos `.cleave` son JSON en `%LOCALAPPDATA%\Cleave\Proyectos`. Guardan rutas y decisiones de edición. Conservá los originales en su ubicación. Si movés un original, devolvelo a la ruta indicada antes de exportar.
- Los originales se leen localmente. Los videos compatibles se reproducen por rangos. Para material incompatible puede hacer falta una copia temporal de vista previa o una extracción de audio. La exportación usa los originales.
- Las formas de onda se dibujan al ver hasta tres minutos de un clip. Acercá el zoom en tomas largas. La miniatura identifica el archivo, no el instante exacto del corte.
- El ejecutable necesita `bin\ffmpeg.exe`, `bin\ffprobe.exe` y Edge. La carpeta `web` contiene el ícono del acceso directo. Las herramientas de compilación son prescindibles para ejecutar la aplicación.

## Exportación

El primer video define los fps, el códec de referencia y la resolución inicial. La resolución de origen conserva el lado corto y la proporción del lienzo. Las alternativas son 720p, 1080p, 1440p (QHD, rotulado 2K) y 2160p (UHD). Por ejemplo, un proyecto 9:16 a 1080p produce 1080 × 1920.

El modo automático intenta AMD AMF y admite una alternativa por CPU. Podés forzar GPU o CPU y elegir AV1, HEVC o H.264. El perfil equilibrado usa el bitrate del primer video y ajusta el objetivo según el códec y la cantidad de píxeles. El tamaño real varía con la duración y la complejidad. Una recodificación con pérdida no garantiza identidad con el original.

Cleave puede copiar el flujo de video sin recodificar con un MP4 SDR completo, sin cambios visuales, mismo tamaño y códec, perfil equilibrado y motor automático, en un solo lote de render. La mezcla de audio se genera de nuevo. Las demás salidas son SDR BT.709 de 8 bits. La vista previa de filtros es aproximada. El límite del motor es de 24 horas, hasta 8192 píxeles por eje y 8192 × 4320 píxeles de área. El codificador elegido puede imponer límites menores.

## Compilar desde el repositorio

Usá PowerShell en Windows x64, Node 24 y pnpm 11. Cerrá la aplicación antes de reemplazar el ejecutable.

```powershell
.\scripts\Build.ps1 -LocalRust -Test -Shortcut
```

El script descarga las herramientas necesarias con verificación SHA-256, usa Rust GNU local en `.local`, prepara los binarios multimedia en `bin` y genera `Cleave.exe` en la raíz. Si ya disponés de Rust con su linker podés omitir `-LocalRust`. `-Shortcut` crea el acceso directo en el escritorio. `-Test` incluye pruebas de edición, render y un recorrido en Edge con material sintético. Para el recorrido con material propio, indicá la ruta de un MP4 audiovisual en la variable de entorno `CLEAVE_SAMPLE`.

Después de modificar la interfaz ejecutá `pnpm run ui` antes de compilar con Cargo. Los recursos se incluyen en tiempo de compilación. Las pruebas de navegador se ejecutan contra una compilación debug con proyectos de prueba aislados y sin abrir selectores de archivos del usuario.

Ver [decisiones técnicas y pruebas](docs/DECISIONES.md). Los íconos de Lucide conservan su [licencia](LICENSE-lucide.txt). Los binarios de FFmpeg se obtienen por separado junto con su licencia y la referencia al código fuente en `bin\README.txt`.
