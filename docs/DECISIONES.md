# Cleave · Decisiones del 15 de diciembre de 2026

## Preferencias confirmadas

- La aplicación abre en una ventana propia con acceso directo, sin instalar Electron.
- El perfil inicial de exportación es equilibrado. La referencia de tamaño por minuto y de códec es el primer video importado.
- La salida MP4 incluye una mezcla estéreo lista para compartir. La edición conserva los streams independientes.

## Implementación

- `src/main.rs` inicia el servidor de la aplicación únicamente en `127.0.0.1` con puerto efímero y ruta aleatoria por sesión. Valida host y origen. Los datos mutables se envían por POST en JSON. La interfaz se ejecuta en Edge en modo aplicación, con perfil de usuario separado. El servidor sale tras unos 110 segundos de inactividad sin exportación.
- `src/studio.rs` gestiona diálogos de Windows, archivos autorizados por ID, guardado en temporal con reemplazo atómico, avance y cancelación. Los archivos de proyecto quedan fuera del repositorio. Cada exportación requiere un nombre nuevo.
- `src/media.rs` consulta FFprobe, responde a solicitudes HTTP Range, genera miniaturas, vistas compatibles y picos de audio de 10 ms a demanda. Los bloques de un minuto se piden de a uno, con una caché acotada en el cliente.
- `web/timeline.mjs` contiene la edición de clips y grupos. `web/tracks.ts` gestiona la interacción y `web/waves.ts` dibuja el área visible. Los tiempos son segundos, los cortes interactivos usan la grilla de fotogramas y las coordenadas se normalizan entre 0 y 1.
- `web/preview.ts` usa Canvas y Web Audio. Reutiliza el decodificador cuando el audio y el video comparten tiempos. `web/crop.ts` opera sobre el fotograma de origen. Los títulos se rasterizan de nuevo al tamaño de salida, con la misma rutina del monitor.
- `src/render` define dimensiones, bitrate, composición, mezcla y ejecución de FFmpeg. D3D11VA acelera la decodificación principal cuando corresponde. AMF codifica en Radeon. Los filtros y la mezcla también usan CPU. Un montaje complejo se procesa en lotes para acotar decodificadores simultáneos. Se usa audio ALAC intermedio y se comprime a AAC una sola vez al final.
- `scripts/Build.ps1` separa las herramientas de desarrollo del programa terminado. Node, pnpm, Rust, LLVM y los artefactos de pruebas se pueden regenerar y no son dependencias de ejecución.

## Comprobaciones locales

En Windows 11 con Radeon RX 9070 XT se inspeccionaron cinco MP4 de Adrenalin, todos AV1 3840 × 2160 con cadencia nominal de 60 fps, BT.709 y audio AAC a 48 kHz. Uno tenía cuatro canales en un único stream. Los videos y las rutas privadas se excluyen del repositorio.

- El recorrido en Edge abrió un clip, reprodujo, recortó, dividió, deshizo y rehízo cambios. Agregó un título, un segundo audio y un filtro, guardó notas, reabrió el proyecto y exportó por AMD. FFprobe confirmó 720 × 1280, 180 cuadros a 60 fps, tres segundos y AAC estéreo. Se verificó además la extensión del montaje con una imagen fija.
- Se probó acceso alrededor del minuto 60 en una grabación de 17,5 GB y una exportación breve desde una posición avanzada. No se renderizó la hora completa.
- El flujo de video de una toma completa sin edición visual conservó su SHA-256. En otra comprobación se verificó la alineación de una pista con inicio a 200 ms.
- La batería local incluye 16 pruebas de edición y 11 de Rust. Tres pruebas de Rust requieren los ejecutables multimedia. Se habilitan con `cargo test --locked -- --include-ignored`.

## Límites y próximos controles

La vista previa de color y desenfoque usa filtros del navegador. El resultado de FFmpeg puede variar ligeramente. La salida HDR no está implementada. Un proyecto conserva rutas absolutas y no empaqueta sus medios. Si se cambia la ubicación de una fuente hace falta restaurarla. Antes de ampliar el soporte de formatos conviene repetir las pruebas con metraje HDR, orientación por metadatos y sesiones largas con muchos clips superpuestos.

## Versión 0.2 · Edición sobre el lienzo

