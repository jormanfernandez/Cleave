# Usar Cleave desde un agente

El ejecutable de Windows admite un proceso local con stdin y stdout. Para editar videos se puede trabajar sin abrir ventanas ni usar el mouse, el teclado o el portapapeles del usuario.

1. Consultá [el protocolo local](docs/MODO_AGENTE.md). Si solo tenés el ejecutable, enviá `{"op":"capabilities"}` y `{"op":"describe"}` a `Cleave.exe --agent` por entrada redirigida. Conservá un proceso por proyecto y leé cada respuesta antes de continuar.
2. Declará las rutas con `--input` y `--output-dir`. Para registrar el trabajo en Proyectos agregá `--library` y usá `project.save`. Para retomar una edición usá `--project-id` y `project.open` con todas sus fuentes autorizadas.
3. Con `media.sample` inspeccioná imagen, tiempos y audio. `media.add` agrega archivos a Medios, `media.insert` crea clips y `media.export` entrega originales, capturas PNG, audio WAV o fragmentos MP4.
4. Para cambios de texto, `titles.apply` admite claves estables, correcciones parciales y `dryRun`. Revisá `clipped` y usá `project.preview` para mirar el resultado. Comprobá la revisión antes de guardar.
5. Reutilizá el mismo `preset` en `estimate`, `project.preview` y `export`. Para escalar con la proporción del lienzo, indicá `resolution: 0` y un lado par en `width` o `height`. Para reducir el peso a la resolución del lienzo, omití ambos lados y usá `resolution: 0`, `mode: "target"` y `targetMB`. Con `encoder: "auto"` se elige la primera GPU compatible y queda la CPU como respaldo. Consultá `result.encoders.preferred` en `estimate` y `result.engine` en `wait`. Si necesitás dos pasadas completas, elegí `cpu`. NVIDIA e Intel son experimentales.
6. Tras `export`, esperá `state: "done"` con `wait` o `job`. Revisá `export.verify` y sus páginas. Si hay un límite de subida, compará `result.bytes` con ese límite. Ante un error, corregí el pedido antes de guardar o exportar.

## Ejemplos

[Cliente PowerShell 7](scripts/Invoke-CleaveAgent.ps1) · [Agregar y exportar recursos](docs/examples/medios.jsonl) · [Revisar, titular y exportar](docs/examples/partida.jsonl)

[Escalar a 1920 px de ancho](docs/examples/escalado.jsonl) · [Video Optimizer automático con objetivo de 25 MB](docs/examples/video-optimizer-auto.jsonl)

## Desarrollo

La entrada del agente está en [src/studio/agent.rs](src/studio/agent.rs). Los cambios de montaje y el dibujo de títulos comparten código con [web/timeline.mjs](web/timeline.mjs) y [web/titleImages.ts](web/titleImages.ts). La guía se incluye en el ejecutable al compilar. Para probar sin reemplazar la instalación, usá `.\scripts\Build.ps1 -LocalRust -Test -NoInstall`. La [prueba de integración](tests/agent-workflow.mjs) usa medios sintéticos y una biblioteca aislada.
