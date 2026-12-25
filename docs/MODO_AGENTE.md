# Cleave para agentes · protocolo local 1

Usá `Cleave.exe --agent` para analizar archivos, preparar una edición, revisar títulos y exportar sin tomar el escritorio. Funciona por stdin y stdout, con una solicitud y una respuesta JSON por línea. No abre el editor ni un puerto HTTP. El ejecutable necesita su carpeta `bin` y usa un WebView2 oculto para trabajar con la línea de tiempo y dibujar texto.

## Descubrir el contrato

En PowerShell 7, desde la carpeta de Cleave, consultá el propio ejecutable. `capabilities` lista las operaciones disponibles y los límites. `describe` devuelve esta guía en `result.guide`. Las versiones anteriores pueden anunciar el mismo número de protocolo con menos operaciones.

```powershell
@('{"op":"capabilities"}','{"op":"describe"}') | & .\Cleave.exe --agent |
    ForEach-Object { $_ | ConvertFrom-Json }
```

## Ejemplos listos para probar

Elegí un video y una carpeta de salida local existente. Los ejemplos no guardan proyectos en la biblioteca ni sobrescriben archivos. El [cliente PowerShell 7](../scripts/Invoke-CleaveAgent.ps1) envía cada línea después de recibir la respuesta anterior y se detiene ante errores. Si usás otro cliente, enviá las mismas solicitudes JSONL al ejecutable.

```powershell
$video = 'D:\Clips\prueba.mp4'
$destino = 'D:\Clips\Salidas'
```

### Escalado y Video Optimizer

Cada ejemplo procesa la entrada completa desde el original. Ejecutá el que te interese con las variables anteriores. Si solo querés calcular la salida, enviá únicamente la primera línea del JSONL.

| Ejemplo | Parámetros principales | Salida |
| --- | --- | --- |
| [Escalado](examples/escalado.jsonl) · [Ver captura](images/escalado.png) | `width: 1920`, `scaler: "lanczos"`, `mode: "lossless"` | `escalado-1920.mp4` con alto proporcional. La codificación H.264 sin pérdida puede generar archivos grandes. |
| [Video Optimizer automático](examples/video-optimizer-auto.jsonl) · [Ver captura](images/video-optimizer.png) | `encoder: "auto"`, `mode: "target"`, `targetMB: 25` | `optimizado-auto-25mb.mp4` con HEVC en una GPU compatible o por CPU. |
| [Video Optimizer con CPU](examples/video-optimizer.jsonl) | `encoder: "cpu"`, `mode: "target"`, `targetMB: 25` | `optimizado-25mb.mp4` a la resolución del lienzo con dos pasadas de H.264. |
| [Video Optimizer con AMD](examples/video-optimizer-amd.jsonl) | `encoder: "amd"`, `mode: "target"`, `targetMB: 25` | `optimizado-amd-25mb.mp4` a la resolución del lienzo con HEVC y AMD AMF. |

```powershell
.\scripts\Invoke-CleaveAgent.ps1 -Inputs $video -OutputDirectory $destino -Requests .\docs\examples\escalado.jsonl
.\scripts\Invoke-CleaveAgent.ps1 -Inputs $video -OutputDirectory $destino -Requests .\docs\examples\video-optimizer-auto.jsonl
.\scripts\Invoke-CleaveAgent.ps1 -Inputs $video -OutputDirectory $destino -Requests .\docs\examples\video-optimizer.jsonl
.\scripts\Invoke-CleaveAgent.ps1 -Inputs $video -OutputDirectory $destino -Requests .\docs\examples\video-optimizer-amd.jsonl
```

Los ejemplos siguen la secuencia `estimate` → `export` → `wait` → `export.verify`. Para adaptar una receta, cambiá el mismo `preset` en las dos primeras solicitudes. Usá un `name` nuevo en `export` si el destino ya existe. Para procesar un recorte guardado, abrí primero el proyecto mediante `project.open` en la misma sesión. Un único `--input` sin proyecto toma el archivo entero.

