# Guía de Cleave

[Inicio y atajos](../README.md) · [Decisiones técnicas](DECISIONES.md) · [Prueba de estabilidad con AV1 4K60](ESTABILIDAD-0.3.md) · [Modo agente](MODO_AGENTE.md) · [Prueba de edición con agentes](EDICION_CON_AGENTES.md)

## Idioma

En la barra superior, junto al botón de atajos, selecciona el globo **ES / EN** y elige **Español (Latinoamérica)** o **English**. El cambio es inmediato. Se mantienen los nombres, títulos y notas que hayas escrito. Los controles propios de Windows siguen el idioma del sistema.

Cleave guarda la preferencia en `%LOCALAPPDATA%\Cleave\language.txt` solo al cambiar de idioma. Si no hay una preferencia válida, usa el idioma inicial del ejecutable.

## Primer montaje

1. Abrí **Cleave** en el escritorio o ejecutá `Cleave.exe`. Siempre empezás con **Sin título** en blanco. Si querés retomar un montaje, abrilo desde **Proyectos**.
2. Soltá archivos del Explorador en cualquier parte del editor para cargarlos en **Medios** sin cambiar la línea de tiempo. Arrastralos a una pista donde quieras que empiecen. Si preferís **Importar archivos**, el primer medio entra directamente en la línea de tiempo si está vacía.
3. Seleccioná un clip y arrastrá sus bordes para ajustar la duración. En **Clip → Tiempo** podés escribir segundos o `hh:mm:ss.mmm`. Cambiar el inicio de origen conserva la posición del clip en el montaje.
4. Para un video vertical, en **Clip → Recorte → Editar encuadre** elegí **9:16**, desplazá el área y aplicá el cambio. Con **Ajustar el lienzo al recorte** activado, todo el montaje adopta el tamaño de la selección. También podés cambiar solo la proporción en **Montaje**, elegir **Rellenar** en cada clip y centrarlo arrastrando sobre la vista previa.
5. Agregá texto con **T**. Editá su contenido, fondo, tamaño y color y arrastralo en el monitor. Si superponés medios, la pista de arriba se ve por delante. Los huecos quedan negros y las pistas silenciadas u ocultas no se mezclan.
6. Usá la ganancia en cada clip de audio, el control de la pista y el volumen general en **Montaje**. El MP4 final lleva una mezcla AAC estéreo de 48 kHz. Cada stream de audio importado tiene su propia pista. Un stream multicanal se mezcla en estéreo.
7. En **Exportar** revisá las dimensiones y el tamaño estimado, y elegí un archivo nuevo. Si se cancela, se descartan los temporales.

## Edición directa

