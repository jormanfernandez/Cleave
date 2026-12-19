# Editar con un agente sin tomar el escritorio

Prueba del 19 de diciembre de 2026 con Cleave 0.6.0 en Windows 11. La primera parte registra los obstáculos encontrados en la edición original. El modo **`--agent` permite repetir el recorrido sin abrir selectores ni tomar el escritorio**. La [guía del protocolo local](MODO_AGENTE.md) incluye ejemplos que se pueden ejecutar.

## Qué pasó en la partida de Helldivers 2

El encargo fue conservar la partida y el audio, entender los chistes por lo que se ve y se escucha, y agregar comentarios breves en inglés. Durante la edición cambiaron el idioma, el largo y la ubicación de los textos. El proyecto quedó con 37 títulos editables en una pista, sin superposiciones, sobre un MP4 AV1 de 2,97 GB, 3840 × 2160, 60 fps y 13 min 47,83 s.

**El mayor obstáculo fue pasar de un montaje válido a un MP4 sin intervención gráfica.** En el ejecutable con el que edité la partida, importar y elegir destino abrieron dos tipos de diálogo de Windows. Además, tuve que ejecutar la interfaz web en Edge sin ventana para que Cleave dibujara los títulos. Aceptar una ruta de salida resolvería el selector de archivos, pero seguiría faltando esa parte de la exportación.

| Paso | Qué me sirvió | Dónde se complicó | Qué debería poder pedirle a Cleave |
| --- | --- | --- | --- |
| Iniciar | `Cleave.exe --server` entregó una URL local de sesión. | Tuve que leer el código y las pruebas, conservar esa URL y enviar `ping` durante el análisis. El proceso inactivo sale a los 110 s si no está exportando. | Consultar versión, capacidades y esquema. Mantener una sesión mientras siga abierto el canal del agente y cerrarla explícitamente. |
| Importar | El registro de medios validó el original y devolvió su ID. | `api/import` abrió el selector nativo aunque ya conocía la ruta. `CLEAVE_FIXTURES` y `CLEAVE_TEST_OUTPUT` están limitados a compilaciones de depuración. | Abrir por ruta local autorizada al arrancar. Reutilizar el archivo por ID, sin duplicar gigabytes ni usar el portapapeles. |
| Entender la partida | Los binarios de FFmpeg y FFprobe incluidos permitieron trabajar localmente. | El analizador externo admitía hasta 512 MiB. Ese límite era externo a Cleave. Preparé muestras, planchas con tiempos, recortes del chat y fragmentos de audio por separado. | Obtener una plancha por intervalo, acercarse a una región y escuchar unos segundos desde el mismo reloj. Devolver el tiempo real de cada muestra. |
| Montar y corregir | Reutilicé `project`, `insert`, `frame` y `validate` de `web/timeline.mjs`. Guardé y reabrí con `save`, `open` y `activate`. | El script dependía del repositorio, gestionaba identificadores y reconstruía el proyecto para hacer correcciones. | Crear un proyecto con el video y su audio vinculado. Crear o modificar títulos en lote por ID estable, con validación previa y una sola escritura. |
| Colocar texto | Las posiciones normalizadas y los saltos de línea permitieron acercar cada frase a quien habla. | Para evitar tapar la mira, el chat o una baja tuve que revisar el inicio, centro y final de cada título. `frame` obtiene la fuente y agrega un medio, no muestra el montaje compuesto. | Pedir imágenes del montaje con texto, límites en píxeles y avisos de recorte. Revisar solo los títulos que cambiaron, sin llenar Medios. |
| Exportar | `estimate` indicó resolución, códec, tamaño estimado y GPU. Cleave conservó el proyecto separado del MP4. | `export` necesita los PNG de los títulos. Los produce Canvas en el cliente. Usé el flujo de la interfaz con Playwright y el selector nativo de destino. Al ajustar la posición cancelé ese diálogo y repetí la operación. | Renderizar el proyecto guardado por ID y revisión. Generar títulos internamente, elegir destino antes de empezar y fallar sin diálogos si ya existe. |
| Seguir y comprobar | `job` informó el porcentaje y `cancel` está disponible. | El mensaje siguió diciendo «Preparando video…» durante la codificación. Las comprobaciones de imagen y audio requirieron herramientas aparte. | Identificar el trabajo, informar etapa, avance y motor real. Consultar el resultado y verificar el MP4 con un informe legible por máquina. |

## Qué quedó resuelto

- **Archivos y sesión.** El [modo agente](../src/studio/agent.rs) usa entrada y salida estándar. El proceso recibe los archivos permitidos mediante `--input` y un destino exacto mediante `--output`. La sesión sigue abierta mientras el cliente mantenga abierta la entrada. El editor interactivo conserva sus selectores.
- **Títulos y exportación.** El editor y el agente comparten [la preparación de títulos](../web/titleImages.ts). Un [WebView2 oculto](../src/window/canvas.rs) ejecuta la lógica de Cleave para crear el borrador de un solo medio y rasterizar texto. El agente puede pasar el proyecto completo en JSON. Se comprobó en Windows con sesión de escritorio iniciada. El uso como servicio sin sesión interactiva queda por verificar.
- **Resultado de la partida.** La exportación original terminó con AMD AMF y produjo 49.670 fotogramas a 60 fps, AAC estéreo y 4.328.305.330 bytes. Se detectó el texto sobre sus regiones en los 37 puntos medios y su ausencia en ocho controles. La comparación de 14 ventanas de audio con el original no detectó desfase, incluso alrededor de la unión a los 634,75 s.
- **Prueba con el nuevo modo.** La importación y la estimación se repitieron con el original y el proyecto entero. Se exportó una copia en memoria de 6,5 s del tramo del platino y se cotejó con la exportación interactiva. El texto de dos líneas conservó la posición junto al personaje. Otra copia de 7,5 s concentró los 37 títulos para verificar su aparición a ambos lados de la unión de segmentos. Se detectaron los 37 en las regiones previstas. La [prueba automatizada](../tests/agent.mjs) usa material sintético y cubre importación, borrador, estimación, texto, estéreo, cancelación y protección de archivos.