Con un video sintético de 24 segundos, los ejemplos de CPU conservaron 720 fotogramas a 30 fps y audio AAC estéreo. En la última respuesta, `result.ok` fue `true`. Para el objetivo de 25 MB, `result.bytes` fue `24707318`. Esa verificación comprueba la estructura del MP4. Si el peso es un requisito, compará los bytes reales con el límite antes de entregar el archivo.

### Medios, títulos y montaje

Para estos dos recorridos elegí un video **con audio de al menos cuatro segundos**.

- [medios.jsonl](examples/medios.jsonl) agrega el video a Medios, inserta cuatro segundos con audio vinculado, exporta una captura, un audio y un recorte, y coloca la captura en otra pista. Muestra el montaje en tres momentos.
- [partida.jsonl](examples/partida.jsonl) analiza los primeros cuatro segundos, coloca dos comentarios, simula una corrección, la aplica, revisa el resultado y **exporta el video entero**. Para revisar sin exportar, usá solo las primeras nueve líneas. Adaptá los tiempos y los textos a la jugada real.

```powershell
.\scripts\Invoke-CleaveAgent.ps1 -Inputs $video -OutputDirectory $destino -Requests .\docs\examples\medios.jsonl
.\scripts\Invoke-CleaveAgent.ps1 -Inputs $video -OutputDirectory $destino -Requests .\docs\examples\partida.jsonl
```

## Lanzamiento y permisos

| Argumento del ejecutable | Equivalente del cliente | Alcance |
| --- | --- | --- |
| `--input RUTA` | `-Inputs $video,$imagen` | Se repite una vez por archivo. El índice de la primera entrada es 0. |
| `--output RUTA.mp4` | `-OutputFile` | Destino fijo de `export`. Omití `name` en esa operación. |
| `--output-dir CARPETA` | `-OutputDirectory` | Carpeta local existente para muestras y recursos. También admite `export` con `name` si se omitió `--output`. |
| `--library` | `-Library` | Habilita `project.save` en la biblioteca del usuario. Solo se escribe al pedir esa operación. |
| `--project-id ID` | `-ProjectId` | Permite abrir ese proyecto guardado por su ID de 32 dígitos hexadecimales. Incluí sus medios en `--input`. |

El ejecutable acepta rutas locales absolutas. Los nombres de salida que llegan por JSON son nombres simples con extensión, sin directorios. Los destinos existentes se conservan. El cliente puede leer y modificar el proyecto en memoria sin conceder escritura en la biblioteca. Las operaciones aceptan solo los medios autorizados al inicio y los recursos exportados por esta sesión.

## Cómo conversar con el proceso

- Conservá el proceso durante el recorrido. Usá UTF-8 sin BOM y redirigí ambos canales estándar. El límite de entrada es de 16 MiB por línea incluido el salto. Los errores de arranque van a stderr. Al cerrar stdin, Cleave espera al render en curso. Los cambios en memoria sin guardar se descartan.
- Incluí `op` y, opcionalmente, `id` de correlación. Leé una línea completa antes de decidir qué hacer. La respuesta tiene `id`, `revision` y `result` o, si falló, `error` y `code`. Una operación fallida deja el proceso disponible, salvo si se supera el límite de línea. Un cliente que envía todas las líneas juntas puede ejecutar un guardado tras un error.
- `revision` es un contador de esta sesión. Comienza en 0 y cambia al confirmar una edición. Podés adjuntarlo a cualquier solicitud para rechazar operaciones sobre una versión vieja. La revisión en disco se comprueba por separado al guardar.
- Los tiempos son segundos. Los intervalos incluyen el inicio y excluyen el final. Los números de fotograma empiezan en cero. Usá punto decimal. Las rutas y los ID que devuelve Cleave se reutilizan literalmente.

## Analizar el original

`import` devuelve `result.assets` con ID, ruta y metadatos. `media.inspect` devuelve un solo medio. En las operaciones sobre archivos, `media` acepta un índice o el ID devuelto por el proceso. Si hay una sola entrada autorizada, es la predeterminada. Los ID de medios son locales a la sesión.