- Hacé **clic derecho en un archivo de Medios** para insertarlo, ubicar su primer clip, mostrarlo en el Explorador o quitarlo. Si ya se usa, Cleave pide confirmación para quitar también sus clips de video y audio. Primero desbloqueá las pistas afectadas. **Ctrl + Z** recupera el medio y sus clips. El original queda en el disco.
- Hacé **clic derecho** en la vista previa o sobre un clip para ver acciones rápidas. En la vista previa, Dividir corta en el cabezal. En la línea de tiempo, corta en el lugar del clic. En video e imágenes también podés seleccionar filtros de color y desenfoque.
- Seleccioná la imagen o el video en la vista previa. En **Tamaño**, arrastrá un borde para cambiar un eje o una esquina para conservar la proporción. Mayús permite cambiar los dos ejes libremente desde una esquina. También podés escribir el ancho y el alto en píxeles en el panel **Clip**. Esas medidas corresponden al lienzo de origen y se escalan en la exportación.
- En **Recortar**, arrastrá un borde o una esquina. Al soltar, el lienzo se ajusta a los píxeles seleccionados y el clip queda centrado al 100 %. Arrastrá el centro para desplazar la imagen dentro del recorte. **Esc** cancela el arrastre y **Ctrl + Z** deshace el recorte junto con el cambio de tamaño.
- El lienzo es común a todo el montaje. Para recortar solo una capa, mantené **Alt** al empezar a arrastrar o desmarcá **Ajustar el lienzo al recorte** en **Clip → Recorte**. La casilla también controla los márgenes en porcentaje. Para ajustar el lienzo a un recorte hecho en una versión anterior, abrí **Editar encuadre**, dejá la casilla marcada y pulsá **Aplicar**.
- Hacé doble clic sobre un título en el monitor o su clip en la línea de tiempo. Enter aplica el texto, Mayús + Enter agrega una línea y Esc cancela. Arrastrá las esquinas del título para cambiar la escala. El panel derecho sigue disponible.
- **Ctrl + V** agrega imágenes, videos y audios del portapapeles a Medios y los inserta en el cabezal. Varios archivos se insertan en secuencia. Dentro de los campos de texto se conserva el pegado habitual.
- Desde el Explorador podés soltar varios archivos juntos. Cleave omite los incompatibles. En la ventana nativa se usan las rutas originales. Si la aplicación tuvo que abrirse en Edge por falta de WebView2, se importan copias locales como al pegar.
- Arrastrá desde **Medios** a una pista compatible. La guía muestra el instante de entrada y el recuadro anticipa el espacio que ocupa el clip. **Alt** desactiva el imán y **Esc** cancela. Soltá en un espacio libre o en el borde de otro clip. **Inicio** desplaza también los clips vinculados y **Final** agrega al final de esa pista. **Nueva pista** inserta en cero. Soltá sobre la regla para crear una pista nueva en otro momento.
- El botón de cámara o **F** extrae el fotograma del video original al que apunta el cabezal. Si hay varios videos activos, usa el seleccionado o el primero visible. El PNG conserva la resolución de origen, sin recortes, filtros ni títulos. Se agrega a **Medios** sin cambiar la línea de tiempo. Usá **Guardar PNG** en su ficha para guardar una copia donde quieras.

Para unir dos fragmentos deben ser contiguos en el material de origen y conservar los mismos ajustes. Para juntar grabaciones distintas, colocalas una junto a otra con el imán activado. El doble clic en el nombre de una pista permite renombrarla. La división entre la vista previa y la línea de tiempo es ajustable.

## Proyectos y archivos

- Podés editar y exportar desde **Sin título** sin crear un archivo de proyecto. Elegí **Guardar** o **Ctrl + S** para darle un nombre y conservar el montaje y las notas. Después usá el mismo botón o atajo para guardar cada vez que quieras. Podés cambiar el nombre en la barra superior.
- **Cerrar proyecto** o **Ctrl + W** vuelve a una edición vacía. Con cambios pendientes podés guardar, salir sin guardar o cancelar. Lo mismo ocurre al cambiar de proyecto o salir de la ventana de Cleave. Si falla el guardado, el montaje queda abierto.
- En **Proyectos**, la papelera de cada fila elimina ese proyecto. **Eliminar todos** afecta solo a los proyectos de la lista confirmada. Ambas opciones borran el montaje y sus notas de forma permanente. Se conservan los originales, los medios guardados y las exportaciones.
- Los archivos `.cleave` son JSON en `%LOCALAPPDATA%\Cleave\Proyectos`. Guardan rutas y decisiones de edición. Conservá los originales en su ubicación. Si movés un original, devolvelo a la ruta indicada antes de exportar.
- Al pegar archivos del Explorador, Cleave compara los nombres y tamaños para reutilizar los originales. Si no los identifica, crea una copia en `%LOCALAPPDATA%\Cleave\Medios`. Las copias, capturas pegadas y fotogramas nuevos son temporales hasta que guardás un proyecto que los incluya. Si solo querés conservar una captura, usá **Guardar PNG** antes de descartar la edición.
- Los originales se leen localmente. Los videos compatibles se reproducen por rangos. Para material incompatible puede hacer falta una copia temporal de vista previa o una extracción de audio. La exportación usa los originales.
- Las formas de onda se dibujan al ver hasta tres minutos de un clip. Acercá el zoom en tomas largas. La miniatura identifica el archivo de origen.
- Conservá `bin` con FFmpeg, FFprobe y el cargador de WebView2 junto al ejecutable. Si el entorno WebView2 no está disponible, la aplicación intenta abrirse con Edge. En ese modo, la X de Windows muestra el aviso genérico del navegador. Usá **Cerrar proyecto** para elegir si guardás los cambios.

