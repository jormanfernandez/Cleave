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
7. En **Exportar** podés [ampliar un recorte](#ampliar-un-recorte) o [reducir el tamaño del MP4](#reducir-el-tamaño-sin-cambiar-la-resolución). Revisá el resumen y elegí un archivo nuevo. Si cancelás, se descartan los temporales.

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

## Revisión en pantalla completa

Abrí **Pantalla completa** desde la esquina superior derecha de la vista previa. Pasá el mouse por la barra inferior para consultar el tiempo. Hacé clic o arrastrá para avanzar o retroceder. Al soltar se conserva el estado de reproducción o pausa. **Espacio** alterna entre ambos, **←** y **→** avanzan o retroceden un fotograma e **Inicio** y **Fin** van a los extremos. Presioná **Esc** para volver a editar en ese punto.

## Transiciones

Seleccioná un clip en la línea de tiempo y abrí **Clip → Transiciones**. Las diagonales marcan la duración de cada efecto en la pista.

- Para terminar un video con un fundido de un segundo, elegí **Fundido** en **Salida** y escribí **1** en el campo de segundos. El clip deja ver la capa inferior o el fondo negro. **A blanco** lleva la imagen al blanco, **Deslizar** la mueve y **Barrido** la revela u oculta de izquierda a derecha.
- Para aplicar un fundido a los dos lados de un corte, seleccioná el clip de la izquierda y pulsá **Fundir con el siguiente**. Para otro efecto, elegilo en **Salida** y pulsá **Aplicar salida al siguiente**. La duración indicada corresponde a cada lado. Los clips quedan separados y editables. Si hay un hueco, se conserva. Podés juntarlos primero con el imán.
- **Incluir audio vinculado** aplica un fundido de volumen con la misma duración al cambiar el efecto. Desmarcalo antes del cambio para modificar solo la imagen. Para fundir solo el sonido, seleccioná el clip de audio en su pista.
- Elegí **Ninguna** en el borde que quieras limpiar. **Ctrl + Z** deshace la última operación. Al acortar un clip, Cleave reduce los efectos si ya no caben. Al dividirlo, conserva la entrada al principio y la salida al final.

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
| `fallos-v1.log` | Al limpiar, al superar 64 KiB o al detectar 14 días sin actividad durante el mantenimiento. Registra la hora, versión y categoría de los errores y bloqueos de vista previa, sin nombres de archivos ni contenido. |
| `Proyectos` y `Medios` | La limpieza de caché los conserva. Al cerrar la edición, se quitan las copias temporales que nunca guardaste. |
| `Ventana` | El perfil de Cleave lo administra Edge. El panel muestra su tamaño por separado. |

El límite de 1 GiB se aplica a vistas previas. Para exportar, reservá espacio adicional junto al destino para el MP4 y los segmentos temporales del montaje. La limpieza conserva los originales y las exportaciones.

## Exportación

El primer video define los fps, el códec de referencia y la resolución inicial. Después de recortar, **Exportar → Resolución → Lienzo** conserva el tamaño del recorte. Si de un video de 1408 × 1190 elegís un área de 982 × 808, el MP4 sale a 982 × 808. Para ampliarlo, elegí **1080p** y obtendrás 1312 × 1080 sin cambiar el proyecto ni agregar franjas negras.

Los formatos 720p, 1080p, 1440p (QHD, rotulado 2K) y 2160p (UHD) indican el lado corto del video. Se conserva la proporción y se redondea a dimensiones pares para el MP4. Por ejemplo, un proyecto 9:16 a 1080p produce 1080 × 1920.

### Ampliar un recorte

En **Exportar → Ancho y alto (px)** escribí cualquiera de las dos medidas. La otra se calcula desde la proporción del lienzo. Por ejemplo, para duplicar un recorte de 982 × 808, escribí **1964** en el ancho y el alto quedará en **1616**. Si escribís un número impar, Cleave lo ajusta a un número par al salir del campo. Revisá las medidas finales en el resumen. Estos cambios solo se aplican al MP4.

<a href="images/escalado.png"><img src="images/escalado.png" width="550" alt="Escalado de 1280 × 720 a 1920 × 1080 con Lanczos y el perfil Video sin pérdida"></a>

La captura muestra una ampliación de 1,5×. El [ejemplo para agentes](examples/escalado.jsonl) fija el ancho en 1920 px y deja que Cleave calcule el alto.

En **Filtro de escala** podés elegir cómo se calculan los píxeles nuevos. **Auto** usa Lanczos al ampliar. Para probar una imagen más suave, elegí **Spline**. Para conservar los bordes de un dibujo en pixel art, usá **Vecino más cercano** y un múltiplo entero, por ejemplo 2×. Los títulos se dibujan a la resolución final. Ampliar una imagen no recupera la información que se perdió al grabarla.

Para un archivo de uso diario, probá **Mayor calidad**. Para conservar exactamente los fotogramas que salen del procesamiento en SDR de 8 bits y formato YUV 4:2:0, elegí **Video sin pérdida · H.264**. Este perfil usa la CPU. Puede producir archivos muy grandes, con compatibilidad limitada en algunos reproductores. La conversión de color, el escalado y los efectos ocurren antes de codificar. El audio sigue siendo AAC.

### Reducir el tamaño sin cambiar la resolución

**Video Optimizer** usa [selección automática](examples/video-optimizer-auto.jsonl) por defecto. También podés elegir [dos pasadas por CPU](examples/video-optimizer.jsonl) o [una GPU específica](examples/video-optimizer-amd.jsonl).

1. En **Exportar**, dejá **Resolución** en **Origen** o **Lienzo** y elegí **Perfil → Tamaño objetivo · CPU o GPU**.
2. Indicá el peso aproximado del MP4 en **MB**. Para un video de 40 MB probá primero con 30 MB. Si necesitás reducirlo más, probá con 25 MB desde el mismo original. Con un único video completo, el panel compara el objetivo con el archivo original.
3. Elegí el códec y dejá **Codificación** en **Automática**. Junto a esa opción aparece el motor previsto. Al cambiar el códec, Cleave vuelve a comprobar qué motores son compatibles. El mensaje final indica cuál se usó.
4. Al terminar, revisá el tamaño real y compará las escenas con movimiento, letras pequeñas y texturas finas. La compresión puede perder detalle. El aviso por tasa baja es orientativo. Si hay un límite de subida estricto, dejá un margen porque el tamaño final puede variar.

<a href="images/video-optimizer.png"><img src="images/video-optimizer.png" width="550" alt="Objetivo de 25 MB con HEVC, AMD AMF, 1280 × 720 y 30 fps"></a>

El **37,7 %** de la captura compara el objetivo con el original. El MP4 de esta prueba sintética ocupó **20,35 MB**. Consultá el tamaño final en el mensaje de exportación o en [el informe del agente](MODO_AGENTE.md#escalado-y-video-optimizer).

| Motor | Cómo funciona |
| --- | --- |
| **Automática** (predeterminada) | Busca una GPU que supere la prueba del códec y del perfil. Ante un fallo de aceleración reconocido, prueba las demás GPU disponibles y por último la CPU. |
| **CPU · 2 pasadas** | Primero analiza el video y después reparte los datos entre las escenas. En montajes largos trabaja por segmentos. Es una buena opción cuando importa mantener la calidad en las escenas más exigentes. |
| **AMD AMF** | Usa bitrate variable y, hasta 1080p, precodificación asistida de AMF. Por encima de 1080p se desactiva esa ayuda porque en las pruebas 4K60 de la RX 9070 XT podía reducir demasiado el bitrate. |
| **NVIDIA NVENC** e **Intel Quick Sync** | Experimentales. Automática puede elegirlos si superan la prueba local del perfil. La selección se probó por simulación. Falta validar la codificación en estas placas. |

Con GPU, Cleave mide el MP4 temporal completo, incluido el audio. Si supera el objetivo y queda margen para bajar la tasa de video, hace un segundo intento desde las fuentes. Si ya cabe, entrega el primer MP4. El tamaño es aproximado incluso después del ajuste.

La selección automática prioriza la aceleración disponible. La calidad depende del material, el códec y los MB elegidos. Para comparar, exportá el mismo fragmento con **Automática** y **CPU · 2 pasadas**, manteniendo el mismo códec y objetivo. Revisá los detalles finos durante el movimiento.

### Codificación

El perfil equilibrado usa el bitrate del primer video y ajusta el objetivo según el códec y la cantidad de píxeles. El tamaño real varía con la duración y la complejidad. Una recodificación con pérdida no garantiza identidad con el original.

| Motor | Aceleración para clips sencillos | Estado |
| --- | --- | --- |
| AMD AMF | D3D11VA y escalado AMF | Probado con AV1, H.264 y HEVC en RX 9070 XT |
| NVIDIA NVENC | NVDEC, CUDA y escalado CUDA | **Experimental** |
| Intel Quick Sync | QSV y escalado QSV | **Experimental** |
| CPU | libaom-av1, libx264 o libx265 | Disponible sin GPU compatible |

**Automática** respeta el códec elegido. Al recodificar, prueba los motores compatibles en el orden de alto rendimiento de Windows. Si reconoce un fallo de aceleración, puede volver a intentar con otro motor y, por último, con CPU. Si elegís un fabricante manualmente, mantiene ese codificador o informa el fallo. El resultado indica qué motor terminó la exportación.

La primera vez que elegís cada códec, Cleave intenta codificar dos cuadros sintéticos de 640 × 360 por fabricante detectado. Video Optimizer hace una comprobación independiente de 36 cuadros con los ajustes de ese perfil. No escribe archivos de prueba en disco. Las opciones que fallan quedan deshabilitadas para esa combinación durante la sesión. Después de cambiar de GPU o actualizar el controlador, cerrá y volvé a abrir Cleave. Si hay dos tarjetas de la misma marca, se ofrece un motor y FFmpeg elige el dispositivo dentro de esa familia.

La prueba corta verifica el codificador. La compatibilidad del decodificador, la resolución de salida y la transferencia directa dependen del equipo. Para probar una GPU nueva, exportá primero un fragmento breve y elegí el fabricante explícitamente. Verificá la duración, el audio, la imagen y el motor informado al terminar.

La ruta directa mantiene los cuadros en la GPU para un único clip visual compatible que cubre todo el montaje, incluso con cortes al inicio o al final, sin efectos ni cambios de encuadre. Al reducir proporcionalmente con el filtro **Auto**, los perfiles **Equilibrado** y **Menor tamaño** pueden usar el escalador del fabricante. **Mayor calidad** usa Lanczos con el filtro **Auto**. Si elegís un filtro específico, el escalado se procesa en la CPU. Los títulos, filtros y capas pueden seguir usando la GPU para codificar. **Video sin pérdida · H.264** siempre codifica en la CPU.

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