- `web/geometry.ts` comparte las medidas de imagen y título entre el monitor y la selección. Los bordes ajustan un eje. Las esquinas mantienen la proporción salvo con Mayús en imágenes y videos. Durante el gesto se dibuja un borrador y se registra una sola edición al soltar. Esc cancela.
- El modelo conserva `zoom` y admite dos factores opcionales, `stretchX` y `stretchY`, con valor inicial 1. Los proyectos anteriores se abren sin migración. El render escala cada eje antes de superponer y descarta la copia directa del flujo si cambia cualquiera de los dos factores.
- `web/handles.ts` implementa el recorte directo y la edición de texto. `web/quick.ts` cambia el menú según el tipo de clip y el lugar del clic. Se mantiene el inspector lateral. El arrastre prepara la inserción en una copia, valida enlaces, bloqueos y colisiones y aplica el conjunto de una vez.
- Al pegar desde el Explorador, `src/clipboard.rs` contrasta los archivos del evento con los de Windows. Si no hay coincidencia completa, `src/ingest.rs` recibe los bytes de cada archivo en flujo. Los medios generados se conservan fuera de la caché de previsualización. El fotograma se extrae de la fuente usando el tiempo del cabezal, el inicio del clip y su desplazamiento dentro del original.
- La exportación limita el grafo al número de fotogramas del montaje y mantiene la cadencia del grafo en FFmpeg. Una prueba con video AV1 4K a 60 fps, lienzo vertical, recorte y siete títulos pasó de 1220 a 1218 fotogramas, con audio y video de 20,300 segundos. La captura de fuente dio un PNG de 3840 × 2160.
- Pasaron 24 pruebas de línea de tiempo, 18 de Rust y el recorrido de Edge. El recorrido usa eventos de pegado con archivos reales y rutas de prueba, sin reemplazar el portapapeles del usuario. El selector de destino de PNG se reemplaza por una ruta de prueba en la compilación de depuración.

## Versión 0.3 · Rendimiento y almacenamiento

- Para este proyecto personal se prioriza la RX 9070 XT. En un montaje sencillo compatible se evita descargar cuadros a RAM entre la decodificación D3D11VA y AMF. Se preserva la composición para filtros y títulos, y Lanczos para reducir en Mayor calidad.
- Se separan los archivos de proyecto y los medios permanentes de las vistas previas regenerables. La cuota es por sesión y la limpieza automática respeta el bloqueo de otras ventanas. Los diagnósticos guardan únicamente hora, versión y tipo de fallo.
- Las aperturas y guardados se coordinan entre la interfaz y el motor. Si dos ventanas editan la misma revisión, la segunda conserva sus cambios en una copia. Los selectores nativos de archivos se muestran al frente mientras están abiertos.
- La [auditoría de la versión 0.3](AUDITORIA-0.3.md) detalla las pruebas, los límites de la revisión y las mediciones en el equipo de referencia.

## Versión 0.4 · Selección de GPU

- Windows enumera los adaptadores físicos por preferencia de rendimiento. Cleave identifica al fabricante por su ID de proveedor y prueba la codificación con FFmpeg para cada códec solicitado. El resultado se conserva durante la sesión. Si falla la consulta a Windows, se prueban los tres fabricantes.
- Cada adaptador define cómo decodificar, escalar y codificar. En modo automático, un fallo de aceleración puede llevar a repetir la exportación con otro motor. Si hay varios segmentos, se reinician juntos para mantener el formato. Elegir un fabricante manualmente permite cambiar la decodificación a CPU y conserva el codificador seleccionado.
- En Windows 11 con la RX 9070 XT se verificaron AV1, H.264 y HEVC. En cortes de tres segundos de una grabación 4K60, FFprobe confirmó 180 cuadros y audio AAC estéreo de la misma duración. También se probó H.264 por CPU. La [prueba de GPU](GUIA.md#probar-una-gpu-nueva) queda disponible para validar NVIDIA e Intel en equipos compatibles. Hasta entonces, esos adaptadores son experimentales.

## Versión 0.5 · Guardado manual

- Cada apertura y cada cierre de proyecto crean un montaje vacío en memoria. El ID de 32 ceros queda reservado para esa plantilla. El motor permite editar y exportar con ese ID, pero impide persistirlo como documento. El primer guardado asigna otro ID sin perder el historial de edición.
- Abrir la lista, editar, exportar y salir sin guardar dejan los proyectos en disco intactos. Solo se escriben al solicitar el guardado o crear explícitamente un proyecto vacío. La eliminación valida el ID y la revisión de cada elemento confirmado bajo el mismo bloqueo que el guardado.
- La ventana Win32 usa WebView2 para consultar al editor antes de aceptar el cierre. El motor espera a que termine el guardado solicitado. Si falla, el montaje sigue abierto. Se mantiene Edge como alternativa para equipos sin WebView2.
- Para probar la X de Windows con una sesión aislada, ejecutá `cargo test --locked --features native-dialog-tests window::tests:: -- --ignored` después de compilar la interfaz. Podés definir `CLEAVE_FIXTURES` con la ruta de un video para comprobar también la decodificación.