## Espacio en disco

Abrí **Almacenamiento local** desde el ícono de disco y elegí **Limpiar caché y diagnósticos**. Si hay una vista previa en preparación, esperá a que termine. Lo que siga en uso puede regenerarse al reproducir.

| Datos en `%LOCALAPPDATA%\Cleave` | Cuándo se eliminan |
| --- | --- |
| `preview-*` con miniaturas, video compatible y audio temporal | Al cerrar la sesión del motor o al limpiar. Hay un presupuesto de 1 GiB por sesión. Si hace falta espacio, salen primero los archivos que llevan más tiempo sin usarse. |
| `fallos-v1.log` | Al limpiar, al superar 64 KiB o al detectar 14 días sin actividad durante el mantenimiento. Solo registra fallos no controlados con hora, versión y categoría. |
| `Proyectos` y `Medios` | La limpieza de caché los conserva. Al cerrar la edición, se quitan las copias temporales que nunca guardaste. |
| `Ventana` | El perfil de Cleave lo administra Edge. El panel muestra su tamaño por separado. |

El límite de 1 GiB se aplica a vistas previas. Para exportar, reservá espacio adicional junto al destino para el MP4 y los segmentos temporales del montaje. La limpieza conserva los originales y las exportaciones.

## Exportación

El primer video define los fps, el códec de referencia y la resolución inicial. Después de recortar, **Exportar → Resolución → Lienzo** conserva el tamaño del recorte. Si de un video de 1408 × 1190 elegís un área de 982 × 808, el MP4 sale a 982 × 808. Para ampliarlo, elegí **1080p** y obtendrás 1312 × 1080 sin cambiar el proyecto ni agregar franjas negras.

Los formatos 720p, 1080p, 1440p (QHD, rotulado 2K) y 2160p (UHD) indican el lado corto del video. Se conserva la proporción y se redondea a dimensiones pares para el MP4. Por ejemplo, un proyecto 9:16 a 1080p produce 1080 × 1920.

El perfil equilibrado usa el bitrate del primer video y ajusta el objetivo según el códec y la cantidad de píxeles. El tamaño real varía con la duración y la complejidad. Una recodificación con pérdida no garantiza identidad con el original.

| Motor | Aceleración para clips sencillos | Estado |
| --- | --- | --- |
| AMD AMF | D3D11VA y escalado AMF | Probado con AV1, H.264 y HEVC en RX 9070 XT |
| NVIDIA NVENC | NVDEC, CUDA y escalado CUDA | **Experimental** |
| Intel Quick Sync | QSV y escalado QSV | **Experimental** |
| CPU | libaom-av1, libx264 o libx265 | Disponible sin GPU compatible |

**Automática** respeta el códec elegido. Al recodificar, prueba los motores compatibles en el orden de alto rendimiento de Windows. Si reconoce un fallo de aceleración, puede volver a intentar con otro motor y, por último, con CPU. Si elegís un fabricante manualmente, mantiene ese codificador o informa el fallo. El resultado indica qué motor terminó la exportación.

La primera vez que elegís cada códec, Cleave intenta codificar dos cuadros sintéticos de 640 × 360 por fabricante detectado. No escribe archivos de prueba en disco. Las opciones que fallan quedan deshabilitadas durante esa sesión. Después de cambiar de GPU o actualizar el controlador, cerrá y volvé a abrir Cleave. Si hay dos tarjetas de la misma marca, se ofrece un motor y FFmpeg elige el dispositivo dentro de esa familia.

La prueba corta verifica el codificador. La compatibilidad del decodificador, la resolución de salida y la transferencia directa dependen del equipo. Para probar una GPU nueva, exportá primero un fragmento breve y elegí el fabricante explícitamente. Verificá la duración, el audio, la imagen y el motor informado al terminar.

La ruta directa mantiene los cuadros en la GPU para un único clip visual que cubre todo el montaje, incluso con cortes al inicio o al final, sin efectos ni cambios de encuadre. Al reducir proporcionalmente en **Equilibrado** y **Menor tamaño** se utiliza el escalador del fabricante. **Mayor calidad** conserva Lanczos al reducir. Los títulos, filtros y capas usan composición con la CPU y pueden seguir codificando en la GPU.