```jsonl
{"op":"media.inspect","media":0}
{"op":"media.sample","media":0,"width":480}
{"op":"media.sample","media":0,"from":240,"to":248,"fps":3,"width":640,"audio":true}
{"op":"media.sample","media":0,"times":[70.05],"crop":[0.36,0,0.28,0.175],"width":800}
```

`media.sample` devuelve `frames` con `requested`, `time` real del fotograma y `path`, además de `sheet` con tiempos y `audio.path` si se pidió audio. Los ejemplos largos suponen una grabación de al menos 248 s. Abrí las imágenes y escuchá el WAV para decidir dónde editar.

- Sin cadencia explícita, toma unas doce muestras. Indicá `step` en segundos **o** `fps`. Para instantes concretos usá `times` sin intervalo ni audio. `crop` contiene izquierda, arriba, ancho y alto normalizados entre 0 y 1. `width` va de 64 a 1920 píxeles. `sheet:false` omite la plancha.
- Hasta 48 fotogramas por página. Si `next` tiene un número, repetí la solicitud con ese valor en `from`. Para escuchar elegí `audio:true` y un intervalo de hasta 120 s por página. `stream` elige la pista de audio desde cero.
- Las muestras y las vistas previas quedan en subcarpetas únicas `cleave-review-*` de `--output-dir`. No se incorporan al proyecto. Hay un límite conjunto de 512 MiB por sesión. Se conservan al cerrar para poder revisarlas. Podés retirar esas subcarpetas cuando termines.

## Agregar, insertar y exportar medios

```jsonl
{"op":"project.create","name":"Mi montaje","empty":true}
{"op":"media.add","media":0}
{"op":"media.insert","media":0,"start":0,"offset":1,"duration":3}
{"op":"media.export","media":0,"format":"original","name":"copia.mp4"}
{"op":"media.export","media":0,"format":"png","time":1.4,"name":"foto.png"}
{"op":"media.export","media":0,"format":"wav","from":1,"to":3,"stream":0,"name":"voz.wav"}
{"op":"media.export","media":0,"format":"mp4","from":1,"to":4,"name":"jugada.mp4"}
```

- `media.add` incorpora el archivo a Medios sin tocar las pistas. Repetirlo devuelve `added:false`. `media.insert` también lo incorpora si hace falta. Por defecto lo coloca al final del montaje. `start` es su posición, `offset` el inicio en el original y `duration` el largo. Podés indicar `track` con el ID de una pista compatible o `newTrack:true`. Cleave conserva las pistas de audio vinculadas y busca espacio libre si no elegiste pista.
- `media.export` trabaja con el original. `original` copia sus bytes con la misma extensión. `png` extrae un fotograma de video a resolución original. `wav` entrega PCM estéreo a 48 kHz. `mp4` recodifica el intervalo a H.264 con el primer audio, si existe. WAV y MP4 usan el archivo entero si omitís los tiempos. Para el montaje con títulos usá `project.preview` o `export`.
- La respuesta incluye `path`, `bytes`, `asset` y `media`. Pasá ese último ID a `media.add` o `media.insert` para usar el recurso generado. También se añade al final de la lista de índices. Conservá los archivos usados en proyectos guardados.

## Editar títulos por lote

`project.create` con `name` y `media` prepara el video completo y su audio. También admite `empty:true` para empezar sin clips o `project` para crear una copia de un objeto de proyecto. Usá una sesión por proyecto. `project.get` devuelve `result.project` con las pistas, medios, notas y clips.

```jsonl
{"op":"project.create","name":"one quick game","media":0}
{"op":"titles.apply","revision":1,"items":[{"key":"pregunta","start":0.25,"end":1.95,"text":"does that reach us?","x":0.35,"y":0.38},{"key":"remate","start":2.25,"end":3.75,"text":"yep","color":"#ffea78"}]}
{"op":"titles.apply","revision":2,"dryRun":true,"items":[{"key":"remate","x":0.5,"y":0.58}]}
{"op":"titles.apply","revision":2,"items":[{"key":"remate","x":0.5,"y":0.58}]}
```

