# Estabilidad de Cleave con AV1 4K60

15 de diciembre de 2026 · Windows 11 · RX 9070 XT de 16 GB · Ryzen 7 5700X3D · 32 GB

## Prueba principal

El ensayo de 0.3.0 duró **2 h 11 min 53 s**. Se usó una grabación de Adrenalin de 2110,125 segundos y 7.899.722.291 bytes, con 126.607 cuadros AV1 y una pista estéreo AAC de 48 kHz. El motor se compiló optimizado con las opciones de prueba para aislar el perfil y automatizar las rutas de los archivos. La interfaz se ejecutó en Edge sin ventana visible y sin sonido, con D3D11 habilitado. El archivo original conservó su tamaño y fecha de modificación.

Se tomaron 1582 muestras a intervalos de cinco segundos. Se sumaron el motor de Cleave, sus procesos multimedia y la instancia de Edge dedicada a la prueba. La RAM es el conjunto de trabajo privado residente. La CPU se expresa como porcentaje de todo el equipo. La VRAM corresponde al uso dedicado atribuido a esos procesos por Windows.

| Etapa | RAM mediana | VRAM mediana | CPU mediana | Actividad gráfica de la placa |
| --- | ---: | ---: | ---: | ---: |
| Primera reproducción | 352 MiB | 420 MiB | 1,54 % | 11 % |
| Exportación completa inicial | 600 MiB | 716 MiB | 12,76 % | 19 % |
| Segunda reproducción | 479 MiB | 541 MiB | 1,68 % | 13 % |
| Proyecto vacío al final | 435 MiB | 287 MiB | 0,00 % | 9 % |

Se descartaron los primeros seis minutos de cada reproducción para comparar estados estables, los primeros 40 segundos de la exportación y los primeros ocho del reposo. Las dos reproducciones completas llegaron al final. Edge informó cero cuadros descartados en ambas. Su contador de presentación incluye cuadros mostrados nuevamente y difiere del recuento de paquetes del archivo.

Windows devolvió cifras imposibles de más del 8000 % en el contador de video de esta Radeon. Se excluyeron esas lecturas. La actividad gráfica, las temperaturas y la potencia se consultaron en el controlador AMD desde el minuto 2,4. Corresponden a toda la placa e incluyen otras aplicaciones y pruebas auxiliares. El uso específico del codificador de video queda sin cuantificar. Los máximos observados fueron 61 °C en la GPU, 64 °C en el punto caliente y 78 °C en la memoria.

## Edición y liberación de memoria

En seis ciclos se hicieron 132 saltos por el metraje, 66 divisiones con deshacer y 36 inserciones de títulos con eliminación. Se alternaron filtros y marcadores, se guardó y se cambió a un proyecto vacío en cada ciclo. Cada montaje de control combinó cuatro fragmentos, cuatro títulos y filtros. Los seis MP4 verticales dieron 3600 cuadros a 60 fps, 720 × 1280 y 60 segundos de audio y video. Tardaron entre 78 y 85 segundos.

- El máximo global muestreado fue de 2885 MiB de RAM privada residente, 3495 MiB de memoria privada comprometida, 910 MiB de VRAM y 21,1 % de CPU. Los picos de RAM coincidieron con las exportaciones de varias capas. Este es el principal costo que queda por optimizar. Conviene medir la composición de tramos consecutivos con menos decodificadores simultáneos antes de alterar la estrategia de lotes.
- La VRAM volvió a 271–289 MiB de mediana con el proyecto vacío en cada ciclo. Tras la última limpieza quedaron unos 430 MiB de RAM y 287 MiB de VRAM mientras la ventana seguía abierta. Edge conservó más recursos que al iniciar. Durante la segunda reproducción la pendiente de RAM fue de aproximadamente 0,07 MiB por minuto tras el calentamiento.
- Se investigó una acumulación de referencias en la automatización. Al cambiar las esperas de Playwright se estabilizaron los manejadores. En una prueba adicional con interacciones directas y recolección forzada, los 16 ciclos terminaron con 668 nodos y 105 manejadores. El uso de memoria de Edge se estabilizó en los últimos ciclos de ese control. No se forzó la recolección en la prueba principal.
- No se confirmó una fuga progresiva de RAM ni VRAM. El alcance es una sesión con esta grabación y este equipo. El muestreo puede omitir picos más breves. La limpieza redujo la caché de 3260 bytes a cero. El registro de fallos se mantuvo vacío y los procesos de la sesión terminaron.

## Hallazgo en la exportación directa

Con el motor AMD forzado para evitar la copia del video intacto, la primera exportación volvió del 11 % al inicio y pasó al recorrido compatible de AMF. Tardó 1117 segundos en total. Se obtuvo un MP4 de 7.820.752.097 bytes y 126.608 cuadros. El intervalo de 33,3 ms entre dos cuadros del original y la normalización a 60 fps explican la diferencia de un cuadro. Ambas pistas duraron 2110,133 segundos.

La repetición aislada reprodujo el error de FFmpeg por agotamiento del conjunto fijo de 24 superficies de decodificación. El punto de fallo varió entre ejecuciones. En 0.3.1 se amplió la reserva de la ruta D3D11 directa de 10 a 34 superficies adicionales, con 48 en total para este AV1. La composición con efectos y la copia sin recodificar conservan sus rutas previas.

La verificación repitió la exportación completa con el motor optimizado y sin la ventana de Edge. Terminó en **806,6 segundos sin reintento**, un 27,8 % menos de tiempo que la primera ejecución, incluido el intento interrumpido. El resultado volvió a medir 7.820.752.097 bytes, 126.608 cuadros y 2110,133 segundos en ambas pistas. No se comparó el contenido de los MP4 byte por byte.

En el tramo compatible inicial FFmpeg usó medianas de 12,7 % de CPU, 249 MiB de RAM residente y 214 MiB de VRAM. En la verificación directa fueron 1,0 %, 49 MiB y 252 MiB. La memoria privada comprometida de FFmpeg aumentó de 388 a 794 MiB al reservar más superficies. Son dos ejecuciones con distinto recorrido, con tareas de desarrollo concurrentes y sin control de la carga de otras aplicaciones. El ahorro observado es específico de esta prueba.
