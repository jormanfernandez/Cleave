# Auditoría de Cleave 0.3

15 de diciembre de 2026 · Windows 11 x64 · RX 9070 XT de 16 GB · Ryzen 7 5700X3D · 32 GB de RAM

Se revisaron por separado el editor, el motor multimedia y el almacenamiento con el servidor local. Los hallazgos se contrastaron con el código y pruebas dirigidas. Para los ensayos de edición se usaron proyectos aislados, una copia del montaje y originales en modo lectura.

## Hallazgos y correcciones

| Prioridad | Qué podía pasar | Cambio y evidencia |
| --- | --- | --- |
| Alta | Una apertura lenta podía pisar ediciones nuevas. Dos ventanas podían guardar sobre la misma versión. | Se invalidan respuestas obsoletas y se ordenan los guardados. Al detectar otra revisión en disco se crea una copia y el editor continúa en ella. Se probaron demoras de apertura, cancelación, dos instancias y el segundo guardado de la copia. |
| Alta | Al interrumpir una transferencia grande, el lector podía reservar tanta RAM como bytes faltaban. | El descarte usa un búfer de hasta 64 KiB. Una prueba del lector verifica el máximo solicitado. Los archivos incompletos se retiran. Ver [cambios locales de tiny_http](../vendor/tiny_http/CLEAVE.md). |
| Alta | Un proyecto alterado podía aportar rutas, referencias o números incoherentes. El servidor y los procesos multimedia podían agotar recursos. | Se validan identificadores, rutas locales, enlaces, tipos, tiempos y rangos. El servidor solo escucha en loopback, con prefijo aleatorio y comprobaciones de host y origen. Se limitan conexiones, solicitudes, lecturas y procesos auxiliares. Se comprobó el cierre de un decodificador bloqueado. |
| Alta | Un corte entre cuadros con cadencia variable podía elegir el cuadro siguiente. Una fuente truncada podía generar una cola congelada. | El grafo conserva los cuadros previos necesarios para el corte y recorta audio y video por sus marcas de tiempo. Se valida el tamaño del original y se aborta ante errores de decodificación. Se contrastaron fotogramas y muestras PCM con una referencia y se probó una entrada truncada. |
| Media | El recorte podía usar dimensiones invertidas cuando el archivo indicaba giro de 90° o 270°. | Se toman las dimensiones visibles y se revisan metadatos de proyectos previos. Un H.264 de 320 × 180 con orientación vertical produjo 180 × 320, 60 cuadros y dos segundos. |
| Media | Editar un título y hacer clic en el lienzo podía perder el último cambio. Cada marcador rehacía las pistas. | Se confirma la edición antes de cambiar la selección y se actualizan solo los marcadores. En una prueba local con 1200 títulos, diez cambios de marcador pasaron de 63–87 ms a 3–4 ms de ejecución síncrona. Esto mide el controlador, no los fps de reproducción. |
| Media | Los títulos de lienzo completo y las capas sincronizadas repetían trabajo. El historial y el registro de medios podían retener datos innecesarios. | Se rasteriza solo el área visible de cada título y se reutilizan los repetidos. La vista previa comparte decodificador si coinciden fuente y desplazamiento. Se acotan el historial y el registro de recursos. El montaje de siete títulos produjo el mismo SHA-256 del MP4 antes y después de optimizar los títulos. |
| Media | Tras un cierre inesperado podían quedar temporales. Escribir la salida de FFmpeg en disco generaba trabajo evitable. | El motor protege sesiones activas mediante un archivo bloqueado, limita la caché y permite limpiar desde la interfaz. De FFmpeg conserva los últimos 4 KiB de error en RAM. Las pruebas cubren caducidad, cuota, archivos ajenos, otra sesión activa y limpieza manual. |

## Rendimiento de la Radeon