- Usá de 1 a 1000 elementos. `key` identifica el título y se guarda como `agentKey`. Para modificar uno existente también podés usar el `id` del clip. Un título nuevo requiere texto, inicio y final. Podés usar `startFrame` y `endFrame` en lugar de segundos. Cleave ajusta los segundos al fotograma más cercano.
- En una corrección se conservan los campos omitidos. Mover solo el inicio conserva la duración. Para quitar un título enviá `{"key":"remate","remove":true}` dentro de `items`. Las pistas bloqueadas se respetan.
- `x` e `y` ubican el centro del título en el lienzo, con origen arriba a la izquierda. `size` usa un porcentaje del lado corto entre 1 y 30, `zoom` va de 0.05 a 10, `color` es `#RRGGBB` y `box` activa el fondo. Indicá `\n` para pasar a otra línea y `track` para elegir una pista de texto.
- El lote se aplica completo o se descarta. `exclusive:true` es el valor predeterminado y evita cruces entre títulos visibles de cualquier pista. `exclusive:false` permite superponer pistas distintas. `dryRun:true` simula el cambio, informa límites en píxeles y devuelve `clipped:true` si alguna caja sobresale. Revisá esa advertencia incluso al confirmar el lote.

## Revisar y guardar

```jsonl
{"op":"project.preview","titles":["pregunta","remate"],"samples":["first","middle","last"],"width":640}
{"op":"project.preview","times":[0.1,1.95,2.25],"sheet":false}
{"op":"project.preview","from":0,"to":4,"width":960}
{"op":"project.save","revision":3}
```

Elegí un modo por solicitud. `titles` admite claves o ID y pide por defecto los tres puntos del ejemplo. `times` pide segundos del montaje. El resultado elimina duplicados, ordena hasta 48 fotogramas y describe los títulos visibles. Las cajas en píxeles corresponden al lienzo `width` × `height` de la respuesta, antes de reducir la imagen. Con `from` y `to` se obtiene `video.path`, un MP4 de hasta 30 s con la mezcla de audio. El ancho de vista solicitado va de 64 a 1920.

`project.save` requiere `--library`. Devuelve `projectId`, `path` y `diskRevision`. Para retomar el montaje, lanzá otro proceso con `--project-id`, los `--input` del proyecto y `--library` si querés actualizarlo. Enviá `{"op":"project.open"}` antes de editar. Si cambió el archivo en otra ventana, el guardado devuelve `REVISION_CONFLICT`. Abrí la versión vigente en otra sesión y conciliá los cambios antes de guardar. La biblioteca está en `%LOCALAPPDATA%\Cleave\Proyectos`.

## Exportar y verificar

```jsonl
{"op":"estimate","preset":{"resolution":0,"codec":"auto","encoder":"auto","mode":"quality"}}
{"op":"export","name":"partida.mp4","preset":{"resolution":0,"codec":"auto","encoder":"auto","mode":"quality"}}
{"op":"wait"}
{"op":"export.verify","checkAudio":true,"checkTitles":true}
```

