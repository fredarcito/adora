# Adora

Prototipo de escritorio en Rust y GPUI. La [especificación](LUMINA.md) cubre el producto completo. Esta iteración permite preparar cantos, consultar la Biblia y proyectar textos, imágenes y videos en una ventana independiente.

## Desarrollo

Para probar los cambios locales, usa `cargo run --locked --offline` desde el proyecto con las dependencias disponibles. Para una biblioteca temporal usa `LUMINA_DATA="$(mktemp -d)" cargo run --locked --offline`. El llavero del sistema se comparte. Consulta el [plan de continuidad](CONTINUAR.md).

## Ejecución

La app de Finder y el ZIP corresponden a la versión anterior 0.3.0. Para ver los cambios de desarrollo, usar el comando de terminal de abajo. Para reconstruir el paquete con firma local usar `./scripts/macos-app.sh`. El paquete 0.3.0 para uso local incluye FFmpeg 7.1 de imageio-ffmpeg 0.6.0 y su aviso de licencia. No está notarizado. Antes de distribuir, revisar las licencias de los componentes y la entrega de los fuentes correspondientes. Para reconstruir con video, indicar la ruta absoluta del ejecutable en `LUMINA_FFMPEG` al ejecutar el script. Sin copia integrada se busca ffmpeg en el PATH del proceso.

Con Rust estable y las herramientas de desarrollo del sistema instaladas, ejecutar desde esta carpeta.

```sh
cargo run --release --locked
```

En **Crear canto**, usar **Cargar ejemplo** o escribir un título y pegar una letra. También se admite un archivo de texto UTF-8 de hasta 64 KiB. Dejar una línea vacía entre párrafos. Se pueden indicar encabezados como [Verso 1], [Coro] y [Puente] en líneas propias.

Elegir **Párrafos** para trabajar sin red ni modelos. Revisar el orden y las repeticiones, dividir las secciones más largas y guardar. La búsqueda local incluye el título, el artista y el texto original. La edición de la letra seguida de una nueva generación vuelve a calcular la estructura. El aviso de OBS es una estimación según el ancho del texto y las líneas.

SQLite guarda los cantos en el directorio de datos local del usuario, dentro de Lumina/lumina.sqlite3. En macOS se usa ~/Library/Application Support/Adora. Se puede indicar otro directorio mediante LUMINA_DATA.

## Análisis opcional

Los modelos reciben líneas numeradas y proponen límites de secciones. Adora reconstruye el texto con las líneas originales. Es necesario un modelo que acepte solicitudes de chat con respuesta JSON. Si no está disponible, se puede volver a Párrafos.

- **Local** usa Ollama en el puerto 11434. Elige un modelo instalado o configura `LUMINA_LOCAL_MODEL`.
- **Nube** abre **IA**, revisa la URL base HTTPS del proveedor compatible con Chat Completions e introduce la API key. Pulsa **Consultar modelos** o escribe el identificador. Elige un modelo compatible con JSON y pulsa **Guardar proveedor y modelo**. La clave se guarda en el llavero del sistema y SQLite conserva la URL y el modelo. Sin perfil guardado se admiten `LUMINA_CLOUD_URL`, `LUMINA_CLOUD_MODEL` y `LUMINA_CLOUD_KEY`. Consultar modelos contacta al proveedor. Generar en la nube envía las líneas de la letra y puede tener costo.
- **Catálogo** admite un archivo `catalogo.json` en el directorio de datos con una lista como `[{"title":"Ensayo","artist":"Equipo","lyrics":"Texto propio"}]`. Las búsquedas externas y los enlaces de YouTube y Spotify aportan metadatos. Para crear diapositivas usa una letra autorizada del catálogo, un archivo o texto pegado.

## Preparar una reunión

1. En **Pantallas**, pulsa **Detectar** e identifica los monitores. Asigna pantallas diferentes a Congregación y Retorno o usa **Ventana** para ensayar. Guarda la configuración. Si cambia la conexión, vuelve a detectar y revisa la asignación.
2. Para OBS con cámara pequeña, captura la ventana de Congregación y superpón la cámara en OBS. Para letras sobre la cámara, activa **OBS Lower Thirds** y captura esa ventana con transparencia. Comprueba el canal alfa antes del servicio. El retorno tiene el texto actual, el siguiente, reloj, cuenta regresiva y mensajes privados.
3. En **Cantos** o **Multimedia → + Presentación**, usa el editor compartido para dividir diapositivas, ajustar estilos y colocar capas. Revisa el aviso de texto largo para OBS.
4. En **Servicio** crea un orden con nombre y fecha. Añade elementos y arrastra secciones para ordenarlas. Seleccionar un elemento prepara el contenido sin cambiar la proyección. Quitar la entrada conserva el original en la biblioteca.

## Operación