## Segunda etapa implementada

| Necesidad observada | Operaciones disponibles | Cómo se comprueba |
| --- | --- | --- |
| Ver una partida extensa sin subirla | `media.inspect`, `media.sample` con tiempos, recorte, plancha paginada y WAV | Se probó la fuente 4K, incluido el chat a los 70,05 s y una ventana de ocho segundos de audio. |
| Agregar o sacar archivos sin controlar Windows | `media.add`, `media.insert` y `media.export` | La [receta de medios](examples/medios.jsonl) crea tres recursos e inserta una captura con un ID de la sesión. |
| Corregir una edición sin reconstruirla | `project.create`, `project.get`, `titles.apply`, `project.save` y `project.open` | Se probó un lote inválido, una simulación, un cambio de posición y un conflicto de guardado entre procesos. |
| Revisar el resultado antes del render largo | `project.preview` para fotogramas o video con audio | Se revisó el inicio, el centro y el final del comentario del platino. La muestra de cinco segundos se generó con el grafo de composición del editor. |
| Seguir y controlar la salida | `estimate`, `export`, `job`, `wait`, `cancel` y `export.verify` | La [receta de edición](examples/partida.jsonl) verifica la codificación, la señal estéreo y los píxeles de los títulos en el MP4. |

El [cliente PowerShell](../scripts/Invoke-CleaveAgent.ps1) permite ejecutar esas recetas línea por línea. La [prueba integral](../tests/agent-workflow.mjs) usa una biblioteca aislada. Las reglas de edición están en [agentEdit.ts](../web/agentEdit.ts) y la ejecución se reparte entre [medios](../src/studio/agent/samples.rs), [proyectos](../src/studio/agent/editing.rs), [vistas previas](../src/studio/agent/preview.rs) y [verificación](../src/studio/agent/verify.rs).

## Comprobaciones con el ejecutable instalado

- El ejecutable enumeró 21 operaciones. La guía devuelta por `describe` coincidió con el archivo del repositorio. Las dos recetas anteriores terminaron correctamente en carpetas separadas con un video de prueba de cuatro segundos.
- En el proyecto de Helldivers se abrió una sesión sin permiso para guardar. La simulación del lote reconoció los 37 títulos, sin recortes de texto. La revisión de la sesión y el contenido del archivo guardado quedaron intactos.
- En otro video, sintético, se agregaron 37 títulos por lote, se movió uno y se cambió otro a dos líneas. AMD AMF generó el MP4. El control detectó 37 de 37 títulos y señal en ambos canales de audio.
- Para comprobar un fallo de extracción se pidió el último milisegundo de un video de 30 fps, sin un fotograma nuevo en ese intervalo. Cleave rechazó el recorte y no dejó un MP4 sin video en el destino. Antes de entregar un recurso, el agente comprueba que se pueda abrir y que contenga el tipo de medio pedido.

## Límites del control automático

El análisis entrega material para que el agente evalúe la jugada y los diálogos. El control de audio mide señal en tres ventanas. El de títulos compara los píxeles de las letras en un fotograma por título. Para revisar el sincronismo, el movimiento de un personaje o la oportunidad de un chiste sigue siendo útil inspeccionar un intervalo corto con audio. El protocolo funciona directamente sobre canales estándar. Un adaptador MCP quedaría como integración opcional.

## Hallazgo reproducible sobre el audio

El original tenía AAC estéreo a 48 kHz. Cleave lo registró como `Audio 1 · 0 ch`. En `media::probe` la etiqueta de respaldo usaba `a["channels"]`, pero la consulta `-show_entries` omitía `channels`. Se corrigió la consulta y se comprobó que al importar otra vez aparece `Audio 1 · 2 ch`. Si se desconoce la cantidad se omite en la etiqueta. Los proyectos ya guardados pueden conservar la etiqueta anterior. La mezcla final se verificó por separado.

## Criterios para repetir el recorrido completo

- Usar el ejecutable de distribución y un cliente de terminal. No instalar dependencias de desarrollo, abrir selectores, leer el portapapeles ni cambiar el foco. Dejar otra aplicación en primer plano durante todo el recorrido.
- Usar material sintético para la prueba automática, con audio estéreo que empiece 208 ms después del video, movimiento y un destello. Incluir una ruta con espacios. Mantener las grabaciones personales fuera del repositorio.
- Crear 37 títulos. Mover uno, cambiar otro a dos líneas, volver a abrir y comprobar que queden 37 y que el audio siga vinculado. Probar también una colisión temporal, un texto recortado y una revisión en conflicto.
- Revisar tres fotogramas por título y un intervalo sin texto entre dos remates. Comprobar que el muestreo deje intacta la lista de medios. Comparar los mismos puntos con el editor interactivo y el MP4.
- Probar cancelación, salida existente y ruta fuera del alcance. En todos los casos deben conservarse los originales, el proyecto y los archivos anteriores. Al completar el render, comprobar duración, cadencia, presencia del texto, ambos canales y sincronización antes y después de la unión de segmentos.