- `estimate` y `export` aceptan el montaje activo o un objeto `project` completo. Si se omiten ambos, se usa un `draft` de una sola entrada. La operación `draft` devuelve directamente el objeto. Los medios de un proyecto externo deben coincidir en ruta y tamaño con las entradas autorizadas.
- Cada solicitud elige su `preset`. Omitirlo conserva la resolución, el códec de referencia, el motor automático y el modo `balanced`. Si lo enviás, incluí `resolution` (0, 720, 1080, 1440 o 2160), `codec` (auto, av1, hevc o h264), `encoder` (auto, amd, nvidia, intel o cpu) y `mode` (balanced, quality, small, target o lossless).
- `resolution: 0` usa el tamaño del lienzo. Si el proyecto trae `canvasShortSide`, conservá ese campo junto con `ratio` para mantener el tamaño del recorte. Sin ese campo se usa el lado corto del primer video o imagen. Una resolución explícita cambia el tamaño de esa exportación y conserva la proporción.
- Para personalizar la salida, usá `resolution: 0` y agregá `width` o `height` en píxeles pares. Cleave calcula la otra dimensión según el lienzo. Si enviás ambas deben respetar la proporción. El campo opcional `scaler` admite `lanczos`, `spline` o `neighbor`. Usá el mismo preset en la estimación, vista previa y exportación.
- `mode: "target"` requiere `targetMB` positivo en MB decimales. Incluye el audio y una reserva para el contenedor. El objetivo es aproximado. Con `encoder: "auto"`, el motor previsto figura en `result.encoders.preferred` de `estimate`. Se prueban las GPU compatibles en el orden de alto rendimiento de Windows. Ante fallos de aceleración reconocidos, Cleave puede cambiar de GPU y finalmente usar la CPU.
- Para mantener dos pasadas completas en recetas anteriores que usaban `auto` con `target`, cambiá a `encoder: "cpu"`. Las fases `analysis` y `secondPass` se repiten por segmento. Para fijar una GPU, elegí un motor con `available: true` en `result.encoders.hardware`. Se probó `amd` en una RX 9070 XT. `nvidia` e `intel` son experimentales.
- La fase `optimizing` codifica en la GPU. Si el MP4 excede el objetivo y se puede reducir la tasa, `adjusting` repite la codificación una vez desde el original. Comprobá `result.engine` en `wait` y `result.bytes` en `export.verify`.
- `mode: "lossless"` conserva sin pérdida los fotogramas ya procesados en SDR de 8 bits, con H.264 (`codec` auto o h264). El audio sigue en AAC. Como el tamaño es variable, `estimate` devuelve `null` para `bytes` y `bitrate`. Requiere CPU (`encoder` auto o cpu).
- `export` inicia el trabajo. `job` consulta `jobId`, `state`, `phase`, `engine`, `progress` de 0 a 1 y `output`. `cancel` solicita cancelar. `wait` bloquea nuevas solicitudes hasta que termine, así que usá `job` si tenés que poder cancelar. Solo hay un trabajo activo y se conserva el estado del último. Para identificarlo agregá `jobId` a la consulta, cancelación, espera o verificación.
- **El MP4 está listo cuando `state` es `done`.** `export.verify` contrasta el contenedor, resolución, duración, códec, cadencia de video recodificado y audio AAC estéreo con el plan del último trabajo. `checkAudio` informa señal por canal en tres ventanas. El silencio puede ser intencional. `checkTitles` compara el color de los píxeles de las letras en el centro temporal de cada título visible. Si `next` es numérico, repetí con ese `offset`. Revisá `ok` en cada página. Es un control por muestreo y puede fallar con texto diminuto u oculto por otra capa. La sincronización y el sentido del chiste necesitan revisión audiovisual.

Si querés cambiar una sola medida, el primer ejemplo fija el alto en 1080 px y calcula el ancho. El segundo conserva la resolución del lienzo y estima una compresión a 30 MB con HEVC.

```jsonl
{"op":"estimate","preset":{"resolution":0,"height":1080,"scaler":"spline","codec":"h264","encoder":"cpu","mode":"quality"}}
{"op":"estimate","preset":{"resolution":0,"codec":"hevc","encoder":"cpu","mode":"target","targetMB":30}}
```

## Recuperación de errores

| Código | Acción |
| --- | --- |
| `INVALID_REQUEST`, `UNKNOWN_OPERATION` | Comprobá los campos con `describe` y las operaciones con `capabilities`. |
| `UNKNOWN_MEDIA` | Consultá `import` y usá un índice o ID válido. |
| `INVALID_EDIT` | Revisá la clave, los tiempos, las pistas y la superposición. El lote quedó sin aplicar. |
| `REVISION_CONFLICT` | Volvé a leer el estado y compará las revisiones. |
| `PERMISSION`, `OUTPUT_EXISTS` | Revisá el alcance concedido al iniciar o elegí un nombre libre. |
| `BUSY`, `UNKNOWN_JOB`, `NOT_READY` | Consultá `job` antes de reintentar. |
| `LIMIT`, `IO`, `OPERATION_FAILED` | Leé `error` y revisá el tamaño del pedido, las rutas, los límites y los streams. |