- **F1 · Cantos.** Cargar un canto, elegir una diapositiva y pulsar Abrir proyección. Con la salida abierta, un clic sobre otra diapositiva la proyecta. La elección de otro canto en la biblioteca por sí sola conserva la salida previa.
- **F2 · Multimedia.** Importar imágenes PNG, JPEG o WebP, videos MP4, M4V, MOV, MKV, WebM o AVI y carpetas locales. La biblioteca almacena una copia y miniaturas. Los archivos idénticos comparten almacenamiento. Se omiten enlaces simbólicos y formatos no compatibles. Límites de importación de 64 MiB y 36 megapíxeles por imagen.
- **Listas de video.** Escribe el nombre de la lista y pulsa **+**. Arrastra videos desde la biblioteca o añade una carpeta completa con **+ Carpeta a lista** o arrastrándola al panel inferior. Se incluyen sus subcarpetas en el orden de la biblioteca y se omiten las imágenes. Si vuelves a añadir la carpeta se repiten las entradas. El deslizador inferior ajusta las miniaturas de la lista. El botón × quita solo esa entrada.
- **Reproducir.** Pulsa una miniatura o ▶. En el panel derecho, haz clic en la barra de tiempo para saltar a otro punto, incluso en pausa. **Silenciar** conserva el volumen elegido. El panel indica el video en curso, su posición en la lista, el tiempo restante y el siguiente video automático. Cambiar de lista conserva la reproducción. Usa **▶ Lista** para iniciar la lista que acabas de abrir. **■** detiene el video y vuelve al contenido anterior.
- **Al terminar.** Pulsa **Continuo** para cambiar a **Manual** y mantener el último cuadro hasta que decidas avanzar. **↻ 1** repite el video actual y **↻ Lista** vuelve al primero después del último. Son opciones excluyentes. El botón › permite avanzar aunque esté activa la repetición individual. Los modos y el orden se guardan en la biblioteca. Las listas de 0.2.0 se abren con la repetición individual desactivada.
- **Fondos de video.** En Cantos o Biblia pulsa **▶ Videos** en Fondos y elige una miniatura. También puedes usar **+ Importar** o **Multimedia → Usar como fondo**. Se incluyen dos fondos en movimiento. El bucle es silencioso y se mantiene al cambiar el texto. Un color sólido configurado en la diapositiva puede ocultarlo.
- **Motor de video.** La decodificación por software funciona a 1280 × 720 y 30 fps. Solo se precarga el siguiente video automático, con una cola de dos cuadros y sin abrir un segundo dispositivo de audio. Los fondos se repiten en silencio.
- **Usar como fondo** mantiene la letra y recorta la imagen para cubrir la salida. **Proyectar imagen** conserva las proporciones de la foto completa. **Volver al texto** recupera el contenido anterior.
- **F3 · Biblia.** Escribir `jn 4 1`, `Sal 23`, un rango del mismo capítulo como `1 Co 13:4-7` o una frase. El rango destaca el pasaje y permite continuar la lectura después del último versículo. También se puede seleccionar libro, capítulo y versículo. El deslizador cambia el tamaño de lectura del operador. Favoritos y fijados se guardan por separado. Enter proyecta una referencia única. Si hay varias coincidencias, seleccionar el capítulo y pulsar el versículo. Espacio o flecha derecha avanza y flecha izquierda retrocede fuera del campo de búsqueda. La edición incluida es [Reina-Valera 1909](assets/README.md). El historial dura la sesión.
- **Salida.** En modo ventana se puede arrastrar Congregación al monitor de destino. Con esa ventana activa, F11 cambia a pantalla completa y Esc vuelve a ventana. Los controles de negro y ocultar letra son independientes. Los cambios de fondo y los controles de tamaño son para la sesión actual.

## Comprobaciones

```sh
cargo fmt --check
cargo test --release --locked
cargo run --release --locked -- --smoke-test
cargo run --release --locked -- --smoke-keys
cargo run --release --locked -- --smoke-video
python3 scripts/video-check.py
cargo run --release --locked -- --bench-output
cargo run --release --locked --bin bench_reader
```

Las pruebas de integración y --bench-output necesitan escritorio gráfico. --smoke-keys envía eventos a GPUI. --smoke-video y video-check.py usan FFmpeg con patrones de prueba y audio silencioso. La primera abre Adora con datos temporales, ejecuta acciones del asistente, comprueba la persistencia y la transición entre módulos y cierra las ventanas. No simula pulsaciones físicas ni evalúa la apariencia.

La medición de la versión 0.1.0 usa un proceso de salida independiente, espera confirmación de cada cuadro y registra 120 cambios de texto tras 10 de calentamiento. En el M1 Pro de desarrollo con Metal a 1920 × 1080 se midieron los siguientes tiempos en ms para una ventana de texto sobre degradado.

| Tramo | Mediana | p95 |
|---|---:|---:|
| Inicio del dibujo hasta el envío a la GPU | 7,03 | 7,66 |
| Inicio del dibujo hasta confirmar la GPU | 8,16 | 8,95 |
| Envío del comando hasta recibir respuesta entre procesos | 8,32 | 9,18 |

La prueba no mide cuánto tarda en encenderse el píxel ni incluye todo el procesamiento de un clic en GPUI. No demuestra el rendimiento con varias salidas o con video.

La prueba bench_reader mide el buscador sin UI. Con 31.102 referencias cargadas en 57,4 ms, 400 consultas de referencia y 400 de frase sobre cuatro casos por grupo dieron p95 de 0,001 y 0,834 ms respectivamente en el mismo Mac. Es un conjunto reducido con caché caliente. La búsqueda de frases limita la vista de resultados a 60 coincidencias.

Los versículos largos se dividen en fragmentos de hasta 195 caracteres para la plantilla actual, priorizando puntuación. Espacio recorre las partes antes de cambiar la referencia. Hay 18 registros sin texto en el archivo de origen. Se omiten al avanzar y pulsarlos no vacía la salida.

## Alcance pendiente

Queda validar la interfaz frente a las maquetas, el rendimiento de la vista previa, el retorno en monitores físicos, la transparencia en OBS, los modelos reales y la compatibilidad con Windows y Linux. También quedan funciones avanzadas del editor, archivos de audio independientes, recorte de video y fundidos. La vista previa recibe imágenes BGRA de 320 píxeles de ancho mediante una cola de un cuadro. En Multimedia el monitor permanece fijo al desplazar los controles. Con el binario de desarrollo actualizado, ejecuta `python3 scripts/preview-check.py` para medir la entrega y comprobar los bordes en tres formatos. Usa `target/debug/adora --smoke-video` para verificar la geometría del monitor en GPUI.