Se comparó el recorrido habitual de AMF con decodificación D3D11VA y el recorrido directo que mantiene los fotogramas en la GPU. Mismo fragmento AV1 3840 × 2160 a 60 fps, desde el segundo 12, 180 cuadros, tres pasadas alternadas por configuración. Las cifras son medianas de la etapa de video de FFmpeg sin audio.

| Salida | AMF habitual | D3D11 directo con AMF | Reducción de tiempo |
| --- | ---: | ---: | ---: |
| 3840 × 2160 | 2431 ms | 1806 ms | 25,7 % |
| 1920 × 1080 | 1817 ms | 1348 ms | 25,8 % |

En 4K las dos recodificaciones dieron el mismo SHA-256. En 1080p el escalado bicúbico de AMF produjo un archivo un 3,5 % mayor en esta muestra. Para reducir con Lanczos elegí **Mayor calidad**. Una medición corta no predice la duración de un montaje con efectos o varias capas.

La ruta directa requiere un solo clip visual compatible durante todo el montaje, SDR de 8 bits, sin giro, filtros ni reencuadre, a igual resolución o con reducción proporcional. El audio se mezcla por separado. Si el controlador rechaza el recorrido directo, se intenta el habitual para errores reconocidos de aceleración. En automático también está disponible la alternativa por CPU ante errores de AMF. La copia del video intacto sigue teniendo prioridad cuando corresponde.

## Espacio y diagnóstico

- La cuota de vistas previas es de **1 GiB por sesión**. Cada tarea reserva su espacio, publica solo un resultado válido y devuelve la diferencia. Se descartan primero los archivos menos usados recientemente. Una vista compatible demasiado grande puede no generarse.
- Al iniciar y al abrir proyectos se revisan las sesiones abandonadas. Para la versión anterior, sin bloqueo, se requieren al menos 24 horas de antigüedad. La limpieza se limita a nombres conocidos y omite directorios redirigidos. El cálculo detallado del perfil y de los medios se hace al abrir el panel.
- Los fallos no controlados de la interfaz y los pánicos de Rust se registran por categoría, versión y hora. Se agrupan repeticiones. El archivo se reinicia antes de exceder 64 KiB y se retira tras 14 días sin actividad al ejecutar mantenimiento. El usuario también puede borrarlo.
- El perfil de Edge incluye componentes administrados por el navegador. Se solicitan límites de 64 MiB para caché de disco y 32 MiB para medios. El perfil completo puede ocupar más. Los proyectos, medios persistentes y archivos de exportación están fuera de la cuota. Un corte de energía durante una exportación puede dejar temporales junto al destino. Cleave evita explorar o borrar carpetas de salida del usuario.

## Validación y límites

Pasaron 24 pruebas de línea de tiempo, 38 de Rust, 3 del lector de transferencias y dos recorridos en Edge. También se verificaron los diálogos nativos de apertura y guardado en el escritorio de Windows. Clippy terminó sin advertencias con todas las características habilitadas.

El motor integrado exportó el fragmento a 4K y 1080p con 180 fotogramas y 3,000 segundos de AV1 y AAC estéreo. El montaje vertical de 720 × 1280 dio 1218 fotogramas y 20,300 segundos en ambos streams. Se verificó que el proyecto de origen conservó su hash.

En seis cortes de control de video AV1 coincidieron todos los fotogramas. En un corte justo al inicio de un grupo de imágenes, 124 muestras de audio AAC decodificado variaron hasta 58 unidades sobre 32768 respecto de decodificar desde el comienzo. La duración se mantuvo. Se conserva la búsqueda rápida para evitar decodificar toda la grabación. Una fuente ya incompleta antes de importarla, pero legible y sin errores señalados por FFmpeg, podría pasar las comprobaciones.

La revisión identificó retención de recursos y trabajo redundante. No se confirmó una fuga progresiva de VRAM ni se realizó una prueba térmica o de uso continuo de varias horas. El control de revisión protege entre instancias de Cleave. Un programa externo que ignore el bloqueo aún podría modificar un proyecto durante el guardado.