Cleave puede copiar el flujo de video sin recodificar con un MP4 SDR completo, sin cambios visuales, mismo tamaño y códec, perfil equilibrado y motor automático, en un solo lote de render. La mezcla de audio se genera de nuevo. Las demás salidas son SDR BT.709 de 8 bits. La vista previa de filtros es aproximada. El límite del motor es de 24 horas, hasta 8192 píxeles por eje y 8192 × 4320 píxeles de área. El codificador elegido puede imponer límites menores.

## Compilar desde el repositorio

### Con doble clic

Descomprime el ZIP del repositorio en una carpeta de Windows x64 donde puedas escribir. Cierra Cleave y abre [`Compilar.cmd`](../Compilar.cmd). Elige **1** para español latino o **2** para inglés. Después de 15 segundos se selecciona español. Deja la ventana abierta hasta que termine. Para ejecutar el editor conserva `Cleave.exe` y la carpeta `bin` juntos.

Este modo descarga las herramientas en una carpeta temporal de `.local`, verifica los archivos descargados y borra esa carpeta al finalizar. Necesita Internet cada vez que compilás. Para hacer cambios frecuentes, la opción manual permite reutilizar las herramientas y ejecutar las pruebas.

### Manual

Usá PowerShell en Windows x64, Node 24 y pnpm 11. Cerrá la aplicación antes de reemplazar el ejecutable.

```powershell
.\scripts\Build.ps1 -LocalRust -Test -Shortcut -Language es
```

El parámetro `-Language` (o `-Lang`) acepta `es` y `en`. Si lo omites, el idioma inicial es español. Para compilar sin interacción con las herramientas temporales, usa `.\Compilar.cmd --sin-pausa en` o `.\Compilar.cmd --sin-pausa es`.

El script descarga las herramientas necesarias con verificación SHA-256, usa Rust GNU local en `.local`, prepara los binarios multimedia en `bin` y genera `Cleave.exe` en la raíz. Si ya disponés de Rust con su linker podés omitir `-LocalRust`. `-Shortcut` crea el acceso directo en el escritorio. `-PrepareOnly` prepara las dependencias y `-NoInstall` permite compilar sin reemplazar el ejecutable en uso. `-Test` incluye pruebas de edición, render y un recorrido en Edge con material sintético. Para el recorrido con material propio, indicá la ruta de un MP4 audiovisual 16:9 de al menos siete segundos en la variable de entorno `CLEAVE_SAMPLE`.

Después de modificar la interfaz ejecutá `pnpm run ui` antes de compilar con Cargo. Los recursos se incluyen en tiempo de compilación. Las pruebas de navegador se ejecutan contra una compilación debug con proyectos de prueba aislados y sin abrir selectores de archivos del usuario.

La fuente del ícono es `assets/cleave.png`. Si la cambiás, ejecutá `node scripts/Icon.mjs` para regenerar `web/cleave.ico`. El script de compilación local prepara LLVM RC y CVTRES para Rust GNU x64. Si usás un entorno GNU propio, incluí esas dos herramientas en el PATH. Con MSVC se usa el compilador de recursos del SDK de Windows.

Con el entorno Rust preparado, `cargo test --locked --features native-dialog-tests dialogs:: -- --ignored` abre y cancela dos selectores reales de Windows para verificar su posición. La prueba requiere un escritorio interactivo.

## Probar una GPU nueva

Con las herramientas de compilación en el `PATH` y los binarios multimedia en `bin`, podés exigir una prueba de la GPU que te interesa. Usá `amd`, `nvidia` o `intel` según el equipo.

```powershell
$env:CLEAVE_TEST_GPU = 'nvidia'
cargo test --locked smoke_detected_encoders -- --ignored --nocapture
Remove-Item Env:CLEAVE_TEST_GPU
```

La prueba genera un segundo de video sintético a 1080p, lo exporta a 720p para cada combinación de motor y códec disponible y comprueba el resultado con FFprobe. Falla si el fabricante elegido no logra codificar en ningún formato. Revisá en la salida qué códecs pasaron y si se usó la ruta directa. Para comprobar la mezcla de audio, los títulos y filtros, exportá también un fragmento de tu proyecto.
